//! Nhận diện các thực thể là dãy chữ số.
//!
//! Thay vì chạy một rừng biểu thức chính quy chồng lấn nhau, bộ này tách văn bản
//! thành các dãy chữ số **một lần** rồi phân loại theo độ dài, cấu trúc và ngữ
//! cảnh. Cách này rẻ hơn, và quan trọng hơn là nó không bao giờ sinh ra hai kết
//! quả lệch nhau vài byte cho cùng một dãy số.
//!
//! Chính sách điểm: điểm nền thấp, cộng thêm khi cấu trúc hợp lệ và khi có từ
//! khóa ngữ cảnh. Những thực thể không có cách kiểm tra nào (số tài khoản, CMND
//! 9 số) **bắt buộc** phải có từ khóa, vì nếu không thì mọi dãy số trong hóa đơn
//! đều thành PII.

use regex::Regex;
use std::sync::LazyLock;

use super::{DigitRun, Doc, Recognizer};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::validate::{PhoneClass, inspect_national_id, inspect_phone, luhn_ok};

/// Cửa sổ tìm từ khóa bên trái một dãy số (byte, trên văn bản gốc).
const LEFT_WINDOW: usize = 56;
/// Cửa sổ bên phải, hẹp hơn: tiếng Việt gần như luôn đặt nhãn trước giá trị.
const RIGHT_WINDOW: usize = 24;

const NAME: &str = "numeric";

/// Điểm của một ứng viên phát ra khi cổng từ khóa không đóng được.
///
/// Nằm dưới ngưỡng mặc định 0.40, nên tự nó không bao giờ được báo ra: nó chỉ
/// tồn tại để lượt đồng hiện diện có cái mà nâng. Xem [`crate::cooccurrence`].
const PROVISIONAL: f32 = 0.25;

pub(crate) struct NumericRecognizer;

impl Recognizer for NumericRecognizer {
    fn name(&self) -> &'static str {
        NAME
    }

    fn entities(&self) -> &'static [Entity] {
        &[
            Entity::NationalId,
            Entity::PersonalTaxId,
            Entity::CompanyTaxId,
            Entity::OldIdCard,
            Entity::Phone,
            Entity::BankCard,
            Entity::BankAccount,
            Entity::SocialInsurance,
            Entity::DriverLicense,
            Entity::DateOfBirth,
            Entity::DeviceId,
        ]
    }

    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>) {
        for (i, run) in doc.runs.iter().enumerate() {
            oddly_separated_phone(doc, i, out);
            if !run.touches_letter() {
                recognize_run(doc, run, out);
                glued_pair(doc, run, out);
                continue;
            }
            // Dãy số nằm trong một mã chữ-số (B1234567, ABC123): để recognizer
            // theo mẫu lo, đừng đoán ở đây — trừ khi chính nhãn đứng đó chứng
            // minh được ranh giới.
            if !label_proves_boundary(doc, run) {
                // `1985-03-15T00:00:00Z`: chữ `T` dính vào đuôi một ngày ISO.
                // Ngày sinh có cổng từ khóa riêng và tự kiểm cả ba thành phần.
                // `DOB:14AUG1991`: cách ghi của ngành hàng không.
                if run.groups == [4, 2, 2] && run.right == Some('T')
                    || matches!(run.groups[..], [1 | 2])
                        && !run.left.is_some_and(char::is_alphanumeric)
                        && run.right.is_some_and(|c| c.is_ascii_alphabetic())
                {
                    date_of_birth(doc, run, out);
                }
                continue;
            }
            let from = out.len();
            recognize_run(doc, run, out);
            let mut i = from;
            while i < out.len() {
                if label_vouches_for(doc, run, out[i].entity) {
                    i += 1;
                } else {
                    out.swap_remove(i);
                }
            }
        }
    }
}

fn recognize_run(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    // `ISBN 0-521-64685-5`: bốn nhóm số mở bằng 0, đúng hình một số cố định.
    if run.raw.contains('-')
        && doc
            .folded(run.start.saturating_sub(12)..run.start)
            .contains("isbn")
    {
        return;
    }
    if is_dotted_quad(run) {
        return;
    }
    phone(doc, run, out);
    national_id_and_personal_tax(doc, run, out);
    company_tax(doc, run, out);
    old_id_card(doc, run, out);
    bank_card(doc, run, out);
    bank_account(doc, run, out);
    social_insurance(doc, run, out);
    driver_license(doc, run, out);
    date_of_birth(doc, run, out);
    device_id(doc, run, out);
}

/// `113.161.72.44`: địa chỉ IP, dù gần đó có nhãn của một dãy mười chữ số.
fn is_dotted_quad(run: &DigitRun<'_>) -> bool {
    run.groups.len() == 4
        && run.raw.bytes().filter(|b| *b == b'.').count() == 3
        && run.raw.split('.').all(|o| {
            o.len() <= 3
                && !(o.len() > 1 && o.starts_with('0'))
                && o.parse::<u16>().is_ok_and(|n| n <= 255)
        })
}

/// `sđt 0912/345/678`, `sđt 0912_345_678`: hai dấu này không phải dấu ngăn chữ số, vì
/// chúng cũng nằm trong ngày tháng và mã. Có nhãn điện thoại đứng trước thì mới ghép.
fn oddly_separated_phone(doc: &Doc<'_>, i: usize, out: &mut Vec<Finding>) {
    let Some([a, b, c]) = doc.runs.get(i..i + 3) else {
        return;
    };
    let gap = &doc.text[a.end..b.start];
    if a.digits.len() != 4
        || !matches!(gap, "/" | "_")
        || &doc.text[b.end..c.start] != gap
        || b.raw.len() != 3
        || c.raw.len() != 3
        || c.touches_letter()
    {
        return;
    }
    let digits = [a.digits.as_str(), &b.digits, &c.digits].concat();
    let span = a.start..c.end;
    if inspect_phone(&digits, false).is_some_and(|p| p.class == PhoneClass::MobileKnown)
        && doc
            .ctx
            .has_before(Entity::Phone, span.clone(), TAIL_LABEL_WINDOW)
    {
        out.push(
            Finding::new(Entity::Phone, span.clone(), 0.80, &doc.text[span], NAME)
                .note("số di động viết với dấu ngăn lạ, có nhãn điện thoại đứng trước"),
        );
    }
}

/// Khoảng cách xa nhất giữa nhãn và giá trị khi **đuôi** giá trị dính chữ.
const TAIL_LABEL_WINDOW: usize = 16;

/// Chỗ chữ gặp số có phải là ranh giới giữa nhãn và giá trị không.
///
/// `Thạnh0912345678` thì không có gì chứng minh, và mục 33 của
/// `docs/verification.md` đã từ chối đoán. `sđt0912345678` thì khác: `sđt` là
/// một mục trong bảng từ khóa, đứng trọn một từ, nên chính nó là ranh giới.
///
/// Bên phải (`sđt: 0912345678nhé`) không có nhãn nào, nên đòi chặt hơn: phần
/// dính phải là một từ toàn chữ, để đuôi của một mã băm không lọt vào.
fn label_proves_boundary(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    if is_letter(run.left) && doc.ctx.glued_at(run.start).next().is_none() {
        return false;
    }
    if is_letter(run.right) {
        let mut n = 0;
        for (at, c) in doc.text[run.end..].char_indices() {
            if c.is_alphabetic() {
                n += 1;
            } else if c.is_numeric() {
                // `sđt0912345678zalo0987654321`: chữ ở giữa là nhãn của số sau.
                return doc.ctx.glued_at(run.end + at).next().is_some();
            } else if c == '_' {
                return false;
            } else {
                break;
            }
        }
        return n >= 2;
    }
    true
}

/// Nhãn ở cạnh có gọi tên đúng loại thực thể này không.
fn label_vouches_for(doc: &Doc<'_>, run: &DigitRun<'_>, entity: Entity) -> bool {
    let is_letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    // `CMND 079185001234` viết theo thói quen cũ vẫn là số định danh 12 số.
    let names = |e: Entity| e == entity || (e == Entity::OldIdCard && entity == Entity::NationalId);
    if is_letter(run.left) {
        if !doc.ctx.glued_at(run.start).any(|k| names(k.entity)) {
            return false;
        }
        // `cake20261221`, `momo20261221`: tên ngân hàng cộng một ngày viết liền.
        if entity == Entity::BankAccount && run.digits.len() < 9 {
            return false;
        }
    }
    if is_letter(run.right) {
        // Đuôi dính chữ thì giá trị còn phải tự kiểm được cấu trúc: `tài khoản
        // 50000000đồng` có nhãn đứng trước mà vẫn là một số tiền.
        // `stk1903447712vcb`: nhãn dính trước, tên ngân hàng dính sau.
        if entity == Entity::BankAccount && is_letter(run.left) {
            const BANKS: &[&str] = &[
                "vcb",
                "tcb",
                "mb",
                "mbb",
                "bidv",
                "acb",
                "vtb",
                "ctg",
                "tpb",
                "vpb",
                "stb",
                "scb",
                "shb",
                "vib",
                "msb",
                "ocb",
                "agribank",
                "vietcombank",
                "techcombank",
            ];
            let tail = doc.text[run.end..]
                .split(|c: char| !c.is_alphanumeric())
                .next()
                .unwrap_or_default();
            return BANKS.iter().any(|b| tail.eq_ignore_ascii_case(b));
        }
        let window = TAIL_LABEL_WINDOW;
        let labelled = doc.ctx.has_before(entity, run.start..run.end, window)
            || (entity == Entity::NationalId
                && doc
                    .ctx
                    .has_before(Entity::OldIdCard, run.start..run.end, window));
        return labelled
            && match entity {
                Entity::Phone => inspect_phone(&run.digits, run.left == Some('+'))
                    .is_some_and(|i| i.class == PhoneClass::MobileKnown),
                Entity::NationalId => {
                    inspect_national_id(&run.digits).is_some_and(|i| i.is_structurally_valid())
                }
                _ => false,
            };
    }
    true
}

/// Điểm cộng từ từ khóa ngữ cảnh, kèm ghi chú để giải trình.
///
/// Hai nguồn, lấy cái lớn hơn: cửa sổ byte quanh dãy số, và ô tiêu đề của cùng
/// cột khi dãy số nằm trong một bảng gạch đứng. Nguồn thứ hai cần thiết vì
/// `LEFT_WINDOW` chỉ 56 byte, còn nhãn trong bảng nằm ở dòng tiêu đề — hàng thứ
/// ba của một bảng đã nằm ngoài tầm với.
///
/// Khi bảng **có hàng tiêu đề**, cửa sổ byte bị bó vào trong chính ô chứa dãy
/// số. Lý do: trong bảng có tiêu đề, các ô là những trường độc lập, nên từ khóa
/// ở ô này không nói gì về ô kia — mà cửa sổ 56 byte thì vượt qua ranh giới ô
/// như không có gì. Hệ quả có thật: trong
/// `| Nhân viên | BHXH | Ghi chú |` + `| Đinh Nhâm | 0122334455 | 0987654321 |`,
/// `BHXH` cách `0987654321` chừng 40 byte, nên số ở cột "Ghi chú" cũng được
/// cộng điểm bảo hiểm xã hội.
///
/// Chỉ bó khi tìm thấy hàng tiêu đề, không bó với mọi hàng gạch đứng: bảng
/// khoá–giá trị (`| Số BHXH | 0309887766 |`) không có hàng tiêu đề, và ở đó
/// nhãn nằm đúng ở ô bên cạnh. Bó hết thì chữa ca này và phá ca kia.
fn boost(doc: &Doc<'_>, entity: Entity, run: &DigitRun<'_>) -> (f32, Option<String>) {
    let found = boost_in(doc, entity, run.start..run.end, LEFT_WINDOW, RIGHT_WINDOW);
    if found.0 < SHORT_LABEL
        && let Some(label) = short_label(doc, entity, run)
    {
        return (SHORT_LABEL, Some(format!("nhãn đứng sát `{label}`")));
    }
    if found.0 > 0.0 && label_belongs_to_a_neighbour(doc, entity, run) {
        return (0.0, None);
    }
    found
}

const SHORT_LABEL: f32 = 0.30;

/// Bỏ những chữ đệm đứng giữa nhãn và giá trị: `mã bảo hiểm của em là`, `số cũ`, `No.`.
fn strip_label_tail(mut label: &str) -> &str {
    const FILLERS: &[&str] = &[
        "la", "so", "no", "number", "cu", "moi", "nay", "ne", "nha", "em", "toi", "minh", "anh",
        "chi", "con", "bo", "me", "vo", "chong", "cua",
    ];
    loop {
        label = label.trim_end_matches(|c: char| !c.is_alphanumeric());
        let word = label
            .rsplit(|c: char| !c.is_alphanumeric())
            .next()
            .unwrap_or("");
        if word.is_empty() || !FILLERS.contains(&word) || label.ends_with("chung minh") {
            return label;
        }
        label = &label[..label.len() - word.len()];
    }
}

/// `bằng B2`, `bằng lái hạng C`, `bằng xe máy`: nhãn bằng lái kèm hạng xe hay loại xe.
fn names_a_licence(label: &str) -> bool {
    const CLASSES: &[&str] = &[
        "a", "a1", "a2", "a3", "a4", "b", "b1", "b2", "be", "c", "c1", "ce", "d", "d1", "d2", "de",
        "e", "fb", "fc", "fd", "fe",
    ];
    let mut words = label
        .rsplit([' ', '\n', ',', '('])
        .filter(|w| !w.is_empty());
    let mut word = words.next().unwrap_or("");
    let classed = CLASSES.contains(&word);
    if classed {
        word = words.next().unwrap_or("");
        if word == "hang" {
            word = words.next().unwrap_or("");
        }
    }
    let of_a_vehicle = match (word, words.next()) {
        ("may", Some("xe")) | ("to", Some("o")) => {
            word = words.next().unwrap_or("");
            true
        }
        ("oto" | "xe", Some(before)) => {
            word = before;
            true
        }
        _ => false,
    };
    word == "bang" && (classed || of_a_vehicle)
}

