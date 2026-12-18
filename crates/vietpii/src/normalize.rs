//! Chuẩn hóa văn bản tiếng Việt, giữ bảng ánh xạ về vị trí gốc.
//!
//! Văn bản thực tế trộn NFC và NFD ("ế" có thể là 1 hay 2 code point), trộn kiểu
//! gõ dấu cũ/mới, và hay bị mất dấu hoàn toàn ("Nguyễn" -> "Nguyen"). Để tìm được
//! trong mọi biến thể, engine tìm trên bản đã bỏ dấu + chữ thường; nhưng kết quả
//! phải trỏ về đúng byte trong văn bản **gốc** mà người dùng đưa vào.
//!
//! [`Normalized`] giữ cả hai: chuỗi đã chuẩn hóa và bảng ánh xạ byte -> byte.
//!
//! ```
//! # use vietpii::normalize::Normalized;
//! let n = Normalized::new("Anh Nguyễn Văn A");
//! assert_eq!(n.text(), "anh nguyen van a");
//! let span = n.to_original(4..10); // "nguyen"
//! assert_eq!(&"Anh Nguyễn Văn A"[span], "Nguyễn");
//! ```

use std::ops::Range;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::{decompose_canonical, decompose_compatible, is_combining_mark};

/// Văn bản đã bỏ dấu và chuyển chữ thường, kèm ánh xạ về văn bản gốc.
#[derive(Debug, Clone)]
pub struct Normalized {
    text: String,
    /// Với mỗi byte của `text`: byte bắt đầu của ký tự gốc sinh ra nó.
    starts: Vec<u32>,
    /// Với mỗi byte của `text`: byte kết thúc (exclusive) của ký tự gốc sinh ra nó.
    ends: Vec<u32>,
    /// Độ dài văn bản gốc, để ánh xạ span rỗng ở cuối.
    original_len: usize,
}

/// Chuyển một ký tự thành dạng cơ sở, bỏ dấu.
///
/// Dùng phân rã canonical của Unicode nên không phải tự bảo trì bảng dấu
/// tiếng Việt; chỉ `đ`/`Đ` phải xử lý riêng vì nó không phân rã được.
fn strip_char(c: char) -> Option<char> {
    // Lối tắt cho ASCII. Không phải tối ưu hoá sớm: ngữ liệu đo thực tế gần như
    // toàn ASCII, và mỗi phép kiểm phía dưới (dấu kết hợp, không hiện hình,
    // phân rã) đều trả lời "không" cho mọi byte ASCII. Mọi ký tự vô hình trong
    // `is_invisible` đều từ U+00AD trở lên, nên lối tắt này không bỏ sót cái nào.
    if c.is_ascii() {
        return Some(c.to_ascii_lowercase());
    }
    if is_combining_mark(c) || is_invisible(c) {
        return None;
    }
    let base = match c {
        // `Ð` U+00D0 (eth) và `ð` U+00F0 trông gần như hệt `Đ` U+0110 / `đ`
        // U+0111, và bộ gõ cùng bộ chuyển mã hay nhầm hai cặp này. Không xử lý
        // thì "Ðặng" lặng lẽ không khớp "Đặng", mà nhìn bằng mắt thì giống nhau.
        // Gặp thật khi nhập một bộ dữ liệu tên bên ngoài.
        'đ' | 'Đ' | 'ð' | 'Ð' => 'd',
        _ => {
            let mut first = None;
            decompose_canonical(c, |d| {
                if first.is_none() && !is_combining_mark(d) {
                    first = Some(d);
                }
            });
            let base = first.unwrap_or(c);
            // Dạng tương thích về đúng MỘT ký tự ASCII thì lấy ký tự ASCII ấy.
            //
            // Phân rã canonical không chạm tới chữ và số dạng fullwidth: `０`
            // U+FF10 không phân rã, nên `０９１２３４５６７８` không hề thành
            // `0912345678` và `digit_runs` thấy một dãy không có chữ số nào —
            // số điện thoại biến mất sạch, không phải điểm thấp. Cũng vậy với
            // `ＣＣＣＤ`, với `＠` U+FF20 trong email, và với dấu chấm fullwidth
            // `．` dùng làm dấu ngăn.
            //
            // Chốt "đúng một ký tự ASCII" là chỗ giữ cho phép này hẹp: `½`
            // U+00BD ra `1⁄2` (ba ký tự) và `㎡` U+33A1 ra `m2` (hai ký tự) nên
            // cả hai đi đường cũ, không làm một ký tự gốc nở ra nhiều ký tự
            // chuẩn hóa. Những gì lọt qua đều là ký tự mà người đọc vốn đã coi
            // là chữ ASCII đó.
            if !base.is_ascii() {
                let mut only = None;
                let mut many = false;
                decompose_compatible(base, |d| match only {
                    None => only = Some(d),
                    Some(_) => many = true,
                });
                if let Some(d) = only
                    && !many
                    && d.is_ascii()
                {
                    return Some(d.to_ascii_lowercase());
                }
            }
            base
        }
    };
    // `to_lowercase` của Unicode có thể sinh nhiều ký tự (ví dụ 'İ'); lấy ký tự
    // đầu để giữ quan hệ 1 ký tự gốc -> tối đa 1 ký tự chuẩn hóa.
    Some(base.to_lowercase().next().unwrap_or(base))
}

