//! Tách văn bản thành dãy chữ số và token chữ, một lượt duy nhất.

use crate::context::Context;
use crate::entity::Entity;
use crate::normalize::is_invisible;
use crate::validate::{PhoneClass, inspect_national_id, inspect_phone, luhn_ok};
use std::cell::Cell;

/// Một dãy chữ số liên tục, có thể có dấu phân cách bên trong.
///
/// `0912.345.678` là một dãy: `raw` giữ nguyên văn, `digits` chỉ còn chữ số.
#[derive(Debug, Clone)]
pub(crate) struct DigitRun<'a> {
    /// Byte bắt đầu trong văn bản gốc.
    pub start: usize,
    /// Byte kết thúc (exclusive) trong văn bản gốc.
    pub end: usize,
    /// Nguyên văn, kể cả dấu phân cách.
    pub raw: &'a str,
    /// Chỉ các chữ số.
    pub digits: String,
    /// Ký tự ngay trước dãy, nếu có.
    pub left: Option<char>,
    /// Ký tự ngay sau dãy, nếu có.
    pub right: Option<char>,
    /// Nhóm chữ số (độ dài từng nhóm), ví dụ `0912.345.678` -> `[4, 3, 3]`.
    pub groups: Vec<usize>,
}

/// Lùi `idx` về biên ký tự UTF-8 gần nhất không vượt quá nó.
///
/// Mọi phép cắt theo khoảng cách byte phải đi qua đây: `&text[a..b]` với `b` rơi
/// vào giữa một ký tự nhiều byte (`ễ` dài 3 byte) làm panic.
pub(crate) fn floor_boundary(text: &str, idx: usize) -> usize {
    let mut i = idx.min(text.len());
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Dấu được phép nằm giữa hai nhóm chữ số.
///
/// Kể cả những biến thể mà máy tự thay vào: Word đổi `-` thành gạch nối không
/// ngắt U+2011 hay gạch ngang U+2013, còn PDF và trang web dùng dấu cách hẹp.
/// Nhìn bằng mắt thì `0912–345–678` và `0912-345-678` là một.
fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '.'
            | '-'
            | '\u{00a0}'
            | '\u{2007}' // dấu cách rộng bằng chữ số
            | '\u{2009}' // dấu cách mỏng
            | '\u{202f}' // dấu cách hẹp không ngắt
    ) || is_dash(c)
}

/// Các dấu gạch ngang ngoài ASCII đứng thay cho `-`.
pub(crate) fn is_dash(c: char) -> bool {
    matches!(c, '\u{2010}'..='\u{2013}' | '\u{2212}')
}

/// Số chữ số nhiều nhất mà một thực thể có thể có (số thẻ ngân hàng, 19 số).
///
/// Dùng làm giới hạn khi gộp các nhóm chữ số qua dấu phân cách. Không có giới
/// hạn này thì `"0912345678 0987654321"` — hai số điện thoại cạnh nhau — gộp
/// thành một dãy 20 chữ số và **cả hai đều bị bỏ sót**.
const MAX_ENTITY_DIGITS: usize = 19;

/// Số chữ số ít nhất để một nhóm có thể **tự nó** là một số hoàn chỉnh.
///
/// Đúng bằng cổng dưới của `bank_account` (8..=16), thực thể số ngắn nhất. Mọi
/// thực thể số khác đều dài hơn: CMND 9, di động và MST 10, định danh và GPLX
/// 12, BHYT 13, IMEI 15, thẻ 16–19.
const MIN_STANDALONE_DIGITS: usize = 8;

/// Dấu ngăn giữa hai nhóm này có nghĩa là "cùng một số" không.
///
/// `MAX_ENTITY_DIGITS` một mình không đủ: nó chỉ hỏi tổng có quá dài không, nên
/// mọi cặp cộng lại dưới 19 số đều được gộp và **cả hai thực thể cùng mất**. Đo
/// được trên `eval/external`:
///
/// | nguyên văn | gộp thành | nhóm | mất |
/// |---|---|---|---|
/// | `0912345678 15/03/1985` | `091234567815` | `[10, 2]` | PHONE + ngày sinh |
/// | `02/09/2001 023456789` | `2001023456789` | `[4, 9]` | ngày sinh + CMND |
/// | `51H-123.45 790123456789` | `12345790123456789` | `[3, 2, 12]` | biển số + GPLX |
///
/// Mỗi dòng là một dấu cách giữa HAI số bị đọc thành dấu ngăn trong MỘT số.
///
/// Tiêu chí: **một nhóm đủ dài để tự nó là một số hoàn chỉnh thì không phải là
/// nhóm của số khác.** Mười chữ số là một số di động, chín số là một CMND, mười
/// hai số là một định danh — chúng không bao giờ là một phần ba của thứ gì.
/// Trong khi nhóm 2–4 số thì tự nó chẳng là gì, nên dấu ngăn cạnh nó đáng tin.
///
/// Lần đầu tôi viết cổng này theo chiều ngược lại — chặn mọi nhóm **trên 4 số** —
/// và nó cắt mất `0912345-678`, một số di động bị in xuống dòng thành `[7, 3]`.
/// Bảy số thì tự nó không là gì cả, nên dấu gạch ấy đúng là dấu ngăn trong một
/// số. Đổi một lượt bỏ sót PII lấy một lượt báo thừa trên mã đơn hàng là đổi sai
/// chiều, nên cổng được viết lại theo "tự nó là một số hoàn chỉnh" thay vì theo
/// độ dài nhóm.
///
/// Hai ngoại lệ nằm ở nơi gọi: MST đơn vị trực thuộc `0101243150-001`, và mã nước hay mã
/// vùng đứng tách, xem [`opens_with_a_dialling_code`].
fn groups_may_join(group: usize, next_group: usize) -> bool {
    group < MIN_STANDALONE_DIGITS && next_group < MIN_STANDALONE_DIGITS
}

