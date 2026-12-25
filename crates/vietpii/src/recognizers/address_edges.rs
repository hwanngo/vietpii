//! Chỉnh hai đầu của một địa chỉ đã nhận ra.
//!
//! Bước nới trong `address.rs` đi từng từ một. Ở đây xét cả một vế: `Tầng 13`,
//! `tòa nhà Hoàng Long`, hay một họ tên đứng trước `Tổ 14`.

use super::{Doc, Word};

/// Từ mở đầu một vế nhỏ hơn số nhà hay tên đường. Vế cần có một giá trị theo sau.
const OPENERS: &[&[&str]] = &[
    &["căn", "hộ"],
    &["căn"],
    &["phòng"],
    &["tầng"],
    &["lầu"],
    &["tòa", "nhà"],
    &["toà", "nhà"],
    &["tòa"],
    &["toà"],
    &["block"],
    &["chung", "cư"],
    &["khu", "dân", "cư"],
    &["lô"],
    &["số", "nhà"],
    &["số"],
    &["kiệt"],
    &["hẻm"],
    &["ngõ"],
    &["ngách"],
    &["đội"],
    &["khu"],
];

/// Cấp nhỏ nhất của một địa chỉ. Trước nó không thể là tên đường không có số nhà.
const SMALLEST: &[&str] = &[
    "số", "tổ", "thôn", "ấp", "xóm", "đội", "làng", "buôn", "bản", "lô", "căn", "phòng", "tầng",
    "khu",
];

/// Chữ của câu văn. Gặp trong một vế thì từ mở đầu ở bên trái không thuộc địa chỉ:
/// `căn nhà tại …`, `số nhà của tôi, …`, `nộp hồ so truc tiep tai …`.
const PROSE: &[&str] = &[
    "tại",
    "ở",
    "của",
    "về",
    "nhà",
    "đất",
    "cước",
    "địa",
    "chỉ",
    "thường",
    "trú",
    "ngụ",
    "tới",
    "nhận",
    "trực",
    "tiếp",
    "dời",
    "hiện",
    "là",
    "từ",
    "cho",
    "có",
];

/// Một vế dài tối đa bao nhiêu từ: `chung cư Vinhomes Central Park`.
const MAX_WORDS: usize = 7;
const MAX_PARTS: usize = 5;

fn reads(w: &Word<'_>, want: &str) -> bool {
    if w.raw.is_ascii() {
        w.folded == crate::normalize::fold(want)
    } else {
        crate::normalize::nfc_lower(w.raw) == want
    }
}

fn gap<'t>(doc: &Doc<'t>, i: usize) -> &'t str {
    &doc.text[doc.words[i].end..doc.words[i + 1].start]
}

/// `12`, `349A`, `159bis`: một số nhà gọn trong một từ.
pub(super) fn is_house_number(w: &Word<'_>) -> bool {
    let digits = w.raw.bytes().take_while(u8::is_ascii_digit).count();
    let tail = &w.folded[digits.min(w.folded.len())..];
    (1..=4).contains(&digits) && (tail.len() <= 1 || matches!(tail, "bis" | "ter"))
}

/// `540kg`, `700k`, `9tr3`, `16h30`: con số đếm một thứ gì đó.
pub(super) fn is_an_amount(w: &Word<'_>) -> bool {
    let digits = w.raw.bytes().take_while(u8::is_ascii_digit).count();
    let unit = w.raw[digits..].trim_end_matches(|c: char| c.is_ascii_digit());
    digits > 0
        && match unit {
            // Một chữ cái viết hoa còn là số nhà: `12K`, `5H`.
            "k" | "h" | "g" | "đ" => true,
            _ => matches!(
                unit.to_lowercase().as_str(),
                "kg" | "tr" | "km" | "cm" | "m2" | "đ" | "vnd" | "vnđ" | "tuổi"
            ),
        }
}

