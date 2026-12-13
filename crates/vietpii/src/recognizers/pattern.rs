//! Nhận diện theo mẫu: email, URL, IP, biển số xe, hộ chiếu.
//!
//! Dùng `regex` (không phải `fancy-regex`/PCRE) nên mọi mẫu chạy trong thời gian
//! tuyến tính theo độ dài đầu vào: một văn bản độc hại không thể làm engine treo.
//!
//! # Vì sao không quét regex trên cả văn bản
//!
//! `IPV4`, `PLATE` và `PASSPORT` không có chuỗi literal nào ở đầu, nên `regex`
//! phải chạy DFA qua từng byte: đo được khoảng 33 MB/s mỗi mẫu, và bốn mẫu như
//! vậy chiếm 73% thời gian của cả `analyze`.
//!
//! Thay vào đó, ứng viên lấy từ lượt quét một lần đã có sẵn trong [`Doc`]:
//!
//! | Thực thể | Ứng viên |
//! |---|---|
//! | Email | từng vị trí `@`, nới sang hai bên theo tập ký tự email |
//! | IPv4 | dãy chữ số có đúng 4 nhóm, phân cách toàn bằng `.` |
//! | Biển số | dãy 2 chữ số mà ký tự ngay sau là chữ cái |
//! | Hộ chiếu | token chữ-số dài 8–9 ký tự |
//! | URL | vẫn quét cả văn bản: `http`/`www.` là literal nên `regex` lọc rất nhanh |
//!
//! Regex vẫn là nơi duy nhất định nghĩa định dạng — nó chỉ được gọi trên vài
//! chục byte quanh mỗi ứng viên thay vì trên toàn bộ đầu vào.

use super::{Doc, Recognizer, scan::Word};
use crate::entity::Entity;
use crate::finding::Finding;
use regex::Regex;
use std::sync::LazyLock;

const NAME: &str = "pattern";
const LEFT_WINDOW: usize = 56;
const RIGHT_WINDOW: usize = 24;

/// Ký hiệu seri biển số xe trong nước, nền trắng chữ đen: 20 chữ cái.
///
/// Theo Thông tư 79/2024/TT-BCA; các chữ I, J, O, Q, R, W không được dùng.
const PLATE_SERIES: &str = "ABCDEFGHKLMNPSTUVXYZ";

/// Seri đặc biệt: xe doanh nghiệp quân đội, máy chuyên dùng, rơ-moóc, ngoại giao...
const PLATE_SPECIAL: &str = "NG|NN|QT|CV|CD|RM|HC|KT";

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[a-z0-9._%+\-]+@[a-z0-9](?:[a-z0-9\-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9\-]*[a-z0-9])?)*\.[a-z]{2,24}\b").unwrap()
});

static URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)\b(?:https?://|ftp://|www\.)[^\s<>"'\\\]\}]+"#).unwrap());

/// Biển số xe cơ giới trong nước.
///
/// Nhóm đầu: 2 số mã địa phương + seri (1-2 chữ cái cho ô tô, 1 chữ cái + 1 số cho
/// mô tô). Nhóm sau: 5 chữ số theo TT 79/2024, viết `123.45` hoặc `12345`.
///
/// **Biển 3 số và 4 số vẫn phải nhận.** Điều 39 TT 79/2024 (điều khoản chuyển
/// tiếp) cho xe mang biển 3 hoặc 4 số đăng ký trước 01/01/2025 tiếp tục lưu
/// thông; chỉ khi cấp đổi, cấp lại hoặc sang tên mới phải đổi sang biển mới.
/// Phần lớn xe đang chạy vẫn mang biển cũ, nên chỉ nhận 5 số sẽ bỏ sót hàng
/// loạt — đúng kiểu lỗi mà bộ đo không thấy, vì bộ sinh chỉ sinh biển mới.
static PLATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)\b(\d{{2}})([{s}]{{1,2}}|[{s}]\d)[\s\-\.]?(\d{{3}}[\s\.\-]?\d{{2}}|\d{{3,4}})\b",
        s = PLATE_SERIES
    ))
    .unwrap()
});