/// `+84 912345678`, `028 38124477`: mã nước hay mã vùng, rồi phần còn lại viết liền.
fn opens_with_a_dialling_code(
    code: &str,
    rest: &str,
    plus: bool,
    labelled: impl Fn() -> bool,
) -> bool {
    let country = code == "84" && (plus || rest.len() == 9 && labelled());
    if !country && !(code.starts_with("02") && code.len() <= 4) {
        return false;
    }
    inspect_phone(&format!("{code}{rest}"), country)
        .is_some_and(|p| matches!(p.class, PhoneClass::MobileKnown | PhoneClass::LandlineKnown))
}

/// Một dấu ngăn rồi chữ số nữa.
fn continues_with_digits(rest: &str) -> bool {
    let b = rest.as_bytes();
    matches!(b, [b'.' | b',' | b'/' | b':' | b'-', d, ..] if d.is_ascii_digit())
}

/// Nhóm chữ số vừa đi qua là số tiền, giờ, ngày hay số lượng: `500.000`, `9h30`, `15/3`,
/// `5 triệu`. `rest` là phần văn bản ngay sau nhóm ấy.
fn is_another_quantity(before: usize, group: &str, rest: &str) -> bool {
    if continues_with_digits(rest) {
        // `0912 34 56 78/2` thì `78/2` không phải ngày nào cả.
        let after = &rest[1..];
        let n = after.bytes().take_while(u8::is_ascii_digit).count();
        let (a, b) = (
            group.parse().unwrap_or(99),
            after[..n].parse().unwrap_or(99),
        );
        return group.len() <= 3
            && match rest.as_bytes()[0] {
                b'.' | b',' => n == 3,
                b'/' => (1..=31).contains(&a) && (1..=12).contains(&b) && n <= 2,
                // `STK 1903 6612 3400 11 12-14`; ngắn hơn thì gạch nối còn có thể là của số ấy.
                b'-' => before >= 10 && group.len() <= 2 && n <= 2,
                b':' => a <= 23 && b <= 59 && n == 2,
                _ => false,
            };
    }
    let spaced = rest.strip_prefix(' ');
    let word: &str = spaced
        .unwrap_or(rest)
        .split(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or_default();
    const UNITS: &[&str] = &[
        "triệu", "trieu", "tr", "nghìn", "ngàn", "nghin", "ngan", "tỷ", "đồng", "dong", "VND",
        "VNĐ", "vnd", "vnđ", "giờ", "tuổi", "tuoi",
    ];
    UNITS.contains(&word)
        || spaced.is_none()
            && matches!(
                word,
                "k" | "K" | "h" | "g" | "đ" | "d" | "x" | "kg" | "m" | "p"
            )
}

impl DigitRun<'_> {
    /// Dãy có dạng số tiền viết theo nhóm nghìn (`1.200.000`, `15 000 000`).
    ///
    /// Dùng để khỏi báo số tiền thành số tài khoản. Điều kiện: có phân cách,
    /// nhóm đầu 1–3 chữ số, mọi nhóm sau đúng 3 chữ số, và có ít nhất 2 nhóm.
    pub fn looks_like_grouped_amount(&self) -> bool {
        // Số 0 dẫn đầu loại bỏ khả năng là số tiền: không ai viết
        // `001.304.557.912` đồng. Nhưng **mã tỉnh của CCCD luôn bắt đầu bằng 0**
        // (001 đến 096 theo Phụ lục I TT 17/2024), nên một CCCD viết theo nhóm 3
        // số — `001 304 557 912`, cách xuất file có thật — rơi đúng vào mẫu
        // `[3,3,3,3]` và trước đây bị cổng này phủ quyết. Xem mục 26 của
        // `docs/verification.md`.
        !self.digits.starts_with('0')
            && self.groups.len() >= 2
            && (1..=3).contains(&self.groups[0])
            && self.groups[1..].iter().all(|g| *g == 3)
    }

    /// Ký tự liền kề là chữ cái (dãy số nằm trong một mã như `B1234567`).
    pub fn touches_letter(&self) -> bool {
        let is_letter = |c: Option<char>| c.is_some_and(|c| c.is_alphabetic());
        is_letter(self.left) || is_letter(self.right)
    }
}

