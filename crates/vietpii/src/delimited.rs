//! Bảng phân cách: CSV, CSV dấu chấm phẩy, ô dán từ bảng tính (tab), bảng gạch
//! đứng, `INSERT INTO … VALUES`, và bảng HTML có `<th>`.
//!
//! Trong một tệp như thế, nhãn của mọi giá trị nằm ở **dòng đầu**. Cửa sổ từ
//! khóa chỉ với tới một hai hàng đầu, nên những thực thể chỉ sống bằng nhãn —
//! ngày sinh, số tài khoản, GPLX, mã BHXH — mất sạch từ đó trở xuống.
//!
//! Dấu phẩy có trong mọi câu văn, nên nhận ra bảng phải chặt: dòng tiêu đề có
//! từ khóa ở ít nhất **hai ô khác nhau** và không mang giá trị nào, các dòng dưới
//! có **đúng ngần ấy ô**, và ô chứa dãy số không chứa gì ngoài nó.
//!
//! Một ô có từ khóa cũng đủ khi mọi ô tiêu đề đều viết như tên trường
//! (`id,ngaySinh,status`): văn xuôi không có dòng nào như thế.

use std::ops::Range;

/// Dòng dài hơn mức này không phải một hàng bảng.
const MAX_LINE: usize = 4096;

/// Tiêu đề cột dài hơn mức này là một câu, không phải một cái tên cột.
const MAX_HEADER_CELL: usize = 80;

/// Dấu cách ở đây nghĩa là **từ hai dấu cách trở lên**: bảng căn cột chép từ PDF.
const SEPARATORS: [u8; 5] = *b"|\t;, ";

#[derive(Debug)]
pub(crate) struct Table {
    kind: Kind,
    /// Các ô tiêu đề, theo thứ tự cột.
    header: Vec<Range<usize>>,
    /// Byte bắt đầu của những hàng có đúng số ô, tăng dần.
    rows: Vec<usize>,
    end: usize,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    /// Mỗi hàng một dòng, ô cách nhau bằng byte này.
    Lines(u8),
    /// Mỗi hàng một cặp ngoặc của SQL; hàng bắt đầu ngay sau `(`.
    Tuples,
    /// Mỗi hàng một `<tr>`.
    Html,
}

/// Tìm mọi bảng. `hits` là vị trí các từ khóa, tăng dần theo `start`.
///
/// Dòng một từ khóa chỉ được đọc khi nó không có dấu cách, nên văn xuôi gần như không
/// trả gì ngoài việc đếm từ khóa theo dòng.
pub(crate) fn find(text: &str, hits: impl Iterator<Item = Range<usize>>) -> Vec<Table> {
    let mut tables: Vec<Table> = Vec::new();
    let mut line = 0..0;
    let mut in_line: Vec<Range<usize>> = Vec::new();
    let mut done_until = 0;
    let mut flush = |line: &Range<usize>, in_line: &mut Vec<Range<usize>>| {
        if in_line.is_empty() || line.start < done_until {
            in_line.clear();
            return;
        }
        let as_lines = || {
            (in_line.len() >= 2 || names_fields_only(text, line))
                .then(|| table_at(text, line, in_line))?
        };
        if let Some(t) = sql_at(text, line.start)
            .or_else(|| html_at(text, line))
            .or_else(as_lines)
        {
            done_until = t.end;
            tables.push(t);
        }
        in_line.clear();
    };
    for h in hits {
        if h.start >= line.end {
            flush(&line, &mut in_line);
            let start = text[line.end..h.start]
                .rfind('\n')
                .map_or(line.end, |i| line.end + i + 1);
            line = start..line_end(text, h.start);
        }
        in_line.push(h);
    }
    flush(&line, &mut in_line);
    tables
}