static PLATE_SPECIAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\b(\d{{2}})({sp})[\s\-\.]?(\d{{3}}[\s\.\-]?\d{{2}}|\d{{2,5}})\b",
        sp = PLATE_SPECIAL
    ))
    .unwrap()
});

/// Hộ chiếu: 1-2 chữ cái rồi 7 chữ số.
static PASSPORT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([A-Z]{1,2})(\d{7})\b").unwrap());

/// Đo thời gian từng mẫu riêng lẻ. Chỉ dùng cho [`crate::profile`].
#[cfg(test)]
pub(crate) fn time_each(text: &str) -> Vec<(&'static str, f64, usize)> {
    use std::time::Instant;
    let mut out = Vec::new();
    macro_rules! t {
        ($name:expr, $body:expr) => {{
            let now = Instant::now();
            let n = $body;
            out.push(($name, now.elapsed().as_secs_f64(), n));
        }};
    }
    t!("  email", EMAIL.find_iter(text).count());
    t!("  url", URL.find_iter(text).count());
    t!("  plate", PLATE.captures_iter(text).count());
    t!(
        "  plate_special",
        PLATE_SPECIAL_RE.captures_iter(text).count()
    );
    t!("  passport", PASSPORT.captures_iter(text).count());
    out
}

pub(crate) struct PatternRecognizer;

impl PatternRecognizer {
    pub fn new() -> Self {
        Self
    }
}

impl Recognizer for PatternRecognizer {
    fn name(&self) -> &'static str {
        NAME
    }

    fn entities(&self) -> &'static [Entity] {
        &[
            Entity::Email,
            Entity::Url,
            Entity::IpAddress,
            Entity::LicensePlate,
            Entity::Passport,
            Entity::HealthInsurance,
            Entity::DeviceId,
        ]
    }

    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>) {
        emails(doc, out);
        obfuscated_emails(doc, out);
        urls(doc, out);
        ips(doc, out);
        plates(doc, out);
        passports(doc, out);
        health_cards(doc, out);
        mac_addresses(doc, out);
        ipv6_addresses(doc, out);
    }
}

fn kw(doc: &Doc<'_>, e: Entity, span: std::ops::Range<usize>) -> (f32, Option<String>) {
    let (b, which) = doc.ctx.boost(e, span, LEFT_WINDOW, RIGHT_WINDOW);
    (b, which.map(|k| format!("từ khóa ngữ cảnh `{k}`")))
}

/// Ký tự được phép ở phần trước `@`.
fn is_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-')
}

/// Ký tự được phép ở phần tên miền.
fn is_domain_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')
}

fn emails(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    let text = doc.text;
    let bytes = text.as_bytes();

    for (at, _) in text.match_indices('@') {
        // Nới sang hai bên theo đúng tập ký tự của email. Hai đầu của đoạn này
        // chắc chắn là ký tự không thuộc tập đó, nên regex chạy trên đoạn cho ra
        // cùng kết quả như chạy trên cả văn bản — không có rủi ro cắt cụt.
        let mut lo = at;
        while lo > 0 && is_local_byte(bytes[lo - 1]) {
            lo -= 1;
        }
        let mut hi = at + 1;
        while hi < bytes.len() && is_domain_byte(bytes[hi]) {
            hi += 1;
        }
        if lo == at || hi == at + 1 {
            continue;
        }

        let cand = &text[lo..hi];
        let rel = at - lo;
        let Some(m) = EMAIL
            .find_iter(cand)
            .find(|m| m.start() <= rel && m.end() > rel)
        else {
            continue;
        };
        let span = lo + m.start()..lo + m.end();

        let (b, note) = kw(doc, Entity::Email, span.clone());
        let mut f = Finding::new(Entity::Email, span, 0.85 + b, m.as_str(), NAME)
            .with_normalized(m.as_str().to_lowercase())
            .note("đúng cú pháp địa chỉ email");
        if let Some(n) = note {
            f = f.note(n);
        }
        out.push(f);
    }
}