/// Tách mọi dãy chữ số trong `text`.
///
/// `ctx` chỉ để biết chữ cái đứng sát trước một dãy có phải là **nhãn** dán liền
/// không: `sđt0912 345 678` thì được gộp nhóm như thường, còn `ipv4 192…` thì không.
pub(crate) fn digit_runs<'a>(text: &'a str, ctx: &Context) -> Vec<DigitRun<'a>> {
    let b = text.as_bytes();
    // Cận trên của số dãy, đếm bằng một lượt quét byte ASCII. `Vec::new()` ở đây
    // nhân đôi từ 1 lên 65 536 trên ngữ liệu 1,5 MB, cộng lại gần 10 MB cấp phát
    // cho 4,5 MB dữ liệu. Dãy có thể **gộp** qua dấu ngăn ở vòng dưới, nên số
    // dãy thô luôn >= số dãy thật.
    let upper = {
        let mut n = 0usize;
        let mut prev = false;
        for &x in b {
            let d = x.is_ascii_digit();
            if d && !prev {
                n += 1;
            }
            prev = d;
        }
        n
    };
    let mut out = Vec::with_capacity(upper);
    let mut i = 0usize;

    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        let starts_after_letter = text[..start]
            .chars()
            .rev()
            .find(|c| !is_invisible(*c))
            .is_some_and(|c| c.is_alphabetic())
            && ctx.glued_at(start).next().is_none();
        let mut digits = String::new();
        let mut groups = Vec::new();
        let mut group = 0usize;
        let mut end = i;

        // Dãy này có mở bằng `(` không — tính cả `(+84`, nơi dấu cộng chen giữa.
        //
        // Mã vùng và mã quốc gia hay viết trong ngoặc: `(028) 3812 4477`,
        // `(+84) 912 345 678`. `)` không phải dấu ngăn thông thường và không
        // được thành dấu ngăn thông thường — `(build 20261105)` thì dấu đóng
        // không nối gì cả. Nhưng khi chính dãy này mở bằng `(` thì dấu đóng ấy
        // là của nó, và cái nó đóng lại là một nhóm chữ số.
        let opened_paren = {
            let mut k = start;
            if k > 0 && b[k - 1] == b'+' {
                k -= 1;
            }
            k > 0 && b[k - 1] == b'('
        };
        let mut closed_paren = false;
        let mut first_separator = None;

        while i < b.len() {
            if b[i].is_ascii_digit() {
                digits.push(b[i] as char);
                group += 1;
                i += 1;
                end = i;
                continue;
            }
            // Dấu phân cách chỉ được tính khi ngay sau nó là chữ số.
            let c = text[i..].chars().next().unwrap();
            let next = i + c.len_utf8();
            // `)` đóng nhóm mở bằng `(`, và sau nó được phép có **một** dấu
            // ngăn thường trước nhóm tiếp theo: `(028) 3812`. Chỉ một lần mỗi
            // dãy, vì một số điện thoại có đúng một mã vùng.
            if c == ')' && opened_paren && !closed_paren {
                let mut j = next;
                if j < b.len() {
                    let c2 = text[j..].chars().next().unwrap();
                    if is_separator(c2) {
                        j += c2.len_utf8();
                    }
                }
                if j < b.len()
                    && b[j].is_ascii_digit()
                    && digits.len() + b[j..].iter().take_while(|x| x.is_ascii_digit()).count()
                        <= MAX_ENTITY_DIGITS
                {
                    closed_paren = true;
                    groups.push(group);
                    group = 0;
                    i = j;
                    continue;
                }
            }
            // Ký tự không hiện hình không ngăn cách gì cả: đi qua nó, giữ
            // nguyên nhóm đang đếm.
            //
            // Đây là lỗ che PII lặng lẽ nhất tìm được: Word chèn dấu nối mềm
            // `U+00AD` ở chỗ ngắt dòng, còn dán từ web hay để lại khoảng trắng
            // rộng-không `U+200B`. Một cái lọt vào giữa `0912345678` thì dãy vỡ
            // thành `[4, 6]` — hai nhóm ngắn, không nhóm nào đủ dài để là số —
            // và số điện thoại **mất hẳn**, không phải tụt điểm. Nhìn bằng mắt
            // thì bản gốc và bản đã che giống hệt nhau.
            //
            // `strip_char` đã bỏ chúng khỏi chuỗi chuẩn hóa, nhưng `digit_runs`
            // quét **văn bản gốc** để span trỏ thẳng vào byte gốc, nên chốt này
            // phải có mặt ở cả hai nơi.
            if is_invisible(c) {
                i = next;
                continue;
            }
            // `0912 - 345 - 678`, `0912  345  678`: hai dấu ngăn liền nhau.
            if c == ' '
                && let Some(j) = wide_gap(b, i)
                && !starts_after_letter
                && phone_groups(&digits, group, &groups, &b[j..])
            {
                groups.push(group);
                group = 0;
                i = j;
                continue;
            }
            if is_separator(c) && next < b.len() && b[next].is_ascii_digit() {
                // Chỉ gộp khi nhóm tiếp theo còn vừa trong giới hạn; nếu không,
                // kết thúc dãy ở đây và để nhóm sau thành một dãy riêng.
                let next_group = b[next..].iter().take_while(|x| x.is_ascii_digit()).count();
                if digits.len() + next_group > MAX_ENTITY_DIGITS {
                    break;
                }
                // Hình dạng nhóm phải nói được rằng đây là một số, không phải hai.
                let floor = out.last().map_or(0, |r: &DigitRun<'_>| r.end);
                let plus = text[..start].ends_with('+');
                let rest = &text[next + next_group..];
                let joins = if groups.is_empty() && group == 10 && next_group == 3 {
                    // `0101243150-001` là mã đơn vị trực thuộc; `0912345678 500.000` và
                    // `0912345678 100k` là một số điện thoại rồi một số tiền.
                    !rest.starts_with(char::is_alphanumeric) && !continues_with_digits(rest)
                } else {
                    groups_may_join(group, next_group)
                        || groups.is_empty()
                            && opens_with_a_dialling_code(
                                &digits,
                                &text[next..next + next_group],
                                plus,
                                || {
                                    ctx.has_before(
                                        Entity::Phone,
                                        start..start,
                                        (start - floor).min(16),
                                    )
                                },
                            )
                };
                let quantity = c == ' '
                    && digits.len() >= 8
                    && is_another_quantity(digits.len(), &text[next..next + next_group], rest);
                let bystander =
                    c == ' ' && is_a_bystander(&digits, &groups, first_separator, &text[next..]);
                if !joins || quantity || bystander {
                    break;
                }
                // Chữ số dính vào chữ cái ở đầu dãy thuộc về **từ**, không phải
                // về một con số, nên dấu ngăn sau nó không nối nó với số kế tiếp.
                //
                // `ipv4 192.168.1.1` là ca lộ ra chuyện này: chữ số `4` của
                // `ipv4` gộp với địa chỉ phía sau thành một dãy năm nhóm
                // `[1,3,3,1,1]`, mà `ips` đòi đúng bốn nhóm, nên CẢ địa chỉ biến
                // mất. `ipv6` cũng vậy.
                //
                // `Q4 0912345678` thì `groups_may_join` đã chặn sẵn (nhóm sau có
                // 10 chữ số, tự nó là một số hoàn chỉnh). Lỗ còn lại đúng ở chỗ
                // số phía sau toàn nhóm ngắn — tức là địa chỉ IP.
                //
                // Cổng này chỉ chặn việc GỘP. Một dãy dính chữ mà đứng một mình
                // không hề đổi, nên mã BHYT `DT4660123456789`, hộ chiếu
                // `C1234567` và mã vận đơn `SPX884712093577` vẫn như cũ.
                if starts_after_letter {
                    break;
                }
                let nineteen = digits.len() == 16
                    && next_group == 3
                    && luhn_ok(&format!("{digits}{}", &text[next..next + 3]));
                // Thẻ 19 số viết `4-4-4-4-3`: mười sáu số đầu qua Luhn chỉ là tình cờ.
                if !nineteen && (c == ' ' || first_separator != Some(c)) && {
                    is_complete(&text[start..end], &digits, &groups, group, plus, || {
                        labelled_as_another_number(ctx, start, floor)
                    }) || !groups.is_empty()
                        && fills_its_label(&digits, next_group, ctx, start, floor)
                        || groups.is_empty()
                            && opens_before_another_number(&digits, c, &text[next..])
                            && !labelled_as_another_number(ctx, start, floor)
                        // `21M-78965 0596 397 722`, `71X9-951.16 0971 484 991`: đuôi biển số,
                        // rồi một số điện thoại viết giãn.
                        || c == ' '
                            && matches!((&groups[..], digits.len()), ([], 4 | 5) | ([3], 5))
                            && follows_a_plate_series(&text[..start])
                            && a_spaced_number_follows(c, &text[next..])
                            && !labelled_as_another_number(ctx, start, floor)
                } {
                    break;
                }
                first_separator.get_or_insert(c);
                groups.push(group);
                group = 0;
                i = next;
                continue;
            }
            break;
        }
        groups.push(group);

        let left = text[..start].chars().rev().find(|c| !is_invisible(*c));
        let right = text[end..].chars().find(|c| !is_invisible(*c));
        out.push(DigitRun {
            start,
            end,
            raw: &text[start..end],
            digits,
            left,
            right,
            groups,
        });
    }
    out
}

