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
            | "lo"
    ) && !is_an_alley_number(head)
        || head.raw.len() > 6
        || !matches!(&doc.text[head.end..next.start], " " | "/")
    {
        return None;
    }
    if is_an_alley_number(head) {
        return alley_address(doc, i);
    }
    if &doc.text[head.end..next.start] != " " {
        return None;
    }
    if let Some(to) = lowercase_address(doc, i) {
        return Some(to);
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
        let mut k = after_slashes(doc, i + 2);
        let street = k;
        while k < w.len() && k < street + 3 && same_part(doc, k) && !is_proper(&w[k]) {
            k += 1;
        }
        proper(doc, k, true)?
    } else if lower == "lô" {
        // `Lô C40, khu dân cư Phú An, Bàn Cờ`.
        (next.has_digit && next.raw.len() <= 4 && opens_an_estate(doc, i + 2).is_some())
            .then_some(i + 2)?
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
        && let Some(end) = proper(doc, opens_an_estate(doc, to).unwrap_or(to), false)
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

/// `khu dân cư`, `khu đô thị`, `chung cư` bắt đầu ở từ `i`; trả về từ đầu của tên riêng.
fn opens_an_estate(doc: &Doc<'_>, i: usize) -> Option<usize> {
    const ESTATES: &[&[&str]] = &[
        &["khu", "dan", "cu"],
        &["khu", "do", "thi"],
        &["chung", "cu"],
        &["kdc"],
        &["kdt"],
    ];
    ESTATES
        .iter()
        .find(|e| {
            e.iter().enumerate().all(|(k, want)| {
                doc.words.get(i + k).is_some_and(|x| x.folded == *want)
                    && (k == 0 || same_part(doc, i + k))
            })
        })
        .map(|e| i + e.len())
}

/// Bỏ qua `/7/5` trong `133/7/5`.
fn after_slashes(doc: &Doc<'_>, mut k: usize) -> usize {
    let w = doc.words;
    while k < w.len() && w[k].has_digit && &doc.text[w[k - 1].end..w[k].start] == "/" {
        k += 1;
    }
    k
}

/// `K44`: kiệt 44, cách ghi ở Đà Nẵng và Huế.
fn is_an_alley_number(w: &Word<'_>) -> bool {
    w.has_digit
        && (2..=5).contains(&w.raw.len())
        && w.raw.starts_with(['K', 'k'])
        && w.raw.bytes().skip(1).all(|b| b.is_ascii_digit())
}

/// `K44/37 Cách Mạng Tháng Tám, Sầm Sơn`: gạch chéo, tên đường, rồi ít nhất một nơi nữa.
fn alley_address(doc: &Doc<'_>, i: usize) -> Option<usize> {
    let w = doc.words;
    let k = after_slashes(doc, i + 1);
    if k == i + 1 {
        return None;
    }
    let mut to = proper(doc, k, true)?;
    let mut parts = 0;
    while to < w.len()
        && parts < 4
        && &doc.text[w[to - 1].end..w[to].start] == ", "
        && let Some(end) = proper(doc, to, false)
    {
        to = end;
        parts += 1;
    }
    (parts >= 1).then_some(to)
}

/// `thôn phước thịnh, phong thủy, lệ thủy, quảng bình`, `lo b27, khu dan cu hong phat, ngoc
/// ha, ha noi`: không có chữ hoa để dựa vào, nên vế cuối phải đúng là một địa danh, và mỗi vế
/// chỉ dài một đến ba chữ.
fn lowercase_address(doc: &Doc<'_>, i: usize) -> Option<usize> {
    let w = doc.words;
    let head = &w[i];
    if !matches!(head.folded, "thon" | "xom" | "ap" | "lo" | "buon" | "bon" | "ban")
        // Gõ không dấu thì `ban` còn là `bán`, `bạn`.
        || !(HAMLETS.contains(&nfc_lower(head.raw).as_str())
            || head.raw.is_ascii() && matches!(head.folded, "thon" | "xom" | "ap" | "lo")
            || nfc_lower(head.raw) == "lô")
        || head.folded == "lo" && !w[i + 1].has_digit
    {
        return None;
    }
    let part = |from: usize| {
        let mut to = from;
        while to < w.len()
            && (to == from || same_part(doc, to))
            && to - from < 4
            && crate::data::is_viet_syllable(w[to].folded)
            && !w[to].has_digit
        {
            to += 1;
        }
        (1..=3).contains(&(to - from)).then_some(to)
    };
    let mut to = if w[i + 1].has_digit {
        (w[i + 1].raw.len() <= 4).then_some(i + 2)?
    } else {
        part(i + 1)?
    };
    let mut last = None;
    for parts in 1..=4 {
        if to >= w.len() || &doc.text[w[to - 1].end..w[to].start] != ", " {
            break;
        }
        let from = opens_an_estate(doc, to).unwrap_or(to);
        // `…, hà nội lấy cái nồi`: vế cuối dừng ở hết tên địa danh.
        let unit = (1..=3).rev().map(|n| from + n).find(|&end| {
            end <= w.len()
                && (from + 1..end).all(|k| same_part(doc, k))
                && crate::data::admin_unit_confidence(&doc.text[w[from].start..w[end - 1].end])
                    > 0.0
        });
        if let Some(end) = unit
            && parts >= 2
        {
            last = Some(end);
        }
        let Some(end) = part(from) else { break };
        to = end;
    }
    last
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
    while to < w.len() && to - from <= 4 && is_proper(&w[to]) && (to == from || same_part(doc, to))
    {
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
