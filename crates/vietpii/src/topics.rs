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
        if !is_number(i) {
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
        .is_ok_and(|y| 2000 + y <= crate::validate::current_year())
        && ["sinh nam ", "nam sinh ", "nam sinh: ", " sn ", " sinh "]
            .iter()
            .any(|l| left.ends_with(l))
}
