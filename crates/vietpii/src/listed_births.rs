//! Ngày sinh không có nhãn, đứng sát sau tên trong một danh sách.
//!
//! Tên và ngày **cùng dòng** chưa đủ: `vào viện 05/04/2001`, `ký ngày 02/03/2016` cũng
//! cùng dòng với một cái tên (mục 46.4 của `docs/verification.md`). Ở đây ngày phải đứng
//! sát sau tên, không có chữ lạ chen giữa, và có thêm một trong ba bằng chứng: giấy tờ
//! tùy thân hay giới tính kề bên, từ chỉ quan hệ gia đình, hoặc ít nhất ba dòng liền nhau cùng dạng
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
/// Số năm mà một ngày phải lùi xa để đứng một mình làm ngày sinh được.
const LONG_AGO: u32 = 15;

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
    /// Có dấu ngăn trường ở cả hai bên: `Tên – 1995 – …`.
    framed: bool,
    /// Như trên, tính cả dấu phẩy.
    listed: bool,
}

pub(crate) fn add(text: &str, found: &mut Vec<Finding>, threshold: f32) {
    if threshold > SCORE {
        return;
    }
    let rows: Vec<Row> = (0..found.len())
        .filter(|&i| found[i].entity == Entity::Person)
        .filter_map(|i| row_at(text, found, i))
        .collect();
    beside_a_paper(text, found);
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

    // `2) Đoàn Thị Hợi – 1990 – +8435…⏎3) Phan Tuyển – 1995 – không có ĐT`: dòng cạnh cùng
    // cách viết đã có bằng chứng.
    let next_to = |a: &Row, b: &Row| {
        a.framed
            && b.framed
            && a.end - a.start == b.end - b.start
            && b.line > a.end
            && text[a.end..b.line].trim_end().find('\n').is_none()
    };
    // `1/ Nguyễn Văn An, 1985, công nhân⏎2/ Trần Thị Bé, 1990, kế toán`: hai mục liền nhau cùng
    // dạng. Một mục lẻ thì có thể là trích dẫn sách.
    for i in 1..rows.len() {
        let (a, b) = (&rows[i - 1], &rows[i]);
        let year = |r: &Row| r.listed && !r.recent && r.end - r.start == 4;
        if year(a) && year(b) && b.line > a.end && b.start - a.end <= 90 {
            keep[i - 1] = true;
            keep[i] = true;
        }
    }
    for i in 1..rows.len() {
        keep[i] |= keep[i - 1] && next_to(&rows[i - 1], &rows[i]);
    }
    for i in (1..rows.len()).rev() {
        keep[i - 1] |= keep[i] && next_to(&rows[i - 1], &rows[i]);
    }

    // Dòng tiêu đề gần nhất phía trên: dòng cuối cùng không có chữ số nào.
    let (mut read, mut other) = (0, false);
    let before = found.len();
    for (row, keep) in rows.iter().zip(keep) {
        if row.line > read {
            let heading = text[read..row.line]
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty() && !line.bytes().any(|b| b.is_ascii_digit()));
            if let Some(line) = heading {
                other = names_another_date(line);
            }
            read = row.line;
        }
        // `Khám đoàn … Nữ, 1963`: tiêu đề nói về một ngày khác, nhưng đây chỉ là một năm.
        if keep && (!other || row.end - row.start == 4 && row.vouched) {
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

/// `b1234567 | 30/03/1962`, `30-08-1976 hộ chiếu C3186126`: ngày đã xa đứng sát số hộ chiếu
/// kể cả khi không nhận ra tên.
///
/// Hộ chiếu có hạn mười năm, nên ngày cách nay từ 15 năm không thể là ngày cấp của nó. Số căn
/// cước thì không tính: `CCCD … 13/09/2007 Nguyễn Văn An` không nói ngày ấy là ngày gì.
fn beside_a_paper(text: &str, found: &mut Vec<Finding>) {
    const LABELS: &[&str] = &["hộ chiếu", "ho chieu", "passport"];
    const LONGEST: usize = 10;
    let long_ago = |(len, year): &(usize, u32)| {
        *len >= 8 && crate::validate::is_past_or_present(year + LONG_AGO)
    };
    let mut dates: Vec<(usize, usize)> = Vec::new();
    for f in found.iter() {
        if f.entity != Entity::Passport {
            continue;
        }
        if let Some(at) = skip_gap(text, f.end).filter(|&at| at > f.end)
            && let Some(date) = crate::recognizers::plain_date(&text[at..]).filter(long_ago)
        {
            dates.push((at, at + date.0));
        }
        let lo = crate::recognizers::floor_boundary(text, f.start.saturating_sub(40));
        let gap: &[char] = &[' ', ',', ';', '|', '-', '–', ':', '(', ')'];
        let mut left = text[lo..f.start].trim_end_matches(gap);
        let lower = nfc_lower(left);
        if lower.len() == left.len()
            && let Some(l) = LABELS.iter().find(|l| lower.ends_with(*l))
        {
            left = left[..left.len() - l.len()].trim_end_matches(gap);
        }
        let end = lo + left.len();
        let date = (8..=LONGEST).rev().find_map(|n| {
            let at = end
                .checked_sub(n)
                .filter(|&at| at >= lo && text.is_char_boundary(at))?;
            let alone = !text[..at].ends_with(|c: char| c.is_alphanumeric() || "/-.".contains(c));
            (alone
                && crate::recognizers::plain_date(&text[at..end])
                    .filter(long_ago)?
                    .0
                    == n)
                .then_some((at, end))
        });
        dates.extend(date);
    }
    for (start, end) in dates {
        let i = found.partition_point(|f| f.start < start);
        let taken = |f: &Finding| f.start < end && start < f.end;
        if found.get(i).is_some_and(taken) || i > 0 && taken(&found[i - 1]) {
            continue;
        }
        let raw = &text[start..end];
        found.insert(
            i,
            Finding::new(Entity::DateOfBirth, start..end, SCORE, raw, "listed-births")
                .note("không có nhãn, nhưng đã xa và đứng sát một số hộ chiếu"),
        );
    }
}

fn names_another_date(line: &str) -> bool {
    // `Đăng ký người phụ thuộc`: không phải ngày ký.
    let line = nfc_lower(line)
        .replace("đăng ký", "")
        .replace("dang ky", "");
    // `nhan vien moi`: không phải `nhận`.
    let line = line
        .replace("nhan vien", "")
        .replace("nhan su", "")
        .replace("nhan khau", "");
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
    let mut at = match skip_gap(text, found[person].end) {
        Some(at) => at,
        None => on_the_next_line(text, found[person].end)?,
    };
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

    // `Nữ | 09/12/1988`. `nam 1990` gõ không dấu là `năm 1990`, nên phải có dấu ngăn.
    if let Some(after) = gender_at(text, at) {
        vouched = true;
        at = skip_gap(text, after)?;
    } else if gender_ends(&text[found[person].start..found[person].end]) {
        vouched = true;
    }
    if let Some(after) = birth_label_at(text, at) {
        vouched = true;
        at = after;
    }

    let (len, year) = match crate::recognizers::plain_date(&text[at..]) {
        Some(date) => date,
        None => match spaced_date(&text[at..]) {
            Some(date) => date,
            None => (4, bare_year(&text[at..])?),
        },
    };
    let end = at + len;
    // `bà PHẠM LAN DIỆU LỆ (1999)`. Không có xưng hô thì có thể là năm xuất bản.
    let grown = crate::validate::is_past_or_present(year + 10);
    if (len == 4 || grown)
        && text[..at].ends_with(" (")
        && text[end..].starts_with(')')
        && at - found[person].end == 2
        && after_an_honorific(text, found[person].start)
    {
        vouched = true;
    }
    if found.get(next).is_some_and(|f| f.start < end) {
        return None;
    }
    // `Nguyễn Bá Thạch 1992, đường huyết`: cùng dòng đã có một ngày sinh có nhãn.
    if len == 4 && at - found[person].end == 1 && text[end..].starts_with(',') {
        vouched |= found[..person]
            .iter()
            .rev()
            .take(6)
            .take_while(|f| !text[f.end..found[person].start].contains('\n'))
            .any(|f| f.entity == Entity::DateOfBirth && f.end - f.start == 4);
    }
    // `sinh nhật chị Trinh (12/01/1991) … và anh Phi (06/05/1985)`.
    if text[..at].ends_with(" (") && text[end..].starts_with(')') {
        let from = crate::recognizers::floor_boundary(text, at.saturating_sub(200));
        let line = text[from..at].rsplit('\n').next().unwrap_or("");
        vouched |= fold(&nfc_lower(line)).contains("sinh nhat");
    }
    // `Cụ Lê Văn Tư (1945 - 2019)`: năm sinh và năm mất.
    if len == 4 && text[..at].ends_with(" (") && after_an_honorific(text, found[person].start) {
        let until = text[end..].trim_start_matches(' ');
        vouched |= until.starts_with(['-', '–'])
            && until
                .trim_start_matches([' ', '-', '–'])
                .split_once(')')
                .is_some_and(|(year, _)| year.len() == 4 && bare_year(year).is_some());
    }
    if len == 4 && text[..at].ends_with(" (") {
        vouched |= then_a_residence(&text[end..])
            || text[end..].starts_with(')') && lists_guests(text, found[person].start);
    }
    let age = crate::validate::current_year().saturating_sub(year);
    let role = role_before(text, found[person].start);
    // Một ngày đã xa đứng sát tên thì gần như chỉ là ngày sinh: ngày ký, ngày hẹn, ngày vào
    // viện trong văn bản đang dùng đều gần đây. Trẻ nhỏ thì phải có chữ nói đó là trẻ.
    if len > 4 {
        vouched |= age >= LONG_AGO
            && !matches!(
                role.as_str(),
                "lập" | "lap" | "ký" | "ky" | "duyệt" | "duyet"
            )
            || age >= 2
                && matches!(
                    role.as_str(),
                    "cháu" | "bé" | "con" | "chau" | "be" | "hs" | "học sinh" | "hoc sinh"
                );
    }
    // `Bệnh nhân Nguyễn Văn An 1985 vào viện`, `Họ tên: Nguyễn Văn An (1985)`.
    if len == 4
        && age >= 1
        && matches!(&text[found[person].end..at], " " | " (" | ", ")
        && matches!(
            role.as_str(),
            "bệnh nhân"
                | "benh nhan"
                | "bn"
                | "vợ"
                | "chồng"
                | "họ tên"
                | "và tên"
                | "ho ten"
                | "va ten"
                | "tên"
                | "khách"
                | "khai tên"
                | "mẹ"
                | "bố"
                | "cha"
        )
    {
        vouched = true;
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
            if gender_at(text, at).is_some() {
                return true;
            }
            // `Lại Thiện; 1953; 3497148402`: năm đứng giữa tên và một số giấy tờ.
            if len == 4 && a_ten_digit_number(&text[at..]) {
                return true;
            }
            // `Đoàn Thị Hợi – 1990 – 0325077005`.
            if (len == 4 || grown) && a_phone_at(found, next, at) {
                return true;
            }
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
    // `SBD 149 – Phạm Quang Đạt – 17/04/1993`.
    if len > 4 {
        let before = &head[head.len().saturating_sub(24)..];
        vouched |= before
            .rsplit(|&b| b == b'\n')
            .next()
            .is_some_and(|b| b.windows(4).any(|w| w.eq_ignore_ascii_case(b"SBD ")));
    }
    let framed = {
        const BARS: &[char] = &['-', '–', '—', ';', '|', '\t'];
        let after = rest.trim_start_matches(' ');
        text[found[person].end..at].contains(BARS)
            && (after.starts_with(BARS) || after.is_empty() || after.starts_with(['\n', '\r']))
    };
    // `Nguyễn Văn An | 1985 | Hà Nội`, `… - 1985 - công nhân`.
    if len == 4 && framed && age >= LONG_AGO {
        vouched = true;
    }
    let listed = framed
        || text[found[person].end..at].trim_end() == ","
            && rest.starts_with([',', ';', '\n', '\r']);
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
        framed,
        listed,
        recent: year + 1 >= crate::validate::current_year(),
    })
}

/// `HOÀNG VĂN THÁI⏎14/08/1987⏎…`: ngày chiếm trọn dòng ngay dưới tên. Chỉ là chỗ để xét, các
/// bằng chứng khác vẫn phải đủ.
fn on_the_next_line(text: &str, end: usize) -> Option<usize> {
    let rest = text[end..].strip_prefix('\r').unwrap_or(&text[end..]);
    let line = rest.strip_prefix('\n')?;
    let at = text.len() - line.len();
    let (len, _) = crate::recognizers::plain_date(line)?;
    line[len..]
        .trim_start_matches([' ', '\r'])
        .chars()
        .next()
        .is_none_or(|c| c == '\n')
        .then_some(at)
}

/// `bị cáo Hoàng Văn Thái (1987, trú Quảng Ninh)`: sau năm là nơi ở hay nghề.
fn then_a_residence(rest: &str) -> bool {
    let Some(rest) = rest.strip_prefix(", ") else {
        return false;
    };
    let (word, _) = word_at(rest, 0);
    matches!(
        nfc_lower(word).as_str(),
        "trú" | "ngụ" | "quê" | "ở" | "hktt" | "tru" | "ngu" | "que"
    )
}

/// Dòng đang nói về khách, vé, phòng: `Khách gồm Phạm Văn Hòa (1975) và Lý Thị Mai (1978)`.
fn lists_guests(text: &str, at: usize) -> bool {
    const GUESTS: &[&str] = &["khách", "vé", "đoàn", "phòng", "ghế", "tour"];
    /// `vé phim`, `phòng tranh`: năm trong ngoặc là năm của tác phẩm.
    const WORKS: &[&str] = &["phim", "tranh", "kịch", "nhạc", "lãm"];
    let from = crate::recognizers::floor_boundary(text, at.saturating_sub(200));
    let line = nfc_lower(text[from..at].rsplit('\n').next().unwrap_or(""));
    let has = |list: &[&str]| {
        line.split(|c: char| !c.is_alphanumeric())
            .any(|w| list.contains(&w))
    };
    has(GUESTS) && !has(WORKS)
}

/// Một số điện thoại đã nhận ra bắt đầu ở `at` (dấu `+` thuộc về nó).
fn a_phone_at(found: &[Finding], next: usize, at: usize) -> bool {
    found[next.min(found.len())..]
        .iter()
        .take_while(|f| f.start <= at)
        .any(|f| f.start == at && f.entity == Entity::Phone)
}

/// `13 03 1974`: chỉ dấu cách. Trông như mọi dãy số chia nhóm, nên một giấy tờ phải theo sau.
fn spaced_date(text: &str) -> Option<(usize, u32)> {
    let raw = text.get(..10)?;
    let b = raw.as_bytes();
    if b[2] != b' ' || b[5] != b' ' {
        return None;
    }
    let (day, month) = (raw[..2].parse().ok()?, raw[3..5].parse().ok()?);
    let date = crate::validate::check_dob(day, month, bare_year(&text[6..])?)?;
    Some((10, date.year))
}

/// Chữ `Nam`/`Nữ` đứng trọn một ô ở `at`; trả về chỗ kết thúc.
fn gender_at(text: &str, at: usize) -> Option<usize> {
    let (word, after) = word_at(text, at);
    let word = nfc_lower(word);
    let alone = !text[after..].starts_with(' ')
        || text[after..]
            .trim_start()
            .starts_with(['-', '|', '–', ',', ';']);
    (matches!(word.as_str(), "nữ" | "nu") || word == "nam" && alone).then_some(after)
}

/// `Duong Truc Uyen Nu`: giới tính gõ không dấu dính vào cuối tên.
fn gender_ends(name: &str) -> bool {
    name.is_ascii() && (name.ends_with(" Nu") || name.ends_with(" NU") || name.ends_with(" nu"))
}

/// `NS: 1985`, `SN 1985`.
fn birth_label_at(text: &str, at: usize) -> Option<usize> {
    let (word, after) = word_at(text, at);
    if !matches!(word.to_ascii_lowercase().as_str(), "ns" | "sn") {
        return None;
    }
    let rest = text[after..].trim_start_matches([' ', ':', '.']);
    Some(text.len() - rest.len())
}

/// Bốn chữ số đứng riêng, đọc được là năm sinh.
fn bare_year(text: &str) -> Option<u32> {
    let b = text.as_bytes();
    let year: u32 = text.get(..4)?.parse().ok()?;
    let apart = match b.get(4..) {
        Some([c, ..]) if c.is_ascii_alphanumeric() => false,
        // Còn nối tiếp chữ số: số tiền, số điện thoại, dãy năm.
        Some([b'.' | b',' | b'-' | b'/', c, ..]) if c.is_ascii_digit() => false,
        _ => true,
    };
    (apart && b[0] != b'+' && (1915..crate::validate::current_year()).contains(&year))
        .then_some(year)
}

/// Mười hay mười hai chữ số, có thể tách nhóm bằng dấu cách hay dấu chấm.
fn a_ten_digit_number(text: &str) -> bool {
    let body = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, ' ' | '.')))
        .map_or(text, |end| &text[..end]);
    let digits = body.bytes().filter(u8::is_ascii_digit).count();
    body.len() <= 16 && matches!(digits, 10 | 12)
}

