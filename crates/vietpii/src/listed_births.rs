//! Ngày sinh không có nhãn, đứng sát sau tên trong một danh sách.
//!
//! Tên và ngày **cùng dòng** chưa đủ: `vào viện 05/04/2001`, `ký ngày 02/03/2016` cũng
//! cùng dòng với một cái tên (mục 46.4 của `docs/verification.md`). Ở đây ngày phải đứng
//! sát sau tên, không có chữ lạ chen giữa, và có thêm một trong ba bằng chứng: giấy tờ
//! tùy thân kề bên, từ chỉ quan hệ gia đình, hoặc ít nhất ba dòng liền nhau cùng dạng
//! dưới một tiêu đề nói về một nhóm người (`Danh sách lớp 6A`).
//!
//! Chạy sau khi giải quyết chồng lấn và chỉ thêm kết quả ở chỗ còn trống.

use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::{fold, nfc_lower};

/// Ngang điểm một giấy tờ được nâng nhờ đồng hiện diện: qua ngưỡng mặc định, và thấp hơn
/// mọi ngày sinh có nhãn.
const SCORE: f32 = 0.43;
const MIN_ROWS: usize = 3;

const PAPERS: &[Entity] = &[
    Entity::NationalId,
    Entity::OldIdCard,
    Entity::Passport,
    Entity::SocialInsurance,
    Entity::HealthInsurance,
    Entity::PersonalTaxId,
];
const PAPER_LABELS: &[&str] = &[
    "cccd", "cmnd", "cmt", "mst", "bhxh", "bhyt", "pp", "passport",
];
const RELATIONS: &[&str] = &[
    "con", "bo", "me", "cha", "ba", "ma", "vo", "chong", "ong", "chau", "em", "anh", "chi",
];
/// Chữ ở dòng tiêu đề cho biết các ngày bên dưới là ngày khác.
const OTHER_DATES: &[&str] = &[
    "ngày", "lịch", "trực", "ký", "họp", "hẹn", "nộp", "vào", "giao", "cấp", "hạn", "nhận", "khám",
    "tham", "tiêm", "mất", "thời", "date",
];
/// Tiêu đề của một danh sách mà ngày đứng cạnh tên là ngày sinh.
const GROUPS: &[&str] = &[
    "lớp",
    "học sinh",
    "thí sinh",
    "trẻ",
    "cháu",
    "đoàn khách",
    "đoàn tour",
];

struct Row {
    start: usize,
    end: usize,
    /// Đầu dòng chứa nó.
    line: usize,
    /// Có giấy tờ hoặc quan hệ gia đình làm chứng.
    vouched: bool,
    /// Dòng chỉ gồm số thứ tự, tên và ngày này.
    bare_row: bool,
    recent: bool,
}

pub(crate) fn add(text: &str, found: &mut Vec<Finding>, threshold: f32) {
    if threshold > SCORE {
        return;
    }
    let rows: Vec<Row> = (0..found.len())
        .filter(|&i| found[i].entity == Entity::Person)
        .filter_map(|i| row_at(text, found, i))
        .collect();
    if rows.is_empty() {
        return;
    }

    let mut keep = vec![false; rows.len()];
    let mut from = 0;
    while from < rows.len() {
        let mut to = from + 1;
        while to < rows.len()
            && rows[from].bare_row
            && rows[to].bare_row
            && text[rows[to - 1].end..rows[to].line].trim().is_empty()
        {
            to += 1;
        }
        let list = to - from >= MIN_ROWS
            && !rows[from..to].iter().any(|r| r.recent)
            && names_a_group(text, rows[from].line);
        for i in from..to {
            keep[i] = list || rows[i].vouched;
        }
        from = to;
    }

    // Dòng tiêu đề gần nhất phía trên: dòng cuối cùng không có chữ số nào.
    let (mut read, mut other) = (0, false);
    let before = found.len();
    for (row, keep) in rows.iter().zip(keep) {
        if row.line > read {
            for line in text[read..row.line].lines() {
                if !line.trim().is_empty() && !line.bytes().any(|b| b.is_ascii_digit()) {
                    other = names_another_date(line);
                }
            }
            read = row.line;
        }
        if keep && !other {
            found.push(
                Finding::new(
                    Entity::DateOfBirth,
                    row.start..row.end,
                    SCORE,
                    &text[row.start..row.end],
                    "listed-births",
                )
                .note("không có nhãn, nhưng đứng sát sau tên trong một danh sách người"),
            );
        }
    }
    if found.len() > before {
        found.sort_by_key(|f| (f.start, f.end));
    }
}

fn names_another_date(line: &str) -> bool {
    // `Đăng ký người phụ thuộc`: không phải ngày ký.
    let line = nfc_lower(line).replace("đăng ký", "");
    let folded = fold(&line);
    if folded.contains("ngay sinh") || folded.contains("nam sinh") {
        return false;
    }
    line.split(|c: char| !c.is_alphanumeric())
        .any(|w| OTHER_DATES.iter().any(|d| is_word(w, d)))
}