/// Nhãn quá ngắn hoặc quá đa nghĩa để nằm trong bảng từ khóa: chỉ tính khi đứng **sát**
/// ngay trước dãy số (`Hương cm 251385617`, `sổ BH 4505811551`).
fn short_label(doc: &Doc<'_>, entity: Entity, run: &DigitRun<'_>) -> Option<&'static str> {
    let labels: &[&str] = match entity {
        Entity::OldIdCard => &["cm", "chung minh", "id card"],
        Entity::SocialInsurance => &[
            "so bh",
            "ma bh",
            "ma so bh",
            "so bao hiem",
            "ma bao hiem",
            "ma so bao hiem",
            "so xa hoi",
            "insurance",
            "si",
            "vssid",
            // Thẻ bảo hiểm y tế nay chỉ in mười chữ số của mã BHXH.
            "bhyt",
            "bhtn",
            "bao hiem that nghiep",
            "bhxh",
            "bao hiem ma",
            "vssid dang nhap bang",
        ],
        Entity::DriverLicense => &["bang", "license", "licence", "gp lai xe", "blx", "dl"],
        Entity::BankAccount => &[
            "nhan tien qua",
            "nhan tien ve",
            "nhan tien vao",
            "a/c",
            "donate",
            "bank qua",
            "bank vao",
            "bank cho",
            "hoan tien ve",
            "hoan tien vao",
            "luong ve",
            "luong vao",
            "acct",
            "ibft",
            "ngan hang",
            "ck qua",
            "ck cho",
            "ck toi",
            "tknh",
            "tktt",
            "bien dong so du",
        ],
        _ => return None,
    };
    let left = left_context(doc, run, 40);
    let label = strip_label_tail(left);
    // `chốt sổ 7912345678`: chữ `so` ở đây không phải chữ đệm.
    if entity == Entity::SocialInsurance && left.trim_end().ends_with("chot so") {
        return Some("chot so");
    }
    let written = |l: &str| {
        label
            .strip_suffix(l)
            .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric()))
    };
    if entity == Entity::OldIdCard
        && ["id number", "id_number", "id no", "id cu"]
            .iter()
            .any(|l| {
                left.trim_end_matches(|c: char| !c.is_alphanumeric())
                    .ends_with(l)
            })
    {
        return Some("id");
    }
    // `cao 170 cm 251385617`.
    let measured = label.ends_with("cm")
        && label[..label.len() - 2]
            .trim_end()
            .ends_with(|c: char| c.is_ascii_digit());
    if let Some(label) = labels.iter().find(|l| written(l))
        && !measured
    {
        // `phòng họp có bảng 12…`, `số bằng tốt nghiệp`: phải nói về lái xe.
        let driving = || {
            let wide = left_context(doc, run, PARAGRAPH_WINDOW);
            ["lai xe", "tai xe", "bang lai", "driver", "driving", "gplx"]
                .iter()
                .any(|w| wide.contains(w))
        };
        let of_its_own =
            *label == "blx" || *label == "gp lai xe" || *label == "dl" && left.ends_with(" no ");
        return (entity != Entity::DriverLicense || of_its_own || driving()).then_some(label);
    }
    match entity {
        Entity::DriverLicense => names_a_licence(label).then_some("bằng lái kèm hạng xe"),
        // `hai sổ BHXH: sổ thứ nhất số 7967889482 …, sổ thứ hai số 0129592614`.
        Entity::SocialInsurance => {
            let nth = ["so thu nhat", "so thu hai", "so thu ba"];
            (nth.iter().any(|n| written(n))
                && ["so bhxh", "so bao hiem"]
                    .iter()
                    .any(|t| left_context(doc, run, PARAGRAPH_WINDOW).contains(t)))
            .then_some("sổ BHXH thứ mấy")
        }
        // `ck cho thủ quỹ Nhã 103873080536 CTG`, `1201023643 - ngân hàng Quân đội`.
        Entity::BankAccount => {
            let right = doc.folded(run.end..run.end + 24);
            let right = right.trim_start_matches([' ', '-', '–', '(', ',']);
            // `NH TMCP Quân Đội, số 0801000123456`.
            if left.trim_end().ends_with(" so")
                && ["ngan hang", "tmcp", "nh quan doi"]
                    .iter()
                    .any(|b| left.contains(b))
            {
                return Some("số tại một ngân hàng");
            }
            let word = right.split(|c: char| !c.is_alphanumeric()).next()?;
            (right.len() < 24
                && (right.starts_with("ngan hang")
                    || matches!(
                        word,
                        "ctg"
                            | "agri"
                            | "techcom"
                            | "vietin"
                            | "vietcom"
                            | "sacom"
                            | "mb"
                            | "stb"
                            | "vpb"
                            | "mbb"
                            | "tpb"
                            | "nh"
                    )))
            .then_some("tên ngân hàng ngay sau")
        }
        _ => None,
    }
}

/// Nhãn của `entity` quanh đây đã có giá trị của nó, và dãy này là một thứ khác.
///
/// `số BHXH 7912345678, SĐT: 098 765 4321` từng ra hai mã BHXH, và `STK 1903…, 0912345678`
/// ra hai số tài khoản: nhãn lan qua con số đứng giữa. Chỉ bỏ nhãn khi dãy này tự nói được
/// nó là gì, hoặc có nhãn riêng: `STK: 0071…, 1903…` thì cả hai vẫn là số tài khoản.
fn label_belongs_to_a_neighbour(doc: &Doc<'_>, entity: Entity, run: &DigitRun<'_>) -> bool {
    if !matches!(
        entity,
        Entity::BankAccount
            | Entity::SocialInsurance
            | Entity::PersonalTaxId
            | Entity::CompanyTaxId
            | Entity::DriverLicense
    ) {
        return false;
    }
    let long = |r: &&DigitRun<'_>| r.digits.len() >= 8;
    let i = doc.runs.partition_point(|r| r.start < run.start);
    let prev = i.checked_sub(1).map(|k| &doc.runs[k]).filter(long);
    let next = doc.runs.get(i + 1).filter(long);
    let span = run.start..run.end;
    let left = prev
        .map_or(LEFT_WINDOW, |p| run.start - p.end)
        .min(LEFT_WINDOW);
    if doc.ctx.has_before(entity, span.clone(), left)
        || !(prev.is_some_and(|p| run.start - p.end < LEFT_WINDOW)
            || next.is_some_and(|n| n.start - run.end < RIGHT_WINDOW))
    {
        return false;
    }
    let mobile = inspect_phone(&run.digits, run.left == Some('+'))
        .is_some_and(|p| p.class == PhoneClass::MobileKnown);
    let citizen = inspect_national_id(&run.digits).is_some_and(|n| n.is_structurally_valid());
    mobile
        || citizen
        || [
            Entity::PersonalTaxId,
            Entity::SocialInsurance,
            Entity::BankAccount,
        ]
        .into_iter()
        .any(|e| {
            e != entity
                && rival_fits(e, run)
                && doc.ctx.has_before(e, span.clone(), left)
                // `MST` trơn không nói của ai: bỏ nhãn kia đi thì số ấy thành mã số thuế
                // công ty, mặc định không che.
                && (e != Entity::PersonalTaxId
                    || PERSONAL_TAX_CUES
                        .iter()
                        .any(|c| left_context(doc, run, left).contains(c)))
        })
}

/// Như [`boost`], nhưng cho một span và một cặp cửa sổ do bên gọi định.
///
/// Tách ra vì `date_of_birth` cần cả hai: span của nó dài hơn dãy số (`15` mở
/// đầu, nhưng span là cả `15/03/1985`), và cửa sổ của nó bị bó vào trong dòng
/// hiện tại. Trước đây nó gọi thẳng `Context::boost`, nên nó là recognizer số
/// duy nhất **không đọc tiêu đề cột** — và trong
/// `| STT | Nhân viên | Ngày sinh | BHXH | GPLX |` thì `BHXH` và `GPLX` ở cùng
/// hàng được nhận, còn ngày sinh thì không, cả bốn hàng.
pub(super) fn boost_in(
    doc: &Doc<'_>,
    entity: Entity,
    span: std::ops::Range<usize>,
    left: usize,
    right: usize,
) -> (f32, Option<String>) {
    let table = doc.ctx.table_context(doc.text, entity, span.clone());

    // Chỉ thu hẹp, không bao giờ nới: một ô rộng vẫn không được vượt cửa sổ.
    let (left, right) = match &table {
        Some(t) if t.header.is_some() => (
            left.min(span.start.saturating_sub(t.cell.start)),
            right.min(t.cell.end.saturating_sub(span.end)),
        ),
        _ => (left, right),
    };

    let (b, which) = doc.ctx.boost(entity, span, left, right);
    if let Some((hb, hwhich)) = table.and_then(|t| t.header)
        && hb > b
    {
        return (hb, hwhich.map(|k| format!("tiêu đề cột `{k}`")));
    }
    (b, which.map(|k| format!("từ khóa ngữ cảnh `{k}`")))
}

/// Tiêu đề cột có gọi tên thực thể này không. Cửa sổ từ khóa chỉ với tới vài hàng đầu
/// của bảng; tiêu đề thì áp cho mọi hàng.
pub(crate) fn header_names(doc: &Doc<'_>, entity: Entity, span: std::ops::Range<usize>) -> bool {
    doc.ctx
        .table_context(doc.text, entity, span)
        .and_then(|t| t.header)
        .is_some_and(|(b, _)| b > 0.0)
}

/// Dấu hiệu nói rõ mã số thuế này là của **cá nhân**.
///
/// Cần vì bản thân từ "MST" không cho biết của ai, mà hai bên có hệ quả khác
/// nhau: MST doanh nghiệp không phải dữ liệu cá nhân và mặc định không che.
const PERSONAL_TAX_CUES: &[&str] = &[
    "ca nhan",
    "ca_nhan",
    "canhan",
    "mstcn",
    "personal",
    "tncn",
    "nguoi nop thue",
    "nguoi phu thuoc",
    "npt",
    "giam tru",
    "ban than",
    "cua toi",
    "cua em",
    "cua anh",
    "cua chi",
    "cua ba",
    "cua ong",
    "nguoi lao dong",
];

/// Ngữ cảnh đoạn văn rộng hơn cửa sổ từ khóa: "công ty" hay "cá nhân" được nêu
/// một lần ở đầu đoạn rồi áp cho cả khối thông tin bên dưới.
const PARAGRAPH_WINDOW: usize = 160;

/// Văn bản bên trái dãy số, đã bỏ dấu, dùng để soi ngữ cảnh đoạn.
fn left_context<'a>(doc: &'a Doc<'_>, run: &DigitRun<'_>, width: usize) -> &'a str {
    doc.folded(run.start.saturating_sub(width)..run.start)
}

/// Ngay sau dãy số là đơn vị tiền tệ -> đây là số tiền, không phải PII.
fn followed_by_currency(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    const UNITS: &[&str] = &[
        "dong", "vnd", "vnđ", "trieu", "ty", "nghin", "usd", "eur", "jpy", "k/", "d/",
    ];
    let folded = doc.folded(run.end..run.end + 24).trim_start();
    // `số sổ 7967889482 đóng tại Lai Châu`: `đóng`, `đông`, `động` bỏ dấu cũng thành `dong`.
    if let Some(after) = folded.strip_prefix("dong") {
        let word: String = doc.text[run.end..]
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphabetic() || ('\u{300}'..='\u{36f}').contains(c))
            .take(12)
            .collect();
        // `bhxh cua em 7912345678 dong tu 2015`: gõ không dấu, nhưng chữ sau nói đây là `đóng`.
        let paid = after.split_whitespace().next().is_some_and(|w| {
            matches!(w, "tu" | "o" | "tai" | "den" | "phi" | "hoc" | "du" | "bao")
        });
        return word.is_ascii() && word.len() == 4 && !paid
            || crate::normalize::nfc_lower(&word) == "đồng"
            || word.eq_ignore_ascii_case("đong");
    }
    UNITS.iter().any(|u| folded.starts_with(u))
        || folded.starts_with('d') && folded[1..].starts_with(|c: char| !c.is_alphanumeric())
}

fn emit(out: &mut Vec<Finding>, f: Finding) {
    out.push(f);
}

// ---------------------------------------------------------------------------
// Số điện thoại
// ---------------------------------------------------------------------------

// ---------------------------------------------------------------------------
// Hai thực thể bị dán liền thành một dãy
// ---------------------------------------------------------------------------

/// Dãy ngắn nhất có thể là hai thực thể dán liền: hai số di động, 10 + 10.
const GLUED_MIN: usize = 20;

/// Dài nhất: hai số định danh, 12 + 12.
const GLUED_MAX: usize = 24;

