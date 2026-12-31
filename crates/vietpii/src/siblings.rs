//! Tên người nhận ra nhờ **các mục bên cạnh**: trong một danh sách mà phần lớn mục đã là tên
//! người, mục còn lại viết cùng một kiểu cũng là tên người.
//!
//! Dành cho tên mà từ điển không có đủ (`Kpă H'Plen`, `Chảo Sài Chiêu`) hoặc mang họ trùng từ
//! thường (`thổ đại hậu`). Chạy sau khi giải quyết chồng lấn và chỉ thêm ở chỗ còn trống.

use std::ops::Range;

use crate::data::{is_viet_syllable, name_token_confidence, surname_confidence};
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::{fold, nfc_lower};
use crate::recognizers::DigitRun;

/// Vừa qua ngưỡng mặc định: bằng chứng nằm ngoài chính cái tên.
const SCORE: f32 = 0.42;
/// Ít nhất chừng này mục đã là tên người.
const MIN_PEOPLE: usize = 2;
const MAX_LINE: usize = 1000;

/// Chữ mở đầu một tổ chức, một tiêu đề hay một ghi chú, không phải tên người.
const NOT_HEADS: &[&str] = &[
    "đợt",
    "cụ",
    "là",
    "tôi",
    "mình",
    "tuổi",
    "nam",
    "nữ",
    "quê",
    "bạn",
    "của",
    "phòng",
    "ban",
    "tổ",
    "đội",
    "nhóm",
    "khoa",
    "lớp",
    "công",
    "cty",
    "trường",
    "bệnh",
    "nhà",
    "tổng",
    "cộng",
    "ghi",
    "khách",
    "người",
    "nhân",
    "số",
    "tên",
    "họ",
    "địa",
    "ngày",
    "chưa",
    "không",
    "còn",
    "các",
    "và",
    "cùng",
    "những",
    "tất",
    "trong",
    "ông",
    "bà",
    "anh",
    "chị",
    "em",
    "cô",
    "chú",
    "bác",
    "cháu",
    "bé",
    "thầy",
    "vợ",
    "chồng",
    "con",
    "mẹ",
    "bố",
    "quận",
    "huyện",
    "xã",
    "phường",
    "tỉnh",
    "thành",
    "thôn",
    "ấp",
    "xóm",
    "đường",
    "kế",
    "giám",
    "trưởng",
    "phó",
    "chủ",
    "thư",
    "nơi",
    "giới",
    "năm",
    "stt",
    "đơn",
    "hàng",
    "sản",
    "loại",
    "ngân",
    "dân",
];

/// Chữ đứng trước một địa danh.
const PLACES: &[&str] = &[
    "ở",
    "tại",
    "quê",
    "xã",
    "phường",
    "huyện",
    "quận",
    "tỉnh",
    "phố",
    "đường",
    "thôn",
    "ấp",
    "xóm",
    "viện",
    "trường",
    "tộc",
];

/// Cách viết hoa của cả một mục.
#[derive(Clone, Copy, PartialEq)]
enum Case {
    Upper,
    Title,
    Lower,
}

struct Item {
    span: Range<usize>,
    /// Dấu mở đầu mục và dấu khép trường tên: hai mục phải giống nhau cả hai.
    form: (u8, u8, usize),
    person: bool,
}

pub(crate) fn add(text: &str, runs: &[DigitRun<'_>], found: &mut Vec<Finding>, threshold: f32) {
    if threshold > SCORE {
        return;
    }
    let born: Vec<Range<usize>> = found
        .iter()
        .filter(|f| f.entity == Entity::DateOfBirth)
        .filter_map(|f| before_a_birth(text, f.start))
        .collect();
    insert(text, found, born, "đứng ngay trước ngày sinh");
    // `sinh viên năm nhất đỗ cát tường vi, 14.2.2006, cần tìm phòng`: không nhãn, nhưng ngày đã xa.
    let dated: Vec<Range<usize>> = runs
        .iter()
        .filter(|r| {
            // `, 14.2.2006`, hoặc trọn trong ngoặc: `nguyen phuoc quoc duy (09/04/1980)`.
            let bracket = text[..r.start].ends_with(" (");
            matches!(r.groups[0], 1 | 2)
                && (bracket || text[..r.start].ends_with(", "))
                && crate::recognizers::plain_date(&text[r.start..]).is_some_and(|(len, y)| {
                    len > 5
                        && crate::validate::is_past_or_present(y + 15)
                        && (!bracket || text[r.start + len..].starts_with(')'))
                })
        })
        .filter_map(|r| name_before(text, r.start - 2, true))
        .collect();
    insert(text, found, dated, "đứng ngay trước một ngày đã xa");
    if found.iter().filter(|f| f.entity == Entity::Person).count() < MIN_PEOPLE {
        return;
    }
    let mut spans: Vec<Range<usize>> = Vec::new();
    // Từng đoạn không có dòng trống. Chỉ đọc kỹ đoạn có từ hai dòng mang tên người và còn dòng chưa
    // có ai, nên một bảng đã nhận đủ tên thì gần như không tốn gì.
    let mut people = found
        .iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| f.start)
        .peekable();
    let mut paragraph: Vec<Range<usize>> = Vec::new();
    let (mut named, mut bare, mut at) = (0, 0, 0);
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let line = line.trim_end();
        let mut here = 0;
        while people.next_if(|&p| p < at).is_some() {
            here += 1;
        }
        if here >= MIN_PEOPLE && line.len() <= MAX_LINE {
            in_a_row(text, start, line, found, &mut spans);
        }
        if line.is_empty() {
            if named >= MIN_PEOPLE && bare > 0 {
                read(text, found, &paragraph, &mut spans);
            }
            paragraph.clear();
            (named, bare) = (0, 0);
            continue;
        }
        named += usize::from(here > 0);
        // Dòng đầu thường là tiêu đề.
        bare += usize::from(here == 0 && !paragraph.is_empty());
        paragraph.push(start..start + line.len());
    }
    if named >= MIN_PEOPLE && bare > 0 {
        read(text, found, &paragraph, &mut spans);
    }
    let note = "các mục bên cạnh trong cùng danh sách đều là tên người";
    insert(text, found, spans, note);
}