/// Con số ngắn đứng cạnh một giá trị viết theo lối khác: `2 59A-123.45`,
/// `2024 113.161.72.44`, `sinh năm 1985 25 tuổi`, `106.7008 25`.
///
/// Nối vào thì cả hai thành một dãy không là gì cả. Dãy mở bằng `0` hay `84` thì để yên:
/// `0912 345.678` là một số điện thoại viết lẫn hai dấu ngăn.
fn is_a_bystander(digits: &str, groups: &[usize], sep: Option<char>, rest: &str) -> bool {
    if digits.starts_with('0') || digits.starts_with("84") || digits.len() > 9 {
        return false;
    }
    if !groups.is_empty() {
        // Một số thập phân, rồi một con số nữa.
        return groups.len() == 1 && digits.len() - groups[0] >= 4 && sep == Some('.');
    }
    if digits.len() > 4 {
        return false;
    }
    let b = rest.as_bytes();
    let n = b.iter().take_while(|x| x.is_ascii_digit()).count();
    match (b.get(n), b.get(n + 1)) {
        (Some(b'.' | b','), Some(d)) if d.is_ascii_digit() => return true,
        (Some(b'/' | b':' | b'-'), Some(d)) if d.is_ascii_digit() && is_a_year(digits) => {
            return true;
        }
        (Some(b'-'), Some(x)) if x.is_ascii_alphabetic() => return true,
        (Some(x), _) if x.is_ascii_alphabetic() => return true,
        _ => {}
    }
    // Năm, rồi thêm chưa tới bốn chữ số: không đủ dài để là số gì, cũng không phải ngày.
    is_a_year(digits)
        && n < 4
        && !matches!((b.get(n), b.get(n + 1)), (Some(b' '), Some(d)) if d.is_ascii_digit())
}

/// Các nhóm đã gom có tự chúng là một số trọn vẹn không.
///
/// `0912 345 678 25 tuổi` từng gom thành một dãy 12 chữ số không là gì cả, và số điện thoại
/// mất hẳn. `groups_may_join` không thấy được, vì nó chỉ xét từng nhóm một.
///
/// `other` cho biết nhãn sát trước có gọi tên một loại số khác không: `STK 0371 000 412 345`
/// là một số tài khoản, dù mười chữ số đầu trông như số di động.
fn is_complete(
    raw: &str,
    digits: &str,
    groups: &[usize],
    group: usize,
    plus: bool,
    other: impl Fn() -> bool,
) -> bool {
    if groups.is_empty() {
        return false;
    }
    let phone = || {
        inspect_phone(digits, plus)
            .is_some_and(|p| matches!(p.class, PhoneClass::MobileKnown | PhoneClass::LandlineKnown))
    };
    match digits.len() {
        10 | 11 if (digits.starts_with('0') || plus) && phone() => return !other(),
        12 if matches!(groups, [3, 3, 3] | [4, 4] | [3, 3] | [6]) => {
            return inspect_national_id(digits).is_some_and(|n| n.is_structurally_valid());
        }
        16 if matches!(groups, [4, 4, 4]) => return luhn_ok(digits),
        _ => {}
    }
    // `113.161.72.44`, `15-03-1985`.
    match (groups, group) {
        ([_, _, _], 1..=3) => raw.split('.').count() == 4 && raw.split('.').all(is_octet),
        ([1 | 2, 1 | 2], 4) => {
            !raw.contains(' ') && (raw.ends_with(year(digits)) && is_a_year(year(digits)))
        }
        _ => false,
    }
}

