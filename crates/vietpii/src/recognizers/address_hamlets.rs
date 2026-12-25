//! Địa chỉ viết theo lối bỏ chữ chỉ cấp: `ấp Chợ, Long Bình Điền, Chợ Gạo`, `số 352 Yên
//! Ninh, Hòa Khánh, Đà Nẵng`.
//!
//! [`super::address`] cần ít nhất hai tín hiệu. Ở đây chỉ có một, nên bằng chứng là hình
//! dạng: chữ chỉ thôn xóm hay số nhà, tên riêng của nó, rồi ít nhất hai tên riêng nữa cách
//! nhau bằng dấu phẩy, không có gì chen vào.

use super::{Doc, Word};
use crate::data::ADMIN_UNITS;
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::nfc_lower;

const SCORE: f32 = 0.45;
/// Chữ chỉ đơn vị dưới xã, theo sau là tên riêng hoặc số.
const HAMLETS: &[&str] = &[
    "thôn", "xóm", "ấp", "bản", "buôn", "bon", "làng", "đội", "khu", "tổ", "khóm",
];
/// Chỉ nhận khi theo sau là số: `Đội Cảnh sát`, `Khu Công nghệ`, `Tổ Trưởng`.
const NUMBERED: &[&str] = &["đội", "khu", "tổ", "khóm"];

pub(super) fn add(doc: &Doc<'_>, first: usize, out: &mut Vec<Finding>) {
    let w = doc.words;
    let mut i = 0;
    let known = first..out.len();
    while i < w.len() {
        let Some(to) = address_at(doc, i) else {
            i += 1;
            continue;
        };
        let from = house_number_before(doc, i);
        let (start, end) = (w[from].start, w[to - 1].end);
        // Đã đọc được một phần chỗ này theo cách khác thì để nguyên.
        if !out[known.clone()].iter().any(|f| {
            f.entity == Entity::Address
                && f.score >= crate::DEFAULT_THRESHOLD
                && f.start < end
                && start < f.end
        }) {
            out.push(
                Finding::new(
                    Entity::Address,
                    start..end,
                    SCORE,
                    &doc.text[start..end],
                    "address-rules",
                )
                .note("thôn xóm hay số nhà, rồi các tên riêng cách nhau bằng dấu phẩy"),
            );
        }
        i = to;
    }
}

/// Địa chỉ bắt đầu ở từ `i`; trả về từ kết thúc.
fn address_at(doc: &Doc<'_>, i: usize) -> Option<usize> {
    let w = doc.words;
    let head = &w[i];
    let next = w.get(i + 1)?;
    // Lọc bằng dạng bỏ dấu trước: hạ chữ thường mọi từ của văn bản thì chậm gấp đôi.
    if !matches!(
        head.folded,
        "so" | "thon"
            | "xom"
            | "ap"
            | "ban"
            | "buon"
            | "bon"
            | "lang"
            | "doi"
            | "khu"
            | "to"
            | "khom"
    ) || head.raw.len() > 6
        || &doc.text[head.end..next.start] != " "
    {
        return None;
    }
    let lower = nfc_lower(head.raw);
    if lower == "bản" && next.folded == "tieng" {
        return None;
    }
    let mut to = if lower == "số" {
        // `số 27 kiệt 121 Bà Triệu`, `số 352 Yên Ninh`: phải có tên đường viết hoa.
        if !next.has_digit || next.raw.len() > 8 {
            return None;
        }
        let mut k = i + 2;
        while k < w.len() && k < i + 5 && same_part(doc, k) && !is_proper(&w[k]) {
            k += 1;
        }
        proper(doc, k, true)?
    } else if HAMLETS.contains(&lower.as_str()) {
        if next.has_digit {
            (next.raw.len() <= 4).then_some(i + 2)?
        } else if NUMBERED.contains(&lower.as_str()) {
            return None;
        } else {
            proper(doc, i + 1, false)?
        }
    } else {
        return None;
    };
    let mut parts = 0;
    while to < w.len()
        && matches!(&doc.text[w[to - 1].end..w[to].start], ", " | " - ")
        && let Some(end) = proper(doc, to, false)
        && parts < 4
    {
        to = end;
        parts += 1;
    }
    // `Ấp Nhiêu, Giao Nạp, Đại Quan, Giá Xuân, Côn Vũ, …`: kể tên nhiều nơi.
    let goes_on = parts == 4
        && w.get(to)
            .is_some_and(|x| &doc.text[w[to - 1].end..x.start] == ", " && is_proper(x));
    // Trong câu viết hoa toàn bộ, chữ hoa không nói gì: cần một địa danh thật.
    let shouted = head.all_caps
        && !(i + 1..to).any(|a| {
            (a + 1..=to.min(a + 3))
                .any(|b| ADMIN_UNITS.contains(&doc.norm.text()[w[a].nstart..w[b - 1].nend]))
        });
    (parts >= 2 && !goes_on && !shouted).then_some(to)
}

/// `195, thôn 5, …`, `Số nhà 76, đội 6, …`: số nhà đứng ngay trước.
fn house_number_before(doc: &Doc<'_>, i: usize) -> usize {
    let w = doc.words;
    let Some(n) = i.checked_sub(1) else { return i };
    if !w[n].has_digit
        || w[n].raw.len() > 6
        || !w[n].raw.starts_with(|c: char| c.is_ascii_digit())
        || &doc.text[w[n].end..w[i].start] != ", "
    {
        return i;
    }
    let lo = super::floor_boundary(doc.text, w[n].start.saturating_sub(16));
    let before = nfc_lower(&doc.text[lo..w[n].start]);
    if before.ends_with("số nhà ") && n >= 2 {
        n - 2
    } else if before.ends_with("số ") && n >= 1 {
        n - 1
    } else if before.ends_with(", ") || before.ends_with(": ") || before.ends_with("tại ") {
        n
    } else {
        i
    }
}

/// Tên riêng viết hoa chữ đầu, một đến bốn chữ, bắt đầu ở `from`.
fn proper(doc: &Doc<'_>, from: usize, after_words: bool) -> Option<usize> {
    let w = doc.words;
    if after_words && !same_part(doc, from) {
        return None;
    }
    let mut to = from;
    while to < w.len() && is_proper(&w[to]) && (to == from || same_part(doc, to)) {
        to += 1;
    }
    (1..=4).contains(&(to - from)).then_some(to)
}

fn is_proper(w: &Word<'_>) -> bool {
    !w.has_digit && w.raw.chars().next().is_some_and(char::is_uppercase)
}

fn same_part(doc: &Doc<'_>, i: usize) -> bool {
    doc.words
        .get(i)
        .is_some_and(|x| &doc.text[doc.words[i - 1].end..x.start] == " ")
}