/// Các dòng liền nhau: gom những dòng cùng kiểu thành khối.
fn read(text: &str, found: &[Finding], lines: &[Range<usize>], out: &mut Vec<Range<usize>>) {
    let mut block: Vec<Vec<Item>> = Vec::new();
    for span in lines {
        let line = &text[span.clone()];
        // Dòng kẻ `|---|---|` không ngắt bảng.
        if line
            .bytes()
            .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'+'))
        {
            continue;
        }
        let row = if line.len() > MAX_LINE {
            Vec::new()
        } else {
            cells(text, span.start, line, found)
        };
        let goes_on = block
            .last()
            .is_some_and(|prev| row.iter().any(|a| prev.iter().any(|b| a.form == b.form)));
        if !goes_on {
            close(text, found, &block, out);
            block.clear();
        }
        if !row.is_empty() {
            block.push(row);
        }
    }
    close(text, found, &block, out);
}

fn insert(text: &str, found: &mut Vec<Finding>, mut spans: Vec<Range<usize>>, note: &str) {
    spans.sort_by_key(|s| s.start);
    spans.dedup();
    for span in spans {
        if overlaps(found, &span) {
            continue;
        }
        let i = found.partition_point(|f| f.start < span.start);
        found.insert(
            i,
            Finding::new(Entity::Person, span.clone(), SCORE, &text[span], "siblings")
                .note(note.to_string()),
        );
    }
}

fn overlaps(found: &[Finding], span: &Range<usize>) -> bool {
    found
        .get(found.partition_point(|f| f.end <= span.start))
        .is_some_and(|f| f.start < span.end)
}

fn is_person(found: &[Finding], span: &Range<usize>) -> bool {
    found[found.partition_point(|f| f.start < span.start)..]
        .iter()
        .take_while(|f| f.start == span.start)
        .any(|f| f.end == span.end && f.entity == Entity::Person)
}

/// Tên kết thúc ngay trước nhãn của ngày sinh ở `birth`: `Thổ Đại Hà, sinh 23.01.1999`,
/// `giang xuan nu (sn 1969`, `cu vu hong sang⏎sinh nam 1936`.
fn before_a_birth(text: &str, birth: usize) -> Option<Range<usize>> {
    const LABELS: &[&str] = &["sinh", "sn", "ns", "dob"];
    let head = text[..birth].trim_end_matches([' ', ':']);
    let lo = crate::recognizers::floor_boundary(text, head.len().saturating_sub(16));
    // Lùi qua `sinh`, `sinh ngày`, `sinh năm`.
    let label = head[lo..]
        .char_indices()
        .rev()
        .filter(|&(_, c)| matches!(c, ' ' | ',' | '(' | '\n'))
        .map(|(i, c)| lo + i + c.len_utf8())
        .take(2)
        .find(|&i| {
            let first = head[i..].split(' ').next().unwrap_or("");
            LABELS.contains(&fold(first).as_str())
        })?;
    let end = text[..label].trim_end_matches([' ', ',', '(', '\n', '\r', '-', '–']);
    if label - end.len() > 4 || end.len() == label {
        return None;
    }
    name_before(text, end.len(), false)
}