/// Nửa của một dãy dán liền có thể mang nhãn gì.
///
/// Chỉ những thực thể **tự kiểm được cấu trúc** mới được dự phần: số định danh
/// (mã tỉnh có trong Phụ lục I TT 17/2024, chữ số thế kỷ hợp lệ, năm sinh không
/// ở tương lai) và số điện thoại có **đầu số nằm trong quy hoạch kho số**.
///
/// Những thực thể chỉ sống bằng từ khóa — số tài khoản, mã BHXH, MST, CMND —
/// tuyệt đối không được vào đây: chúng nhận mọi dãy đúng độ dài, nên cho chúng
/// dự phần thì mọi dãy 20 số đều tách được ở đâu đó, và luật này thành máy đẻ
/// báo thừa. Cả đầu số điện thoại "chưa có trong bảng" cũng bị loại, cùng một lẽ.
fn glued_half(digits: &str) -> Option<(Entity, f32, &'static str)> {
    if digits.len() == 12 && inspect_national_id(digits).is_some_and(|i| i.is_structurally_valid())
    {
        return Some((
            Entity::NationalId,
            0.45,
            "12 số, cấu trúc số định danh hợp lệ (mã tỉnh, thế kỷ, năm sinh)",
        ));
    }
    match inspect_phone(digits, false).map(|p| p.class) {
        Some(PhoneClass::MobileKnown) => Some((
            Entity::Phone,
            0.65,
            "đầu số di động có trong quy hoạch kho số",
        )),
        Some(PhoneClass::LandlineKnown) => Some((
            Entity::Phone,
            0.55,
            "mã vùng điện thoại cố định có trong bảng",
        )),
        _ => None,
    }
}

/// Hai thực thể dán liền thành một dãy số, do nối hai cột khi xuất file.
///
/// `079123456789` + `0912345678` ghép lại thành một dãy 22 chữ số mà **không
/// recognizer nào nhận** — không phải sai biên, mà mất trắng hai nhãn. Lỗi này
/// không phải giả định: nối hai cột trong Excel là cách hỏng dữ liệu thường gặp
/// nhất trong văn phòng, và dấu phân cách — thứ duy nhất chứng minh được ranh
/// giới — chính là thứ bị xóa.
///
/// Nên bằng chứng phải đến từ chỗ khác: **cả hai nửa cùng qua được phép kiểm cấu
/// trúc của riêng nó**, và chỉ tách được đúng một cách. Đo trên 200 000 dãy chữ
/// số ngẫu nhiên mỗi độ dài, tỉ lệ một dãy tách được là 0,36 % ở 20 số và giảm
/// còn 0,03 % ở 24 số; tách được nhiều hơn một cách là 3 lần trên 200 000. Xem
/// mục 33 của `docs/verification.md`.
///
/// Nhiều hơn một cách tách thì **không emit gì**: hai cách đều có bằng chứng
/// ngang nhau nghĩa là không cách nào có bằng chứng.
///
/// Điểm thấp hơn dạng thường 0,10: bản thân phép tách là suy luận, vì dấu phân
/// cách chứng minh nó đã mất. Không trừ nhiều hơn, vì 0,3 % không phải là một
/// phỏng đoán.
fn glued_pair(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    // Chỉ dãy **liền mạch**: một dãy có dấu ngăn bên trong thì chính dấu ngăn ấy
    // là ranh giới, và `digit_runs` đã xử lý. Ở đây ranh giới mới là thứ phải đoán.
    if run.groups.len() != 1 {
        return;
    }
    let n = run.digits.len();
    if !(GLUED_MIN..=GLUED_MAX).contains(&n) {
        return;
    }

    let mut found = None;
    for i in 1..n {
        let (a, b) = run.digits.split_at(i);
        let (Some(x), Some(y)) = (glued_half(a), glued_half(b)) else {
            continue;
        };
        if found.is_some() {
            return;
        }
        found = Some((i, x, y));
    }
    let Some((cut, (ea, sa, na), (eb, sb, nb))) = found else {
        return;
    };

    // Dãy toàn chữ số ASCII, nên vị trí byte trùng vị trí ký tự.
    let mid = run.start + cut;
    for (entity, score, note, span) in [(ea, sa, na, run.start..mid), (eb, sb, nb, mid..run.end)] {
        emit(
            out,
            Finding::new(entity, span.clone(), score, &doc.text[span], NAME)
                .note(note)
                .note(format!(
                    "tách từ một dãy {n} số dán liền; đây là cách tách duy nhất mà cả hai nửa đều hợp cấu trúc"
                )),
        );
    }
}

/// Những thực thể cũng là dãy 10 chữ số và cũng chỉ phân biệt được bằng nhãn.
const PHONE_RIVALS: &[Entity] = &[
    Entity::PersonalTaxId,
    Entity::CompanyTaxId,
    Entity::BankAccount,
    // Mã số BHXH cũng là 10 số, y hệt số di động: chỉ từ khóa phân biệt được.
    Entity::SocialInsurance,
];

/// Đối thủ này có thể nhận **chính dãy số đang xét** không.
///
/// `PHONE_RIVALS` sinh ra cho đúng một ca: dãy 10 chữ số, nơi MST doanh nghiệp,
/// mã BHXH và số di động không khác gì nhau ở phần chữ số. Nhưng hình phạt
/// trước đây áp cho **mọi** dãy, kể cả dãy mà đối thủ từ chối ngay ở dòng đầu
/// hàm nhận dạng của nó. Hệ quả có thật, bắt được trên `eval/external`:
/// `Số cố định của chi nhánh: 028 3812 4477` mất hẳn số điện thoại, vì
/// `chi nhanh` boost `CompanyTaxId` 0,30 trong khi dãy dài **11** chữ số — độ
/// dài mà `company_tax` loại ngay. Một nhãn của thực thể không thể nhận dãy này
/// thì không nói được gì về dãy này, nên nó không được quyền phủ quyết.
///
/// Độ dài ở đây phải khớp với cổng vào của chính hàm nhận dạng tương ứng.
/// `rivals_keep_their_own_length_gates` ghim ràng buộc đó lại.
fn rival_fits(e: Entity, run: &DigitRun<'_>) -> bool {
    let n = run.digits.len();
    match e {
        // `national_id_and_personal_tax`: nhánh cá nhân chỉ xét dãy 10 số.
        Entity::PersonalTaxId => n == 10,
        // `looks_like_social_id`: đúng 10 số.
        Entity::SocialInsurance => n == 10,
        // `company_tax`: 10 số, hoặc 13 số viết thành nhóm [10, 3].
        Entity::CompanyTaxId => n == 10 || (n == 13 && run.groups.as_slice() == [10, 3]),
        // `bank_account`: 8..=16.
        Entity::BankAccount => (8..=16).contains(&n),
        // Không phải đối thủ đã liệt kê: giữ nguyên hành vi cũ.
        _ => true,
    }
}

/// `AT-`, `TD-`: hai tới ba chữ hoa và gạch nối ngay trước dãy số. Trả về chỗ mở đầu.
fn code_prefix(doc: &Doc<'_>, start: usize) -> Option<usize> {
    let head = doc.text[..start].strip_suffix('-')?;
    let letters = head
        .bytes()
        .rev()
        .take_while(u8::is_ascii_uppercase)
        .take(4)
        .count();
    let at = head.len() - letters;
    ((2..=3).contains(&letters) && !doc.text[..at].ends_with(char::is_alphanumeric)).then_some(at)
}

/// `SĐT 912345678`: bảng tính bỏ mất số không ở đầu. Chỉ khi nhãn điện thoại đứng sát hay là
/// tên cột.
fn without_its_zero(doc: &Doc<'_>, run: &DigitRun<'_>) -> Option<crate::validate::PhoneInfo> {
    if run.digits.len() != 9 || run.raw.len() != 9 || run.left == Some('+') {
        return None;
    }
    let label = strip_label_tail(left_context(doc, run, 24));
    let named = ["sdt", "dt", "dien thoai", "phone", "mobile", "zalo", "tel"]
        .iter()
        .any(|l| {
            label
                .strip_suffix(l)
                .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric()))
        });
    (named || header_names(doc, Entity::Phone, run.start..run.end))
        .then(|| inspect_phone(&format!("0{}", run.digits), false))
        .flatten()
        .filter(|info| info.class == PhoneClass::MobileKnown)
}

fn phone(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    let had_plus = run.left == Some('+');
    let info = inspect_phone(&run.digits, had_plus).or_else(|| without_its_zero(doc, run));
    let Some(info) = info else {
        return;
    };

    // Số tiền viết nhóm nghìn không bao giờ là số điện thoại.
    if run.looks_like_grouped_amount() && info.class != PhoneClass::MobileKnown {
        return;
    }

    // Lấy cả dấu `+` vào span để văn bản đã che không còn `+` lơ lửng.
    // Giữa dấu cộng và con số có thể có ký tự ẩn.
    let plus_start = if had_plus {
        doc.text[..run.start].rfind('+').unwrap_or(run.start)
    } else {
        run.start
    };
    // Và cả cặp ngoặc của mã vùng, cùng một lẽ: `(028) 3812 4477` che thành
    // `(028)` + mặt nạ thì dấu mở còn lơ lửng, mà `028` vẫn đọc được. Dãy chỉ
    // chứa `)` khi `scan` đã nối qua nó, và nó chỉ nối khi dãy mở bằng `(`.
    let start = if run.raw.contains(')') && doc.text[..plus_start].ends_with('(') {
        plus_start - 1
    } else {
        plus_start
    };
    // `+84 (0) 912 345 678`: mã nước đứng ngoài cặp ngoặc.
    let start = if doc.text[start..].starts_with("(0)") {
        let head = doc.text[..start].trim_end_matches(' ');
        head.strip_suffix("+84").map_or(start, str::len)
    } else {
        start
    };

    let (b, note) = boost(doc, Entity::Phone, run);
    // `0 923 0 97 829`, `0 88 7136 416`: một hàng số liệu mở đầu bằng số không.
    // `0 9 1 2 …` rời từng chữ số thì vẫn là một số điện thoại.
    if b == 0.0
        && run.groups.len() >= 3
        && run.groups[0] == 1
        && run.groups.iter().any(|g| *g != 1)
        && run.groups[1..].iter().any(|g| *g < 2 || *g > 4)
            | (run.groups[1] < 3 && run.groups[2..].iter().any(|g| *g > 2))
    {
        return;
    }
    // `mã AT-0912345678`: phần số của một mã hàng.
    if b == 0.0
        && let Some(at) = code_prefix(doc, run.start)
        && doc
            .folded(at.saturating_sub(10)..at)
            .trim_end_matches([' ', ':'])
            .rsplit(|c: char| !c.is_alphanumeric())
            .next()
            .is_some_and(|w| matches!(w, "ma" | "sku" | "code"))
    {
        return;
    }

    // Một MST doanh nghiệp 10 số và một số di động 10 số **không khác gì nhau**
    // ở phần chữ số: 0342027564 vừa là đầu số Viettel hợp lệ vừa là MST hợp lệ.
    // Chỉ cái nhãn trong văn bản phân biệt được. Nên khi có nhãn của thực thể
    // khác ở gần hơn mọi nhãn điện thoại, giả thiết "điện thoại" phải bị trừ
    // đúng bằng sức mạnh của nhãn kia.
    let mut rival = 0.0f32;
    let mut rival_kw = None;
    for e in PHONE_RIVALS {
        // Dấu `+` đã nói đây là số quốc tế; số tài khoản không viết như vậy.
        // `Công ty đã gọi số 0794695755`: chữ `công ty`, `hóa đơn` ở gần không nói gì về một
        // số di động; phải là nhãn mã số thuế.
        if !rival_fits(*e, run) || had_plus && *e == Entity::BankAccount {
            continue;
        }
        let (rb, rk) = doc
            .ctx
            .boost(*e, run.start..run.end, LEFT_WINDOW, RIGHT_WINDOW);
        // Nhãn đã có giá trị của nó thì không gọi tên dãy này, nên cũng không trừ điểm nó:
        // `STK 1903…, 0912345678` từng mất hẳn số điện thoại.
        if *e == Entity::CompanyTaxId
            && info.class == PhoneClass::MobileKnown
            && !rk.is_some_and(|k| {
                ["thue", "mst", "doanh nghiep", "dkkd"]
                    .iter()
                    .any(|l| k.contains(l))
            })
        {
            continue;
        }
        if rb > rival && !label_belongs_to_a_neighbour(doc, *e, run) {
            rival = rb;
            rival_kw = rk;
        }
    }
    let penalty = if rival > b { rival } else { 0.0 };

    let mut f = Finding::new(
        Entity::Phone,
        start..run.end,
        info.class.base_score() + b - penalty,
        &doc.text[start..run.end],
        NAME,
    )
    .with_normalized(info.e164.clone())
    .note(match info.class {
        PhoneClass::MobileKnown => "đầu số di động có trong quy hoạch kho số",
        PhoneClass::MobileUnknownPrefix => "đúng dạng di động nhưng đầu số chưa có trong bảng",
        PhoneClass::MobileLegacy11 => "dạng 11 số kiểu cũ (01xx), chỉ còn trong dữ liệu lịch sử",
        PhoneClass::LandlineKnown => "mã vùng điện thoại cố định có trong bảng",
        PhoneClass::LandlineUnknownPrefix => "dạng cố định nhưng mã vùng chưa có trong bảng",
    });
    if let Some(op) = info.operator {
        // Nói "đầu số được cấp cho", không nói "nhà mạng hiện tại": từ
        // 16/11/2018 Việt Nam cho chuyển mạng giữ số (TT 35/2017/TT-BTTTT),
        // nên đầu số KHÔNG còn cho biết thuê bao đang ở mạng nào. Khối đầu số
        // vẫn được cấp cho nhà mạng đó, nên dùng để nhận dạng vẫn đúng; chỉ
        // kết luận "ai đang phục vụ số này" là sai. Mã vùng cố định thì không
        // chuyển được giữa các tỉnh nên vẫn chỉ đúng tỉnh.
        f = f.note(format!(
            "đầu số được cấp cho: {op} (có thể đã chuyển mạng giữ số)"
        ));
    }
    if let Some(n) = note {
        f = f.note(n);
    }
    if penalty > 0.0 {
        f = f.note(format!(
            "trừ {penalty:.2}: có nhãn `{}` ở gần hơn mọi nhãn điện thoại",
            rival_kw.unwrap_or("?")
        ));
    }
    emit(out, f);
}