/// Nhãn sát trước quy định sẵn độ dài, và dãy đã đủ: `số BHXH 7912 345 678 2`.
fn fills_its_label(digits: &str, next: usize, ctx: &Context, start: usize, floor: usize) -> bool {
    let width = (start - floor).min(24);
    let near = |e| ctx.has_before(e, start..start, width);
    match digits.len() {
        // `CMND 079 185 004 418` là số định danh 12 số viết sau nhãn cũ.
        9 => next != 3 && near(Entity::OldIdCard) && !near(Entity::NationalId),
        10 => {
            (near(Entity::SocialInsurance)
                || next != 3 && (near(Entity::PersonalTaxId) || near(Entity::CompanyTaxId)))
                && !near(Entity::BankAccount)
                && !near(Entity::NationalId)
        }
        12 => near(Entity::DriverLicense),
        _ => false,
    }
}

fn is_octet(s: &str) -> bool {
    !(s.len() > 1 && s.starts_with('0')) && s.parse::<u8>().is_ok()
}

fn year(digits: &str) -> &str {
    &digits[digits.len() - 4..]
}

fn is_a_year(s: &str) -> bool {
    s.len() == 4 && (s.starts_with("19") || s.starts_with("20"))
}

/// `3 0912 345 678`, `1985 0912 345 678`: số thứ tự hay năm, rồi một số điện thoại hay số
/// định danh viết giãn.
fn opens_before_another_number(digits: &str, gap: char, rest: &str) -> bool {
    if digits.starts_with('0') || digits == "84" || !(digits.len() <= 3 || is_a_year(digits)) {
        return false;
    }
    a_spaced_number_follows(gap, rest)
}

/// Ngay trước là mã địa phương và seri của biển số: `21M-`, `71X9-`, `93Z `, `29AB`.
fn follows_a_plate_series(before: &str) -> bool {
    let b = before.as_bytes();
    let b = b.strip_suffix(b"-").or(b.strip_suffix(b" ")).unwrap_or(b);
    let b = match b {
        [head @ .., letter, digit] if letter.is_ascii_alphabetic() && digit.is_ascii_digit() => {
            &b[..head.len() + 1]
        }
        _ => b,
    };
    let letters = b
        .iter()
        .rev()
        .take_while(|x| x.is_ascii_alphabetic())
        .count();
    let digits = b[..b.len() - letters]
        .iter()
        .rev()
        .take_while(|x| x.is_ascii_digit())
        .count();
    (1..=2).contains(&letters) && digits == 2
}

/// Ngay sau là trọn một số điện thoại hay số định danh viết giãn.
fn a_spaced_number_follows(gap: char, rest: &str) -> bool {
    if !rest.starts_with('0') {
        return false;
    }
    let mut phone = String::with_capacity(12);
    let mut spaced = false;
    for c in rest.chars() {
        if c.is_ascii_digit() {
            phone.push(c);
            if phone.len() > 12 {
                return false;
            }
        } else if is_separator(c) && phone.len() < 10 {
            // Mười chữ số trở lên thì đã đủ một số di động.
            // `12-0912-345-678`: dấu ngăn như nhau thì không biết đâu là ranh giới.
            if gap != ' ' && c == gap {
                return false;
            }
            spaced = true;
        } else {
            break;
        }
    }
    spaced
        && (inspect_phone(&phone, false).is_some_and(|p| {
            matches!(p.class, PhoneClass::MobileKnown | PhoneClass::LandlineKnown)
        }) || inspect_national_id(&phone).is_some_and(|n| n.is_structurally_valid()))
}

/// Nhãn sát trước dãy, sau con số liền trước nó, là của một loại số không phải điện thoại.
fn labelled_as_another_number(ctx: &Context, start: usize, floor: usize) -> bool {
    let width = (start - floor).min(24);
    let near = |e| ctx.has_before(e, start..start, width);
    !near(Entity::Phone)
        && [
            Entity::BankAccount,
            Entity::BankCard,
            Entity::NationalId,
            Entity::PersonalTaxId,
            Entity::CompanyTaxId,
            Entity::DriverLicense,
            Entity::SocialInsurance,
            Entity::DeviceId,
        ]
        .into_iter()
        .any(near)
}

/// Khoảng trống rộng hơn một dấu ngăn mở ra tại `i`: hai dấu cách, hay ` - `.
/// Trả về vị trí chữ số đầu tiên sau nó.
fn wide_gap(b: &[u8], i: usize) -> Option<usize> {
    let n = match b.get(i + 1..)? {
        [b' ', d, ..] if d.is_ascii_digit() => 2,
        [b'-' | b'.', b' ', d, ..] if d.is_ascii_digit() => 3,
        _ => return None,
    };
    Some(i + n)
}

/// Nối qua khoảng trống rộng có ra đúng hình dạng một số điện thoại không.
///
/// Khoảng trống rộng cũng là thứ ngăn hai cột, và ` - ` cũng là dấu của một
/// khoảng giá trị (`100 - 200`), nên chỉ nối khi dãy mở đầu bằng `0`, các nhóm
/// dài như nhóm của một số điện thoại, và tổng không vượt quá nó.
fn phone_groups(digits: &str, group: usize, groups: &[usize], rest: &[u8]) -> bool {
    let next = rest.iter().take_while(|x| x.is_ascii_digit()).count();
    let first = groups.first().copied().unwrap_or(group);
    if !digits.starts_with('0') || !(3..=4).contains(&first) || !(2..=4).contains(&next) {
        return false;
    }
    if digits.len() + next > 11 {
        return false;
    }
    // Lần nối đầu tiên phải thấy được phần còn lại, để `0800 - 1700` không dính.
    let mut total = digits.len() + next;
    let mut at = next;
    while total <= 11
        && let Some(j) = wide_gap(rest, at)
    {
        let n = rest[j..].iter().take_while(|x| x.is_ascii_digit()).count();
        total += n;
        at = j + n;
    }
    (10..=11).contains(&total)
}