/// Bỏ qua dấu cách tiến tới.
fn skip_spaces(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    i
}

/// Bỏ qua dấu cách lùi lại.
fn skip_spaces_back(b: &[u8], mut i: usize) -> usize {
    while i > 0 && b[i - 1] == b' ' {
        i -= 1;
    }
    i
}

/// `(dot)` hoặc `[dot]` tại `i`; trả về byte ngay sau dấu đóng.
fn dot_marker(b: &[u8], i: usize) -> Option<usize> {
    let close = match b.get(i)? {
        b'(' => b')',
        b'[' => b']',
        _ => return None,
    };
    let word = b.get(i + 1..i + 4)?;
    if !word.eq_ignore_ascii_case(b"dot") || *b.get(i + 4)? != close {
        return None;
    }
    Some(i + 5)
}

/// Email viết tránh bot: `thuyen.dao (at) example (dot) net`.
///
/// Dạng này có mặt vì một người muốn người khác đọc được địa chỉ mà máy quét
/// thì không. Với một bộ che PII thì vế đầu mới là vế quan trọng: địa chỉ vẫn
/// đọc được, nên nó vẫn là PII, và `emails` thì neo vào ký tự `@` — thứ duy
/// nhất mà cách viết này cố ý bỏ đi.
///
/// Neo vào token `at` đã có sẵn từ lượt tách từ, nên hàm này **không quét thêm
/// một lượt nào** qua văn bản. Điều kiện nhận dạng là cặp ngoặc bao quanh token
/// ấy: `at` trần (`ten at example dot net`) thì không nhận, vì `at` là một từ
/// tiếng Anh thường gặp và `dot` cũng vậy — cặp ngoặc chính là thứ nói rằng đây
/// là một ký hiệu, không phải một từ.
///
/// Chuỗi dựng lại phải khớp **trọn vẹn** `EMAIL`, nên "giá 50 (at) 3 nghìn"
/// không qua được: `50@3` thiếu tên miền có dấu chấm.
fn obfuscated_emails(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    let text = doc.text;
    let b = text.as_bytes();

    for w in doc.words {
        if w.folded != "at" || w.start == 0 {
            continue;
        }
        let close = match b[w.start - 1] {
            b'(' => b')',
            b'[' => b']',
            _ => continue,
        };
        if b.get(w.end) != Some(&close) {
            continue;
        }

        // Phần local: lùi qua dấu cách, rồi qua đúng tập ký tự của phần local.
        let local_end = skip_spaces_back(b, w.start - 1);
        let mut lo = local_end;
        while lo > 0 && is_local_byte(b[lo - 1]) {
            lo -= 1;
        }
        // Phần local phải mở đầu bằng chữ hoặc số, như `\b` trong `EMAIL`:
        // không có vế này thì `bot: .thuyen.dao` lấy cả dấu chấm đứng trước.
        while lo < local_end && !b[lo].is_ascii_alphanumeric() {
            lo += 1;
        }
        if lo == local_end {
            continue;
        }

        // Phần tên miền: nhãn, rồi có thể `(dot)`, rồi nhãn nữa. Một dấu chấm
        // thật cũng đi qua được, vì nó nằm trong `is_domain_byte` — nên
        // `ten (at) example.net` nhận được y như dạng thay cả hai ký hiệu.
        let mut domain = String::new();
        let mut i = skip_spaces(b, w.end + 1);
        loop {
            let from = i;
            while i < b.len() && is_domain_byte(b[i]) {
                i += 1;
            }
            // Dấu chấm cuối câu là một `is_domain_byte` hợp lệ, nên nó đi vào
            // nhãn: `… (dot) net.` dựng lại thành `example.net.` và trượt
            // `EMAIL`. Dạng thường không gặp lỗi này vì ở đó regex tự tìm đoạn
            // khớp dài nhất; ở đây chuỗi được dựng tay nên phải tự cắt đuôi.
            while i > from && matches!(b[i - 1], b'.' | b'-') {
                i -= 1;
            }
            if i == from {
                break;
            }
            domain.push_str(&text[from..i]);
            match dot_marker(b, skip_spaces(b, i)) {
                Some(next) => {
                    domain.push('.');
                    i = skip_spaces(b, next);
                }
                None => break,
            }
        }
        if domain.is_empty() {
            continue;
        }

        let address = format!("{}@{}", &text[lo..local_end], domain);
        let full = EMAIL
            .find(&address)
            .is_some_and(|m| m.start() == 0 && m.end() == address.len());
        if !full {
            continue;
        }

        let span = lo..i;
        let (bst, note) = kw(doc, Entity::Email, span.clone());
        // Thấp hơn 0,85 của dạng thường một bậc: địa chỉ ở đây là **dựng lại**,
        // không phải đọc nguyên văn.
        let mut f = Finding::new(Entity::Email, span.clone(), 0.80 + bst, &text[span], NAME)
            .with_normalized(address.to_lowercase())
            .note("email viết tránh bot: `(at)` thay `@`, `(dot)` thay `.`");
        if let Some(n) = note {
            f = f.note(n);
        }
        out.push(f);
    }
}