// ---------------------------------------------------------------------------
// Số định danh cá nhân và mã số thuế cá nhân
// ---------------------------------------------------------------------------

fn national_id_and_personal_tax(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    if run.digits.len() == 10 {
        // MST cá nhân kiểu cũ 10 số. Từ 01/7/2025 MST cá nhân là số định danh
        // 12 số (khoản 2 Điều 38 TT 86/2024/TT-BTC; MST do cơ quan thuế cấp cho
        // cá nhân chỉ dùng đến hết 30/6/2025). TT 86/2024 đã bị TT 90/2026/TT-BTC
        // thay thế từ 01/7/2026 và nội dung bản mới CHƯA được đối chiếu — xem
        // mục tương ứng trong `docs/verification.md`. Quy tắc dưới đây giữ
        // nguyên vì nó nói về dữ liệu lịch sử, thứ không đổi theo văn bản mới.
        // Nên một MST 10 số trong dữ liệu hôm nay
        // gần như luôn là của doanh nghiệp. Chỉ gán nhãn cá nhân khi văn bản
        // nói rõ, còn lại để `company_tax` xử lý.
        let (b, note) = boost(doc, Entity::PersonalTaxId, run);
        if b > 0.0 {
            let ctx = left_context(doc, run, PARAGRAPH_WINDOW);
            if let Some(cue) = PERSONAL_TAX_CUES
                .iter()
                .find(|c| ctx.contains(**c) || note.as_ref().is_some_and(|n| n.contains(**c)))
            {
                let mut f = Finding::new(
                    Entity::PersonalTaxId,
                    run.start..run.end,
                    0.30 + b,
                    run.raw,
                    NAME,
                )
                .note("MST cá nhân 10 số (định dạng trước 01/7/2025)")
                .note(format!("ngữ cảnh nói rõ là của cá nhân: `{cue}`"));
                if let Some(n) = note {
                    f = f.note(n);
                }
                emit(out, f);
            }
        }
        return;
    }

    if run.digits.len() != 12 || run.looks_like_grouped_amount() {
        return;
    }
    let Some(info) = inspect_national_id(&run.digits) else {
        return;
    };

    // Cấu trúc hợp lệ là **cổng**, không phải điểm cộng lẻ. Một dãy 12 số sai
    // cấu trúc chỉ được báo khi ngữ cảnh nói rõ đó là số định danh; nếu không,
    // mọi mã vận đơn 12 số đều thành PII. Số định danh không có checksum, nên
    // đây là tất cả những gì kiểm tra được.
    let score = if info.is_structurally_valid() {
        0.55
    } else {
        0.25
    };
    let mut notes = Vec::new();
    match info.province {
        Some(p) => {
            notes.push(format!("mã tỉnh {} = {p}", info.area_code));
        }
        None => notes.push(format!(
            "mã tỉnh {} không có trong Phụ lục I TT 17/2024 (có thể là mã quốc gia)",
            info.area_code
        )),
    }
    if let Some(c) = info.century {
        notes.push(format!(
            "thế kỷ {c}, {}",
            match info.sex {
                Some(crate::validate::Sex::Male) => "nam",
                Some(crate::validate::Sex::Female) => "nữ",
                None => "không rõ giới tính",
            }
        ));
    }
    if info.year_plausible {
        if let Some(y) = info.birth_year {
            notes.push(format!("năm sinh {y}"));
        }
    } else if let Some(y) = info.birth_year {
        notes.push(format!("năm sinh {y} ở tương lai"));
    }

    let (b_id, note_id) = boost(doc, Entity::NationalId, run);
    let (b_tax, note_tax) = boost(doc, Entity::PersonalTaxId, run);

    let mut f = Finding::new(
        Entity::NationalId,
        run.start..run.end,
        score + b_id,
        run.raw,
        NAME,
    );
    for n in &notes {
        f = f.note(n.clone());
    }
    if let Some(n) = note_id {
        f = f.note(n);
    }
    emit(out, f);

    // Từ 01/7/2025, MST cá nhân chính là số định danh cá nhân (TT 86/2024/TT-BTC,
    // nay là TT 90/2026/TT-BTC — bản mới chưa đối chiếu).
    // Nếu ngữ cảnh nói "MST" thì nhãn đúng hơn là MST cá nhân.
    if b_tax > 0.0 {
        let mut t = Finding::new(
            Entity::PersonalTaxId,
            run.start..run.end,
            score + b_tax,
            run.raw,
            NAME,
        )
        .note("từ 01/7/2025 MST cá nhân trùng số định danh cá nhân (TT 86/2024/TT-BTC, nay là TT 90/2026/TT-BTC)");
        for n in &notes {
            t = t.note(n.clone());
        }
        if let Some(n) = note_tax {
            t = t.note(n);
        }
        emit(out, t);
    }
}

// ---------------------------------------------------------------------------
// Mã số thuế doanh nghiệp
// ---------------------------------------------------------------------------