/// Ký tự định dạng không hiện hình, không mang nghĩa cho việc so khớp.
///
/// Đây là một lỗ che PII thật, không phải chuyện lý thuyết: một dấu nối mềm
/// `U+00AD` hay một khoảng trắng rộng-không `U+200B` lọt vào giữa `0912345678`
/// — Word chèn cái thứ nhất khi ngắt dòng, dán từ web hay sinh ra cái thứ hai —
/// thì `digit_runs` thấy hai nhóm `[4, 6]` thay vì một số mười chữ số, và số
/// điện thoại **mất hẳn** chứ không phải tụt điểm. Nhìn bằng mắt thì văn bản
/// trước và sau khi che giống hệt nhau, nên lỗi này lặng lẽ.
///
/// Bỏ hẳn chúng là đúng với chính luật mà `strip_char` đã theo cho dấu kết hợp:
/// cái gì không hiện lên thì không được đổi kết quả so khớp. Danh sách liệt kê
/// tay thay vì tra phạm trù `Cf` của Unicode, vì nó chỉ cần phủ những ký tự
/// **thật sự** đi lạc vào văn bản Việt (soạn thảo, dán web, xuất PDF), và liệt
/// kê tay thì đọc được và kiểm được.
pub(crate) fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'            // dấu nối mềm
            | '\u{200b}'..='\u{200f}' // rộng-không, nối/không nối, dấu chiều viết
            | '\u{2028}'..='\u{202e}' // ngắt dòng/đoạn, nhúng và ghi đè chiều viết
            | '\u{2060}'..='\u{2064}' // nối từ, dấu toán học vô hình
            | '\u{feff}' // dấu thứ tự byte
    )
}

/// Độ dài dãy escape `%XX` liền nhau bắt đầu tại `at`, tính theo byte gốc.
///
/// Gom cả dãy chứ không từng cái một, vì một ký tự tiếng Việt mã hóa thành
/// nhiều escape: `ầ` là `%E1%BA%A7`. Giải từng cái thì ra byte lẻ không thành
/// UTF-8 hợp lệ.
fn percent_run(bytes: &[u8], at: usize) -> usize {
    let mut n = 0;
    while at + n + 2 < bytes.len() + 1
        && bytes.get(at + n) == Some(&b'%')
        && bytes.get(at + n + 1).is_some_and(u8::is_ascii_hexdigit)
        && bytes.get(at + n + 2).is_some_and(u8::is_ascii_hexdigit)
    {
        n += 3;
    }
    n
}

fn hex_val(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => b - b'A' + 10,
    }
}

impl Normalized {
    /// Chuẩn hóa `original`.
    pub fn new(original: &str) -> Self {
        Self::build(original, false)
    }

    /// Chuẩn hóa `original`, giải cả percent-encoding (`%20`, `%E1%BA%A7`).
    ///
    /// Dùng cho log, query string, dữ liệu form — nơi PII đi qua dạng mã hóa.
    /// **Không** bật mặc định: `%` trong văn bản thường ("giảm 20%") là chuyện
    /// bình thường, và một công cụ che PII không nên âm thầm biến đổi input.
    ///
    /// Span của kết quả vẫn trỏ vào văn bản **gốc** (dạng còn mã hóa), nên che
    /// vẫn thay đúng những byte đó.
    pub fn new_decoding_percent(original: &str) -> Self {
        Self::build(original, true)
    }