fn urls(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for m in URL.find_iter(doc.text) {
        // Dấu câu cuối câu không thuộc URL.
        let trimmed = m
            .as_str()
            .trim_end_matches(['.', ',', ';', ':', ')', '"', '\'']);
        if trimmed.is_empty() {
            continue;
        }
        out.push(
            Finding::new(
                Entity::Url,
                m.start()..m.start() + trimmed.len(),
                0.70,
                trimmed,
                NAME,
            )
            .note("đúng cú pháp URL"),
        );
    }
}

/// IPv4: bốn nhóm 1–3 chữ số, mỗi nhóm `0..=255`, phân cách bằng dấu chấm.
///
/// Kiểm tra bằng cấu trúc thay cho regex `\b(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\b`
/// trước đây: `digit_runs` đã tách sẵn các nhóm, nên không cần quét lại văn bản.
fn ips(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for run in doc.runs {
        // `digit_runs` gộp qua dấu `.`, nên "192.168.1.1" đã là một dãy 4 nhóm.
        if run.groups.len() != 4 {
            continue;
        }
        // `\b` của regex cũ: hai đầu không được là chữ/số.
        if run.left.is_some_and(|c| c.is_alphanumeric())
            || run.right.is_some_and(|c| c.is_alphanumeric())
        {
            continue;
        }
        let parts: Vec<&str> = run.raw.split('.').collect();
        if parts.len() != 4
            || !parts
                .iter()
                .all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        let octets: Vec<u32> = parts.iter().map(|p| p.parse().unwrap_or(999)).collect();
        if octets.iter().any(|o| *o > 255) {
            continue;
        }
        let m = Span {
            start: run.start,
            end: run.end,
            text: run.raw,
        };
        // "phiên bản 1.2.3.4" trông y hệt một địa chỉ IP; chỉ số nhỏ thì để điểm thấp.
        let looks_like_version = octets.iter().all(|o| *o < 10);
        let (b, note) = kw(doc, Entity::IpAddress, m.start()..m.end());
        let mut f = Finding::new(
            Entity::IpAddress,
            m.start()..m.end(),
            if looks_like_version { 0.18 } else { 0.50 } + b,
            m.as_str(),
            NAME,
        );
        f = f.note(if looks_like_version {
            "bốn octet đều nhỏ hơn 10: có thể là số phiên bản"
        } else {
            "đúng dạng IPv4"
        });
        if let Some(n) = note {
            f = f.note(n);
        }
        out.push(f);
    }
}

/// Đoạn đã khớp, để phần tính điểm dùng chung cho cả hai đường ứng viên.
struct Span<'a> {
    start: usize,
    end: usize,
    text: &'a str,
}

impl Span<'_> {
    fn start(&self) -> usize {
        self.start
    }
    fn end(&self) -> usize {
        self.end
    }
    fn as_str(&self) -> &str {
        self.text
    }
}

