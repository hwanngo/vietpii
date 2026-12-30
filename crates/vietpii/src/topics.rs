//! Số và ngày sinh mà nhãn đứng xa, có khi ở câu trước: `cái mã thuế em bảo chị tra ấy, đây:
//! 8126640398`, `bằng A1 của em đây, 301205839164`.
//!
//! Người ta nói tên thứ giấy tờ một lần rồi mới đọc số, nên ở đây xét **chủ đề** của đoạn văn
//! quanh số. Chủ đề là bằng chứng yếu, nên cần đủ: đúng độ dài của loại giấy ấy, chưa có luật
//! nào nhận, chữ sát trước không gọi nó là một mã khác, và không chủ đề nào khác ở gần hơn.
//! Riêng mã số thuế còn phải có dấu hiệu là của một người, như trong [`crate::named_codes`].

use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::nfc_lower;
use crate::recognizers::{DigitRun, Doc, Word, floor_boundary};

const SCORE: f32 = 0.42;
/// Tầm tìm chủ đề, theo byte.
const BEFORE: usize = 160;
const AFTER: usize = 60;

const TAX: &[&str] = &[
    "thue", "mst", "tncn", "etax", "giam tru", "taxpayer", "08/ck",
];
const INSURANCE: &[&str] = &[
    "so so",
    "bhxh",
    "so bao hiem",
    "bao hiem xa hoi",
    "vssid",
    "so huu",
    "chot so",
    "dong bao hiem",
    "bia so",
    "thai san",
    "bao tang",
];
const DRIVING: &[&str] = &[
    "bang lai",
    "gplx",
    "giay phep",
    "giay phep lai xe",
    "csgt",
    "sat hach",
    "doi bang",
    "bang a1",
    "bang b1",
    "bang b2",
    "bang c",
    "so bang",
    "giu bang",
    "lai xe",
];
const BANKING: &[&str] = &[
    "stk",
    "tai khoan",
    "so tk",
    "sao ke",
    "chuyen tien",
    "chuyen khoan",
    "gui tien",
    "gui lon tien",
    "chuyen vo",
    "app ngan hang",
];
/// Cụm từ đứng sát trước số và gọi nó là một thứ khác.
const OTHER_CODES: &[&str] = &[
    "ma lo",
    "lo hang",
    "tai lieu",
    "link",
    "don",
    "van don",
    "hop dong",
    "hd",
    "hoa don",
    "giao dich",
    "gd",
    "hotline",
    "tong dai",
    "sdt",
    "dt",
    "dien thoai",
    "goi",
    "alo",
    "zalo",
    "tham chieu",
    "ref",
    "ticket",
    "yeu cau",
    "so may",
    "serial",
    "seri",
    "phieu",
    "sku",
    "imei",
    "quyet dinh",
    "san pham",
    "ma hang",
    "otp",
    "msv",
    "mssv",
    "msnv",
    "sbd",
    "bien lai",
    "phone",
    "tel",
    "ma vach",
    "vin",
    "so khung",
    "order",
    "cccd",
    "cmnd",
    "chung minh",
    "can cuoc",
    "ho chieu",
    "ma ve",
    "pnr",
    "to khai",
    "ma khach",
    "khach hang",
    "ma kh",
    "cong van",
    "ho so",
    "sinh vien",
    "nhan vien",
];
const COMPANIES: &[&str] = &[
    "cong ty",
    "cty",
    "tnhh",
    "doanh nghiep",
    "chi nhanh",
    "nha cung cap",
    "ben ban",
    "ben mua",
    "ho kinh doanh",
    "hkd",
    "don vi",
    "cua hang",
    "giam doc",
    "co phan",
    "hoa don",
];
const OWNERS: &[&str] = &[
    "em", "toi", "minh", "anh", "chi", "co", "chu", "bac", "di", "vo", "chong", "con", "nguoi",
    "tncn", "status", "me", "bo",
];