fn company_tax(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    let n = run.digits.len();
    if n != 10 && n != 13 {
        return;
    }
    // 13 số là MST đơn vị trực thuộc: 10 số + 3 số, thường viết `0101243150-001`.
    if n == 13 && run.groups != vec![10, 3] {
        return;
    }
    let (b, note) = boost(doc, Entity::CompanyTaxId, run);
    if b == 0.0 {
        return;
    }
    let mut f = Finding::new(
        Entity::CompanyTaxId,
        run.start..run.end,
        0.30 + b,
        run.raw,
        NAME,
    )
    .note(if n == 13 {
        "MST đơn vị trực thuộc (10+3 số)"
    } else {
        "MST doanh nghiệp 10 số"
    })
    .note("không phải dữ liệu cá nhân; mặc định không che")
    .note("quy tắc kiểm tra mã số thuế chưa được cài: xem docs/verification.md");
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

// ---------------------------------------------------------------------------
// CMND 9 số
// ---------------------------------------------------------------------------

fn old_id_card(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    if run.digits.len() != 9 || keyed_as_something_else(doc, run.start) {
        return;
    }
    // Không có checksum và dễ nhầm với mọi thứ, nên từ khóa đứng trước là bằng
    // chứng chính. Vắng nó, dãy số vẫn được phát ra làm **ứng viên dưới ngưỡng**:
    // một CMND trong bản ghi liệt kê không có nhãn nào, và chỗ duy nhất còn lại
    // để tìm bằng chứng là cái tên đứng cạnh. Xem `crate::cooccurrence`.
    if !doc
        .ctx
        .has_before(Entity::OldIdCard, run.start..run.end, LEFT_WINDOW)
        && !header_names(doc, Entity::OldIdCard, run.start..run.end)
        && short_label(doc, Entity::OldIdCard, run).is_none()
    {
        // Ứng viên thì phải qua những cổng mà đường có từ khóa không cần: không
        // có nhãn nào thì một số tiền chín chữ số trông y hệt một số CMND.
        if run.looks_like_grouped_amount() || followed_by_currency(doc, run) {
            return;
        }
        // `Hợp đồng TD-2025-77120`: phần số của một mã.
        if code_prefix(doc, run.start).is_some() {
            return;
        }
        emit(
            out,
            Finding::new(
                Entity::OldIdCard,
                run.start..run.end,
                PROVISIONAL,
                run.raw,
                NAME,
            )
            .note("CMND 9 số: không có cách kiểm tra và không có từ khóa đứng trước")
            .note("ứng viên dưới ngưỡng, chờ dấu hiệu đồng hiện diện"),
        );
        return;
    }
    let (b, note) = boost(doc, Entity::OldIdCard, run);
    let mut f = Finding::new(
        Entity::OldIdCard,
        run.start..run.end,
        0.30 + b,
        run.raw,
        NAME,
    )
    .note("CMND 9 số: không có cách kiểm tra, chỉ bắt khi có từ khóa đứng trước");
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

// ---------------------------------------------------------------------------
// Thẻ ngân hàng
// ---------------------------------------------------------------------------

/// `19.11 2.062 163.33261 24`: nhiều con số đứng cạnh nhau, không phải một số chia nhóm.
///
/// Cứ mười dãy thì một dãy tình cờ qua được Luhn, nên khi không có nhãn thì cách chia nhóm
/// phải giống cách người ta viết: một dấu ngăn, và các nhóm (trừ nhóm cuối) đủ dài.
fn is_a_row_of_figures(run: &DigitRun<'_>, long_enough: impl Fn(usize) -> bool) -> bool {
    let mut gaps = run.raw.chars().filter(|c| !c.is_ascii_digit());
    let first = gaps.next();
    gaps.any(|c| Some(c) != first)
        || !run.groups[..run.groups.len() - 1]
            .iter()
            .all(|g| long_enough(*g))
}

fn bank_card(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    let n = run.digits.len();
    // American Express dài **15** số, IIN 34 hoặc 37; mọi mạng thẻ khác dùng
    // 16–19. Cổng `16..=19` cũ bỏ sót cả một mạng thẻ lớn, và tệ hơn: một dãy
    // 15 số qua được Luhn thì `is_imei` nhận, nên thẻ Amex ra nhãn `DEVICE_ID`
    // — vừa một bỏ sót vừa một báo thừa từ cùng một dãy.
    let amex = n == 15 && (run.digits.starts_with("34") || run.digits.starts_with("37"));
    if !(amex || (16..=19).contains(&n)) || run.looks_like_grouped_amount() {
        return;
    }
    let ok = luhn_ok(&run.digits);
    let (b, note) = boost(doc, Entity::BankCard, run);
    // Một dãy 15 số qua được Luhn khớp cả Amex lẫn IMEI, và tôi **không kiểm
    // được** 34/37 có nằm trong danh mục Reporting Body Identifier hay không:
    // bảng ấy là phụ lục A của GSMA TS.06, chỉ cấp cho đối tác. Không kiểm được
    // thì không phán — để ngữ cảnh quyết, đúng như mọi chỗ khác trong bộ nhận.
    // Không có nhãn thẻ nào thì `device_id` giữ nguyên dãy ấy, và nó giữ đúng:
    // trên dữ liệu sinh có 2 IMEI mở đầu bằng 34/37, và vế này là thứ khiến
    // chúng không bị đổi nhãn.
    if amex && b == 0.0 {
        return;
    }
    if b == 0.0 && !run.digits.starts_with("9704") && is_a_row_of_figures(run, |g| g >= 4) {
        return;
    }
    let mut f = Finding::new(
        Entity::BankCard,
        run.start..run.end,
        if ok { 0.60 } else { 0.18 } + b,
        run.raw,
        NAME,
    )
    .note(if ok {
        "qua được thuật toán Luhn"
    } else {
        "KHÔNG qua được Luhn"
    });
    if run.digits.starts_with("9704") {
        f = f.add_score(0.08).note("BIN 9704: thẻ nội địa Napas");
    }
    if amex {
        // Cùng mức cộng với BIN Napas, và nó có việc phải làm: không có nó thì
        // thẻ Amex hòa điểm với IMEI (cùng 0,60 khi không có từ khóa) và khử
        // chồng lấn chọn theo thứ tự chứ không theo bằng chứng. Nhãn `IMEI`
        // đứng ngay cạnh vẫn thắng, và đúng ra phải thắng.
        f = f
            .add_score(0.08)
            .note("IIN 34/37 dài 15 số: thẻ American Express");
    }
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

// ---------------------------------------------------------------------------
// Số tài khoản ngân hàng
// ---------------------------------------------------------------------------

fn opens_with_iso_date(raw: &str) -> bool {
    let b = raw.as_bytes();
    b.len() >= 10 && matches!(&b[..2], b"19" | b"20") && b[4] == b'-' && b[7] == b'-'
}

/// `19.09.2012`, `1998-1999`: ngân hàng được nhắc tới gần đó, còn số là thời gian.
fn is_a_date_or_year_range(run: &DigitRun<'_>) -> bool {
    let year = |y: &str| y.starts_with("19") || y.starts_with("20");
    let d = &run.digits;
    // `luc 14:02 03-12-2026`: phút của giờ dính vào ngày.
    if let [2, 2, 2, 4] = run.groups[..] {
        return run.left == Some(':') && year(&d[6..]);
    }
    match run.groups[..] {
        [4, 4] => year(&d[..4]) && year(&d[4..]),
        [1 | 2, 1 | 2, 4] => {
            let (day, month) = (run.groups[0], run.groups[1]);
            let n = |r: std::ops::Range<usize>| d[r].parse::<u32>().unwrap_or(0);
            (1..=31).contains(&n(0..day))
                && (1..=12).contains(&n(day..day + month))
                && year(&d[day + month..])
        }
        _ => false,
    }
}

/// `tài khoản số 743 037 494`, `chuyển vào TK 895.215.779.820 - VIB`: tách ba số như số
/// tiền, nhưng nhãn đứng sát nói rõ là số tài khoản.
fn is_a_grouped_account(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    if run.digits.ends_with("000") {
        return false;
    }
    let left = left_context(doc, run, 24);
    let left = left.trim_end_matches([' ', ':']);
    let ends = |labels: &[&str]| {
        labels.iter().any(|l| {
            left.strip_suffix(l)
                .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric()))
        })
    };
    if ends(&["stk", "so tk", "so tai khoan", "tai khoan so"]) {
        return true;
    }
    // `vào 513 113 254 540 Techcombank`, và nhãn `TK` trơn: phải có tên ngân hàng ngay sau.
    let hi = super::floor_boundary(doc.text, doc.text.len().min(run.end + 24));
    let right = doc
        .folded(run.end..hi)
        .trim_start_matches([' ', '-', ',', '(', ';']);
    (ends(&["tk", "tai khoan"]) || run.groups.len() >= 3 && run.groups.iter().all(|&g| g == 3))
        && right
            .split(|c: char| !c.is_alphanumeric())
            .next()
            .is_some_and(|w| super::anchored_names::BANKS.contains(&w))
}

fn bank_account(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    // `VCB.2026122112345`: tên ngân hàng, dấu chấm, rồi số dính liền là mã giao
    // dịch trong nội dung chuyển khoản. Số tài khoản không viết sau dấu chấm ấy,
    // còn `stk.0071…` thì có, nên chỉ chặn khi trước dấu chấm là một tên viết tắt.
    if run.left == Some('.') {
        let before = doc.folded(run.start.saturating_sub(5)..run.start - 1);
        if ["vcb", "tcb"].iter().any(|n| before.ends_with(n)) {
            return;
        }
    }
    // `+84…` là số điện thoại, và `2026-12-04 03:18` là dấu thời gian đầu dòng log.
    if run.left == Some('+') || opens_with_iso_date(run.raw) || is_a_date_or_year_range(run) {
        return;
    }
    let n = run.digits.len();
    if !(8..=16).contains(&n) {
        return;
    }
    // `1900 545413`, `1800…`: tổng đài.
    if n <= 10 && ["1900", "1800"].iter().any(|p| run.digits.starts_with(p)) {
        return;
    }
    if followed_by_currency(doc, run)
        || run.looks_like_grouped_amount() && !is_a_grouped_account(doc, run)
    {
        return;
    }
    // Một dãy 16 số qua được Luhn là số thẻ, không phải số tài khoản. Nếu không
    // chặn ở đây, từ khóa "số tài khoản" ở câu trước sẽ kéo số thẻ ở câu sau
    // sang nhãn sai, vì cửa sổ từ khóa rộng hơn một câu.
    if n >= 16 && luhn_ok(&run.digits) {
        return;
    }
    // Không có chuẩn chung giữa các ngân hàng: hoàn toàn dựa vào ngữ cảnh.
    let (mut b, mut note) = boost(doc, Entity::BankAccount, run);
    if b == 0.0 {
        // `CT tu 1023456712 LE HONG PHUC toi 19036612340011`: nội dung chuyển khoản mà
        // ngân hàng tự ghi, nêu tài khoản hai đầu.
        let left = left_context(doc, run, 90);
        if !(left.ends_with(" toi ") && left.contains("ct tu ") && !left.contains('\n')) {
            return;
        }
        (b, note) = (
            0.25,
            Some("tài khoản nhận trong nội dung chuyển khoản".into()),
        );
    }
    if keyed_as_something_else(doc, run.start) || called_another_code(doc, run) {
        return;
    }
    let mut f = Finding::new(
        Entity::BankAccount,
        run.start..run.end,
        0.30 + b,
        run.raw,
        NAME,
    )
    .note("số tài khoản: không có chuẩn độ dài hay checksum, phụ thuộc ngữ cảnh");
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

/// Mã số bảo hiểm xã hội: 10 chữ số, **không có chữ số kiểm tra**.
///
/// Nguồn: Quyết định 1351/QĐ-BHXH. ⚠️ chưa đối chiếu bản gốc — xem
/// `docs/verification.md`.
///
/// Mười chữ số trần trụi trùng hình dạng với số di động và mã số thuế doanh
/// nghiệp, và không có cấu trúc nội tại nào kiểm được, nên recognizer này
/// **bắt buộc phải có từ khóa** mới báo. Không có cổng ấy thì mọi số điện thoại
/// trong văn bản sẽ thành mã BHXH.
fn social_insurance(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    if !crate::validate::looks_like_social_id(&run.digits) {
        return;
    }
    if run.looks_like_grouped_amount() || followed_by_currency(doc, run) {
        return;
    }
    let (b, note) = boost(doc, Entity::SocialInsurance, run);
    if b == 0.0 {
        return;
    }
    let mut f = Finding::new(
        Entity::SocialInsurance,
        run.start..run.end,
        0.35 + b,
        run.raw,
        NAME,
    )
    .note("mã số BHXH: 10 số, không có chữ số kiểm tra, phụ thuộc hoàn toàn ngữ cảnh");
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

/// `Bằng lái mất rồi, tra lại số được không? Mình nhớ mang máng là 641162019560`: nhãn ở câu
/// trước, giữa đó không có số nào.
fn recalled_licence_number(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    // Cổng rẻ trước khi lấy cả đoạn văn.
    if !doc.text[..run.start]
        .trim_end_matches([' ', ':'])
        .ends_with(['a', 'à', 'A', 'À', '\u{300}'])
    {
        return false;
    }
    let left = left_context(doc, run, PARAGRAPH_WINDOW);
    (left.ends_with(" la ") || left.ends_with(" la: "))
        && ["bang lai", "giay phep lai xe", "gplx"]
            .iter()
            .filter_map(|l| left.rfind(l))
            .max()
            .is_some_and(|at| !left[at..].bytes().any(|b| b.is_ascii_digit()))
}

fn followed_by_a_licence_class(doc: &Doc<'_>, at: usize) -> bool {
    let hi = super::floor_boundary(doc.text, doc.text.len().min(at + 16));
    let rest = doc
        .folded(at..hi)
        .trim_start_matches([' ', ',', '-', '(', ';']);
    let Some(class) = rest.strip_prefix("hang ") else {
        return false;
    };
    let b = class.as_bytes();
    matches!(b.first(), Some(b'a'..=b'f'))
        && match b.get(1) {
            Some(b'0'..=b'9' | b'e') => b.get(2).is_none_or(|c| !c.is_ascii_alphanumeric()),
            Some(c) => !c.is_ascii_alphanumeric(),
            None => true,
        }
}

/// Số giấy phép lái xe: 12 chữ số, **bắt buộc có từ khóa**.
///
/// Nguồn: TT 35/2024/TT-BGTVT, rồi TT 12/2025/TT-BCA (khoản 3 Điều 26). Xem
/// `docs/verification.md`.
///
/// GPLX dài đúng bằng số định danh cá nhân và mã số thuế cá nhân, và cấu trúc
/// của nó **nằm trọn trong** cấu trúc một CCCD hợp lệ: không có phép kiểm nào
/// tách được hai thứ. Vì vậy chỉ từ khóa mới quyết định, và khi vắng từ khóa thì
/// nhãn CCCD là phán đoán đúng hơn.
fn driver_license(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    let Some(info) = crate::validate::inspect_driver_license(&run.digits) else {
        return;
    };
    let (mut b, note) = boost(doc, Entity::DriverLicense, run);
    // `bằng VN số 121111716751 hạng B2`: hạng xe đứng ngay sau số.
    if b == 0.0 && (followed_by_a_licence_class(doc, run.end) || recalled_licence_number(doc, run))
    {
        b = 0.20;
    }
    if b == 0.0 {
        return;
    }
    let mut score = 0.35 + b;
    let mut f = Finding::new(
        Entity::DriverLicense,
        run.start..run.end,
        score,
        run.raw,
        NAME,
    )
    .note("12 chữ số — độ dài theo TT 12/2025/TT-BCA");
    // Thông tư chỉ quy định độ dài. Cách chia các phần bên trong đến từ nguồn
    // thứ cấp, nên mọi tín hiệu dưới đây chỉ cộng điểm, không cái nào loại.
    if let Some(y) = info.exam_year {
        score += 0.03;
        f = f.note(format!(
            "hai chữ số thứ 4-5 hợp với năm sát hạch {y} (quy ước, không có trong thông tư)"
        ));
    }
    if let Some(p) = info.province {
        score += 0.05;
        let now = crate::data::PROVINCE_2D_RENAMED_2025
            .get(info.province_code.as_str())
            .map(|n| format!(", nay thuộc {n} sau sắp xếp 01/7/2025"))
            .unwrap_or_default();
        f = f.note(format!(
            "hai chữ số đầu khớp mã tỉnh {} = {p} (hệ mã 2 chữ số){now}",
            info.province_code
        ));
    }
    if info.century_sex_ok {
        score += 0.03;
    }
    if let Some(x) = note {
        f = f.note(x);
    }
    f.score = score.clamp(0.0, 1.0);
    emit(out, f);
}

/// Định danh thiết bị dạng số: IMEI 15 chữ số qua Luhn.
///
/// Địa chỉ MAC do recognizer theo mẫu lo, vì nó có chữ cái.
///
/// IMEI tự đứng được nhờ chữ số kiểm tra, nên **không cần từ khóa** — nhưng vẫn
/// được cộng điểm khi có.
fn device_id(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    if run.digits.len() != 15 {
        return;
    }
    if run.looks_like_grouped_amount() || followed_by_currency(doc, run) {
        return;
    }
    let valid = crate::validate::is_imei(&run.digits);
    let (b, note) = boost(doc, Entity::DeviceId, run);
    // Sai số kiểm tra mà có nhãn `IMEI` đứng cạnh thì nhiều khả năng là gõ nhầm
    // một chữ số; bỏ qua là để lộ mười bốn chữ số còn lại.
    if !valid && note.is_none() {
        return;
    }
    if b == 0.0
        && !matches!(run.groups[..], [2, 6, 6, 1] | [6, 2, 6, 1])
        && is_a_row_of_figures(run, |g| g >= 6)
    {
        return;
    }
    let mut f = Finding::new(
        Entity::DeviceId,
        run.start..run.end,
        (if valid { 0.60 } else { 0.25 } + b).clamp(0.0, 1.0),
        run.raw,
        NAME,
    )
    .note(if valid {
        "IMEI: 15 chữ số, qua được thuật toán Luhn"
    } else {
        "15 chữ số có nhãn thiết bị, nhưng sai số kiểm tra Luhn"
    });
    if let Some(x) = note {
        f = f.note(x);
    }
    emit(out, f);
}

/// `15/03/1985`, `15-3-1985`, `15 / 03 / 1985`, và năm hai chữ số `15/3/85`.
///
/// Hai dấu ngăn phải giống nhau, nhưng `regex` **cố ý không có
/// backreference** — đó là cái giá của bảo đảm thời gian tuyến tính (không
/// ReDoS) mà kế hoạch đã chọn. Nên bắt cả hai rồi so bằng code.
static DMY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\d{1,2}) ?([/.\-‐‑‒–]) ?(\d{1,2}) ?([/.\-‐‑‒–]) ?(\d{4}|\d{2})(?:[^\d/.\-]|[/.\-]\D|[/.\-]?$)",
    )
    .unwrap()
});

/// `1985-03-15` (ISO), kể cả khi giờ dính liền sau đó: `1985-03-15T00:00:00Z`.
static YMD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{4})[/.\-‐‑‒–](\d{1,2})[/.\-‐‑‒–](\d{1,2})").unwrap());

/// `15-Mar-1985`, `15 March 1985`.
static DMY_ENGLISH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{1,2})[ \-]?([A-Za-z]{3,9})[ \-,]{0,2}([0-9]{4})\b").unwrap()
});

/// Ngay sau `head` chữ số của `win` là tên một tháng tiếng Anh. Hỏi trước [`DMY_ENGLISH`].
fn english_month_follows(win: &str, head: usize) -> bool {
    let rest = win.get(head..).unwrap_or_default();
    let rest = rest.strip_prefix([' ', '-']).unwrap_or(rest);
    let word = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    english_month(&rest[..word]).is_some()
}

fn english_month(word: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    let w = word.to_ascii_lowercase();
    let i = MONTHS
        .iter()
        .position(|m| *m == w || w.len() == 3 && m.starts_with(&w))?;
    u32::try_from(i + 1).ok()
}

/// Chỗ bắt đầu của `Mar 15, ` hay `March 15 ` đứng ngay trước năm tại `year`.
fn english_month_day_before(doc: &Doc<'_>, year: usize) -> Option<usize> {
    let head = doc.text[..year].trim_end_matches([' ', ',']);
    let month_and_gap = head.trim_end_matches(|c: char| c.is_ascii_digit());
    let day: u32 = head[month_and_gap.len()..].parse().ok()?;
    let month = month_and_gap.strip_suffix(' ')?;
    let at = month
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .len();
    english_month(&month[at..])?;
    (1..=31).contains(&day).then_some(at)
}

/// `Đỗ Xuân Trường (Nam, 1982)`: giới tính rồi năm sinh, cách phiếu xét nghiệm ghi.
fn in_brackets_after_gender(text: &str, run: &DigitRun<'_>) -> bool {
    let head = text[..run.start].trim_end();
    run.raw.len() == 4
        && text[run.end..].starts_with(')')
        && ["(Nam,", "(Nữ,", "(nam,", "(nữ,", "(NAM,", "(NỮ,"]
            .iter()
            .any(|k| head.ends_with(k))
}

/// `Kiều Thị Tư (SN 1956)`: cách báo chí và hồ sơ vụ việc ghi năm sinh.
fn in_brackets_after_sn(text: &str, start: usize) -> bool {
    let head = text[..start].trim_end_matches([' ', ':', '.']);
    ["(SN", "(sn", "(Sn", "(NS"]
        .iter()
        .any(|k| head.ends_with(k))
}

/// `NS 15/03/1985`, `sn: 15/03/1985`: viết tắt của năm sinh, ngày sinh.
///
/// Không vào bảng từ khóa được, vì `ns` còn là ngân sách, `sn` còn là số nhà và số
/// sê-ri. Chỉ tính khi đứng sát một ngày đủ ba thành phần.
fn ns_abuts(doc: &Doc<'_>, start: usize) -> bool {
    let head = doc
        .folded(start.saturating_sub(12)..start)
        .trim_end_matches([' ', ':', '.']);
    ["ns", "sn", "n/s"].iter().any(|k| {
        head.strip_suffix(k)
            .is_some_and(|rest| !rest.ends_with(|c: char| c.is_alphanumeric() || c == '_'))
    })
}