fn plate_finding(
    doc: &Doc<'_>,
    span: std::ops::Range<usize>,
    code: &str,
    series: &str,
    tail: &str,
    special: bool,
) -> Finding {
    let mut score = 0.40;
    let mut f = Finding::new(
        Entity::LicensePlate,
        span.clone(),
        score,
        &doc.text[span.clone()],
        NAME,
    );
    match crate::data::PLATE_CODES.get(code) {
        Some(p) => {
            score += 0.15;
            f = f.note(format!("mã địa phương {code} = {p}"));
        }
        None => {
            f = f.note(format!(
                "mã địa phương {code} không có trong bảng TT 79/2024 (bảng chưa đối chiếu bản gốc)"
            ));
        }
    }
    if special {
        score += 0.10;
        f = f.note(format!("seri đặc biệt {series}"));
    }
    let digits: String = tail.chars().filter(char::is_ascii_digit).collect();
    if digits.len() == 5 {
        score += 0.05;
        f = f.note("5 chữ số thứ tự theo TT 79/2024 (hiệu lực 01/01/2025)");
    } else {
        f = f.note("4 chữ số thứ tự: biển cấp trước TT 79/2024");
    }
    let (b, note) = kw(doc, Entity::LicensePlate, span);
    if let Some(n) = note {
        f = f.note(n);
    }
    f.score = (score + b).clamp(0.0, 1.0);
    f.normalized = Some(format!("{code}{}-{digits}", series.to_uppercase()));
    f.note("từ 01/01/2025 biển số gắn với định danh chủ xe nên là dữ liệu cá nhân")
}

/// Cửa sổ thẩm định biển số. Biển dài nhất ("30AB-123.45") là 11 byte, nên 32
/// byte luôn phủ hết và regex không bao giờ bị cắt cụt ở cuối cửa sổ.
const PLATE_WINDOW: usize = 32;

fn plates(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for run in doc.runs {
        // Mã địa phương là đúng 2 chữ số, ngay sau là ký hiệu seri (chữ cái).
        if run.digits.len() != 2 || !run.right.is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // `\b` của regex cũ ở đầu mẫu.
        if run.left.is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        let hi = super::scan::floor_boundary(doc.text, run.start + PLATE_WINDOW);
        let cand = &doc.text[run.start..hi];

        for (re, special) in [(&*PLATE, false), (&*PLATE_SPECIAL_RE, true)] {
            let Some(c) = re.captures(cand) else { continue };
            let m = c.get(0).unwrap();
            if m.start() != 0 {
                continue;
            }
            out.push(plate_finding(
                doc,
                run.start..run.start + m.end(),
                c.get(1).unwrap().as_str(),
                c.get(2).unwrap().as_str(),
                c.get(3).unwrap().as_str(),
                special,
            ));
            break;
        }
    }
}

fn passports(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for w in doc.words {
        // `\b...\b` của regex cũ nghĩa là mẫu phủ trọn một token chữ-số.
        if !w.has_digit || !(8..=9).contains(&w.raw.len()) {
            continue;
        }
        let Some(c) = PASSPORT.captures(w.raw) else {
            continue;
        };
        let m = c.get(0).unwrap();
        if m.start() != 0 || m.end() != w.raw.len() {
            continue;
        }
        let m = Span {
            start: w.start,
            end: w.end,
            text: w.raw,
        };
        let letters = c.get(1).unwrap().as_str();
        let (b, note) = kw(doc, Entity::Passport, m.start()..m.end());
        let mut score = 0.20 + b;
        let mut f = Finding::new(
            Entity::Passport,
            m.start()..m.end(),
            score,
            m.as_str(),
            NAME,
        )
        .note("định dạng hộ chiếu hiện hành CHƯA được xác minh: xem docs/verification.md");
        if letters.len() == 1 && "BCDNP".contains(letters) {
            score += 0.05;
            f = f.note(format!(
                "ký tự đầu `{letters}` khớp dải hộ chiếu Việt Nam thường gặp"
            ));
        }
        if let Some(n) = note {
            f = f.note(n);
        }
        f.score = score.clamp(0.0, 1.0);
        out.push(f);
    }
}