/// Dòng có chữ ngay trên dòng bắt đầu ở `at` nói về một nhóm người.
fn names_a_group(text: &str, at: usize) -> bool {
    let above = text[..at].trim_end();
    let from = above.rfind('\n').map_or(0, |i| i + 1);
    let line = &above[from..];
    if line.len() > 200 || names_another_date(line) {
        return false;
    }
    let line = nfc_lower(line);
    let words: Vec<&str> = line
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    GROUPS.iter().any(|g| {
        let g: Vec<&str> = g.split(' ').collect();
        words
            .windows(g.len())
            .any(|w| w.iter().zip(&g).all(|(w, g)| is_word(w, g)))
    })
}

/// `word` là `want`, hay là cách viết không dấu của nó. `nhân` không phải `nhận`.
fn is_word(word: &str, want: &str) -> bool {
    word == want || word.is_ascii() && word == fold(want)
}

/// Ngày đứng sát sau tên `found[person]`, nếu có.
fn row_at(text: &str, found: &[Finding], person: usize) -> Option<Row> {
    let mut at = skip_gap(text, found[person].end)?;
    let mut next = person + 1;
    let mut vouched = false;
    let (word, after) = word_at(text, at);
    if RELATIONS.contains(&fold(word).as_str()) {
        vouched = true;
        at = skip_gap(text, after)?;
    }
    if let Some(end) = paper_at(text, found, next, at) {
        vouched = true;
        while found.get(next).is_some_and(|f| f.start < end) {
            next += 1;
        }
        at = skip_gap(text, end)?;
    }

    let (len, year) = crate::recognizers::plain_date(&text[at..])?;
    let end = at + len;
    if found.get(next).is_some_and(|f| f.start < end) {
        return None;
    }
    let rest = &text[end..];
    // `12/03/2019 10:32`: dấu thời gian của tin nhắn hay nhật ký.
    let clock = rest.trim_start_matches([' ', ',', 'T']).as_bytes();
    if matches!(
        clock,
        [b'0'..=b'9', b':', ..] | [b'0'..=b'9', b'0'..=b'9', b':' | b'h', ..]
    ) {
        return None;
    }
    if !vouched {
        vouched = skip_gap(text, end).is_some_and(|at| {
            let (word, after) = word_at(text, at);
            let at = if PAPER_LABELS.contains(&fold(word).as_str()) {
                skip_gap(text, after).unwrap_or(at)
            } else {
                at
            };
            paper_at(text, found, next, at).is_some()
        });
    }
    // Chỉ tìm đầu dòng trong tầm một số thứ tự, để dòng rất dài không tốn thời gian.
    let head = &text.as_bytes()[..found[person].start];
    let lead = head.iter().rev().take(16).position(|&b| b == b'\n');
    let line = match lead {
        Some(n) => head.len() - n,
        None if head.len() <= 16 => 0,
        None => found[person].start,
    };
    let line_known = lead.is_some() || head.len() <= 16;
    let bare_row = line_known
        && !text[line..found[person].start].contains(char::is_alphabetic)
        && rest
            .trim_start_matches([' ', '\t', '.', ';', ',', '|', '\r'])
            .chars()
            .next()
            .is_none_or(|c| c == '\n');
    Some(Row {
        start: at,
        end,
        line,
        vouched,
        bare_row,
        recent: year + 1 >= crate::validate::current_year(),
    })
}

/// Bỏ qua dấu ngăn giữa hai trường; `None` khi gặp hết dòng.
fn skip_gap(text: &str, at: usize) -> Option<usize> {
    const MAX: usize = 24;
    let gap = text[at..].char_indices().take(MAX).find(|(_, c)| {
        !(matches!(
            c,
            ' ' | '\t' | ',' | ';' | '|' | '(' | ')' | '-' | '–' | '—'
        ))
    })?;
    (gap.1 != '\n' && gap.1 != '\r').then_some(at + gap.0)
}

fn word_at(text: &str, at: usize) -> (&str, usize) {
    let len: usize = text[at..]
        .chars()
        .take(10)
        .take_while(|c| c.is_alphabetic())
        .map(char::len_utf8)
        .sum();
    (&text[at..at + len], at + len)
}

/// Giấy tờ bắt đầu đúng ở `at`: đã nhận ra, hoặc có dáng số hộ chiếu (`K0248817`).
fn paper_at(text: &str, found: &[Finding], from: usize, at: usize) -> Option<usize> {
    if let Some(f) = found[from.min(found.len())..]
        .iter()
        .take_while(|f| f.start <= at)
        .find(|f| f.start == at)
    {
        return PAPERS.contains(&f.entity).then_some(f.end);
    }
    let b = &text.as_bytes()[at..];
    (b.len() >= 8
        && b[0].is_ascii_uppercase()
        && b[1..8].iter().all(u8::is_ascii_digit)
        && b.get(8).is_none_or(|c| !c.is_ascii_alphanumeric()))
    .then_some(at + 8)
}