/// `15 tháng 3 năm 1985`, có dấu hoặc không: cách viết của giấy tờ hành chính.
static DMY_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^([0-9]{1,2}) *th[áa]\x{301}?ng *([0-9]{1,2})(?:,? *n[ăa]\x{306}?m *|, *)([0-9]{4})",
    )
    .unwrap()
});

fn starts_with_th(s: &str) -> bool {
    s.get(..2).is_some_and(|x| x.eq_ignore_ascii_case("th"))
}

fn is_date_mark(c: char) -> bool {
    matches!(c, '/' | '.' | '-' | '\u{2010}'..='\u{2013}')
}

/// Ngày, tháng, năm và chỗ hết năm mà [`DMY`] đọc được, khi hai dấu ngăn giống nhau.
///
/// Gần như mọi con số ngắn của văn bản đi qua đây, nên đọc thẳng từng byte. Chữ số ngoài
/// ASCII đứng sát sau năm thì mới phải hỏi lại biểu thức.
fn day_month_year(win: &str) -> Option<(u32, u32, u32, usize)> {
    let number = |at: usize, max: usize| {
        let n = win.as_bytes()[at..]
            .iter()
            .take(max)
            .take_while(|b| b.is_ascii_digit())
            .count();
        (n > 0).then(|| Some((win[at..at + n].parse::<u32>().ok()?, at + n)))?
    };
    let space = |at: usize| at + usize::from(win.as_bytes().get(at) == Some(&b' '));
    let mark = |at: usize| {
        let c = win[at..].chars().next()?;
        is_date_mark(c).then(|| (c, at + c.len_utf8()))
    };
    let (day, at) = number(0, 2)?;
    let (first, at) = mark(space(at))?;
    let (month, at) = number(space(at), 2)?;
    let (second, at) = mark(space(at))?;
    let at = space(at);
    let (year, end) = number(at, 5)?;
    if first != second || !matches!(end - at, 2 | 4) {
        return None;
    }
    let mut after = win[end..].chars();
    let next = match after.next() {
        Some('/' | '.' | '-') => after.next(),
        other => other,
    };
    let closed = match next {
        None => true,
        Some(c) if c.is_ascii() => !c.is_ascii_digit(),
        Some(c) => {
            !c.is_numeric()
                || DMY
                    .captures(win)
                    .and_then(|c| c.get(5))
                    .is_some_and(|y| y.end() == end)
        }
    };
    closed.then_some((day, month, year, end))
}

/// Dài nhất một ngày tháng chiếm: `15 tháng 03 năm 1985` = 22 byte, chừa dư.
const DATE_WINDOW: usize = 28;

/// Năm viết hai chữ số: `85` là 1985, `05` là 2005.
fn full_year(y: u32) -> u32 {
    if y >= 100 {
        return y;
    }
    let now = crate::validate::current_year();
    let this_century = now / 100 * 100 + y;
    if this_century > now {
        this_century - 100
    } else {
        this_century
    }
}

/// Độ dài và năm của ngày viết bằng số ở ngay đầu `text`, nếu có thể là ngày sinh.
pub(crate) fn plain_date(text: &str) -> Option<(usize, u32)> {
    let head = text.bytes().take(5).take_while(u8::is_ascii_digit).count();
    if !matches!(head, 1 | 2 | 4) {
        return None;
    }
    let win = &text[..super::scan::floor_boundary(text, DATE_WINDOW.min(text.len()))];
    // `20 tháng 11 năm 1992`, `12MAR1995`.
    if head <= 2
        && text[head..]
            .trim_start_matches([' ', '-'])
            .starts_with(char::is_alphabetic)
    {
        let in_words = starts_with_th(text[head..].trim_start_matches(' '))
            .then(|| DMY_WORDS.captures(win))
            .flatten();
        let (c, month) = match in_words {
            Some(c) => {
                let month = c[2].parse().ok()?;
                (c, month)
            }
            None => {
                if !english_month_follows(win, head) {
                    return None;
                }
                let c = DMY_ENGLISH.captures(win)?;
                let month = english_month(&c[2])?;
                (c, month)
            }
        };
        let date = crate::validate::check_dob(c[1].parse().ok()?, month, c[3].parse().ok()?)?;
        return Some((c.get(0)?.end(), date.year));
    }
    if head != 4 {
        let (d, m, y, end) = day_month_year(win)?;
        return Some((end, crate::validate::check_dob(d, m, full_year(y))?.year));
    }
    let c = YMD.captures(win)?;
    let g = |i: usize| c[i].parse::<u32>().ok();
    let date = crate::validate::check_dob(g(3)?, g(2)?, full_year(g(1)?))?;
    Some((c.get(3)?.end(), date.year))
}

/// Dòng trên chỉ gồm đúng nhãn ngày sinh, không dấu hai chấm: văn bản chép từ PDF và
/// biểu mẫu hai dòng.
fn is_only_a_birth_label(doc: &Doc<'_>, prev: &str) -> bool {
    const LONGEST: usize = 40;
    let tail = &prev.as_bytes()[prev.len().saturating_sub(LONGEST)..];
    let start = match tail.iter().rposition(|b| *b == b'\n') {
        Some(i) => prev.len() - tail.len() + i + 1,
        None if tail.len() == prev.len() => 0,
        None => return false,
    };
    matches!(
        doc.folded(start..prev.len())
            .trim_matches(|c: char| !c.is_alphanumeric()),
        "ngay sinh"
            | "ngay_sinh"
            | "ngaysinh"
            | "nam sinh"
            | "sinh ngay"
            | "ngay thang nam sinh"
            | "ngay, thang, nam sinh"
            | "dob"
            | "date of birth"
            | "date_of_birth"
            | "birthday"
    )
}

/// Giữa con số đứng trước và ngày này có từ chỉ một **sự kiện khác** không.
///
/// `Ngày sinh: 15/03/1985, ngày cấp 01/02/2021`: từ khóa ngày sinh vẫn nằm trong
/// cửa sổ của ngày cấp, nhưng nó đã có giá trị của nó rồi.
fn belongs_to_another_event(doc: &Doc<'_>, start: usize, line_left: usize) -> bool {
    const EVENTS: &[(&str, &str)] = &[
        ("cap", "cấp"),
        ("han", "hạn"),
        ("mat", "mất"),
        ("vao", "vào"),
        ("nhap", "nhập"),
        ("xuat", "xuất"),
        ("ky", "ký"),
        ("lap", "lập"),
        ("hieu", "hiệu"),
        ("bat", "bắt"),
        ("ket", "kết"),
        ("tham", "tham"),
        ("tao", "tạo"),
        ("expiry", "expiry"),
        ("expires", "expires"),
        ("expiration", "expiration"),
        ("issue", "issue"),
        ("issued", "issued"),
    ];
    let from = start.saturating_sub(LEFT_WINDOW.min(line_left));
    let end = doc.words.partition_point(|w| w.end <= start);
    let mut event = false;
    // Một chữ có thể là tên gọi (`Lê Văn Lập 15/03/1985`), trừ khi gần đó có chữ `ngày`.
    let (mut named, mut a_day) = (false, false);
    for i in (0..end).rev() {
        let w = &doc.words[i];
        if w.start < from {
            return false;
        }
        if w.has_digit {
            return event || named && a_day;
        }
        if matches!(w.folded, "sinh" | "dob" | "birth") {
            return false;
        }
        a_day |= w.folded == "ngay";
        let Some((_, accented)) = EVENTS.iter().find(|(f, _)| *f == w.folded) else {
            continue;
        };
        // `Nguyễn Văn Hiếu`, `Trần Thị Thắm`: bỏ dấu mới trùng `hiệu`, `tham`.
        if !w.raw.is_ascii() && crate::normalize::nfc_lower(w.raw) != *accented {
            continue;
        }
        let upper = |w: &crate::recognizers::Word<'_>| w.capitalized || w.all_caps;
        if upper(w) && i > 0 && upper(&doc.words[i - 1]) {
            named = true;
        } else {
            event = true;
        }
    }
    false
}

/// `Mùa Giáng sinh năm 2017`, mà không phải `bà Trần Thị Giang sinh năm 1980`.
fn at_christmas(doc: &Doc<'_>, start: usize) -> bool {
    if !doc
        .folded(start.saturating_sub(24)..start)
        .contains("giang sinh")
    {
        return false;
    }
    let from = super::scan::floor_boundary(doc.text, start.saturating_sub(40));
    let left = crate::normalize::nfc_lower(&doc.text[from..start]);
    // `chị Mai Thục Giáng sinh năm 1985`: `Giáng` cũng là một tên gọi.
    let giang = doc.words[..doc.words.partition_point(|w| w.end <= start)]
        .iter()
        .rposition(|w| w.folded == "giang");
    let part = |i: usize| {
        let w = &doc.words[i];
        (w.capitalized || w.all_caps) && &doc.text[w.end..doc.words[i + 1].start] == " "
    };
    // Trước nó là một họ, hoặc hai chữ hoa liền nhau.
    let named = giang.and_then(|i| i.checked_sub(1)).is_some_and(|i| {
        let w = &doc.words[i];
        part(i)
            && !matches!(w.folded, "mua" | "dip" | "dem" | "le" | "ngay" | "tuan")
            && (w.surname_confidence() > 0.0 || i > 0 && part(i - 1))
    });
    left.contains("giáng sinh") && !named
        || ["mua giang sinh", "dip giang sinh", "dem giang sinh"]
            .iter()
            .any(|k| left.contains(k))
}

/// `sinh năm 1938, đã từ trần lúc 4h20 ngày 9/11/2026`: ngày mất.
fn is_a_date_of_death(doc: &Doc<'_>, start: usize) -> bool {
    const DEATHS: &[(&str, &str)] = &[
        ("tu tran", "từ trần"),
        ("qua doi", "qua đời"),
        ("ta the", "tạ thế"),
        ("tu vong", "tử vong"),
        ("mat ngay", "mất ngày"),
        ("mat nam", "mất năm"),
        ("mat luc", "mất lúc"),
    ];
    let left = doc.folded(start.saturating_sub(40)..start);
    let left = &left[left.rfind('\n').map_or(0, |i| i + 1)..];
    let Some((at, accented)) = DEATHS
        .iter()
        .filter_map(|(d, accented)| Some((left.rfind(d)?, accented)))
        .max()
    else {
        return false;
    };
    if ["sinh", "sn ", "ns ", "dob", "birth"]
        .iter()
        .any(|k| left[at..].contains(k))
    {
        return false;
    }
    // `Lại Tú Trân`: bỏ dấu mới thành `từ trần`.
    let from = super::scan::floor_boundary(doc.text, start.saturating_sub(64));
    let raw = &doc.text[from..start];
    raw.is_ascii() || crate::normalize::nfc_lower(raw).contains(accented)
}