/// Chỗ địa chỉ thật sự bắt đầu, sau khi lấy thêm các vế đứng trước `start`.
pub(super) fn grow_left(doc: &Doc<'_>, start: usize) -> usize {
    let mut at = doc.words.partition_point(|w| w.start < start);
    if doc.words.get(at).is_none_or(|w| w.start != start) {
        return start;
    }
    for _ in 0..MAX_PARTS {
        match part_before(doc, at) {
            Some(earlier) => at = earlier,
            None => break,
        }
    }
    doc.words[at].start
}

/// `số 001 234 567 890 do Hà Nội`: số giấy tờ viết tách nhóm, không phải số nhà.
fn holds_a_long_run(doc: &Doc<'_>, span: std::ops::Range<usize>) -> bool {
    doc.runs[doc.runs.partition_point(|r| r.start < span.start)..]
        .iter()
        .take_while(|r| r.start < span.end)
        .any(|r| r.digits.len() >= 8)
}

fn part_before(doc: &Doc<'_>, at: usize) -> Option<usize> {
    let w = doc.words;
    let last = at.checked_sub(1)?;
    let joined = match gap(doc, last) {
        " " => true,
        ", " | " - " | "," => false,
        _ => return None,
    };
    for i in (at.saturating_sub(MAX_WORDS)..at).rev() {
        // Trong một vế, các từ chỉ cách nhau dấu cách, trừ `10.04` và `18/5`.
        if i < last && !matches!(gap(doc, i), " " | "." | "/" | "-") {
            return None;
        }
        if !joined && (i == last && bare_number_at(doc, i, at) || room_at(doc, i)) {
            return Some(i);
        }
        if let Some(value) = opener_at(doc, i) {
            if !(value < at || joined && value == at) || ends_a_name(doc, i) {
                return None;
            }
            // `tòa nhà cao`: sau từ mở đầu phải là một con số hay một tên riêng, trừ khi
            // cả đoạn gõ chữ thường.
            let crosses = w[value..at].iter().any(|x| {
                x.has_digit && x.folded.len() > 5 && !is_house_number(x)
                    || (x.all_caps || !x.capitalized) && PROSE.iter().any(|p| reads(x, p))
            });
            if crosses
                || holds_a_long_run(doc, w[i].start..w[at].start)
                || i > 0
                    && reads(&w[i], "phòng")
                    && reads(&w[i - 1], "văn")
                    && gap(doc, i - 1) == " "
            {
                return None;
            }
            let first = &w[value];
            let lower = w[at]
                .raw
                .starts_with(|c: char| c.is_lowercase() || c.is_ascii_digit());
            let named = first.has_digit || first.capitalized || first.all_caps;
            if !named && !(lower && at - value <= 3) {
                return None;
            }
            return Some(with_house_number(doc, i));
        }
        // `317B Lê Thánh Tôn - phường 6`.
        if !joined && is_house_number(&w[i]) && (2..=5).contains(&(last - i)) {
            let street = &w[i + 1..at];
            let named = street.iter().all(|x| x.capitalized || x.all_caps);
            let own = i == 0 || !matches!(gap(doc, i - 1), "." | "/" | "-" | ":");
            return (named && own && gap(doc, i) == " " && !after_a_number(doc, i)).then_some(i);
        }
    }
    None
}

/// Vị trí của giá trị, nếu một từ mở đầu đứng ở `i`.
fn opener_at(doc: &Doc<'_>, i: usize) -> Option<usize> {
    OPENERS
        .iter()
        .find(|o| {
            o.iter().enumerate().all(|(k, want)| {
                doc.words.get(i + k).is_some_and(|w| reads(w, want))
                    && (k == 0 || gap(doc, i + k - 1) == " ")
            })
        })
        .map(|o| i + o.len())
}

/// `P.2408, chung cư Times City`: số phòng, không phải số phường.
fn room_at(doc: &Doc<'_>, i: usize) -> bool {
    let number = doc.words.get(i + 1);
    matches!(doc.words[i].raw, "P" | "p")
        && number.is_some_and(|n| n.raw.len() >= 3 && is_house_number(n))
        && matches!(gap(doc, i), "." | ". ")
}