/// Tên dài nhất kết thúc ở `end`. `strict` thì phải mở đầu bằng một họ và đủ ba chữ.
fn name_before(text: &str, end: usize, strict: bool) -> Option<Range<usize>> {
    let end = &text[..end];
    let lo = crate::recognizers::floor_boundary(text, end.len().saturating_sub(48));
    let line = end[lo..]
        .rsplit(['\n', ',', ':', '.', '(', ';', '|', '\t', '/'])
        .next()?
        .trim_start();
    let words: Vec<&str> = line.split(' ').collect();
    (2..=5.min(words.len())).rev().find_map(|n| {
        let run = &words[words.len() - n..];
        let len: usize = run.iter().map(|w| w.len()).sum::<usize>() + n - 1;
        let name = &end[end.len() - len..];
        let known = surname_confidence(run[0]) >= 0.5;
        let before = words[..words.len() - n].last().map(|w| nfc_lower(w));
        let place = before.is_some_and(|w| PLACES.contains(&w.as_str()));
        (reads_as_a_name(name)
            && (!strict || known && n >= 3 && run.iter().all(|w| name_token_confidence(w) >= 0.5))
            && !place
            && (n >= 3 || known && case(name) != Some(Case::Lower))
            && (case(name) == Some(Case::Title) || known || is_rare(run[0], name)))
        .then(|| end.len() - len..end.len())
    })
}

/// Một khối dòng liền nhau: xét từng cột.
fn close(text: &str, found: &[Finding], block: &[Vec<Item>], out: &mut Vec<Range<usize>>) {
    if block.len() <= MIN_PEOPLE {
        return;
    }
    let mut forms: Vec<(u8, u8, usize)> = Vec::new();
    for item in block.iter().flatten() {
        if !forms.contains(&item.form) {
            forms.push(item.form);
        }
    }
    for form in forms {
        let items: Vec<&Item> = block.iter().flatten().filter(|i| i.form == form).collect();
        let people: Vec<&&Item> = items.iter().filter(|i| i.person).collect();
        // Dòng đầu của bảng là tên cột.
        let from = usize::from(form.0 == b'|');
        if people.len() < MIN_PEOPLE || people.len() * 2 < items.len() - from.min(items.len()) {
            continue;
        }
        for item in items.iter().skip(from).filter(|i| !i.person) {
            if !overlaps(found, &item.span)
                && people
                    .iter()
                    .any(|p| case(&text[p.span.clone()]) == case(&text[item.span.clone()]))
                && reads_as_a_name(&text[item.span.clone()])
            {
                out.push(item.span.clone());
            }
        }
    }
}

/// Trường tên của dòng; với bảng gạch đứng hay tab thì là mọi ô.
fn cells(text: &str, start: usize, line: &str, found: &[Finding]) -> Vec<Item> {
    let item = |from: usize, to: usize, form| {
        let raw = &text[from..to];
        let from = from + (raw.len() - raw.trim_start().len());
        let span = from..from + raw.trim().len();
        Item {
            person: is_person(found, &span),
            span,
            form,
        }
    };
    for bar in ['|', '\t'] {
        if line.matches(bar).count() >= 2 {
            let mut at = start;
            return line
                .split(bar)
                .enumerate()
                .map(|(i, cell)| {
                    let from = at;
                    at += cell.len() + 1;
                    item(from, from + cell.len(), (b'|', bar as u8, i))
                })
                .filter(|i| !i.span.is_empty())
                .collect();
        }
    }
    let body = line.trim_start();
    let mut from = start + line.len() - body.len();
    let digits = body.bytes().take_while(u8::is_ascii_digit).count();
    let mut marker = 0;
    if (1..=3).contains(&digits) {
        let rest = &body[digits..];
        let after = rest.trim_start_matches(['.', ')', '/', ' ', ':']);
        if after.len() == rest.len() {
            return Vec::new();
        }
        marker = b'1';
        from += body.len() - after.len();
    } else if let Some(rest) = body.strip_prefix(['-', '•', '*', '+', '–']) {
        marker = b'-';
        from = start + line.len() - rest.trim_start().len();
    }
    let rest = &text[from..start + line.len()];
    let b = rest.as_bytes();
    let cut = rest.char_indices().find(|&(i, c)| {
        matches!(c, ',' | ';' | ':' | '|' | '\t' | '/' | '(' | '–' | '—')
            || c == '-' && i > 0 && b[i - 1] == b' '
            || c.is_ascii_digit()
    });
    let (len, sep) = match cut {
        Some((_, c)) if c.is_ascii_digit() => (cut.map_or(0, |c| c.0), b'0'),
        Some((i, c)) => (i, if c.is_ascii() { c as u8 } else { b'-' }),
        None => (rest.len(), b'\n'),
    };
    vec![item(from, from + len, (marker, sep, 0))]
}

