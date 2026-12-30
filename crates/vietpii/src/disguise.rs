//! Bản thường của một văn bản có ký tự **trông như thường mà không phải**.
//!
//! Dấu cách rộng-không chen giữa một số thẻ, chữ số fullwidth từ bộ gõ tiếng Nhật,
//! chữ `O` thay số `0`, chữ có dấu và dấu xuống dòng bị JSON viết thành
//! `\u1ed3`, `\n`, dấu thanh gõ tách rời chữ (NFD): người đọc không thấy khác, còn mọi mẫu khớp trên văn bản gốc
//! thì trượt. Thay vì dạy từng recognizer, engine phân tích bản thường rồi trả vị trí
//! về văn bản gốc. Văn bản không có gì để đổi thì chỉ tốn một lượt nhìn byte.

use crate::normalize::is_mark;
use unicode_normalization::UnicodeNormalization;

/// Bản thường và đường về văn bản gốc.
pub(crate) struct Plain {
    pub text: String,
    /// Các đoạn liền mạch, sắp theo vị trí trong `text`.
    segments: Vec<Segment>,
}

struct Segment {
    plain: usize,
    original: usize,
    /// Số byte gốc của một ký tự đã thay; `None` là đoạn chép nguyên.
    replaced: Option<usize>,
}

impl Plain {
    /// Dựng bản thường, hoặc `None` khi văn bản vốn đã thường.
    pub fn of(text: &str) -> Option<Self> {
        let (special, letter_o) = suspicious(text.as_bytes());
        if !special && !letter_o {
            return None;
        }
        let mut out = Self {
            text: String::with_capacity(text.len()),
            segments: vec![Segment {
                plain: 0,
                original: 0,
                replaced: None,
            }],
        };
        let mut changed = false;
        if special {
            let mut before = None;
            let mut resume = 0;
            let quoted = text.contains('"');
            // Chỗ hết dãy ký tự ẩn đang đi qua, và ký tự đứng ở đó.
            let mut visible = (0, None);
            while let Some(c) = text[resume..].chars().next() {
                // Chép một lèo tới byte đầu tiên có thể mở đầu một ký tự phải đổi.
                let b = text.as_bytes();
                let run = b[resume..]
                    .iter()
                    .take_while(|b| !opens_special(**b))
                    .count();
                if run > 0 {
                    let copied = &text[resume..resume + run];
                    out.text.push_str(copied);
                    before = copied.chars().next_back();
                    resume += run;
                    continue;
                }
                let at = resume;
                let end = at + c.len_utf8();
                resume = end;
                if c == '\\'
                    && let Some((letter, len)) = escaped(&text.as_bytes()[at..])
                    && (letter as u32 >= 0x80 || quoted || !in_a_path(text, at, at + len))
                {
                    resume = at + len;
                    if is_mark(letter) && out.compose(letter, resume) {
                        before = out.text.chars().next_back();
                        changed = true;
                        continue;
                    }
                    out.jump(at, Some(len));
                    out.text.push(letter);
                    out.jump(resume, None);
                    before = Some(letter);
                    changed = true;
                    continue;
                }
                if is_mark(c) && out.compose(c, end) {
                    before = out.text.chars().next_back();
                    changed = true;
                    continue;
                }
                if is_droppable(c) {
                    if end > visible.0 {
                        let next = text[end..].char_indices().find(|(_, c)| !is_droppable(*c));
                        visible = (
                            next.map_or(text.len(), |(n, _)| end + n),
                            next.map(|(_, c)| c),
                        );
                    }
                    if !separates(before, visible.1) {
                        out.jump(end, None);
                        changed = true;
                        continue;
                    }
                }
                before = Some(c);
                if let Some(ascii) = halfwidth(c) {
                    out.jump(at, Some(c.len_utf8()));
                    out.text.push(ascii);
                    out.jump(end, None);
                    changed = true;
                } else {
                    out.text.push(c);
                }
            }
        } else {
            out.text.push_str(text);
        }
        // Cùng độ dài byte nên không cần thêm đoạn nào.
        changed |= letter_o && zero_for_letter_o(&mut out.text);
        changed.then_some(out)
    }

    fn jump(&mut self, original: usize, replaced: Option<usize>) {
        let plain = self.text.len();
        if self.segments.last().is_some_and(|s| s.plain == plain) {
            self.segments.pop();
        }
        self.segments.push(Segment {
            plain,
            original,
            replaced,
        });
    }

    /// Ghép một dấu rời, hết ở byte gốc `end`, vào chữ vừa chép. `false` khi không có chữ nào
    /// dựng sẵn cho cặp ấy.
    fn compose(&mut self, mark: char, end: usize) -> bool {
        let Some(letter) = self.text.chars().next_back().filter(|c| c.is_alphabetic()) else {
            return false;
        };
        let mut composed = [letter, mark].into_iter().nfc();
        let (Some(whole), None) = (composed.next(), composed.next()) else {
            return false;
        };
        let at = self.text.len() - letter.len_utf8();
        let segment = self.segment_at(at);
        let original = segment.original + (at - segment.plain);
        self.text.truncate(at);
        while self.segments.last().is_some_and(|s| s.plain > at) {
            self.segments.pop();
        }
        self.jump(original, Some(end - original));
        self.text.push(whole);
        self.jump(end, None);
        true
    }