/// Một token chữ hoặc chữ-số.
///
/// `folded` **mượn** chuỗi đã chuẩn hóa của cả văn bản thay vì cấp phát một
/// `String` cho từng token: một file 2 MB có khoảng 400 nghìn token, và chừng ấy
/// lần cấp phát chiếm phần lớn thời gian chạy.
#[derive(Debug, Clone)]
pub(crate) struct Word<'a> {
    /// Byte bắt đầu trong văn bản gốc.
    pub start: usize,
    /// Byte kết thúc trong văn bản gốc.
    pub end: usize,
    /// Byte bắt đầu trong chuỗi đã chuẩn hóa.
    pub nstart: usize,
    /// Byte kết thúc trong chuỗi đã chuẩn hóa.
    pub nend: usize,
    /// Nguyên văn.
    pub raw: &'a str,
    /// Dạng đã bỏ dấu, chữ thường.
    pub folded: &'a str,
    /// Chữ đầu viết hoa.
    pub capitalized: bool,
    /// Toàn bộ viết hoa và dài hơn 1 ký tự.
    pub all_caps: bool,
    /// Có chứa chữ số.
    pub has_digit: bool,
    /// Có chữ thường rồi chữ hoa ngay sau ("nhUNG"): dấu vết dữ liệu bị máy
    /// làm hỏng chữ hoa. Xem [`crate::normalize::TokenSpan::internal_caps`].
    pub internal_caps: bool,
    /// Kết quả tra từ điển tên, xem [`Word::confidences`]. Gói trong một byte vì văn bản lớn có
    /// hàng trăm nghìn từ: `0` là chưa tra, còn lại là `1 + 3 × tên + họ`, đơn vị nửa điểm.
    seen: Cell<u8>,
    /// Kết quả của [`super::placed_names::is_rare_surname`], cũng chỉ tra một lần.
    pub rare: Cell<Option<bool>>,
}

impl Word<'_> {
    /// Độ chắc chắn là một thành tố tên, xem [`crate::data::name_token_confidence`].
    pub fn name_confidence(&self) -> f32 {
        self.confidences().0
    }

    /// Độ chắc chắn là một họ, xem [`crate::data::surname_confidence`].
    pub fn surname_confidence(&self) -> f32 {
        self.confidences().1
    }

    /// Một chữ trong tên bị nhiều luật hỏi lại, nên chỉ tra từ điển lần đầu.
    fn confidences(&self) -> (f32, f32) {
        let half = |n: u8| f32::from(n) / 2.0;
        if let Some(known) = self.seen.get().checked_sub(1) {
            return (half(known / 3), half(known % 3));
        }
        let found = crate::data::confidences(self.folded, self.raw);
        let halves = |c: f32| (c * 2.0) as u8;
        self.seen.set(1 + 3 * halves(found.0) + halves(found.1));
        found
    }

    /// Token có thể là một thành tố tên người: viết hoa, hoặc toàn hoa, không có số.
    pub fn name_shaped(&self) -> bool {
        !self.has_digit && !self.folded.is_empty() && (self.capitalized || self.all_caps)
    }
}

/// Dựng danh sách token từ biên mà [`Normalized`] đã ghi lại.
///
/// Việc **tìm** biên không còn ở đây: nó đi chung lượt với chuẩn hóa, vì cả hai
/// duyệt đúng một dãy ký tự (xem [`crate::normalize::TokenSpan`]). Hàm này chỉ
/// còn cắt lát và không đọc lại một ký tự nào của văn bản.
///
/// `spans` không bị `Vec<Word>` mượn, nên nơi gọi thả nó được ngay sau đây.
///
/// [`Normalized`]: crate::normalize::Normalized
pub(crate) fn words<'a>(
    text: &'a str,
    norm: &'a crate::normalize::Normalized,
    spans: &[crate::normalize::TokenSpan],
) -> Vec<Word<'a>> {
    let hay = norm.text();
    // Lần này là con số **đúng**, không phải cận trên: biên đã đếm xong.
    let mut out = Vec::with_capacity(spans.len());
    for t in spans {
        let (start, end) = (t.start as usize, t.end as usize);
        let (nstart, nend) = (t.nstart as usize, t.nend as usize);
        out.push(Word {
            start,
            end,
            nstart,
            nend,
            raw: &text[start..end],
            folded: &hay[nstart..nend],
            capitalized: t.capitalized,
            all_caps: t.all_caps,
            has_digit: t.has_digit,
            internal_caps: t.internal_caps,
            seen: Cell::new(0),
            rare: Cell::new(None),
        });
    }
    out
}

#[cfg(test)]
mod apostrophe_tests {
    use crate::normalize::Normalized;

    fn toks(text: &str) -> Vec<String> {
        let (n, t) = Normalized::scan(text, false);
        super::words(text, &n, &t)
            .iter()
            .map(|w| w.raw.to_string())
            .collect()
    }

    #[test]
    fn an_apostrophe_between_letters_stays_inside_the_word() {
        // Tên Ê Đê, Cơ Ho, Cơ Tu dùng nháy đơn **bên trong** một thành tố:
        // `H'Hen` là một thành tố, không phải `H` cộng `Hen`.
        assert_eq!(toks("H'Hen Êban"), vec!["H'Hen", "Êban"]);
        assert_eq!(toks("K'Brồi"), vec!["K'Brồi"]);
        assert_eq!(toks("Bh'riu Văn Chơơr"), vec!["Bh'riu", "Văn", "Chơơr"]);
    }