/// `đã xác nhận: Chảo Sài Chiêu, Khúc Văn Tám, Dương Thị Lành`: danh sách nằm trên một dòng.
fn in_a_row(text: &str, start: usize, line: &str, found: &[Finding], out: &mut Vec<Range<usize>>) {
    if !line.contains(", ") {
        return;
    }
    let mut items: Vec<Range<usize>> = Vec::new();
    let mut at = start;
    for part in line.split(", ") {
        let (mut from, to) = (at, at + part.len());
        at = to + 2;
        // Sau dấu hai chấm mới là danh sách.
        if let Some(i) = text[from..to].rfind(": ") {
            from += i + 2;
        } else if items.is_empty() {
            // Mục đầu mà không có dấu hai chấm thì còn dính phần đầu câu.
            items.push(from..from);
            continue;
        }
        let part = &text[from..to];
        let mut push = |a: usize, b: usize| {
            let raw = text[a..b].trim_end_matches(['.', ' ', ';', '!']);
            items.push(a..a + raw.len());
        };
        match [" và ", " va "]
            .iter()
            .find_map(|j| part.find(j).map(|i| (i, j.len())))
        {
            Some((i, n)) => {
                push(from, from + i);
                push(from + i + n, to);
            }
            None => push(from, to),
        }
    }
    let known: Vec<bool> = items.iter().map(|i| is_person(found, i)).collect();
    if known.iter().filter(|k| **k).count() < MIN_PEOPLE {
        return;
    }
    for (i, span) in items.iter().enumerate() {
        let beside = [i.checked_sub(1), Some(i + 1)]
            .into_iter()
            .flatten()
            .filter(|&j| known.get(j) == Some(&true))
            .any(|j| case(&text[items[j].clone()]) == case(&text[span.clone()]));
        if !known[i] && beside && !overlaps(found, span) && reads_as_a_name(&text[span.clone()]) {
            out.push(span.clone());
        }
    }
}

fn case(name: &str) -> Option<Case> {
    let mut case = None;
    for word in name.split(' ') {
        let mut letters = word.chars().filter(|c| c.is_alphabetic());
        let this = if !letters.next()?.is_uppercase() {
            Case::Lower
        } else if word.chars().filter(|c| c.is_alphabetic()).count() > 1
            && letters.all(char::is_uppercase)
        {
            Case::Upper
        } else {
            Case::Title
        };
        case = match case {
            None => Some(this),
            Some(c) if c == this => case,
            // `Y BHIU`, `A Lăng`: một chữ cái thì chưa biết.
            Some(Case::Title) if this == Case::Upper => Some(this),
            _ => return None,
        };
    }
    case
}

/// Hai tới năm chữ, có họ đứng đầu hoặc mọi chữ đều hay dùng để đặt tên.
fn reads_as_a_name(name: &str) -> bool {
    let words: Vec<&str> = name.split(' ').collect();
    if !(2..=5).contains(&words.len())
        || !words.iter().all(|w| {
            w.chars()
                .all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '`'))
                && w.starts_with(char::is_alphabetic)
        })
        || case(name).is_none()
    {
        return false;
    }
    let head = nfc_lower(words[0]);
    if NOT_HEADS.iter().any(|n| {
        head == *n || name.is_ascii() && head == fold(n) && surname_confidence(words[0]) < 0.5
    })
        // Gõ không dấu thì `cu`, `khong`, `ong` là từ thường nhiều hơn là họ.
        || name.is_ascii()
            && matches!(
                fold(words[0]).as_str(),
                "cu" | "khong" | "ong" | "ba" | "la" | "chau" | "co" | "em" | "anh" | "chi"
            ) || crate::data::ADMIN_UNITS.contains(fold(name).as_str())
        || crate::recognizers::opens_with_a_common_pair(words[0], words[1])
    {
        return false;
    }
    let rest_used = words[1..].iter().all(|w| name_token_confidence(w) >= 0.5);
    let foreign = words
        .iter()
        .filter(|w| w.contains(['\'', '’', '`']) || !is_viet_syllable(&fold(w)))
        .count();
    if foreign * 2 >= words.len() {
        return true;
    }
    let known = surname_confidence(words[0]) >= 0.5;
    if case(name) == Some(Case::Lower) {
        // Gõ thường thì một ghi chú ngắn cũng có dáng ấy.
        return rest_used && (words.len() >= 3 || known || is_rare(words[0], name));
    }
    // `Chảo Sài Chiêu`: họ và đệm lạ, chữ cuối là một tên gọi.
    known
        || rest_used
        // `A Lăng Bhuốch`.
        || foreign > 0 && words.len() >= 3 && !name.is_ascii()
        || words.len() >= 3
            && !name.is_ascii()
            && crate::data::is_given_name(fold(words[words.len() - 1]).as_str())
}

/// Họ trùng một từ thường.
fn is_rare(word: &str, name: &str) -> bool {
    let word = nfc_lower(word);
    crate::data::ambiguous_surnames()
        .any(|s| nfc_lower(s) == word || name.is_ascii() && fold(s) == word)
}