    fn build(original: &str, decode_percent: bool) -> Self {
        let mut text = String::with_capacity(original.len());
        let mut starts = Vec::with_capacity(original.len());
        let mut ends = Vec::with_capacity(original.len());
        let bytes = original.as_bytes();
        let mut buf: Vec<u8> = Vec::new();

        let mut push = |base: char, s: u32, e: u32, text: &mut String| {
            let before = text.len();
            text.push(base);
            for _ in before..text.len() {
                starts.push(s);
                ends.push(e);
            }
        };

        let mut i = 0;
        while i < original.len() {
            if decode_percent && bytes[i] == b'%' {
                let run = percent_run(bytes, i);
                if run > 0 {
                    buf.clear();
                    for k in (i..i + run).step_by(3) {
                        buf.push(hex_val(bytes[k + 1]) << 4 | hex_val(bytes[k + 2]));
                    }
                    // Dãy nào không ra UTF-8 hợp lệ thì để nguyên, đừng đoán.
                    if let Ok(decoded) = std::str::from_utf8(&buf) {
                        let (s, e) = (i as u32, (i + run) as u32);
                        for c in decoded.chars() {
                            if let Some(base) = strip_char(c) {
                                push(base, s, e, &mut text);
                            }
                        }
                        i += run;
                        continue;
                    }
                }
            }
            let c = original[i..].chars().next().expect("biên ký tự hợp lệ");
            if let Some(base) = strip_char(c) {
                push(base, i as u32, (i + c.len_utf8()) as u32, &mut text);
            }
            i += c.len_utf8();
        }

        Self {
            text,
            starts,
            ends,
            original_len: original.len(),
        }
    }

    /// Chuỗi đã chuẩn hóa.
    #[inline]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Số byte của chuỗi đã chuẩn hóa.
    #[inline]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    /// Chuỗi chuẩn hóa rỗng.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Ánh xạ một span trên chuỗi chuẩn hóa về span trên văn bản gốc.
    ///
    /// Span trả về luôn nằm trên biên ký tự của văn bản gốc. Với span rỗng,
    /// kết quả là span rỗng ở vị trí tương ứng.
    pub fn to_original(&self, span: Range<usize>) -> Range<usize> {
        let start = span.start.min(self.text.len());
        let end = span.end.clamp(start, self.text.len());

        let os = match self.starts.get(start) {
            Some(&v) => v as usize,
            // start == len: đứng sau ký tự cuối cùng.
            None => self.original_len,
        };
        if start == end {
            return os..os;
        }
        let oe = self.ends[end - 1] as usize;
        os..oe.max(os)
    }

    /// Ánh xạ một vị trí byte trên chuỗi chuẩn hóa về byte bắt đầu tương ứng ở gốc.
    pub fn to_original_pos(&self, pos: usize) -> usize {
        self.to_original(pos..pos).start
    }

    /// Ánh xạ ngược: từ vị trí byte trên văn bản gốc về vị trí trên chuỗi chuẩn hóa.
    ///
    /// Trả về vị trí chuẩn hóa đầu tiên có ký tự nguồn bắt đầu từ `pos` trở đi.
    /// Dùng tìm nhị phân trên bảng ánh xạ (đã sắp tăng dần), nên không cấp phát
    /// và không phải chuẩn hóa lại một lần nữa.
    pub fn from_original(&self, pos: usize) -> usize {
        self.starts.partition_point(|&s| (s as usize) < pos)
    }
}

/// Chuyển chữ thường và đưa về NFC, **giữ nguyên dấu**.
///
/// Dùng để phân biệt những từ chỉ khác nhau ở dấu. Sau khi bỏ dấu, "Ngô" (họ)
/// trùng với "ngõ" (đường), "Xa" trùng "xã", "Tô" trùng "tổ" — nếu chỉ so khớp
/// bản đã bỏ dấu thì một cái tên biến thành một phần địa chỉ.
pub fn nfc_lower(s: &str) -> String {
    s.to_lowercase().nfc().collect()
}