fn date_of_birth(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    // Đang ở giữa một ngày tháng (`03` và `1985` trong `15/03/1985`): bỏ qua,
    // dãy đầu tiên đã lo cả cụm.
    if run
        .left
        .is_some_and(|c| matches!(c, '/' | '-' | '.') || super::scan::is_dash(c))
        && !doc.text[..run.start].ends_with("Nữ/")
        && !doc.text[..run.start].ends_with("/Nam/")
    {
        return;
    }
    // Nhóm đầu của một ngày là ngày (1–2 số), năm (4 số), hoặc cả ngày viết liền
    // (8 số). Mọi dãy khác ra về trước khi chạm tới một biểu thức chính quy nào.
    let head = run.groups[0];
    if !matches!(head, 1 | 2 | 4 | 8) {
        return;
    }
    let rest = &doc.text[run.start..];
    let win = &rest[..super::scan::floor_boundary(rest, DATE_WINDOW.min(rest.len()))];

    let parsed = (head <= 2)
        .then(|| day_month_year(win))
        .flatten()
        .and_then(|(d, m, y, end)| Some((crate::validate::check_dob(d, m, full_year(y))?, end)))
        .or_else(|| {
            (head == 4 && win.get(4..).is_some_and(|r| r.starts_with(is_date_mark)))
                .then(|| YMD.captures(win))
                .flatten()
                .and_then(|c| {
                    let g = |i: usize| c.get(i).unwrap().as_str().parse::<u32>().ok();
                    Some((
                        crate::validate::check_dob(g(3)?, g(2)?, g(1)?)?,
                        c.get(0).unwrap().end(),
                    ))
                })
        })
        .or_else(|| {
            // Cổng rẻ: chỉ chạy mẫu khi ngay sau ngày là `th`.
            let after = doc.text[run.end..].trim_start_matches(' ');
            if run.digits.len() > 2 || !starts_with_th(after) {
                return None;
            }
            let c = DMY_WORDS.captures(win)?;
            let g = |i: usize| c.get(i).unwrap().as_str().parse::<u32>().ok();
            Some((
                crate::validate::check_dob(g(1)?, g(2)?, g(3)?)?,
                c.get(0).unwrap().end(),
            ))
        })
        .or_else(|| {
            // `15-Mar-1985`, trên hộ chiếu và biểu mẫu song ngữ.
            let c = (head <= 2 && english_month_follows(win, head))
                .then(|| DMY_ENGLISH.captures(win))
                .flatten()?;
            let g = |i: usize| c.get(i).unwrap().as_str().parse::<u32>().ok();
            Some((
                crate::validate::check_dob(g(1)?, english_month(c.get(2)?.as_str())?, g(3)?)?,
                c.get(0).unwrap().end(),
            ))
        })
        .or_else(|| {
            // `sinh ngày 15 03 1985`: chỉ có dấu cách thì phải có nhãn đứng sát.
            if !matches!(run.groups[..], [1 | 2, 1 | 2, 4])
                || run.raw.contains(['.', '-'])
                || !doc
                    .ctx
                    .has_before(Entity::DateOfBirth, run.start..run.end, 14)
            {
                return None;
            }
            let (d, m) = (run.groups[0], run.groups[0] + run.groups[1]);
            let g = |r: std::ops::Range<usize>| run.digits[r].parse::<u32>().ok();
            crate::validate::check_dob(g(0..d)?, g(d..m)?, g(m..m + 4)?)
                .map(|date| (date, run.raw.len()))
        })
        .or_else(|| {
            // `15031985`, `19850315`: tám số liền thì trông như mọi mã khác, nên
            // nhãn phải đứng ngay trước nó.
            if run.raw.len() != 8
                || !run.digits.bytes().eq(run.raw.bytes())
                || !doc
                    .ctx
                    .has_before(Entity::DateOfBirth, run.start..run.end, 14)
            {
                return None;
            }
            let g = |r: std::ops::Range<usize>| run.digits[r].parse::<u32>().ok();
            crate::validate::check_dob(g(0..2)?, g(2..4)?, g(4..8)?)
                .or_else(|| crate::validate::check_dob(g(6..8)?, g(4..6)?, g(0..4)?))
                .map(|d| (d, 8))
        });

    // Lời giải thích chỉ viết ra khi đã chắc là nhận: phần lớn ngày tháng dừng trước đó.
    enum Read {
        Date(crate::validate::Dob),
        Year(u32),
        ShortYear,
    }
    let (span_end, read) = match parsed {
        Some((d, len)) => (run.start + len, Read::Date(d)),
        // `Mùa Giáng sinh năm 2017`.
        None if at_christmas(doc, run.start) => {
            return;
        }
        // `học sinh năm học 2024`, `thu BHYT sinh viên khóa 2023`.
        None if ["nam hoc ", "nien khoa "].iter().any(|k| {
            doc.folded(run.start.saturating_sub(16)..run.start)
                .ends_with(k)
        }) =>
        {
            return;
        }
        // Năm sinh đứng một mình: "sinh năm 1985".
        None if run.digits.len() == 4 && run.raw.len() == 4 => {
            match run
                .digits
                .parse::<u32>()
                .ok()
                .and_then(crate::validate::check_birth_year)
            {
                Some(y) => (run.end, Read::Year(y)),
                None => return,
            }
        }
        // `sinh năm 88`. `năm sinh` không dấu và `nam sinh` khác nhau, nên chỉ nhận `sinh năm`.
        None if run.raw.len() == 2
            && ["sinh nam ", "nam sinh: "].iter().any(|l| {
                doc.folded(run.start.saturating_sub(16)..run.start)
                    .ends_with(l)
            })
            && !run.right.is_some_and(|c| c.is_alphanumeric() || c == '/')
            && run.digits.as_str() >= "30" =>
        {
            (run.end, Read::ShortYear)
        }
        None => return,
    };

    // Cửa sổ ngữ cảnh co lại trong **dòng hiện tại**. Mặc định nó đo theo byte
    // và vượt qua `\n` như không có gì: trong một biểu mẫu toàn dòng ngắn,
    //
    //     Anh Nam sinh năm 1992
    //     Hóa đơn lập ngày 10/12/2026
    //
    // thì `sinh năm` ở dòng trên nằm trong cửa sổ của ngày ở dòng dưới, và ngày
    // lập hóa đơn bị gắn nhãn ngày sinh. Từ khóa ở dòng khác là bằng chứng yếu
    // hơn nhiều, nên ở đây không tính.
    // Chỉ nhìn trong tầm cửa sổ: dò tới tận đầu dòng thì một tệp JSON hay SQL viết liền
    // một dòng chạy lâu theo bình phương độ dài.
    let near = run.start.saturating_sub(LEFT_WINDOW);
    let newline = |from: usize, to: usize| {
        doc.text.as_bytes()[from..to]
            .iter()
            .rposition(|b| *b == b'\n')
            .map(|i| from + i)
    };
    let line_left = match newline(near, run.start) {
        None => LEFT_WINDOW.min(run.start),
        Some(nl) => {
            // Ngoại lệ: dòng trước là một **dòng nhãn**, kết thúc bằng dấu hai
            // chấm. Biểu mẫu và bảng hay xếp như vậy:
            //
            //     Ngày sinh:
            //     15/03/1985
            //
            // Dấu hai chấm cuối dòng chính là thứ tách nó khỏi `sinh năm 1992`,
            // nơi từ khóa còn có số của riêng nó ngay sau.
            let prev = doc.text[..nl].trim_end();
            if prev.ends_with([':', '?']) || is_only_a_birth_label(doc, prev) {
                let from = near.min(prev.len());
                run.start - newline(from, prev.len()).map_or(near, |i| i + 1)
            } else {
                run.start - nl - 1
            }
        }
    };
    if belongs_to_another_event(doc, run.start, line_left) {
        return;
    }
    let after = &doc.text.as_bytes()[span_end..doc.text.len().min(span_end + RIGHT_WINDOW)];
    let line_right = after
        .iter()
        .position(|b| *b == b'\n')
        .unwrap_or(after.len());
    let (b, kw) = boost_in(
        doc,
        Entity::DateOfBirth,
        run.start..span_end,
        LEFT_WINDOW.min(line_left),
        RIGHT_WINDOW.min(line_right),
    );
    // `sinh` đứng **ngay** trước ngày, không kèm `ngày`: `sinh 19/03/1957`.
    //
    // Không thể thêm `sinh` trống vào bảng từ khóa ở `context.rs`, vì bảng đó
    // khớp chuỗi con trong một cửa sổ: `sinh` nằm trong `học sinh`, `sinh viên`,
    // `nơi sinh`, `phát sinh`, `sinh hoạt`, và mọi ngày tháng ở gần những từ đó
    // sẽ thành ngày sinh. Điều kiện **kề nhau** là thứ phân biệt được, vì trong
    // các cụm kia luôn có từ khác chen giữa `sinh` và ngày.
    let whole_date = span_end > run.end || run.groups.len() == 3 || run.raw.len() == 8;
    let (b, kw, adjacent) = if b == 0.0
        && (sinh_abuts(doc, run.start)
            || whole_date && ns_abuts(doc, run.start)
            || in_brackets_after_sn(doc.text, run.start)
            || in_brackets_after_gender(doc.text, run)
            || run.raw.len() == 4 && a_national_id_repeats_the_year(doc, run)
            || whole_date && in_a_birth_row(doc, run.start)
            || short_birth_label(doc, run.start, whole_date)
            || answers_a_birth_question(doc, run.start)
            || joined_to_a_birth(doc, run.start, out)
            || after_a_birthplace(doc, run.start)
            || whole_date && tells_of_a_birth(doc, run.start)
            || (!whole_date || matches!(&read, Read::Date(d) if a_generation_ago(d.year)))
                && a_year_after_gender_or_age(doc, run))
    {
        // Cùng trọng số với các từ khóa `ngay sinh` trong `context.rs`.
        (0.50, kw, true)
    } else {
        (b, kw, false)
    };
    if b == 0.0
        || is_a_date_of_death(doc, run.start)
        || the_label_has_its_date(doc, run.start, out)
        || not_a_persons_birth(doc, run.start)
    {
        return;
    }
    // `Mar 15, 1985`: phần tháng ngày đứng trước cũng là ngày sinh.
    let start = (run.raw.len() == 4 && span_end == run.end)
        .then(|| english_month_day_before(doc, run.start))
        .flatten()
        .unwrap_or(run.start);
    let mut f = Finding::new(
        Entity::DateOfBirth,
        start..span_end,
        (0.35 + b).clamp(0.0, 1.0),
        &doc.text[start..span_end],
        NAME,
    )
    .note(match read {
        Read::Date(d) => format!("ngày sinh {:02}/{:02}/{}", d.day, d.month, d.year),
        Read::Year(y) => format!("năm sinh {y}"),
        Read::ShortYear => format!("năm sinh 19{}", run.digits),
    })
    .note("ngày tháng chỉ là PII khi có từ khóa chỉ rõ đó là ngày sinh");
    if let Some(k) = kw {
        f = f.note(k);
    }
    if adjacent {
        f = f.note("`sinh` đứng ngay trước ngày");
    }
    emit(out, f);
}

/// `1992, 001092058588`: số căn cước đứng ngay sau mang đúng năm sinh ấy.
fn a_national_id_repeats_the_year(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    let i = doc.runs.partition_point(|r| r.start < run.end);
    doc.runs.get(i).is_some_and(|next| {
        next.start - run.end <= 3
            && next.digits.len() == 12
            && inspect_national_id(&next.digits).is_some_and(|id| {
                id.is_structurally_valid()
                    && id.birth_year.is_some_and(|y| run.digits == y.to_string())
            })
    })
}

/// `chào đời hôm 12/3/2021`, `sinh vào ngày 12/03/1990`, `SN 1985`: nhãn đứng sát, có thể
/// cách ngày vài chữ đệm.
fn short_birth_label(doc: &Doc<'_>, start: usize, whole_date: bool) -> bool {
    /// Chữ đứng trước `sinh` làm nó mang nghĩa khác.
    const OTHER_SINH: &[&str] = &[
        "hoc", "thi", "nu", "giang", "ve", "phuc", "hy", "phat", "noi", "tan", "chung", "ky",
        "sinh", "tuyen", "moi", "hoa", "san", "sat", "khai", "tieu", "an", "thu",
    ];
    let lo = super::floor_boundary(doc.text, start.saturating_sub(40));
    let left = doc.folded(lo..start);
    let left = left.rsplit('\n').next().unwrap_or(left);
    let mut words = left
        .rsplit(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .skip_while(|w| {
            matches!(
                *w,
                "ngay"
                    | "vao"
                    | "hom"
                    | "nam"
                    | "la"
                    | "on"
                    | "year"
                    | "date"
                    | "khoang"
                    | "mong"
                    | "mung"
            )
        });
    let (Some(last), before) = (words.next(), words.next()) else {
        return false;
    };
    match last {
        "sinh" => !before.is_some_and(|w| OTHER_SINH.contains(&w)),
        "ra" => before == Some("sinh"),
        // Gõ nhầm và viết tắt.
        "sih" | "nsinh" | "ngsinh" => true,
        // `đẻ` bỏ dấu trùng `để`, `đề`.
        "de" => crate::normalize::nfc_lower(&doc.text[lo..start]).contains("đẻ"),
        // `D.O.B 14/08/1991`, `s.năm 1991`, `s/n 1991`.
        "b" => before == Some("o") && words.next() == Some("d"),
        "s" => left.ends_with("s.nam ") || left.ends_with("s.nam: "),
        "n" => {
            before == Some("s")
                && left.trim_end_matches([' ', ':']).ends_with("s/n")
                && (whole_date || is_a_past_year(doc, start))
        }
        // `mẹ em 1962, bố em 1960`, `con đầu 2012, con thứ 2015`.
        "em" | "toi" | "minh" => {
            !whole_date
                && matches!(before, Some("me" | "bo" | "ba" | "cha" | "vo" | "chong"))
                && stands_as_a_year(doc, start)
        }
        // `má sinh tui năm 1975`. `sinh con ngày …` là một sự kiện của người mẹ.
        "tui" | "no" | "chau" if before == Some("sinh") && words.next() != Some("hoc") => {
            left.ends_with(" nam ") || left.ends_with(" ngay ")
        }
        "dau" | "thu" | "ut" | "ca" | "hai" if matches!(before, Some("con" | "be")) => {
            !whole_date && stands_as_a_year(doc, start)
        }
        "sin" => before == Some("ngay"),
        // `tuổi Sửu, 1985`, `tuổi Giáp Tý 1984`.
        "ty" | "suu" | "dan" | "mao" | "thin" | "ngo" | "mui" | "than" | "dau" | "tuat" | "hoi" => {
            before == Some("tuoi") || before.is_some() && words.next() == Some("tuoi")
        }
        "doi" => {
            matches!(before, Some("chao" | "sinh"))
                || before == Some("ra")
                    && words
                        .next()
                        .is_some_and(|w| matches!(w, "be" | "chau" | "con" | "em"))
        }
        "ntns" | "birth" | "born" | "birthday" | "bday" => true,
        "day" => before == Some("b"),
        // `SN 12 Lê Lợi` là số nhà, nên phải là một năm bốn chữ số đứng ngay sau.
        // `sn 2024 vui vẻ` là sinh nhật.
        "sn" => {
            !whole_date
                && left.trim_end_matches([' ', ':', '.']).ends_with("sn")
                && is_a_past_year(doc, start)
        }
        _ => false,
    }
}

/// `chào đời lúc 4h sáng ngày 17/9/2023`, `con ra đời đêm …`: kể chuyện một đứa trẻ, trong cùng
/// một câu. Phim và sản phẩm cũng `ra đời`, nên cần thêm một chữ chỉ trẻ con.
fn tells_of_a_birth(doc: &Doc<'_>, start: usize) -> bool {
    let lo = super::floor_boundary(doc.text, start.saturating_sub(70));
    let plain = doc.folded(lo..start);
    if !["chao doi", "ra doi", "lot long"]
        .iter()
        .any(|t| plain.contains(t))
    {
        return false;
    }
    let left = crate::normalize::nfc_lower(&doc.text[lo..start]);
    let line = left.rsplit(['\n', '!', '?']).next().unwrap_or(&left);
    let line = line.rsplit(". ").next().unwrap_or(line);
    let told = |t: &str| line.rfind(t).is_some_and(|at| !line[at..].contains('/'));
    (told("chào đời") || told("lọt lòng") || told("ra đời"))
        && line
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| matches!(w, "bé" | "con" | "cháu" | "nhóc"))
}