/// Số thẻ bảo hiểm y tế: 15 ký tự, `AA` + mức hưởng + mã tỉnh + 10 số BHXH.
///
/// Nguồn: Quyết định 1351/QĐ-BHXH. ⚠️ chưa đối chiếu bản gốc — xem
/// `docs/verification.md`.
///
/// Khác BHXH, thẻ BHYT có cấu trúc đủ chặt để tự đứng được: 15 ký tự với đúng
/// hai chữ cái đầu và mức hưởng 1–5 thì gần như không trùng với thứ gì khác,
/// nên không cần cổng từ khóa.
/// Mã thẻ BHYT bắt đầu tại `w`, ở dạng viết liền hoặc dạng in trên thẻ.
///
/// Thẻ BHYT thật **in cách nhóm**: `HC4 79 0123456789`, và ba nhóm ấy đúng là
/// ba phần của mã — hai chữ cái mã đối tượng cộng chữ số mức hưởng, hai chữ số
/// mã tỉnh, mười chữ số mã BHXH. Lượt tách từ cắt theo dấu cách, nên dạng này
/// ra ba token và không token nào dài 15 ký tự: cổng `w.raw.len() != 15` cũ bỏ
/// qua cả cách in chính thức của chính cái thẻ.
///
/// Trả về mã đã gộp và khoảng byte của nguyên văn.
fn health_card_span(text: &str, w: &Word<'_>) -> Option<(String, std::ops::Range<usize>)> {
    /// `AA4` + dấu cách + `79` + dấu cách + 10 chữ số.
    const GROUPED_LEN: usize = 17;

    if w.raw.len() == 15 {
        return Some((w.raw.to_string(), w.start..w.end));
    }
    if w.raw.len() != 3 {
        return None;
    }
    let b = text.as_bytes();
    let end = w.start + GROUPED_LEN;
    if end > b.len() {
        return None;
    }
    let s = &b[w.start..end];
    if s[3] != b' '
        || s[6] != b' '
        || !s[4..6].iter().all(u8::is_ascii_digit)
        || !s[7..].iter().all(u8::is_ascii_digit)
    {
        return None;
    }
    // Không cắt giữa một dãy dài hơn: `HC4 79 01234567890` không phải thẻ.
    if b.get(end).is_some_and(u8::is_ascii_alphanumeric) {
        return None;
    }
    let mut compact = String::with_capacity(15);
    compact.push_str(&text[w.start..w.start + 3]);
    compact.push_str(&text[w.start + 4..w.start + 6]);
    compact.push_str(&text[w.start + 7..end]);
    Some((compact, w.start..end))
}

fn health_cards(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for w in doc.words {
        if !w.has_digit {
            continue;
        }
        let Some((compact, span)) = health_card_span(doc.text, w) else {
            continue;
        };
        let Some(card) = crate::validate::inspect_health_card(&compact) else {
            continue;
        };
        let (b, note) = kw(doc, Entity::HealthInsurance, span.clone());
        let mut score = 0.55 + b;
        let mut f = Finding::new(
            Entity::HealthInsurance,
            span.clone(),
            score,
            &doc.text[span],
            NAME,
        )
        .with_normalized(compact.to_ascii_uppercase())
        .note(format!(
            "thẻ BHYT: mức hưởng {}, mã tỉnh {:02}, 10 số cuối là mã BHXH",
            card.benefit, card.province
        ));
        if card.group_known {
            score += 0.10;
            f = f.note(format!(
                "mã đối tượng `{}` nằm trong danh sách đã biết",
                card.group
            ));
        }
        if let Some(n) = note {
            f = f.note(n);
        }
        f.score = score.clamp(0.0, 1.0);
        out.push(f);
    }
}