    #[test]
    fn an_apostrophe_not_between_letters_still_separates() {
        // Nháy mở/đóng ngoặc kép không được dính vào từ.
        assert_eq!(
            toks("nói 'xin chào' nhé"),
            vec!["nói", "xin", "chào", "nhé"]
        );
        assert_eq!(toks("Minh' "), vec!["Minh"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digit_runs(text: &str) -> Vec<DigitRun<'_>> {
        super::digit_runs(text, &Context::default())
    }

    #[test]
    fn splits_simple_runs() {
        let r = digit_runs("abc 123 def 4567");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].digits, "123");
        assert_eq!(r[1].digits, "4567");
        assert_eq!(r[1].raw, "4567");
    }

    #[test]
    fn joins_across_single_separators() {
        for text in ["0912.345.678", "0912 345 678", "0912-345-678"] {
            let r = digit_runs(text);
            assert_eq!(r.len(), 1, "{text}");
            assert_eq!(r[0].digits, "0912345678", "{text}");
            assert_eq!(r[0].groups, vec![4, 3, 3], "{text}");
        }
    }

    #[test]
    fn does_not_join_beyond_the_longest_entity() {
        // Hai số điện thoại cạnh nhau phải là hai dãy, không phải một dãy 20 số.
        let r = digit_runs("0912345678 0987654321");
        assert_eq!(r.len(), 2, "{r:?}");
        assert_eq!(r[0].digits, "0912345678");
        assert_eq!(r[1].digits, "0987654321");

        // Số thẻ 16 số viết theo nhóm 4 vẫn gộp bình thường.
        let card = digit_runs("9704 1234 5678 9012");
        assert_eq!(card.len(), 1, "{card:?}");
        assert_eq!(card[0].digits, "9704123456789012");

        // Thẻ rồi tới năm hết hạn: tách đúng chỗ.
        let both = digit_runs("9704 1234 5678 9012 2028");
        assert_eq!(both.len(), 2, "{both:?}");
        assert_eq!(both[0].digits, "9704123456789012");
        assert_eq!(both[1].digits, "2028");
    }

    #[test]
    fn does_not_join_across_slash_or_double_space() {
        let r = digit_runs("01/01/1990");
        assert_eq!(
            r.iter().map(|x| x.digits.as_str()).collect::<Vec<_>>(),
            ["01", "01", "1990"]
        );
        let r2 = digit_runs("12  34");
        assert_eq!(r2.len(), 2);
    }

    #[test]
    fn detects_grouped_amounts() {
        assert!(digit_runs("1.200.000")[0].looks_like_grouped_amount());
        assert!(digit_runs("15 000 000")[0].looks_like_grouped_amount());
        assert!(!digit_runs("0912.345.678")[0].looks_like_grouped_amount());
        assert!(!digit_runs("001199012345")[0].looks_like_grouped_amount());
        // Số 0 dẫn đầu: CCCD viết theo nhóm, không phải số tiền.
        assert!(!digit_runs("001 304 557 912")[0].looks_like_grouped_amount());
        assert!(!digit_runs("036.188.472.905")[0].looks_like_grouped_amount());
        // Không có số 0 dẫn đầu thì vẫn là số tiền như cũ.
        assert!(digit_runs("123 456 789 012")[0].looks_like_grouped_amount());
    }

    #[test]
    fn records_adjacent_chars() {
        let r = digit_runs("B1234567x");
        assert_eq!(r[0].left, Some('B'));
        assert_eq!(r[0].right, Some('x'));
        assert!(r[0].touches_letter());
        let r2 = digit_runs(" 123 ");
        assert!(!r2[0].touches_letter());
    }

    #[test]
    fn spans_are_char_aligned_with_unicode() {
        let text = "Số điện thoại 0912345678 của Nguyễn";
        let r = digit_runs(text);
        assert_eq!(r.len(), 1);
        assert_eq!(&text[r[0].start..r[0].end], "0912345678");
    }

    #[test]
    fn tokenizes_words_with_diacritics() {
        let text = "Anh NGUYỄN Văn a1";
        let (n, t) = crate::normalize::Normalized::scan(text, false);
        let w = words(text, &n, &t);
        let got: Vec<_> = w
            .iter()
            .map(|x| (x.raw, x.folded, x.capitalized, x.all_caps, x.has_digit))
            .collect();
        assert_eq!(got[0], ("Anh", "anh", true, false, false));
        assert_eq!(got[1], ("NGUYỄN", "nguyen", true, true, false));
        assert_eq!(got[2], ("Văn", "van", true, false, false));
        assert_eq!(got[3], ("a1", "a1", false, false, true));
        assert!(w[1].name_shaped());
        assert!(!w[3].name_shaped());
    }

    #[test]
    fn word_spans_slice_cleanly() {
        let text = "Trần Thị Bích Hợp, ĐC: 12 Lê Lợi";
        let (n, t) = crate::normalize::Normalized::scan(text, false);
        for w in words(text, &n, &t) {
            assert_eq!(&text[w.start..w.end], w.raw);
            assert_eq!(&n.text()[w.nstart..w.nend], w.folded);
            assert_eq!(crate::normalize::fold(w.raw), w.folded);
        }
    }

