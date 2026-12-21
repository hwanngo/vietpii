//! Bảng phân cách: CSV, CSV dấu chấm phẩy, ô dán từ bảng tính (tab), và bảng
//! gạch đứng.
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

const SEPARATORS: [u8; 4] = *b"|\t;,";

#[derive(Debug)]
pub(crate) struct Table {
    sep: u8,
    /// Các ô tiêu đề, theo thứ tự cột.
    header: Vec<Range<usize>>,
    /// Byte bắt đầu của những hàng có đúng số ô, tăng dần.
    rows: Vec<usize>,
    end: usize,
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
        if (in_line.len() >= 2 || in_line.len() == 1 && names_fields_only(text, line))
            && line.start >= done_until
            && let Some(t) = table_at(text, line, in_line)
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
            separated |= SEPARATORS.contains(&b);
            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'"' | b'-') || SEPARATORS.contains(&b)
        })
        && separated
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

fn table_at(text: &str, line: &Range<usize>, hits: &[Range<usize>]) -> Option<Table> {
    // Bốn chữ số liền là một giá trị, không phải tên cột. Đứng trước phép tách
    // ô vì nó loại gần hết dòng của một văn bản dày PII chỉ sau vài chục byte.
    if line.len() > MAX_LINE
        || text.as_bytes()[line.clone()]
            .windows(4)
            .any(|w| w.iter().all(u8::is_ascii_digit))
    {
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
        if row.len() > MAX_LINE || cells(text, &row, sep).count() != header.len() {
            break;
        }
        rows.push(row.start);
        end = row.end;
        at = row.end + 1;
    }
    (!rows.is_empty()).then_some(Table {
        sep,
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
    let mut at = Some(first);
    std::iter::from_fn(move || {
        let start = at?;
        let mut quoted = false;
        let mut i = start;
        while i < end {
            if b[i] == b'"' {
                quoted = !quoted;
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
    let line = row..line_end(text, row);
    let (col, cell) = cells(text, &line, t.sep)
        .enumerate()
        .find(|(_, c)| c.start <= span.start && span.end <= c.end)?;
    let bare = |s: &str| !s.chars().any(char::is_alphanumeric);
    (bare(&text[cell.start..span.start]) && bare(&text[span.end..cell.end]))
        .then(|| (cell, t.header[col].clone()))
}