/// Mức độ khớp giữa một đoạn văn bản gốc và các cách viết có dấu được chấp nhận.
///
/// - `1.0`: khớp đúng một cách viết có dấu (hoặc từ khóa vốn không có dấu).
/// - `0.5`: văn bản gốc **không có dấu nào**, nên không phân biệt được; vẫn tính
///   nhưng chỉ nửa điểm, vì "duong" có thể là "đường" mà cũng có thể là "dương".
/// - `0.0`: văn bản gốc có dấu, và dấu đó cho ra một từ khác.
pub fn accent_confidence(original: &str, accepted: &[&str]) -> f32 {
    if accepted
        .iter()
        .any(|a| lower_nfc(a).eq(lower_nfc(original)))
    {
        return 1.0;
    }
    // Văn bản gốc không có dấu nào: bản chữ thường trùng bản đã bỏ dấu.
    if lower_nfc(original).eq(original.chars().filter_map(strip_char)) {
        return 0.5;
    }
    0.0
}

/// Như [`accent_confidence`], nhưng cho người gọi đã có sẵn hai thứ.
///
/// - `accepted` **đã** ở dạng `nfc_lower`, nên khỏi chuẩn hóa lại. Bản kia gọi
///   `lower_nfc` trên cả hai phía, tức chuẩn hóa lại dữ liệu vốn đã chuẩn hóa,
///   một lần cho MỖI dạng được chấp nhận.
/// - `folded` là dạng đã bỏ dấu của `original`, thường có sẵn ở `Word::folded`,
///   nên phép kiểm "gốc không có dấu nào" thành một so sánh thẳng.
///
/// Không cấp phát. Nằm trên đường quét token nên hai điều trên đáng kể: đổi sang
/// bản này lấy lại được tốc độ đã mất khi bắt đầu xét dấu.
pub fn accent_confidence_prepared(original: &str, folded: &str, accepted: &[String]) -> f32 {
    if accepted.iter().any(|a| lower_nfc(original).eq(a.chars())) {
        return 1.0;
    }
    if lower_nfc(original).eq(folded.chars()) {
        return 0.5;
    }
    0.0
}

/// Chữ thường + NFC dưới dạng iterator, không cấp phát.
///
/// Hàm này nằm trên đường nóng (gọi cho từng tín hiệu địa chỉ và từng token tên
/// người), nên bản cấp phát `String` làm chậm đáng kể.
fn lower_nfc(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(char::to_lowercase).nfc()
}