/// Dòng chỉ gồm tên trường và dấu ngăn: `id,ngaySinh,status`.
fn names_fields_only(text: &str, line: &Range<usize>) -> bool {
    let mut separated = false;
    let cr_free = text[line.clone()].trim_end_matches('\r');
    cr_free.len() <= MAX_LINE
        && cr_free.bytes().all(|b| {
            let separator = SEPARATORS[..4].contains(&b);
            separated |= separator;
            separator || b.is_ascii_alphanumeric() || matches!(b, b'_' | b'"' | b'-')
        })
        && separated
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// `INSERT INTO kh (ho_ten, ngay_sinh) VALUES ('…', '…'), (…);`
fn sql_at(text: &str, line_start: usize) -> Option<Table> {
    let line = text[line_start..].trim_start();
    let insert = line.get(..6)?.eq_ignore_ascii_case("insert");
    if !insert && !line.starts_with('(') {
        return None;
    }
    let mut near = MAX_LINE.min(line.len());
    while !line.is_char_boundary(near) {
        near -= 1;
    }
    let open = text.len() - line.len() + line[..near].find('(')? + 1;
    let (header, mut at) = tuple(text, open)?;
    let skip = |at: usize| at + (text[at..].len() - text[at..].trim_start().len());
    at = skip(at);
    if !text.get(at..at + 6)?.eq_ignore_ascii_case("values") {
        return None;
    }
    at = skip(at + 6);
    let mut rows = Vec::new();
    let mut end = at;
    while text[at..].starts_with('(') {
        let Some((cells, after)) = tuple(text, at + 1) else {
            break;
        };
        if cells.len() == header.len() {
            rows.push(at + 1);
        }
        end = after;
        at = skip(after);
        if !text[at..].starts_with(',') {
            break;
        }
        at = skip(at + 1);
    }
    (!rows.is_empty()).then_some(Table {
        kind: Kind::Tuples,
        header,
        rows,
        end,
    })
}

/// Các ô từ `start` tới `)` đóng, và vị trí ngay sau nó.
fn tuple(text: &str, start: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let b = text.as_bytes();
    let (mut out, mut from) = (Vec::new(), start);
    let mut quote = None;
    let mut depth = 0;
    let mut i = start;
    while i < b.len() && i - start <= MAX_LINE {
        match (quote, b[i]) {
            (Some(_), b'\\') => i += 1,
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, c @ (b'\'' | b'"' | b'`')) => quote = Some(c),
            (None, b'(') => depth += 1,
            (None, b')') if depth > 0 => depth -= 1,
            (None, c @ (b',' | b')')) if depth == 0 => {
                // `N'Võ Thị Nhung'`: chuỗi Unicode của SQL Server.
                let lead = text[from..i].len() - text[from..i].trim_start().len();
                let n = usize::from(text[from + lead..i].starts_with("N'"));
                out.push(from + if n == 1 { lead + 1 } else { 0 }..i);
                from = i + 1;
                if c == b')' {
                    return Some((out, i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Bảng HTML mà dòng tiêu đề dùng `<th>`.
fn html_at(text: &str, line: &Range<usize>) -> Option<Table> {
    let mut near = line.end.min(line.start + MAX_LINE);
    while !text.is_char_boundary(near) {
        near -= 1;
    }
    let th = line.start + text[line.start..near].find("<th")?;
    let mut lo = th.saturating_sub(MAX_LINE);
    while !text.is_char_boundary(lo) {
        lo += 1;
    }
    let tr = lo + text[lo..th].rfind("<tr")?;
    let (header, mut at) = html_row(text, tr)?;
    let mut rows = Vec::new();
    let mut end = at;
    while let Some(next) = next_row(text, at) {
        let Some((cells, after)) = html_row(text, next) else {
            break;
        };
        if cells.len() == header.len() {
            rows.push(next);
        }
        end = after;
        at = after;
    }
    (!rows.is_empty()).then_some(Table {
        kind: Kind::Html,
        header,
        rows,
        end,
    })
}

/// `<tr` kế tiếp của cùng một bảng.
fn next_row(text: &str, at: usize) -> Option<usize> {
    let gap = window(text, at, MAX_LINE);
    let tr = gap.find("<tr")?;
    (!gap[..tr].contains("</table")).then_some(at + tr)
}

/// Tối đa `len` byte kể từ `at`, lùi về biên ký tự.
fn window(text: &str, at: usize, len: usize) -> &str {
    let mut end = text.len().min(at + len);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[at..end]
}

/// Các ô của một `<tr>`, bỏ thẻ bao quanh nội dung, và vị trí sau `</tr>`.
fn html_row(text: &str, tr: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let end = tr + window(text, tr, 4 * MAX_LINE).find("</tr")?;
    let mut out = Vec::new();
    let mut at = tr + 3;
    while let Some(open) = text[at..end].find("<t").map(|i| at + i) {
        if !matches!(text.as_bytes()[open + 2], b'd' | b'h') {
            at = open + 2;
            continue;
        }
        let mut from = open + text[open..end].find('>')? + 1;
        let close = text[from..end].find("</t").map_or(end, |i| from + i);
        while text[from..close].trim_start().starts_with('<') {
            from += text[from..close].find('>')? + 1;
        }
        let to = text[from..close].find('<').map_or(close, |i| from + i);
        out.push(from..to);
        at = close;
    }
    // `</tr` có thể là chỗ văn bản bị cắt, nên không tính dấu `>`.
    Some((out, end + "</tr".len()))
}

/// Hàng kẻ ngang: `-----+-----`, `+----+----+`, `|---|:--:|`.
fn is_a_rule(row: &str) -> bool {
    row.len() >= 3
        && row
            .bytes()
            .all(|b| matches!(b, b'-' | b'+' | b'|' | b'=' | b':' | b' ' | b'\r'))
}

/// Có bốn chữ số liền nhau không. Mỗi bước nhìn chữ cuối của cửa sổ trước, nên văn xuôi
/// chỉ bị đọc một phần tư.
fn has_four_digits(b: &[u8]) -> bool {
    let mut from = 0;
    while let Some(w) = b.get(from..from + 4) {
        match w.iter().rposition(|c| !c.is_ascii_digit()) {
            Some(i) => from += i + 1,
            None => return true,
        }
    }
    false
}

fn table_at(text: &str, line: &Range<usize>, hits: &[Range<usize>]) -> Option<Table> {
    // Bốn chữ số liền là một giá trị, không phải tên cột. Đứng trước phép tách
    // ô vì nó loại gần hết dòng của một văn bản dày PII chỉ sau vài chục byte.
    if line.len() > MAX_LINE || has_four_digits(&text.as_bytes()[line.clone()]) {
        return None;
    }
    let (sep, header) = SEPARATORS
        .iter()
        .filter_map(|&sep| Some((sep, header_cells(text, line, sep, hits)?)))
        .max_by_key(|(_, cells)| cells.len())?;

    let mut rows = Vec::new();
    let mut at = line.end + 1;
    let mut end = line.end;
    while at < text.len() {
        let row = at..line_end(text, at);
        if is_a_rule(&text[row.clone()]) {
            at = row.end + 1;
            continue;
        }
        if row.len() > MAX_LINE || cells(text, &row, sep).count() != header.len() {
            break;
        }
        rows.push(row.start);
        end = row.end;
        at = row.end + 1;
    }
    (!rows.is_empty()).then_some(Table {
        kind: Kind::Lines(sep),
        header,
        rows,
        end,
    })
}

fn header_cells(
    text: &str,
    line: &Range<usize>,
    sep: u8,
    hits: &[Range<usize>],
) -> Option<Vec<Range<usize>>> {
    let whole = &text[line.clone()];
    // Không có dấu ngăn thì chỉ có một ô: đa số dòng văn xuôi ra về ở đây.
    let separated = if sep == b' ' {
        whole.contains("  ") && !whole.contains(':')
    } else {
        whole.as_bytes().contains(&sep)
    };
    if !separated {
        return None;
    }
    let cols: Vec<_> = cells(text, line, sep).collect();
    let named = |c: &Range<usize>| {
        let s = &text[c.clone()];
        c.len() <= MAX_HEADER_CELL && s.chars().any(char::is_alphabetic)
    };
    let needed = if names_fields_only(text, line) { 1 } else { 2 };
    let labelled = cols
        .iter()
        .filter(|c| hits.iter().any(|h| c.start <= h.start && h.end <= c.end))
        .count();
    (labelled >= needed && cols.len() >= 2 && cols.iter().all(named)).then_some(cols)
}

/// Các ô của một dòng. Dấu ngăn nằm trong cặp nháy kép không ngăn gì cả.
fn cells<'a>(
    text: &'a str,
    line: &Range<usize>,
    sep: u8,
) -> impl Iterator<Item = Range<usize>> + 'a {
    let b = text.as_bytes();
    // Dòng CRLF: `\r` không thuộc ô cuối.
    let end = if line.end > line.start && b[line.end - 1] == b'\r' {
        line.end - 1
    } else {
        line.end
    };
    // Hàng gạch đứng mở và đóng bằng chính dấu ngăn: `| a | b |` là hai ô.
    let (mut first, mut end) = (line.start, end);
    if sep == b'|' {
        let s = text[first..end].trim_end();
        end = first + s.len();
        first = end - s.trim_start().len();
        if s.trim_start().len() >= 2 && b[first] == b'|' && b[end - 1] == b'|' {
            first += 1;
            end -= 1;
        }
    }
    if sep == b' ' {
        let s = text[first..end].trim_end();
        end = first + s.len();
        first = end - s.trim_start().len();
    }
    let mut at = Some(first);
    std::iter::from_fn(move || {
        let start = at?;
        let mut quoted = false;
        let mut i = start;
        while i < end {
            if b[i] == b'"' {
                quoted = !quoted;
            } else if sep == b' ' {
                let gap = b[i..end].iter().take_while(|x| **x == b' ').count();
                if gap >= 2 {
                    at = Some(i + gap);
                    return Some(start..i);
                }
            } else if b[i] == sep && !quoted {
                at = Some(i + 1);
                return Some(start..i);
            }
            i += 1;
        }
        at = None;
        Some(start..end)
    })
}

/// Ô chứa `span` và ô tiêu đề cùng cột, nếu `span` **là** toàn bộ giá trị của ô.
///
/// Ô ghi chú viết cả câu thì không tính: tên cột không nói gì về một dãy số nằm
/// giữa câu.
pub(crate) fn lookup(
    tables: &[Table],
    text: &str,
    span: &Range<usize>,
) -> Option<(Range<usize>, Range<usize>)> {
    let t = tables.get(tables.partition_point(|t| t.end < span.end))?;
    let row = *t.rows.get(
        t.rows
            .partition_point(|r| *r <= span.start)
            .checked_sub(1)?,
    )?;
    let holds = |c: &Range<usize>| c.start <= span.start && span.end <= c.end;
    let (col, cell) = match t.kind {
        Kind::Lines(sep) => cells(text, &(row..line_end(text, row)), sep)
            .enumerate()
            .find(|(_, c)| holds(c)),
        Kind::Tuples => tuple(text, row)?
            .0
            .into_iter()
            .enumerate()
            .find(|(_, c)| holds(c)),
        Kind::Html => html_row(text, row)?
            .0
            .into_iter()
            .enumerate()
            .find(|(_, c)| holds(c)),
    }?;
    let bare = |s: &str| !s.chars().any(char::is_alphanumeric);
    (bare(&text[cell.start..span.start]) && bare(&text[span.end..cell.end]))
        .then(|| (cell, t.header[col].clone()))
}