/// Bốn chữ số ở `start` là một năm đã qua ít nhất năm năm.
fn is_a_past_year(doc: &Doc<'_>, start: usize) -> bool {
    doc.text
        .get(start..start + 4)
        .and_then(|y| y.parse::<u32>().ok())
        .is_some_and(|y| crate::validate::is_past_or_present(y + 5))
}

/// Như trên, và sau nó hết vế: `mẹ em 2000 cái bánh` là một số lượng.
fn stands_as_a_year(doc: &Doc<'_>, start: usize) -> bool {
    is_a_past_year(doc, start)
        && doc.text[start + 4..]
            .trim_start_matches(' ')
            .chars()
            .next()
            .is_none_or(|c| matches!(c, ',' | '.' | ';' | ')' | '\n' | '\r'))
}

/// `BOT: cho em xin ngày sinh ạ⏎KH: 05/03/1988`: dòng trên hỏi, dòng này chỉ có câu trả lời.
fn answers_a_birth_question(doc: &Doc<'_>, start: usize) -> bool {
    /// Tên vai trong hội thoại và tiếng đệm được phép đứng trước câu trả lời.
    const LEADS: &[&str] = &[
        "kh", "khach", "hang", "user", "client", "customer", "bn", "da", "em", "minh", "toi", "la",
        "a", "vang", "con", "chau", "anh", "chi", "me", "ban", "ok", "u", "uh",
    ];
    let lo = super::floor_boundary(doc.text, start.saturating_sub(24));
    let Some(nl) = doc.text[lo..start].rfind('\n').map(|i| lo + i) else {
        return false;
    };
    if !doc
        .folded(nl + 1..start)
        .split(|c: char| !c.is_alphanumeric())
        .all(|w| w.is_empty() || LEADS.contains(&w))
    {
        return false;
    }
    let from = super::floor_boundary(doc.text, nl.saturating_sub(120));
    let asked = doc.folded(from..nl);
    let asked = asked.trim_end().rsplit('\n').next().unwrap_or(asked);
    !asked.bytes().any(|b| b.is_ascii_digit())
        && [
            "ngay sinh",
            "nam sinh",
            "sinh ngay",
            "sinh nam",
            "ngay thang nam sinh",
        ]
        .iter()
        .any(|q| asked.contains(q))
}

/// Một ngày đã xa cỡ này thì không còn là ngày hẹn, ngày ký hay ngày nhập viện.
fn a_generation_ago(year: u32) -> bool {
    crate::validate::is_past_or_present(year + 15)
}

/// Nhãn ngày sinh đứng trước đã có giá trị của nó, còn số này thuộc về chuyện khác:
/// `sinh năm 1985, học khóa 2014`, `"dob":"1991-08-14","created_at":"2026-12-11"`,
/// `sinh năm 1986, CCCD …. Ngày 28/11/2025 có người`.
fn the_label_has_its_date(doc: &Doc<'_>, start: usize, out: &[Finding]) -> bool {
    let Some(birth) = out
        .iter()
        .rev()
        .take(8)
        .find(|f| f.entity == Entity::DateOfBirth)
        .filter(|f| f.end < start && start - f.end <= LEFT_WINDOW)
    else {
        return false;
    };
    let between = crate::normalize::nfc_lower(&doc.text[birth.end..start]);
    if ["sinh", "dob", "birth", "sn", "ns"]
        .iter()
        .any(|k| between.contains(k))
    {
        return false;
    }
    // Gõ có dấu thì `Khoa`, `Quyên` là tên người.
    let last = between.trim_end().rsplit(' ').next().unwrap_or("");
    let plain = doc.text[..start]
        .trim_end()
        .ends_with(|c: char| c.is_ascii())
        && between.is_ascii()
        && matches!(last, "khoa" | "quyen");
    plain
        || matches!(last, "khóa" | "khoá" | "quyển")
        || between.ends_with(". ngày ")
        || between.ends_with(". ngay ")
        || between.contains("\":") && between.contains('"')
}

/// `"income":392960000`, `&ref=134067183430`: tên trường đứng sát nói đây là thứ khác.
fn keyed_as_something_else(doc: &Doc<'_>, start: usize) -> bool {
    const KEYS: &[&str] = &[
        "ref",
        "amount",
        "income",
        "withheld",
        "total",
        "balance",
        "fee",
        "price",
        "salary",
        "txn",
        "txnid",
        "txn_id",
        "trace",
        "trace_id",
        "order_id",
        "transaction_id",
        "timestamp",
    ];
    let left = doc.text[..start].trim_end_matches(['"', '\'', ' ']);
    let Some(left) = left.strip_suffix(['=', ':']) else {
        return false;
    };
    let left = left.trim_end_matches(['"', '\'']);
    let from = left
        .bytes()
        .rposition(|b| !b.is_ascii_alphanumeric() && b != b'_')
        .map_or(0, |i| i + 1);
    // `ref: 0123…` trong câu chữ thì chưa chắc: phải là khoá JSON hoặc tham số URL.
    let machine = from > 0 && matches!(left.as_bytes()[from - 1], b'"' | b'\'' | b'&' | b'?');
    machine && KEYS.iter().any(|k| left[from..].eq_ignore_ascii_case(k))
}

/// `mã GD 123456789012 VCB`, `hóa đơn 0011001234567 thanh toán qua VCB`: tên ngân hàng ở gần,
/// nhưng chữ đứng sát số đã gọi nó là một mã khác.
fn called_another_code(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    const CODES: &[&str] = &[
        "ma gd",
        "giao dich",
        "tham chieu",
        "hoa don",
        "ma loi",
        "ma dat cho",
        "ma don",
        "ma don hang",
        "ma van don",
        "so van don",
        "bien lai",
        "ma hd",
    ];
    let label = strip_label_tail(left_context(doc, run, 24));
    CODES.iter().any(|c| {
        label
            .strip_suffix(c)
            .is_some_and(|rest| !rest.ends_with(char::is_alphanumeric))
    })
}

/// `sinh tại Nghệ An ngày 14/03/1991`, `nơi sinh: Nghệ An, năm 1991`: nơi sinh chen giữa.
fn after_a_birthplace(doc: &Doc<'_>, start: usize) -> bool {
    if !doc.text[..start].ends_with(' ') || !doc.text[..start - 1].ends_with(['y', 'm', 'Y', 'M']) {
        return false;
    }
    let left = doc.folded(super::floor_boundary(doc.text, start.saturating_sub(60))..start);
    let line = left.rsplit(['\n', '.', ';']).next().unwrap_or(left);
    let Some(place) = line
        .strip_suffix(" ngay ")
        .or_else(|| line.strip_suffix(" nam "))
    else {
        return false;
    };
    [
        "sinh tai ",
        "sinh o ",
        "sinh ra o ",
        "sinh ra tai ",
        "noi sinh: ",
    ]
    .iter()
    .filter_map(|k| place.rfind(k).map(|at| (at, &place[at + k.len()..])))
    .any(|(at, name)| {
        let name = name.trim_end_matches([',', ' ']);
        // `học sinh tại Huế năm 2020`, `vệ sinh ở phòng hai ngày …`.
        let before = place[..at].trim_end().rsplit(' ').next().unwrap_or("");
        ![
            "hoc", "ve", "thi", "phat", "giam", "tuyen", "noi", "ho", "nu", "khu",
        ]
        .contains(&before)
            && (2..=30).contains(&name.len())
            && name.split(' ').count() <= 5
            && !name.bytes().any(|b| b.is_ascii_digit())
    })
}

/// `sinh nhật công ty … 12/05/2024`, `Tuyển sinh năm 2025`: chữ `sinh` không nói về ai.
fn not_a_persons_birth(doc: &Doc<'_>, start: usize) -> bool {
    let from = super::floor_boundary(doc.text, start.saturating_sub(LEFT_WINDOW));
    let left = doc.folded(from..start);
    let line = left.rsplit('\n').next().unwrap_or(left);
    line.ends_with("tuyen sinh nam ")
        || line.rfind("sinh nhat ").is_some_and(|at| {
            [
                "cong ty",
                "quan ",
                "shop",
                "cua hang",
                "thuong hieu",
                "sieu thi",
            ]
            .iter()
            .any(|k| line[at + 10..].starts_with(k))
        })
}

/// `hai cháu sinh 12/03/2015 và 05/07/2018`.
fn joined_to_a_birth(doc: &Doc<'_>, start: usize, out: &[Finding]) -> bool {
    out.iter()
        .rev()
        .take(8)
        .find(|f| f.entity == Entity::DateOfBirth)
        .is_some_and(|f| f.end < start && matches!(doc.folded(f.end..start).trim(), "va" | "&"))
}

/// `BN nữ 1985 vào viện`, `Nam, 1985, nhập viện`, `34 tuổi (1990)`.
fn a_year_after_gender_or_age(doc: &Doc<'_>, run: &DigitRun<'_>) -> bool {
    // Cổng rẻ: ngay trước nó phải là `Nam`, `nữ`, hoặc một dấu mở ngoặc.
    let head = &doc.text[..run.start];
    if !head.ends_with('(')
        && !head
            .trim_end_matches([' ', ',', '-', '–', '|', '/'])
            .ends_with(['m', 'M', 'ữ', 'Ữ', '\u{303}'])
    {
        return false;
    }
    let lo = super::floor_boundary(doc.text, run.start.saturating_sub(24));
    let left = crate::normalize::nfc_lower(&doc.text[lo..run.start]);
    let left = left.rsplit('\n').next().unwrap_or(&left);
    if doc.text[run.end..].starts_with(')')
        && let Some(age) = left.strip_suffix('(')
        && (age.contains("tuổi") && age.bytes().any(|b| b.is_ascii_digit())
            // `34t (1991)`.
            || age
                .trim_end()
                .strip_suffix('t')
                .is_some_and(|n| n.ends_with(|c: char| c.is_ascii_digit())))
    {
        return true;
    }
    let head = left.trim_end_matches([' ', ',', '-', '–', '|', '/']);
    let Some(before) = head.strip_suffix("nam").or_else(|| head.strip_suffix("nữ")) else {
        return false;
    };
    let patient = ["bn ", "bệnh nhân "].iter().any(|p| before.ends_with(p));
    let cell = (left.len() > head.len() + 1 || left.ends_with('/'))
        && (before.is_empty() && (lo == 0 || doc.text[lo..run.start].contains('\n'))
            || before
                .trim_end_matches(' ')
                .ends_with([',', ';', '|', '-', '–', '/']));
    patient || cell
}

/// `Ngày sinh | 16/4/1989 | 6/9/1984`: tên trường nằm ở ô đầu, mỗi cột sau là một người.
fn in_a_birth_row(doc: &Doc<'_>, start: usize) -> bool {
    let lo = super::floor_boundary(doc.text, start.saturating_sub(LEFT_WINDOW));
    let left = doc.folded(lo..start);
    let line = left.rsplit('\n').next().unwrap_or(left);
    let mut cells = line.trim_start_matches(['|', ' ']).split('|');
    matches!(cells.next().map(str::trim), Some("ngay sinh" | "nam sinh"))
        && left.contains('\n')
        && line.contains('|')
        && cells.all(|c| !c.contains(char::is_alphabetic))
}

/// Từ ngay trước `start` là `sinh`, và nó không phải phần sau của một cụm khác.
///
/// Chỉ nhận khi `sinh` **kề** ngày: giữa chúng chỉ được có khoảng trắng và dấu
/// ngăn nhẹ. `học sinh`, `nơi sinh`, `phát sinh`, `sinh viên`, `sinh hoạt` bị
/// loại bằng cách xét từ đứng trước `sinh`.
fn sinh_abuts(doc: &Doc<'_>, start: usize) -> bool {
    let left = doc.text[..start].trim_end_matches([' ', '\t', ',', ':', '-']);
    let mut words = left
        .rsplit([' ', '\t', ',', ':', '(', '\n'])
        .filter(|w| !w.is_empty());
    let Some(last) = words.next() else {
        return false;
    };
    if !last.eq_ignore_ascii_case("sinh") {
        return false;
    }
    // `nơi sinh` chỉ địa điểm, `học sinh`/`sinh viên` chỉ người, `phát sinh` chỉ
    // chi phí: ngày đứng sau chúng không phải ngày sinh.
    !matches!(
        words.next().map(str::to_lowercase).as_deref(),
        Some("hoc" | "học" | "noi" | "nơi" | "phat" | "phát" | "tuyen" | "tuyển")
    )
}

#[cfg(test)]
mod date_tests {
    use super::*;

    /// Bản đọc tay phải trả lời y như biểu thức, trên mọi cách ghép các mảnh dưới đây.
    #[test]
    fn reading_a_date_by_hand_agrees_with_the_pattern() {
        let by_pattern = |win: &str| {
            let c = DMY.captures(win)?;
            let g = |i: usize| c[i].parse::<u32>().ok();
            (c[2] == c[4]).then_some((g(1)?, g(3)?, g(5)?, c.get(5)?.end()))
        };
        let marks = ["/", " / ", "-", ".", "–", " –", "‐", "  /", "", "/ ", ","];
        let ends = [
            "", " ", "/", "-", ".", "/ ", "-x", "/1", "--", ".5", "a", "–", "1", " nữ", "٣", "½",
            "/٣", "ế", "٣5", "٣٣",
        ];
        for day in ["1", "15", "031", "x", "٣", ""] {
            for month in ["3", "12", "123", ""] {
                for year in ["85", "1985", "198", "19855", "5", ""] {
                    for a in marks {
                        for b in marks {
                            for end in ends {
                                let win = format!("{day}{a}{month}{b}{year}{end}");
                                assert_eq!(day_month_year(&win), by_pattern(&win), "{win:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}