pub(crate) fn add(
    doc: &Doc<'_>,
    runs: &[DigitRun<'_>],
    found: &mut Vec<Finding>,
    threshold: impl Fn(Entity) -> Option<f32>,
) {
    let wanted = |e: Entity| threshold(e).is_some_and(|bar| bar <= SCORE);
    let mut new = Vec::new();
    for run in runs {
        if matches!(run.digits.len(), 9..=16)
            && free(found, run.start, run.end)
            && let Some(entity) = by_topic(doc, run)
            && wanted(entity)
        {
            new.push(
                finding(doc, entity, run.start, run.end)
                    .note("nhãn đứng xa: cả đoạn đang nói về loại giấy tờ này"),
            );
        }
    }
    if wanted(Entity::BankAccount) {
        last_single_digit(doc, found);
        for (at, _) in doc.text.match_indices("711A") {
            let end = at + 12;
            if doc
                .text
                .as_bytes()
                .get(at + 4..end)
                .is_some_and(|d| d.iter().all(u8::is_ascii_digit))
                && !doc.text[..at].ends_with(|c: char| c.is_alphanumeric())
                && !doc.text[end..].starts_with(|c: char| c.is_alphanumeric())
                && free(found, at, end)
            {
                new.push(
                    finding(doc, Entity::BankAccount, at, end)
                        .note("dạng số tài khoản cũ của VietinBank"),
                );
            }
        }
    }
    if wanted(Entity::DateOfBirth) {
        new.extend(
            spoken_dates(doc)
                .into_iter()
                .filter(|&(a, b)| free(found, a, b))
                .map(|(a, b)| {
                    finding(doc, Entity::DateOfBirth, a, b).note("ngày sinh đọc bằng chữ")
                }),
        );
        births_by_topic(doc, runs, found, &mut new);
        for (a, b) in years_of_a_family(doc, runs, found) {
            if !new.iter().any(|f: &Finding| f.start < b && a < f.end) {
                new.push(
                    finding(doc, Entity::DateOfBirth, a, b)
                        .note("năm sinh của từng người trong nhà"),
                );
            }
        }
        new.extend(
            doc.words
                .iter()
                .filter(|w| w.has_digit && a_year_in_k(doc, w) && free(found, w.start, w.end))
                .map(|w| finding(doc, Entity::DateOfBirth, w.start, w.end).note("năm viết `2k`")),
        );
    }
    if !new.is_empty() {
        found.append(&mut new);
        found.sort_by_key(|f| (f.start, f.end));
    }
}

fn finding(doc: &Doc<'_>, entity: Entity, start: usize, end: usize) -> Finding {
    Finding::new(entity, start..end, SCORE, &doc.text[start..end], "topic")
}

fn free(found: &[Finding], start: usize, end: usize) -> bool {
    found
        .get(found.partition_point(|f| f.end <= start))
        .is_none_or(|f| f.start >= end)
}

fn words(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

fn by_topic(doc: &Doc<'_>, run: &DigitRun<'_>) -> Option<Entity> {
    let n = run.digits.len();
    let spaced = run.raw.len() > n;
    if !(9..=16).contains(&n)
        || !run.raw.bytes().all(|b| b.is_ascii_digit() || b == b' ')
        || run
            .left
            .is_some_and(|c| c.is_alphanumeric() || "+-/._#,;|\t\n".contains(c))
        || run
            .right
            .is_some_and(|c| c.is_alphanumeric() || "-/_".contains(c))
        || !matches!(n, 10 | 12) && !spaced
    {
        return None;
    }
    let from = floor_boundary(doc.text, run.start.saturating_sub(BEFORE));
    // Đoạn trước cách một dòng trống là chuyện khác.
    let from = doc.text[from..run.start]
        .rfind("\n\n")
        .map_or(from, |i| from + i + 2);
    let to = floor_boundary(doc.text, doc.text.len().min(run.end + AFTER));
    let to = doc.text[run.end..to]
        .find("\n\n")
        .map_or(to, |i| run.end + i);
    let (left, right) = (doc.folded(from..run.start), doc.folded(run.end..to));
    let money = right.trim_start_matches(' ');
    if ["d ", "dong", "vnd", "trieu", "usd", "k "]
        .iter()
        .any(|u| money.starts_with(u))
    {
        return None;
    }
    let near = &left[floor_boundary(left, left.len().saturating_sub(24))..];
    // Chủ đề gần nhất về phía trước, không có thì mới nhìn ra sau.
    let topics = [
        (Entity::PersonalTaxId, TAX),
        (Entity::SocialInsurance, INSURANCE),
        (Entity::DriverLicense, DRIVING),
        (Entity::BankAccount, BANKING),
    ];
    let whole = |text: &str, at: usize, t: &str| {
        !text[..at].ends_with(|c: char| c.is_alphanumeric())
            && !text[at + t.len()..].starts_with(|c: char| c.is_alphanumeric())
    };
    // `bhxh_muc_dong: 1200000000` là tên trường, và nhãn sát số là việc của các luật khác: một
    // `MST 8…` trơn đã được cân nhắc rồi.
    let label = near.trim_end_matches(|c: char| !c.is_alphanumeric());
    if near.contains('_') || ["mst", "ma so thue"].iter().any(|l| label.ends_with(l)) {
        return None;
    }
    if OTHER_CODES
        .iter()
        .any(|t| near.rmatch_indices(t).any(|(i, _)| whole(near, i, t)))
    {
        return None;
    }
    let before = topics
        .iter()
        .flat_map(|(e, list)| {
            list.iter()
                .filter_map(|t| left.rmatch_indices(t).find(|&(i, _)| whole(left, i, t)))
                .map(|(i, _)| (*e, i))
        })
        .max_by_key(|&(_, i)| i);
    let after = || {
        topics
            .iter()
            .flat_map(|(e, list)| {
                list.iter()
                    .filter_map(|t| right.match_indices(t).find(|&(i, _)| whole(right, i, t)))
                    .map(|(i, _)| (*e, i))
            })
            .min_by_key(|&(_, i)| i)
    };
    let (entity, _) = before.or_else(after)?;
    let fits = match entity {
        Entity::PersonalTaxId => {
            n == 10
                && run.digits.starts_with('8')
                && !COMPANIES
                    .iter()
                    .any(|c| left.contains(c) || right.contains(c))
                && words(left).chain(words(right)).any(|w| OWNERS.contains(&w))
        }
        Entity::SocialInsurance => n == 10,
        Entity::DriverLicense => n == 12,
        _ => {
            spaced
                && run.groups.len() >= 3
                && run.groups[0] >= 3
                && !run.looks_like_grouped_amount()
        }
    };
    fits.then_some(entity)
}

/// `0021 0003 8475 6`: chữ số lẻ cuối cùng cũng thuộc về số tài khoản.
fn last_single_digit(doc: &Doc<'_>, found: &mut [Finding]) {
    for i in 0..found.len() {
        let f = &found[i];
        let rest = &doc.text.as_bytes()[f.end..];
        if f.entity == Entity::BankAccount
            && f.text.len() == 14
            && f.text.split(' ').all(|g| g.len() == 4)
            && matches!(rest, [b' ', d, ..] if d.is_ascii_digit())
            && !doc.text[f.end + 2..].starts_with(|c: char| c.is_alphanumeric())
            && !matches!(rest, [_, _, b' ' | b'/' | b'.' | b',', d, ..] if d.is_ascii_digit())
        {
            let (start, end) = (f.start, f.end + 2);
            if found.get(i + 1).is_none_or(|n| n.start >= end) {
                found[i].end = end;
                found[i].text = doc.text[start..end].into();
            }
        }
    }
}

/// `sinh ngày hai mươi ba tháng bảy năm một nghìn chín trăm tám mươi tư`, và câu trả lời đọc
/// bằng miệng sau một câu hỏi: `Năm sinh? – Một chín sáu lăm`.
fn spoken_dates(doc: &Doc<'_>) -> Vec<(usize, usize)> {
    const NUMBERS: &[&str] = &[
        "một", "hai", "ba", "bốn", "tư", "năm", "lăm", "nhăm", "sáu", "bảy", "bẩy", "tám", "chín",
        "mười", "mươi", "mốt", "trăm", "nghìn", "ngàn", "linh", "lẻ", "không", "mùng", "mồng",
        "tháng", "ngày",
    ];
    const ASKS: &[&str] = &["sinh ngày", "ngày sinh", "sinh năm", "năm sinh"];
    let mut out = Vec::new();
    // Hiếm, nên hỏi một câu rẻ cho cả văn bản trước.
    if !doc.words.iter().any(|w| w.folded == "sinh") {
        return out;
    }
    /// Dạng không dấu của [`NUMBERS`], để loại nhanh mà không phải hạ chữ thường.
    const PLAIN: &[&str] = &[
        "mot", "hai", "ba", "bon", "tu", "nam", "lam", "nham", "sau", "bay", "tam", "chin", "muoi",
        "tram", "nghin", "ngan", "linh", "le", "khong", "mung", "mong", "thang", "ngay",
    ];
    let is_number = |i: usize| {
        let w = &doc.words[i];
        !w.has_digit && PLAIN.contains(&w.folded) && NUMBERS.contains(&nfc_lower(w.raw).as_str())
    };
    let mut i = 0;
    while i < doc.words.len() {
        // Một chữ số lẻ loi thì chưa thành ngày nào.
        if !doc
            .words
            .get(i + 1)
            .is_some_and(|w| PLAIN.contains(&w.folded))
            || !is_number(i)
        {
            i += 1;
            continue;
        }
        let mut to = i + 1;
        while to < doc.words.len()
            && &doc.text[doc.words[to - 1].end..doc.words[to].start] == " "
            && is_number(to)
        {
            to += 1;
        }
        let mut from = i;
        while from < to && matches!(doc.words[from].folded, "ngay" | "thang" | "nam") {
            from += 1;
        }
        i = to;
        // `em sinh năm chín mươi tám`.
        if matches!(to - from, 2 | 3)
            && doc.words[from + 1].folded == "muoi"
            && doc
                .folded(
                    floor_boundary(doc.text, doc.words[from].start.saturating_sub(12))
                        ..doc.words[from].start,
                )
                .ends_with("sinh nam ")
        {
            out.push((doc.words[from].start, doc.words[to - 1].end));
            continue;
        }
        // Đủ ngày tháng năm, hoặc một năm đọc bốn chữ như `một chín sáu lăm`.
        if to - from < 4 {
            continue;
        }
        let (start, end) = (doc.words[from].start, doc.words[to - 1].end);
        let lo = floor_boundary(doc.text, start.saturating_sub(90));
        let left = nfc_lower(&doc.text[lo..start]);
        if ASKS
            .iter()
            .filter_map(|a| left.rfind(a).map(|at| left.split_at(at)))
            // `học sinh năm hai`.
            .filter(|(before, _)| !before.ends_with("học "))
            .map(|(_, rest)| rest)
            .any(|rest| !rest.bytes().any(|b| b.is_ascii_digit()))
        {
            out.push((start, end));
        }
    }
    out
}

/// `bé sinh năm 2k18`, `sn 2k3`.
fn a_year_in_k(doc: &Doc<'_>, w: &Word<'_>) -> bool {
    let Some(years) = w
        .folded
        .strip_prefix("2k")
        .filter(|y| matches!(y.len(), 1 | 2))
    else {
        return false;
    };
    let left = doc.folded(floor_boundary(doc.text, w.start.saturating_sub(16))..w.start);
    years
        .parse::<u32>()
        .is_ok_and(|y| crate::validate::is_past_or_present(2000 + y))
        && ["sinh nam ", "nam sinh ", "nam sinh: ", " sn ", " sinh "]
            .iter()
            .any(|l| left.ends_with(l))
}

/// Đoạn văn đang nói về ngày sinh.
const BIRTHS: &[&str] = &[
    "khai sinh",
    "chung sinh",
    "ngay sinh",
    "nam sinh",
    "sinh ngay",
    "sinh doi",
    "sinh nhat",
];

/// `khai sinh … đúng là 06/09/2010 mà giấy ghi 09/06/2010`: chủ đề ở câu trước, còn ngày đứng sau
/// một chữ dẫn giá trị hoặc sát một tên gọi. Cùng những cách viết hiếm khác của ngày sinh.
fn births_by_topic(
    doc: &Doc<'_>,
    runs: &[DigitRun<'_>],
    found: &[Finding],
    new: &mut Vec<Finding>,
) {
    /// Chữ dẫn một giá trị.
    const VALUES: &[&str] = &[
        "ghi", "la", "thanh", "sang", "nham", "khai", "nhap", "dung", "phai",
    ];
    /// Ngày của một việc khác.
    const EVENTS: &[&str] = &[
        "cap", "ky", "nop", "hen", "han", "het", "kham", "lap", "giao", "nhan", "hop", "mat",
        "cuoi", "vien", "hoc", "hon", "tiem", "tu", "truoc", "sau", "hieu", "lam", "dang", "to",
    ];
    /// Người trong nhà, đứng trước ngày của chính họ.
    const KIN: &[&str] = &[
        "con", "be", "chau", "vo", "chong", "me", "bo", "cha", "ba", "ong", "anh", "chi", "em",
        "nhi", "gai", "trai", "ban", "nguoi", "dua", "minh",
    ];
    /// Người đứng trước `sinh 77`.
    const WHO: &[&str] = &[
        "ban", "anh", "chi", "em", "toi", "minh", "co", "chu", "bac", "chau", "vo", "chong", "me",
        "bo",
    ];
    // Phần lớn con số đứng xa mọi chữ dưới đây, nên hỏi vị trí của chúng trước.
    let cues: Vec<usize> = doc
        .words
        .iter()
        .filter(|w| {
            matches!(w.folded.len(), 2..=4)
                && matches!(
                    w.folded,
                    "sinh" | "doi" | "tuoi" | "de" | "sn" | "be" | "chau"
                )
        })
        .map(|w| w.start)
        .collect();
    if cues.is_empty() {
        return;
    }
    for run in runs {
        let n = run.digits.len();
        if run
            .left
            .is_some_and(|c| !matches!(c, ' ' | '(' | '\n' | ':'))
            || !(matches!(run.groups[0], 1 | 2) || matches!(n, 4 | 6) && run.raw.len() == n)
        {
            continue;
        }
        if cues
            .get(cues.partition_point(|&c| c + 220 < run.start))
            .is_none_or(|&c| c > run.end + 80)
        {
            continue;
        }
        let rest = &doc.text[run.start..];
        let from = floor_boundary(doc.text, run.start.saturating_sub(220));
        let left = doc.folded(from..run.start);
        let mut before = words(left).rev();
        let (last, second) = (before.next().unwrap_or(""), before.next().unwrap_or(""));
        let mut push = |len: usize, note: &'static str| {
            let end = run.start + len;
            if free(found, run.start, end) {
                new.push(finding(doc, Entity::DateOfBirth, run.start, end).note(note));
            }
        };
        // `ban sinh 77, lay chong …`.
        if n == 2 && run.raw.len() == 2 {
            if last == "sinh"
                && left.ends_with("sinh ")
                && WHO.contains(&second)
                && run.digits.as_str() >= "40"
                && !matches!(rest.as_bytes().get(2..4), Some([b'/' | b'-' | b'.' | b',', d]) if d.is_ascii_digit())
                && rest[2..]
                    .chars()
                    .next()
                    .is_none_or(|c| matches!(c, ',' | '.' | ';' | ')' | '\n'))
            {
                push(2, "`sinh` và hai chữ số cuối của năm");
                continue;
            }
            if let Some(len) = lunar_date(rest)
                && ["ra doi", "chao doi", "sinh "].iter().any(|t| {
                    left[floor_boundary(left, left.len().saturating_sub(24))..].contains(t)
                })
            {
                push(len, "ngày sinh âm lịch");
                continue;
            }
        }
        let sentence = left.rsplit(['\n', '?', '!']).next().unwrap_or(left);
        let kin = words(sentence).rev().take(3).any(|w| KIN.contains(&w));
        let ends = |at: usize| {
            rest[at..]
                .chars()
                .next()
                .is_none_or(|c| matches!(c, ',' | '.' | ';' | ')' | '\n' | '\r'))
        };
        // `Em sinh tháng 3 năm 1998`, `bé sinh 5/2015`.
        let lead = words(sentence).rev().find(|w| {
            !matches!(
                *w,
                "thang" | "hoi" | "khoang" | "vao" | "ngay" | "mong" | "mung"
            )
        });
        let born = lead == Some("sinh")
            && ![
                "hoc sinh",
                "phat sinh",
                "ve sinh",
                "tuyen sinh",
                "thi sinh",
                "ho sinh",
                "sinh sinh",
            ]
            .iter()
            .any(|t| sentence.trim_end_matches(" thang ").trim_end().ends_with(t));
        if born && let Some(len) = month_and_year(rest).or_else(|| short_worded_date(rest)) {
            push(len, "tháng và năm sinh");
            continue;
        }
        // `Em sn 97 ạ`: `SN 97 Lê Lợi` là số nhà.
        if n == 2
            && run.raw.len() == 2
            && last == "sn"
            && WHO.contains(&second)
            && run.digits.as_str() >= "40"
            && rest[2..]
                .strip_prefix(' ')
                .map_or(ends(2), |r| r.starts_with(char::is_lowercase))
        {
            push(2, "`sn` và hai chữ số cuối của năm");
            continue;
        }
        // `Em tuổi Sửu 97`, `em đời 95`: `xe đời 95` là đời xe.
        if n == 2
            && run.raw.len() == 2
            && run.digits.as_str() >= "40"
            && ends(2)
            && (last == "doi" && WHO.contains(&second)
                || second == "tuoi" && ZODIAC.contains(&last))
        {
            push(2, "hai chữ số cuối của năm sinh");
            continue;
        }
        // `Mai 04/3 là sinh nhật vợ em`, `sinh nhật chị Hoa là 20/10`: chỉ có ngày và tháng.
        if let Some(len) = day_and_month(rest) {
            let after = floor_boundary(doc.text, doc.text.len().min(run.start + len + 40));
            let after = doc.folded(run.start + len..after);
            let told = sentence.rfind("sinh nhat").map(|i| &sentence[i + 9..]);
            let mine = |t: &str| {
                words(t).any(|w| WHO.contains(&w) || KIN.contains(&w) || w == "sep")
                    && !words(t).any(|w| matches!(w, "shop" | "quan" | "cong" | "cua" | "hang"))
            };
            if after
                .trim_start()
                .strip_prefix("la sinh nhat")
                .is_some_and(mine)
                || told.is_some_and(|t| {
                    words(t).count() <= 5
                        && !t.contains(|c: char| c.is_ascii_digit() || c == ',')
                        && !words(t).any(|w| EVENTS.contains(&w))
                        && mine(
                            &sentence
                                [floor_boundary(sentence, sentence.len().saturating_sub(40))..],
                        )
                })
            {
                push(len, "ngày và tháng của một sinh nhật");
                continue;
            }
        }
        // `mật khẩu là ngày sinh của em 120390`.
        if n == 6
            && run.raw.len() == 6
            && !run.right.is_some_and(char::is_alphanumeric)
            && sentence[floor_boundary(sentence, sentence.len().saturating_sub(24))..]
                .contains("ngay sinh")
            && crate::recognizers::plain_date(&format!(
                "{}/{}/{}",
                &run.digits[..2],
                &run.digits[2..4],
                &run.digits[4..]
            ))
            .is_some()
        {
            push(6, "ngày sinh viết liền sáu số");
            continue;
        }
        // `Anh Tuấn (sinh 1987) và chị Hằng (1990)`, `cháu đầu sinh 2012, cháu thứ hai 2015`: cùng
        // câu đã có ngày sinh của một người khác, viết cùng dạng.
        if (n == 4 && run.raw.len() == 4 || n > 4) && ends(run.raw.len()) && kin {
            let earlier = found[..found.partition_point(|f| f.start < run.start)]
                .iter()
                .rev()
                .take_while(|f| f.end + 60 > run.start)
                .find(|f| f.entity == Entity::DateOfBirth);
            let year: Option<u32> = run.digits.parse().ok();
            if n == 4
                && earlier.is_some_and(|f| {
                    f.end - f.start == 4 && !doc.text[f.end..run.start].contains('\n')
                })
                && year.is_some_and(|y| crate::validate::is_past_or_present(y + 2))
                && year.and_then(crate::validate::check_birth_year).is_some()
                && !words(sentence).rev().take(3).any(|w| EVENTS.contains(&w))
            {
                push(4, "cùng câu với năm sinh của người khác");
                continue;
            }
        }
        // `khai sinh ghi 1999 mà CCCD ghi 1998`, `sai năm sinh, 1989 chứ không phải 1998`.
        if n == 4
            && run.raw.len() == 4
            && matches!(last, "ghi" | "la" | "phai" | "thanh")
            && BIRTHS.iter().any(|t| sentence.contains(t))
            && !words(sentence).rev().take(4).any(|w| EVENTS.contains(&w))
            && is_a_birth_year(&run.digits)
            && !run
                .right
                .is_some_and(|c| c.is_alphanumeric() || matches!(c, '/' | '-'))
        {
            push(4, "năm ghi trên giấy tờ, trong câu nói về năm sinh");
            continue;
        }
        // `Bé Bông 03/02/2019, cân nặng 3,2kg`.
        let small = matches!(second, "be" | "chau")
            && doc.words[..doc.words.partition_point(|w| w.start < run.start)]
                .last()
                .is_some_and(|w| w.name_shaped() && run.start - w.end <= 2);
        let Some((len, year)) = crate::recognizers::plain_date(rest) else {
            continue;
        };
        let passage = left.rsplit("\n\n").next().unwrap_or(left);
        // `Đã sinh con lúc 22 giờ 40 phút, ngày 16 tháng 6 năm 2024`.
        let near = &passage[floor_boundary(passage, passage.len().saturating_sub(48))..];
        let told = ["sinh con luc", "sinh ra", "nguoi me sinh"]
            .iter()
            .any(|t| near.contains(t))
            || near.contains(" de ")
                && kin_and_delivery(
                    &doc.text[floor_boundary(doc.text, run.start.saturating_sub(48))..run.start],
                );
        if told && !near.contains('/') && !words(near).rev().take(2).any(|w| EVENTS.contains(&w)) {
            push(len, "ngày sinh của đứa trẻ vừa nói tới");
            continue;
        }
        let after = floor_boundary(doc.text, doc.text.len().min(run.start + len + 60));
        let after = doc.folded(run.start + len..after);
        let after = after.split('\n').next().unwrap_or(after);
        // `xem tuổi: chồng 12/3/1990, vợ 5/6/1992`, `con lớn 12/3/2012 … khai sinh ở Huế`.
        let visit = [
            "kham",
            "tiem",
            "hen",
            "luc",
            "nhap vien",
            "tai kham",
            "co lich",
        ]
        .iter()
        .any(|t| after.contains(t));
        if small && !visit && ends(len)
            || kin
                && year < crate::validate::current_year()
                && !words(sentence).rev().take(4).any(|w| EVENTS.contains(&w))
                && [sentence, after].iter().any(|t| {
                    t.contains("khai sinh") || t.contains("tuoi") || t.contains("ngay sinh")
                })
        {
            push(
                len,
                "đứng sau người được nói tới, trong câu về tuổi hay khai sinh",
            );
            continue;
        }
        if year + 5 > crate::validate::current_year()
            || !BIRTHS
                .iter()
                .any(|t| passage.contains(t) || after.contains(t))
            || words(passage).rev().take(4).any(|w| EVENTS.contains(&w))
                // `đổi từ 03/02/1999 thành 02/03/1999 trên khai sinh`.
                && !(last == "tu" && ["thanh ", "sang "].iter().any(|t| after.trim_start().starts_with(t)))
        {
            continue;
        }
        let called = doc.words[..doc.words.partition_point(|w| w.start < run.start)]
            .last()
            .filter(|w| w.end + 1 == run.start)
            .is_some_and(|w| w.name_shaped() && crate::data::is_given_name(w.folded));
        if (VALUES.contains(&last) || last == "tu") && left.ends_with(' ')
            || (last, second) == ("ngay", "cung")
            || called
        {
            push(len, "cả đoạn đang nói về ngày sinh");
        }
    }
}

const ZODIAC: &[&str] = &[
    "ty", "suu", "dan", "mao", "meo", "thin", "ngo", "mui", "than", "dau", "tuat", "hoi",
];

fn is_a_birth_year(digits: &str) -> bool {
    digits.parse::<u32>().is_ok_and(|y| {
        y < crate::validate::current_year() && crate::validate::check_birth_year(y).is_some()
    })
}

/// `Bố: 1960. Mẹ: 1963.`, `đứa lớn 2012, đứa nhỏ 2015`: từ hai năm trở lên trên cùng một dòng, năm
/// nào cũng đứng sát sau một người trong nhà.
fn years_of_a_family(
    doc: &Doc<'_>,
    runs: &[DigitRun<'_>],
    found: &[Finding],
) -> Vec<(usize, usize)> {
    const PEOPLE: &[&str] = &[
        "bố",
        "mẹ",
        "ba",
        "má",
        "cha",
        "vợ",
        "chồng",
        "con",
        "đứa",
        "cháu",
        "bé",
        "mình",
        "em",
        "anh",
        "chị",
        "bạn gái",
        "bạn trai",
        "ông",
        "bà",
    ];
    /// `đứa lớn`, `cháu thứ hai`, `bố em`.
    const TAILS: &[&str] = &[
        " lớn",
        " nhỏ",
        " đầu",
        " út",
        " thứ hai",
        " thứ ba",
        " em",
        " mình",
        " tôi",
        " cả",
        " sau",
    ];
    let mut out = Vec::new();
    let mut last: Option<(usize, usize)> = None;
    for run in runs.iter().filter(|r| {
        r.raw.len() == 4
            && r.digits.len() == 4
            && matches!(r.left, Some(' ' | '('))
            && is_a_birth_year(&r.digits)
    }) {
        // Chữ sát trước năm, hỏi bằng dạng bỏ dấu cho rẻ.
        let near = doc.words[..doc.words.partition_point(|w| w.start < run.start)].last();
        if !near.is_some_and(|w| run.start - w.end <= 3 && !w.has_digit && w.folded.len() <= 5) {
            continue;
        }
        let rest = &doc.text[run.end..];
        let stops = rest
            .trim_start_matches(' ')
            .chars()
            .next()
            .is_none_or(|c| matches!(c, ',' | '.' | ';' | ')' | '\n' | '\r'))
            || [" đứa ", " còn ", " và ", " mẹ ", " vợ "]
                .iter()
                .any(|t| rest.starts_with(t));
        let lo = floor_boundary(doc.text, run.start.saturating_sub(28));
        let left = nfc_lower(&doc.text[lo..run.start]);
        let left = left
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches([' ', ':', '(']);
        let left = TAILS
            .iter()
            .find_map(|t| left.strip_suffix(t))
            .unwrap_or(left);
        let person = PEOPLE.iter().any(|p| {
            left.strip_suffix(p)
                .is_some_and(|b| !b.ends_with(char::is_alphanumeric))
        }) && !["cho ", "của ", "trả "].iter().any(|t| left.contains(t));
        if !person || !stops {
            continue;
        }
        if let Some((a, b)) = last
            && run.start - b < 60
            && !doc.text[b..run.start].contains('\n')
        {
            out.extend([(a, b), (run.start, run.end)]);
        }
        last = Some((run.start, run.end));
    }
    out.dedup();
    out.retain(|&(a, b)| free(found, a, b));
    out
}

/// `20/10` ở đầu `text`, không phải phần đầu của một ngày đủ ba thành phần.
fn day_and_month(text: &str) -> Option<usize> {
    let day = text.bytes().take(3).take_while(u8::is_ascii_digit).count();
    let rest = text[day..].strip_prefix(['/', '-'])?;
    let month = rest.bytes().take(3).take_while(u8::is_ascii_digit).count();
    let after = &rest[month..];
    (matches!((day, month), (1 | 2, 1 | 2))
        && (1..=31).contains(&text[..day].parse::<u32>().ok()?)
        && (1..=12).contains(&rest[..month].parse::<u32>().ok()?)
        && !after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '/' | '-'))
        && !after
            .strip_prefix(['.', ','])
            .is_some_and(|a| a.starts_with(|c: char| c.is_ascii_digit())))
    .then_some(day + 1 + month)
}

/// `3 tháng 2 năm 99`, `03-Feb-99`: hai chữ số cuối của năm, sau chữ `sinh`.
fn short_worded_date(text: &str) -> Option<usize> {
    let mut at = 0;
    let mut number = |most: usize, from: usize| {
        let len = text[from..]
            .bytes()
            .take(most + 1)
            .take_while(u8::is_ascii_digit)
            .count();
        (1..=most).contains(&len).then(|| {
            at = from + len;
            (text[from..at].parse::<u32>().unwrap_or(0), at)
        })
    };
    let (day, end) = number(2, 0)?;
    let from = [" tháng ", " thang "]
        .iter()
        .find(|t| text[end..].starts_with(**t))
        .map(|t| end + t.len())?;
    let (month, end) = number(2, from)?;
    let from = [" năm ", " nam "]
        .iter()
        .find(|t| text[end..].starts_with(**t))
        .map(|t| end + t.len())?;
    let (year, end) = number(2, from)?;
    ((1..=31).contains(&day)
        && (1..=12).contains(&month)
        && (year >= 40 || year <= crate::validate::current_year() % 100)
        && end - from == 2)
        .then_some(end)
}

/// `28 tháng Chạp năm 2021`: độ dài của ngày âm lịch ở đầu `text`.
fn lunar_date(text: &str) -> Option<usize> {
    let mut parts = text.split(' ');
    let first = parts.next()?;
    let day: u32 = first.parse().ok()?;
    let (month, name) = (parts.next()?, parts.next()?);
    let (word, year) = (parts.next()?, parts.next()?);
    let digits = year.bytes().take_while(u8::is_ascii_digit).count();
    ((1..=30).contains(&day)
        && crate::normalize::fold(month) == "thang"
        && matches!(crate::normalize::fold(name).as_str(), "gieng" | "chap")
        && crate::normalize::fold(word) == "nam"
        && digits == 4)
        .then(|| first.len() + 4 + month.len() + name.len() + word.len() + digits)
}

/// `5/2015`, `3 năm 1998` ở đầu `text`.
fn month_and_year(text: &str) -> Option<usize> {
    let digits = text.bytes().take(3).take_while(u8::is_ascii_digit).count();
    let month: u32 = text.get(..digits)?.parse().ok()?;
    let rest = &text[digits..];
    let gap = ["/", "-", " năm ", " nam "]
        .iter()
        .find(|g| rest.starts_with(**g))?;
    let year = rest.get(gap.len()..gap.len() + 4)?;
    let after = &rest[gap.len() + 4..];
    (digits <= 2
        && (1..=12).contains(&month)
        && year.bytes().all(|b| b.is_ascii_digit())
        && !after.starts_with(|c: char| c.is_alphanumeric() || c == '/')
        && year
            .parse()
            .ok()
            .and_then(crate::validate::check_birth_year)
            .is_some())
    .then_some(digits + gap.len() + 4)
}

/// `Chị đẻ bé ngày …`, `mẹ nó đẻ nó hôm …`. Bỏ dấu thì `đẻ` trùng `để`, `đề`.
fn kin_and_delivery(left: &str) -> bool {
    let left = nfc_lower(left);
    let line = left.rsplit(['\n', '.']).next().unwrap_or(&left);
    line.contains(" đẻ ")
        && line
            .split(' ')
            .any(|w| matches!(w, "bé" | "nó" | "con" | "cháu" | "em"))
}