/// Bỏ dấu và chuyển chữ thường một chuỗi, không giữ ánh xạ.
///
/// Dùng khi chỉ cần so khớp (tra từ điển, gộp bí danh), không cần vị trí.
pub fn fold(s: &str) -> String {
    s.chars().filter_map(strip_char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_vietnamese_diacritics() {
        assert_eq!(fold("Nguyễn Thị Ánh Tuyết"), "nguyen thi anh tuyet");
        assert_eq!(fold("Đặng Đình Đức"), "dang dinh duc");
        // `Ð` U+00D0 (eth), không phải `Đ` U+0110 — mắt thường không phân biệt được.
        assert_eq!(fold("Ðặng Ðình Ðức"), "dang dinh duc");
        assert_eq!(fold("Ðỗ"), fold("Đỗ"));
        assert_eq!(fold("Phố Lãn Ông, Hoàn Kiếm"), "pho lan ong, hoan kiem");
    }

    #[test]
    fn invisible_formatting_characters_vanish() {
        // Dấu nối mềm của Word và khoảng trắng rộng-không của web: mắt không
        // thấy, nên so khớp cũng không được thấy.
        assert_eq!(fold("Nguy\u{00ad}ễn V\u{200b}ăn A"), "nguyen van a");
        assert_eq!(fold("0912\u{200b}345678"), "0912345678");
        assert_eq!(fold("a\u{200d}b\u{feff}c"), "abc");
        // Span gốc vẫn phải bao trọn ký tự vô hình, nếu không thì che hụt byte.
        let original = "0912\u{200b}345678";
        let n = Normalized::new(original);
        assert_eq!(n.text(), "0912345678");
        assert_eq!(n.to_original(0..10), 0..original.len());
    }

    #[test]
    fn fullwidth_forms_fold_to_ascii() {
        assert_eq!(fold("０９１２３４５６７８"), "0912345678");
        assert_eq!(fold("ＣＣＣＤ"), "cccd");
        assert_eq!(fold("ａ＠ｂ．ｃｏｍ"), "a@b.com");
        // Hẹp có chủ ý: dạng tương thích dài hơn một ký tự thì để nguyên, nên
        // một ký tự gốc không nở ra nhiều ký tự chuẩn hóa.
        assert_eq!(fold("½"), "½");
        assert_eq!(fold("㎡"), "㎡");
    }

    #[test]
    fn nfc_and_nfd_fold_the_same() {
        // "ế" dạng precomposed vs dạng e + U+0302 + U+0301
        let nfc = "Lê Bế";
        let nfd = "Le\u{0302}\u{0301} Be\u{0302}\u{0301}";
        assert_eq!(fold("Lế Bế"), fold(nfd));
        assert_eq!(fold(nfc), "le be");
    }

    #[test]
    fn accent_confidence_separates_lookalikes() {
        // "ngõ" (đường) và "Ngô" (họ) chỉ khác nhau ở dấu.
        assert_eq!(accent_confidence("Ngõ", &["ngõ"]), 1.0);
        assert_eq!(accent_confidence("ngõ", &["ngõ"]), 1.0);
        assert_eq!(accent_confidence("Ngô", &["ngõ"]), 0.0);
        assert_eq!(accent_confidence("Tô", &["tổ"]), 0.0);
        assert_eq!(accent_confidence("Xá", &["xã"]), 0.0);
        // "Xa" (họ) không có dấu nào, nên thật sự không phân biệt được với "xã":
        // nửa điểm là câu trả lời trung thực, không phải 0.
        assert_eq!(accent_confidence("Xa", &["xã"]), 0.5);
        assert_eq!(accent_confidence("Huệ", &["huế"]), 0.0);
        // Viết không dấu: không phân biệt được, tính nửa điểm.
        assert_eq!(accent_confidence("ngo", &["ngõ"]), 0.5);
        assert_eq!(accent_confidence("DUONG", &["đường"]), 0.5);
        // Từ khóa vốn không có dấu.
        assert_eq!(accent_confidence("TP", &["tp"]), 1.0);
    }

    #[test]
    fn nfc_lower_keeps_diacritics() {
        assert_eq!(nfc_lower("NGÕ"), "ngõ");
        assert_eq!(nfc_lower("Ho\u{0300}a"), nfc_lower("Hòa"));
    }

    #[test]
    fn maps_back_to_original_bytes() {
        let original = "CCCD của Nguyễn Văn Ánh là 001199012345";
        let n = Normalized::new(original);
        let idx = n.text().find("nguyen van anh").unwrap();
        let span = n.to_original(idx..idx + "nguyen van anh".len());
        assert_eq!(&original[span], "Nguyễn Văn Ánh");
    }

    #[test]
    fn maps_back_with_decomposed_input() {
        let original = "Ho\u{0300}a Bi\u{0300}nh 0987654321";
        let n = Normalized::new(original);
        assert_eq!(n.text(), "hoa binh 0987654321");
        let idx = n.text().find("hoa binh").unwrap();
        let span = n.to_original(idx..idx + "hoa binh".len());
        assert_eq!(&original[span], "Ho\u{0300}a Bi\u{0300}nh");
    }

    #[test]
    fn empty_and_edge_spans() {
        let n = Normalized::new("abc");
        assert_eq!(n.to_original(0..0), 0..0);
        assert_eq!(n.to_original(3..3), 3..3);
        assert_eq!(n.to_original(0..3), 0..3);
        // span vượt biên bị kẹp lại thay vì panic
        assert_eq!(n.to_original(2..99), 2..3);
        let empty = Normalized::new("");
        assert_eq!(empty.to_original(0..0), 0..0);
    }

    #[test]
    fn combining_marks_alone_vanish() {
        let n = Normalized::new("a\u{0301}\u{0302}b");
        assert_eq!(n.text(), "ab");
        let span = n.to_original(0..2);
        // span gốc phải bao cả hai dấu kết hợp
        assert_eq!(span, 0..6);
    }
}