/// Địa chỉ MAC: `00:1A:2B:3C:4D:5E` hoặc `00-1a-2b-3c-4d-5e`.
///
/// Không cần từ khóa: 17 ký tự xen kẽ hex và dấu ngăn là dạng rất riêng, hầu
/// như không trùng thứ gì khác trong văn bản tiếng Việt.
///
/// Ứng viên lấy từ lượt quét đã có — token hex đầu tiên — rồi mới kiểm trên một
/// cửa sổ 17 byte, nên không phải chạy regex qua toàn bộ văn bản.
fn mac_addresses(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    const MAC_LEN: usize = 17;
    let text = doc.text;
    let bytes = text.as_bytes();
    for w in doc.words {
        // Cặp hex đầu tiên: đúng 2 ký tự, và ngay sau là `:` hoặc `-`.
        if w.raw.len() != 2 || !w.raw.bytes().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        if w.start + MAC_LEN > bytes.len() {
            continue;
        }
        if !matches!(bytes.get(w.end), Some(b':') | Some(b'-')) {
            continue;
        }
        // Không bắt đầu giữa chừng một địa chỉ MAC dài hơn.
        if w.start > 0 && matches!(bytes[w.start - 1], b':' | b'-') {
            continue;
        }
        let end = w.start + MAC_LEN;
        let Some(cand) = text.get(w.start..end) else {
            continue;
        };
        if !crate::validate::is_mac_address(cand) {
            continue;
        }
        // Không được cắt giữa một token dài hơn.
        if bytes.get(end).is_some_and(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let (b, note) = kw(doc, Entity::DeviceId, w.start..end);
        let mut f = Finding::new(
            Entity::DeviceId,
            w.start..end,
            (0.65 + b).clamp(0.0, 1.0),
            cand,
            NAME,
        )
        .note("địa chỉ MAC: 6 cặp hex");
        if let Some(n) = note {
            f = f.note(n);
        }
        out.push(f);
    }
}

/// Địa chỉ IPv6.
///
/// Đi đường riêng, không dùng `DigitRun` như IPv4: IPv6 có dấu hai chấm và chữ
/// hex nên nó không bao giờ gộp thành một dãy chữ số. `eval/external` bắt được
/// thiếu sót này — `2001:db8:0:1234::9f2a` không ra thực thể nào.
///
/// Ứng viên là đoạn dài nhất chỉ gồm hex, `:` và `.` (chấm để nhận đuôi IPv4
/// nhúng, `::ffff:192.0.2.1`). Việc sàng để `is_ipv6_address` lo; ở đây chỉ
/// thêm điều kiện hai đầu không dính chữ, để không cắt giữa một token dài hơn.
fn ipv6_addresses(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    fn is_candidate_byte(b: u8) -> bool {
        b.is_ascii_hexdigit() || b == b':' || b == b'.'
    }

    let text = doc.text;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if !is_candidate_byte(bytes[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && is_candidate_byte(bytes[i]) {
            i += 1;
        }
        // Dấu chấm cuối câu bị nuốt vào ứng viên, vì `.` nằm trong tập ký tự để
        // nhận đuôi IPv4 nhúng (`::ffff:192.0.2.1`). Một địa chỉ IPv6 không bao
        // giờ kết thúc bằng `.`, nên cắt đi là an toàn — và nếu không cắt thì
        // `… là 2001:db8:0:1234::9f2a.` không khớp gì cả, đúng ca mà
        // `eval/external` hỏi.
        let mut end = i;
        while end > start && bytes[end - 1] == b'.' {
            end -= 1;
        }

        // Hai đầu không được là chữ/số ngoài tập ứng viên: `xyz2001:db8::1` thì
        // đoạn bắt được chỉ là phần đuôi, và đó không phải một địa chỉ.
        let left_ok = start == 0
            || !text[..start]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let right_ok = end == bytes.len()
            || !text[end..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        if !left_ok || !right_ok {
            continue;
        }

        let Some(cand) = text.get(start..end) else {
            continue;
        };
        if !crate::validate::is_ipv6_address(cand) {
            continue;
        }

        let (b, note) = kw(doc, Entity::IpAddress, start..end);
        let mut f = Finding::new(
            Entity::IpAddress,
            start..end,
            (0.50 + b).clamp(0.0, 1.0),
            cand,
            NAME,
        )
        .note("đúng dạng IPv6");
        if let Some(n) = note {
            f = f.note(n);
        }
        out.push(f);
    }
}