/// `Địa chỉ: 808, đội 6`, `Kon Víp, 195, thôn 5`: số nhà đứng một mình một vế.
fn bare_number_at(doc: &Doc<'_>, i: usize, next: usize) -> bool {
    let w = doc.words;
    is_house_number(&w[i])
        && !super::address::is_a_year(w[i].raw)
        && SMALLEST.iter().any(|s| reads(&w[next], s))
        && i > 0
        && matches!(gap(doc, i - 1), ": " | ", ")
        && !w[i - 1].has_digit
}

/// `26 kiệt 196`, `số 22 kiệt 22`: số nhà đứng trước tên hẻm.
fn with_house_number(doc: &Doc<'_>, i: usize) -> usize {
    let w = doc.words;
    let alley = ["kiệt", "hẻm", "ngõ", "ngách"]
        .iter()
        .any(|a| reads(&w[i], a));
    if alley
        && i > 0
        && is_house_number(&w[i - 1])
        && gap(doc, i - 1) == " "
        && !after_a_number(doc, i - 1)
    {
        return i - 1;
    }
    i
}

/// Con số ở `i` là phần cuối của một số viết thành nhóm.
fn after_a_number(doc: &Doc<'_>, i: usize) -> bool {
    i > 0 && doc.words[i - 1].has_digit && matches!(gap(doc, i - 1), " " | "." | "/" | "-")
}

/// `Nguyen Thanh Phong, 12 Le Loi`: chữ không dấu ở cuối một họ tên.
fn ends_a_name(doc: &Doc<'_>, i: usize) -> bool {
    let w = doc.words;
    w[i].raw.is_ascii()
        && i > 0
        && gap(doc, i - 1) == " "
        && !w[i - 1].has_digit
        && (w[i - 1].capitalized || w[i - 1].all_caps)
        && (w[i].capitalized || w[i].all_caps)
}

/// `Huỳnh Bích Hậu, Tổ 14, …`: bỏ họ tên đứng trước vế nhỏ nhất.
pub(super) fn skip_a_name(doc: &Doc<'_>, start: usize) -> usize {
    let w = doc.words;
    let mut from = w.partition_point(|x| x.start < start);
    // `Thuyền144B Ngõ 32`: địa chỉ bắt đầu giữa một từ.
    if w.get(from).is_none_or(|x| x.start != start) {
        return start;
    }
    // `CMND SO 069781573 DIA CHI XOM NA SANG`: nhãn viết hoa.
    for label in [["địa", "chỉ"], ["thường", "trú"]] {
        if from + 2 < w.len() && reads(&w[from], label[0]) && reads(&w[from + 1], label[1]) {
            from += 2;
        }
    }
    // `nguyen quan: xa Phuoc Loc`: chữ cuối của nhãn `nguyên quán`, không phải `quận`.
    if from > 0
        && from + 1 < w.len()
        && w[from].folded == "quan"
        && gap(doc, from) == ": "
        && matches!(w[from - 1].folded, "nguyen" | "que" | "tru" | "sinh")
    {
        from += 1;
    }
    let start = w.get(from).map_or(start, |x| x.start);
    let mut to = from;
    while w
        .get(to)
        .is_some_and(|x| (x.capitalized || x.all_caps) && !x.has_digit)
        && to - from < 6
        && (to == from || gap(doc, to - 1) == " ")
    {
        to += 1;
    }
    let (Some(first), Some(next)) = (w.get(from), w.get(to)) else {
        return start;
    };
    if first.start != start || !(2..=5).contains(&(to - from)) || gap(doc, to - 1) != ", " {
        return start;
    }
    let smallest =
        is_house_number(next) || room_at(doc, to) || SMALLEST.iter().any(|s| reads(next, s));
    let named = crate::data::surname_confidence_folded(first.folded, first.raw) > 0.0
        && crate::data::admin_unit_confidence(&doc.text[first.start..w[to - 1].end]) == 0.0
        // `Tổ Hai, thôn …`, `DUONG LANG, 12 …`: mở đầu bằng một từ chỉ cấp.
        && !SMALLEST.iter().any(|s| reads(first, s))
        && first.folded != "duong";
    if smallest && named { next.start } else { start }
}