/// Một hay hai chữ ngay trước tên, viết thường: `bệnh nhân`, `họ tên`, `bé`.
fn role_before(text: &str, at: usize) -> String {
    let from = crate::recognizers::floor_boundary(text, at.saturating_sub(24));
    let before = nfc_lower(&text[from..at]);
    let line = before.rsplit('\n').next().unwrap_or("");
    let mut words = line
        .trim_end_matches([' ', ':', '.'])
        .rsplit(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty());
    let last = words.next().unwrap_or("").to_string();
    match (last.as_str(), words.next()) {
        ("nhân" | "nhan" | "tên" | "ten", Some(first)) => format!("{first} {last}"),
        _ => last,
    }
}

fn after_an_honorific(text: &str, at: usize) -> bool {
    let word = text[..at]
        .trim_end()
        .rsplit(|c: char| !c.is_alphabetic())
        .next()
        .unwrap_or("");
    let word = nfc_lower(word);
    [
        "ông", "bà", "anh", "chị", "em", "cháu", "bé", "cô", "chú", "cụ",
    ]
    .iter()
    .any(|h| is_word(&word, h))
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
    let mut b = &text.as_bytes()[at..];
    // `E 1603093`.
    let spaced = usize::from(b.len() >= 9 && b[0].is_ascii_uppercase() && b[1] == b' ');
    if spaced == 1 {
        b = &b[1..];
        return (b[1..8].iter().all(u8::is_ascii_digit)
            && b.get(8).is_none_or(|c| !c.is_ascii_alphanumeric()))
        .then_some(at + 9);
    }
    (b.len() >= 8
        && b[0].is_ascii_uppercase()
        && b[1..8].iter().all(u8::is_ascii_digit)
        && b.get(8).is_none_or(|c| !c.is_ascii_alphanumeric()))
    .then_some(at + 8)
}