    fn segment_at(&self, plain: usize) -> &Segment {
        let i = self.segments.partition_point(|s| s.plain <= plain);
        &self.segments[i.saturating_sub(1)]
    }

    /// Đưa một span khác rỗng về văn bản gốc.
    pub fn to_original(&self, start: usize, end: usize) -> (usize, usize) {
        let s = self.segment_at(start);
        // Hỏi theo byte **cuối** của span, để ký tự ẩn ngay sau nó không bị kéo vào.
        let e = self.segment_at(end - 1);
        (
            s.original + (start - s.plain),
            e.original + e.replaced.unwrap_or(end - e.plain),
        )
    }
}

/// Có ký tự phải bỏ hay thay, và có chữ `O` đứng ở chỗ của số `0`, không.
///
/// Mỗi khúc được lọc bằng một phép gộp không rẽ nhánh, để trình biên dịch xử lý nhiều
/// byte một lần; chỉ khúc có byte đáng ngờ mới bị soi từng vị trí. Dấu câu thường
/// (`–`, `“`, `•`) chung byte dẫn với ký tự ẩn, nên lọc theo byte dẫn thôi thì văn
/// bản nào cũng bị chép lại: đo được chậm 26%.
fn suspicious(b: &[u8]) -> (bool, bool) {
    const CHUNK: usize = 64;
    let (mut special, mut letter_o) = (false, false);
    for (n, chunk) in b.chunks(CHUNK).enumerate() {
        let hit = chunk.iter().fold(false, |acc, &x| acc | opens_special(x));
        let next = &b[(n * CHUNK + 1).min(b.len())..];
        let o = chunk.iter().zip(next).fold(false, |acc, (&x, &y)| {
            acc | ((x | 0x20 == b'o') & (y.wrapping_sub(b'0') < 10))
        });
        if !hit && !o {
            continue;
        }
        for i in n * CHUNK..n * CHUNK + chunk.len() {
            special |= hit && is_special(&b[i..]);
            letter_o |= o
                && b[i] | 0x20 == b'o'
                && b.get(i + 1).is_some_and(u8::is_ascii_digit)
                && !i
                    .checked_sub(1)
                    .is_some_and(|p| b[p].is_ascii_alphabetic() || b[p] >= 0x80);
        }
        if special && letter_o {
            break;
        }
    }
    (special, letter_o)
}

/// Byte đầu của mọi ký tự mà [`is_special`] nhận.
#[inline(always)]
fn opens_special(b: u8) -> bool {
    (b == b'\\') | (b == 0xC2) | (b == 0xCC) | (b == 0xCD) | (b == 0xE2) | (b == 0xE3) | (b == 0xEF)
}

/// `b` mở đầu bằng một ký tự mà [`is_droppable`] hay [`halfwidth`] sẽ đụng tới.
fn is_special(b: &[u8]) -> bool {
    if b[0] == b'\\' {
        return escaped(b).is_some();
    }
    matches!(
        b,
        [0xC2, 0xAD, ..]
            | [0xCC, ..]
            | [0xCD, 0x80..=0xAF, ..]
            | [0xE2, 0x80, 0x8B..=0x8F | 0xAA..=0xAE, ..]
            | [0xE2, 0x81, 0xA0..=0xA4, ..]
            | [0xE3, 0x80, 0x80, ..]
            | [0xEF, 0xBB, 0xBF, ..]
            | [0xEF, 0xBC | 0xBD, ..]
    )
}

/// `\u1ed3`: chữ có dấu trong JSON chỉ dùng ASCII, và số byte của nó. JSON lồng trong JSON
/// thì có nhiều gạch chéo hơn.
fn escaped(b: &[u8]) -> Option<(char, usize)> {
    let slashes = b.iter().take(4).take_while(|x| **x == b'\\').count();
    let space = match b.get(slashes)? {
        b'n' => Some('\n'),
        b'r' => Some('\r'),
        b't' => Some('\t'),
        _ => None,
    };
    if let Some(c) = space {
        return Some((c, slashes + 1));
    }
    let [b'u', hex @ ..] = b.get(slashes..slashes + 5)? else {
        return None;
    };
    let code = hex
        .iter()
        .try_fold(0, |n, h| Some(n * 16 + char::from(*h).to_digit(16)?))?;
    // Chữ Latinh có dấu và dấu rời; những thứ khác không giúp nhận ra điều gì.
    matches!(code, 0xC0..=0x24F | 0x300..=0x36F | 0x1E00..=0x1EFF)
        .then(|| char::from_u32(code))?
        .map(|c| (c, slashes + 5))
}

/// `CORP\nguyenvana`, `C:\temp`: gạch chéo của đường dẫn. Trong JSON thì luôn có dấu
/// nháy kép ở đâu đó, nên bên gọi chỉ hỏi khi không thấy dấu nào.
fn in_a_path(text: &str, at: usize, end: usize) -> bool {
    let b = text.as_bytes();
    at.checked_sub(1)
        .is_some_and(|p| b[p].is_ascii_alphanumeric() || matches!(b[p], b':' | b'\\'))
        && b.get(end).is_some_and(u8::is_ascii_lowercase)
}