    /// Dấu ngăn không được nối một nhóm **từ 5 chữ số trở lên** vào nhóm khác.
    ///
    /// Cách viết nhóm của tiếng Việt dùng nhóm 2–4 chữ số (`9704 1234 5678 9012`,
    /// `0912.345.678`, `028 3812 4477`). Một nhóm 9, 10 hay 12 số là một mã
    /// hoàn chỉnh, không bao giờ là một nhóm của số lớn hơn — nên khi nó đứng
    /// cạnh một nhóm khác qua dấu cách, đó là HAI số, không phải một.
    ///
    /// Trước bản vá, `MAX_ENTITY_DIGITS` là cổng duy nhất, nên mọi cặp cộng lại
    /// dưới 19 số đều bị gộp, và cả hai thực thể cùng mất:
    ///
    /// | nguyên văn | gộp thành | nhóm | mất |
    /// |---|---|---|---|
    /// | `0912345678 15/03/1985` | `091234567815` | `[10, 2]` | PHONE + ngày sinh |
    /// | `02/09/2001 023456789` | `2001023456789` | `[4, 9]` | ngày sinh + CMND |
    /// | `51H-123.45 790123456789` | `12345790123456789` | `[3, 2, 12]` | biển số + GPLX |
    #[test]
    fn a_long_group_is_its_own_number() {
        let cases: &[(&str, &[&[usize]])] = &[
            // `/` không nằm trong `is_separator`, nên ngày tháng vốn đã là ba
            // dãy rời và do regex trong `pattern.rs` nhận. Việc cần ở đây chỉ là
            // đừng dán năm hay ngày vào mã số bên cạnh.
            ("0912345678 15/03/1985", &[&[10], &[2], &[2], &[4]]),
            ("02/09/2001 023456789", &[&[2], &[2], &[4], &[9]]),
            ("123.45 790123456789", &[&[3, 2], &[12]]),
            // Mặt kia của cổng: nhóm ngắn thì dấu ngăn vẫn đáng tin. Đây là một
            // số di động bị in xuống dòng; bảy số tự nó không là gì cả, nên
            // `[7, 3]` phải gộp. Bản đầu của cổng này cắt mất nó.
            ("0912345-678", &[&[7, 3]]),
            ("DH-2026-0048812", &[&[4, 7]]),
        ];
        for (text, want) in cases {
            let got: Vec<Vec<usize>> = digit_runs(text).iter().map(|r| r.groups.clone()).collect();
            let want: Vec<Vec<usize>> = want.iter().map(|g| g.to_vec()).collect();
            assert_eq!(got, want, "{text:?}");
        }
    }

    /// Mặt kia: nhóm đều đặn 2–4 số vẫn phải gộp thành MỘT dãy.
    #[test]
    fn regular_grouping_still_merges() {
        let cases: &[(&str, &[usize])] = &[
            ("9704 1234 5678 9012", &[4, 4, 4, 4]),
            ("1903 8812 4477 01", &[4, 4, 4, 2]),
            ("0912.345.678", &[4, 3, 3]),
            ("028 3812 4477", &[3, 4, 4]),
            ("001 304 557 912", &[3, 3, 3, 3]),
        ];
        for (text, want) in cases {
            let got = digit_runs(text);
            assert_eq!(got.len(), 1, "{text:?} phải là một dãy: {got:?}");
            assert_eq!(got[0].groups, want.to_vec(), "{text:?}");
        }
    }

    /// Ngoại lệ đã ghi trong `rival_fits`: MST đơn vị trực thuộc viết `[10, 3]`.
    ///
    /// Nhóm đầu 10 số, nên luật ở trên sẽ chặn. Nó là ngoại lệ DUY NHẤT, vì
    /// `company_tax` nhận đúng hình dạng này và không hình dạng nào khác.
    #[test]
    fn a_digit_glued_to_a_word_does_not_absorb_the_next_number() {
        // `ipv4` kết thúc bằng một chữ số, nhưng chữ số ấy thuộc về **từ**, không
        // phải đầu của một con số. Gộp nó qua dấu cách thì địa chỉ IP phía sau
        // thành nhóm thứ năm của một dãy, và `ips` đòi đúng bốn nhóm nên bỏ qua
        // — cả địa chỉ biến mất.
        let r = digit_runs("ipv4 192.168.1.1");
        let shapes: Vec<&[usize]> = r.iter().map(|x| x.groups.as_slice()).collect();
        assert_eq!(shapes, vec![&[1usize][..], &[3, 3, 1, 1][..]], "{shapes:?}");

        // Cổng chỉ chặn việc gộp qua dấu ngăn; dãy dính chữ mà đứng một mình thì
        // không đổi, nên mã BHYT và hộ chiếu vẫn nguyên.
        let r = digit_runs("DT4660123456789");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].digits, "4660123456789");
        let r = digit_runs("C1234567");
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].digits, "1234567");
    }

    #[test]
    fn an_invisible_character_does_not_split_a_number() {
        // Dấu nối mềm (Word, chỗ ngắt dòng) và khoảng trắng rộng-không (dán từ
        // web): trước bản vá, mỗi cái cắt số thành hai nhóm ngắn và cả số biến
        // mất.
        for text in [
            "0912\u{00ad}345678",
            "0912\u{200b}345678",
            "09\u{200d}1234\u{feff}5678",
        ] {
            let runs = digit_runs(text);
            assert_eq!(runs.len(), 1, "{text:?} phải là MỘT dãy");
            assert_eq!(runs[0].digits, "0912345678", "{text:?}");
            assert_eq!(runs[0].groups, vec![10], "{text:?} phải là một nhóm");
        }
    }

    #[test]
    fn the_subsidiary_tax_id_shape_is_the_one_exception() {
        let r = digit_runs("0101243150-001");
        assert_eq!(r.len(), 1, "{r:?}");
        assert_eq!(r[0].groups, vec![10, 3]);
        // Và chỉ đúng `[10, 3]`: 10 số cạnh một nhóm khác thì vẫn là hai số.
        let r2 = digit_runs("0101243150-0012");
        assert_eq!(r2.len(), 2, "{r2:?}");
        assert_eq!(r2[0].groups, vec![10]);
    }
}