/// Ký tự không hiện hình, trừ dấu ngắt dòng và ngắt đoạn: chúng có nghĩa.
fn is_droppable(c: char) -> bool {
    crate::normalize::is_invisible(c) && !matches!(c, '\u{2028}' | '\u{2029}')
}

/// `Nguyễn Văn An⟨ẩn⟩0912345678`: giữa chữ và số thì ký tự ẩn là chỗ duy nhất còn lại
/// của ranh giới, nên bỏ nó đi là dán hai giá trị vào nhau.
fn separates(before: Option<char>, after: Option<char>) -> bool {
    let (Some(a), Some(b)) = (before, after) else {
        return false;
    };
    a.is_alphabetic() && b.is_numeric() || a.is_numeric() && b.is_alphabetic()
}

fn halfwidth(c: char) -> Option<char> {
    match c {
        '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0),
        '\u{3000}' => Some(' '),
        _ => None,
    }
}

/// `CCCD: O79…`, `sđt o912…`: chữ `O` gõ thay số `0`.
///
/// Chỉ đổi khi đổi xong thì ra đúng độ dài của số di động (10) hay số định danh (12)
/// mở đầu bằng `0`, và có không quá ba chữ `O`. Mã như `O12345` hay `PO2024` giữ nguyên.
fn zero_for_letter_o(text: &mut String) -> bool {
    let b = text.as_bytes();
    let is_o = |x: u8| x | 0x20 == b'o';
    let mut at = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let starts = (is_o(b[i]) || b[i] == b'0')
            && !text[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '-' | '/'));
        if !starts {
            i += 1;
            continue;
        }
        let (mut j, mut n, mut os) = (i, 0, Vec::new());
        while j < b.len() {
            if is_o(b[j]) {
                os.push(j);
                n += 1;
            } else if b[j].is_ascii_digit() {
                n += 1;
            } else if !(matches!(b[j], b' ' | b'.' | b'-')
                && b.get(j + 1).is_some_and(u8::is_ascii_digit))
            {
                break;
            }
            j += 1;
        }
        let ends = !text[j..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if ends && matches!(n, 10 | 12) && (1..=3).contains(&os.len()) {
            at.append(&mut os);
        }
        i = j.max(i + 1);
    }
    if at.is_empty() {
        return false;
    }
    let mut bytes = std::mem::take(text).into_bytes();
    for i in at {
        bytes[i] = b'0';
    }
    // Chỉ thay một byte ASCII bằng một byte ASCII, nên vẫn là UTF-8.
    *text = String::from_utf8(bytes).unwrap_or_default();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn back(original: &str, needle: &str) -> String {
        let p = Plain::of(original).expect("có thứ để đổi");
        let at = p.text.find(needle).expect("bản thường có giá trị");
        let (s, e) = p.to_original(at, at + needle.len());
        original[s..e].to_string()
    }

    #[test]
    fn ordinary_text_is_not_copied() {
        for t in [
            "",
            "Nguyễn Văn An 0912345678",
            "“STK” – 123 • hết…",
            "PO2024 zoom2 O12345",
        ] {
            assert!(Plain::of(t).is_none(), "{t}");
        }
    }

    /// Hai cách nhận ra một ký tự cần đổi, theo byte và theo `char`, phải nói cùng một điều.
    #[test]
    fn the_byte_filter_agrees_with_the_char_rules() {
        for c in ('\u{80}'..='\u{ffff}').filter(|c| !('\u{ff00}'..='\u{ff7f}').contains(c)) {
            let want = is_droppable(c) || halfwidth(c).is_some() || is_mark(c);
            assert_eq!(
                is_special(c.to_string().as_bytes()),
                want,
                "U+{:04X}",
                c as u32
            );
        }
        for c in '\u{ff01}'..='\u{ff5e}' {
            assert!(is_special(c.to_string().as_bytes()));
        }
    }

    /// Ký tự cần đổi nằm vắt qua ranh giới hai khúc vẫn phải bị thấy.
    #[test]
    fn chunk_edges_hide_nothing() {
        for pad in 55..75 {
            let a = " ".repeat(pad);
            assert!(Plain::of(&format!("{a}1\u{200b}2")).is_some(), "{pad}");
            assert!(Plain::of(&format!("{a}O912345678")).is_some(), "{pad}");
        }
    }

    #[test]
    fn spans_come_back_to_the_original_bytes() {
        assert_eq!(
            back("a C12\u{200b}34567\u{200b} b", "C1234567"),
            "C12\u{200b}34567"
        );
        assert_eq!(back("số ０９１２ nhé", "0912"), "０９１２");
        assert_eq!(back("\u{feff}số O912345678", "0912345678"), "O912345678");
    }

    #[test]
    fn a_hidden_boundary_between_a_word_and_a_number_survives() {
        let p = Plain::of("\u{feff}An\u{200b}0912345678").unwrap();
        assert_eq!(p.text, "An\u{200b}0912345678");
    }
}
