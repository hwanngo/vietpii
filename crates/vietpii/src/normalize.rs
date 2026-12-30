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
use std::sync::LazyLock;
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
    /// Với mỗi khối [`BLOCK`] byte của văn bản gốc: vị trí chuẩn hóa đầu tiên thuộc khối đó
    /// trở đi, để [`Normalized::from_original`] chỉ phải tìm trong một khối.
    blocks: Vec<u32>,
    /// Có token nào viết chữ thường rồi chữ hoa ngay sau không ("nhUNG").
    any_internal_caps: bool,
    /// Độ dài văn bản gốc, để ánh xạ span rỗng ở cuối.
    original_len: usize,
}

/// Biên của một token chữ-số, chỉ gồm số: không mượn chuỗi nào.
///
/// Việc tách token đi chung lượt với chuẩn hóa vì cả hai duyệt **đúng một dãy
/// ký tự**: chuẩn hóa đọc từng ký tự gốc rồi sinh ra ký tự đã bỏ dấu, còn tách
/// token chỉ hỏi ký tự đã bỏ dấu ấy có phải chữ-số không. Tách rời thì văn bản
/// bị duyệt ba lượt — một lượt chuẩn hóa, một lượt đếm trước số token, một lượt
/// tách — và mỗi token còn phải tra ngược bảng ánh xạ cùng quét lại nguyên văn
/// để biết nó có viết hoa không. Xem mục 44 của `docs/verification.md`.
///
/// Dùng `u32` chứ không `usize`: một văn bản trên 4 GB không phải thứ engine này
/// nhận, và mỗi token tiết kiệm 16 byte thì trên 2 MB văn bản — 358 nghìn token —
/// là 5,7 MB.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TokenSpan {
    /// Byte bắt đầu trong văn bản gốc.
    pub start: u32,
    /// Byte kết thúc trong văn bản gốc.
    pub end: u32,
    /// Byte bắt đầu trong chuỗi đã chuẩn hóa.
    pub nstart: u32,
    /// Byte kết thúc trong chuỗi đã chuẩn hóa.
    pub nend: u32,
    /// Chữ đầu viết hoa.
    pub capitalized: bool,
    /// Toàn bộ chữ cái viết hoa, và có hơn một chữ cái.
    pub all_caps: bool,
    /// Có chứa chữ số.
    pub has_digit: bool,
    /// Có chữ thường rồi chữ hoa ngay sau ("nhUNG").
    ///
    /// Người viết không tạo ra dạng này; nó là dấu vết của dữ liệu bị máy làm
    /// hỏng chữ hoa, và `person` dùng nó để nới luật dựng dãy tên. Tính ở đây
    /// vì lượt này đã có sẵn dạng cơ sở của từng ký tự: hỏi hoa/thường trên đó
    /// là hai phép so sánh, còn `person` hỏi trên nguyên văn có dấu thì mỗi ký
    /// tự là một phép tìm bảng Unicode, cho **mỗi token của mỗi cửa sổ**.
    pub internal_caps: bool,
}

/// Một ký tự vừa được sinh ra, cùng chỗ nó đứng ở cả hai phía.
#[derive(Clone, Copy)]
struct Emitted {
    /// Ký tự đã bỏ dấu, đã hạ chữ thường — thứ nằm trong chuỗi chuẩn hóa.
    norm: char,
    /// Dạng cơ sở, còn giữ hoa/thường: xem [`strip_char_cased`].
    base: char,
    /// Khoảng byte trên chuỗi chuẩn hóa.
    nstart: u32,
    nend: u32,
    /// Khoảng byte của ký tự gốc trên văn bản gốc.
    start: u32,
    end: u32,
}

/// Trạng thái của token đang mở, trong lượt quét gộp.
///
/// Nuôi dần bốn cờ từ **ký tự nguồn** đang đi qua, thay vì quét lại nguyên văn
/// của token sau khi đã biết biên của nó. Ký tự bị bỏ (dấu kết hợp, ký tự không
/// hiện hình) không ảnh hưởng ba cờ đầu: chúng không phải chữ cái, nên đếm hay
/// không đếm cũng vậy. Với `internal_caps` thì chúng **có** đổi câu trả lời, và
/// đổi theo chiều đúng hơn: xem mục 44 của `docs/verification.md`.
#[derive(Default)]
struct TokenScan {
    open: bool,
    start: u32,
    end: u32,
    nstart: u32,
    nend: u32,
    letters: u32,
    all_upper: bool,
    capitalized: bool,
    has_digit: bool,
    internal_caps: bool,
    prev_lower: bool,
    /// Có token NÀO trong cả văn bản hỏng chữ hoa không.
    any_internal_caps: bool,
    /// Vừa gặp một dấu nháy đơn bên trong token, chưa biết nó nối hay ngăn.
    pending_apostrophe: bool,
}

impl TokenScan {
    /// Nhận một ký tự vừa sinh ra.
    ///
    /// Cờ hoa/thường đọc `c.base` chứ không đọc ký tự gốc: xem
    /// [`strip_char_cased`]. `#[inline(always)]` vì hàm này chạy một lần cho mỗi
    /// ký tự của văn bản và trạng thái của nó phải nằm trong thanh ghi. Thiếu nó
    /// — cùng với việc đặt trước dung lượng cho `out` — thì cả phép gộp **lỗ**:
    /// 73,6 → 76,7 ms trên 2 MB, tức chậm hơn bản chưa gộp. Hai thứ đó cộng lại
    /// đưa về 68,2 ms.
    #[inline(always)]
    fn feed(&mut self, c: Emitted, out: &mut Vec<TokenSpan>) {
        let Emitted {
            norm: nc,
            base,
            nstart: ns,
            nend: ne,
            start: os,
            end: oe,
        } = c;
        let word_char = if nc.is_ascii() {
            nc.is_ascii_alphanumeric()
        } else {
            nc.is_alphanumeric()
        };
        if word_char {
            // Dấu nháy chỉ nối khi sau nó còn **chữ**. Sau nó là chữ số thì nó
            // là dấu ngăn, và chữ số ấy mở một token mới.
            if self.open && self.pending_apostrophe && !nc.is_alphabetic() {
                self.close(out);
            }
            if !self.open {
                self.open = true;
                self.start = os;
                self.nstart = ns;
                self.letters = 0;
                self.all_upper = true;
                self.capitalized = base.is_uppercase();
                self.has_digit = false;
                self.internal_caps = false;
                self.prev_lower = false;
            }
            self.pending_apostrophe = false;
            self.nend = ne;
            self.end = oe;
            if base.is_alphabetic() {
                self.letters += 1;
                if base.is_uppercase() {
                    if self.prev_lower {
                        self.internal_caps = true;
                    }
                } else {
                    self.all_upper = false;
                }
            }
            self.prev_lower = base.is_lowercase();
            if nc.is_ascii_digit() {
                self.has_digit = true;
            }
        } else if self.open && (nc == '\'' || nc == '\u{2019}') {
            // Nháy đơn nằm **giữa hai chữ** là một phần của từ, không phải dấu
            // ngăn: tên của người Ê Đê, Cơ Ho, Cơ Tu dùng nó bên trong một
            // thành tố — `H'Hen`, `K'Brồi`, `Bh'riu`. Tách ở đây thì dãy token
            // đứt ngay giữa tên, và cả cái tên biến mất khỏi kết quả.
            //
            // Hai nháy liền nhau thì cái thứ nhất đã không nối được gì: đóng.
            if self.pending_apostrophe {
                self.close(out);
            } else {
                self.pending_apostrophe = true;
            }
        } else if self.open {
            self.close(out);
        }
    }

    /// Một dấu kết hợp ở `start..end`: nó thuộc về chữ ngay trước, nếu có.
    #[cold]
    fn extend(&mut self, start: u32, end: u32, ends: &mut [u32]) {
        let last = ends.last().copied();
        if last != Some(start) {
            return;
        }
        for e in ends.iter_mut().rev().take_while(|e| **e == start) {
            *e = end;
        }
        if self.open && self.end == start {
            self.end = end;
        }
    }

    fn close(&mut self, out: &mut Vec<TokenSpan>) {
        out.push(TokenSpan {
            start: self.start,
            end: self.end,
            nstart: self.nstart,
            nend: self.nend,
            capitalized: self.capitalized,
            all_caps: self.letters > 1 && self.all_upper,
            has_digit: self.has_digit,
            internal_caps: self.internal_caps,
        });
        self.any_internal_caps |= self.internal_caps;
        self.open = false;
        self.pending_apostrophe = false;
    }

    /// Hết văn bản: token đang mở vẫn là một token.
    fn finish(&mut self, out: &mut Vec<TokenSpan>) {
        if self.open {
            self.close(out);
        }
    }
}

/// Chuyển một ký tự thành dạng cơ sở, bỏ dấu.
///
/// Dùng phân rã canonical của Unicode nên không phải tự bảo trì bảng dấu
/// tiếng Việt; chỉ `đ`/`Đ` phải xử lý riêng vì nó không phân rã được.
fn strip_char(c: char) -> Option<char> {
    strip_char_cased(c).map(|(_, lower)| lower)
}

/// Như [`strip_char`], nhưng trả về **cả** dạng cơ sở chưa hạ chữ thường.
///
/// Dạng cơ sở ấy là chỗ duy nhất còn giữ thông tin hoa/thường sau khi bỏ dấu,
/// và với văn bản Việt nó gần như luôn là một chữ ASCII: `Ễ` ra `E`, `Đ` ra `D`,
/// `Ａ` ra `A`. Hỏi `is_uppercase` và `is_alphabetic` trên nó là hai phép so
/// sánh, còn hỏi trên ký tự có dấu là một phép tìm nhị phân trong bảng Unicode.
///
/// Khoảng ba phần mười ký tự của văn xuôi tiếng Việt mang dấu, nên khác biệt ấy
/// đo được **14,9 ms trên 2 MB** — hơn một phần năm toàn bộ thời gian phân tích.
/// Xem mục 44 của `docs/verification.md`.
#[inline(always)]
fn strip_char_cased(c: char) -> Option<(char, char)> {
    // Lối tắt cho ASCII. Không phải tối ưu hoá sớm: ngữ liệu đo thực tế gần như
    // toàn ASCII, và mỗi phép kiểm phía dưới (dấu kết hợp, không hiện hình,
    // phân rã) đều trả lời "không" cho mọi byte ASCII. Mọi ký tự vô hình trong
    // `is_invisible` đều từ U+00AD trở lên, nên lối tắt này không bỏ sót cái nào.
    if c.is_ascii() {
        return Some((c, c.to_ascii_lowercase()));
    }
    // Chữ có dấu của tiếng Việt nằm trọn trong hai khối này, và phân rã từng ký tự
    // theo bảng Unicode từng chiếm khoảng một phần mười thời gian phân tích.
    let i = c as usize;
    if i < LATIN_END {
        STRIPPED.0[i]
    } else if (VIET_START..VIET_END).contains(&i) {
        STRIPPED.1[i - VIET_START]
    } else {
        strip_by_unicode(c)
    }
}

const LATIN_END: usize = 0x370;
const VIET_START: usize = 0x1E00;
const VIET_END: usize = 0x1F00;

/// Kết quả của [`strip_by_unicode`] tính sẵn cho Latin, dấu kết hợp, và Latin mở rộng.
#[allow(clippy::type_complexity)]
static STRIPPED: LazyLock<(
    [Option<(char, char)>; LATIN_END],
    [Option<(char, char)>; VIET_END - VIET_START],
)> = LazyLock::new(|| {
    let at = |i: usize| char::from_u32(i as u32).and_then(strip_by_unicode);
    (
        std::array::from_fn(at),
        std::array::from_fn(|i| at(VIET_START + i)),
    )
});

fn strip_by_unicode(c: char) -> Option<(char, char)> {
    if is_combining_mark(c) || is_invisible(c) {
        return None;
    }
    let base = match c {
        // `Ð` U+00D0 (eth) và `ð` U+00F0 trông gần như hệt `Đ` U+0110 / `đ`
        // U+0111, và bộ gõ cùng bộ chuyển mã hay nhầm hai cặp này. Không xử lý
        // thì "Ðặng" lặng lẽ không khớp "Đặng", mà nhìn bằng mắt thì giống nhau.
        // Gặp thật khi nhập một bộ dữ liệu tên bên ngoài.
        'đ' | 'ð' => 'd',
        'Đ' | 'Ð' => 'D',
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
                    return Some((d, d.to_ascii_lowercase()));
                }
            }
            base
        }
    };
    // `to_lowercase` của Unicode có thể sinh nhiều ký tự (ví dụ 'İ'); lấy ký tự
    // đầu để giữ quan hệ 1 ký tự gốc -> tối đa 1 ký tự chuẩn hóa.
    Some((base, base.to_lowercase().next().unwrap_or(base)))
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

/// Dấu thanh, dấu mũ gõ tách rời chữ (NFD).
pub(crate) fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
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
    ///
    /// Lượt này cũng tìm luôn biên token, nhưng bản này vứt chúng đi; bên trong
    /// engine thì `Normalized::scan` giữ lại. Cả hai đều không phải API công
    /// khai, nên ở đây không liên kết tới chúng.
    pub fn new(original: &str) -> Self {
        Self::build(original, false).0
    }

    /// Như [`Normalized::new`], nhưng trả về cả biên token của chính lượt ấy.
    ///
    /// Biên token là **giàn giáo cho một bước**: nơi gọi dựng `Vec<Word>` từ
    /// chúng rồi thả ngay, nên chúng không nằm trong đỉnh bộ nhớ cạnh các
    /// `Vec<Finding>`. Giữ chúng trong `Normalized` thì đỉnh đội thêm 5 MB cho
    /// mỗi 1,5 MB văn bản — 40,5× lên 45,4× — mà sau bước dựng ấy không ai còn
    /// đọc tới. Xem mục 44 của `docs/verification.md`.
    pub(crate) fn scan(original: &str, decode_percent: bool) -> (Self, Vec<TokenSpan>) {
        Self::build(original, decode_percent)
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
        Self::build(original, true).0
    }

    fn build(original: &str, decode_percent: bool) -> (Self, Vec<TokenSpan>) {
        let mut text = String::with_capacity(original.len());
        let mut starts = Vec::with_capacity(original.len());
        let mut ends = Vec::with_capacity(original.len());
        // Không đặt trước chỗ cho token: cận trên đòi một lượt đếm riêng, mà
        // lượt ấy chính là thứ phép gộp này bỏ đi. `TokenSpan` chỉ 20 byte nên
        // vài lần nhân đôi rẻ hơn một lượt quét cả văn bản.
        let mut tokens: Vec<TokenSpan> = Vec::with_capacity(original.len() / 5);
        let bytes = original.as_bytes();
        let mut buf: Vec<u8> = Vec::new();
        let mut scan = TokenScan::default();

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
                        let mut e = i as u32;
                        for c in decoded.chars() {
                            // Mỗi byte là một `%XX`.
                            let s = e;
                            e += 3 * c.len_utf8() as u32;
                            if let Some((base, lower)) = strip_char_cased(c) {
                                let ns = text.len() as u32;
                                text.push(lower);
                                for _ in ns as usize..text.len() {
                                    starts.push(s);
                                    ends.push(e);
                                }
                                // Cờ viết hoa đọc ký tự **đã giải mã**, không
                                // phải chuỗi escape: `%54%68%69` là "Thi", và
                                // nói nó không viết hoa thì sai. Chỉ khác bản cũ
                                // ở chế độ giải mã, và khác theo chiều đúng hơn.
                                scan.feed(
                                    Emitted {
                                        norm: lower,
                                        base,
                                        nstart: ns,
                                        nend: text.len() as u32,
                                        start: s,
                                        end: e,
                                    },
                                    &mut tokens,
                                );
                            } else if is_mark(c) {
                                scan.extend(s, e, &mut ends);
                            }
                        }
                        i += run;
                        continue;
                    }
                }
            }
            let b = bytes[i];
            let (base, lower, len) = if b.is_ascii() {
                (b as char, b.to_ascii_lowercase() as char, 1)
            } else {
                let c = original[i..].chars().next().expect("biên ký tự hợp lệ");
                let Some((base, lower)) = strip_char_cased(c) else {
                    let next = i + c.len_utf8();
                    if is_mark(c) {
                        scan.extend(i as u32, next as u32, &mut ends);
                    }
                    i = next;
                    continue;
                };
                (base, lower, c.len_utf8())
            };
            let (s, e) = (i as u32, (i + len) as u32);
            let ns = text.len() as u32;
            text.push(lower);
            for _ in 0..lower.len_utf8() {
                starts.push(s);
                ends.push(e);
            }
            scan.feed(
                Emitted {
                    norm: lower,
                    base,
                    nstart: ns,
                    nend: text.len() as u32,
                    start: s,
                    end: e,
                },
                &mut tokens,
            );
            i += len;
        }
        scan.finish(&mut tokens);

        (
            Self {
                blocks: blocks_of(&starts, original.len()),
                any_internal_caps: scan.any_internal_caps,
                text,
                starts,
                ends,
                original_len: original.len(),
            },
            tokens,
        )
    }

    /// Có token nào bị máy làm hỏng chữ hoa không ("nhUNG").
    ///
    /// Gần như luôn `false`. `person` hỏi câu này trước khi dò cửa sổ token, và
    /// một câu trả lời cho cả văn bản thay được hàng nghìn lượt dò.
    pub(crate) fn any_internal_caps(&self) -> bool {
        self.any_internal_caps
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
        let at = |block: usize| {
            self.blocks
                .get(block)
                .map_or(self.starts.len(), |&i| i as usize)
        };
        let (lo, hi) = (at(pos / BLOCK), at(pos / BLOCK + 1));
        lo + self.starts[lo..hi].partition_point(|&s| (s as usize) < pos)
    }
}

const BLOCK: usize = 64;

fn blocks_of(starts: &[u32], original_len: usize) -> Vec<u32> {
    let mut at = 0;
    (0..=original_len / BLOCK)
        .map(|block| {
            // Đi tiếp từ khối trước, mỗi bước xét một đoạn ngắn.
            loop {
                let ahead = &starts[at..starts.len().min(at + 2 * BLOCK)];
                let n = ahead.partition_point(|&s| (s as usize) < block * BLOCK);
                at += n;
                if n < ahead.len() || n == 0 {
                    return at as u32;
                }
            }
        })
        .collect()
}

/// `c.is_alphabetic()`, trả lời ngay cho chữ Latin có dấu thay vì tra bảng Unicode.
pub(crate) fn is_letter(c: char) -> bool {
    match c {
        '\u{c0}'..='\u{24f}' => !matches!(c, '×' | '÷'),
        '\u{1e00}'..='\u{1eff}' => true,
        _ => c.is_alphabetic(),
    }
}

/// Chữ thường của một ký tự mà [`is_plain_latin`] nhận.
fn lower_latin(c: char) -> char {
    static TABLE: LazyLock<([char; 0x300], [char; VIET_END - VIET_START])> = LazyLock::new(|| {
        let at = |i: usize| {
            let c = char::from_u32(i as u32).unwrap_or_default();
            c.to_lowercase().next().unwrap_or(c)
        };
        (
            std::array::from_fn(at),
            std::array::from_fn(|i| at(VIET_START + i)),
        )
    });
    let i = c as usize;
    if c.is_ascii() {
        c.to_ascii_lowercase()
    } else if i < VIET_START {
        TABLE.0[i]
    } else {
        TABLE.1[i - VIET_START]
    }
}

/// Chuyển chữ thường và đưa về NFC, **giữ nguyên dấu**.
///
/// Dùng để phân biệt những từ chỉ khác nhau ở dấu. Sau khi bỏ dấu, "Ngô" (họ)
/// trùng với "ngõ" (đường), "Xa" trùng "xã", "Tô" trùng "tổ" — nếu chỉ so khớp
/// bản đã bỏ dấu thì một cái tên biến thành một phần địa chỉ.
pub fn nfc_lower(s: &str) -> String {
    if is_plain_latin(s) {
        s.to_lowercase()
    } else {
        s.to_lowercase().nfc().collect()
    }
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
    if is_plain_latin(original) {
        grade(|| original.chars().map(lower_latin), folded, accepted)
    } else {
        grade(|| lower_nfc(original), folded, accepted)
    }
}

fn grade<I: Iterator<Item = char>>(
    lower: impl Fn() -> I,
    folded: &str,
    accepted: &[String],
) -> f32 {
    if accepted.iter().any(|a| lower().eq(a.chars())) {
        1.0
    } else if lower().eq(folded.chars()) {
        0.5
    } else {
        0.0
    }
}

/// Đoạn này chuyển sang chữ thường xong thì **vốn đã** ở dạng NFC.
///
/// Đúng cho mọi chữ Latin dựng sẵn, tức gần như mọi văn bản tiếng Việt. `İ`
/// (U+0130) là ngoại lệ duy nhất: chữ thường của nó tách ra một dấu kết hợp.
fn is_plain_latin(s: &str) -> bool {
    s.chars()
        .all(|c| (c < '\u{300}' && c != '\u{130}') || ('\u{1e00}'..='\u{1eff}').contains(&c))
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

/// `fold(s) == folded`, không cấp phát. Dùng để loại nhanh trước khi so có dấu.
pub(crate) fn folds_to(s: &str, folded: &str) -> bool {
    // Chữ đầu là ASCII thì so ngay được, và phần lớn dừng ở đây.
    if let (Some(a), b) = (s.bytes().next(), folded.bytes().next())
        && a.is_ascii()
        && Some(a.to_ascii_lowercase()) != b
    {
        return false;
    }
    s.chars().filter_map(strip_char).eq(folded.chars())
}

/// Chữ thường, bỏ khoảng trắng và dấu câu, **giữ dấu** nhưng không kể chỗ đặt dấu
/// thanh: `Hoà` và `HÒA` ra một, `Hùng` và `Hưng` ra hai.
pub(crate) fn accented_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    each_of_key(s, |c| out.push(c));
    out
}

/// `accented_key(s) == key`, không cấp phát.
pub(crate) fn has_accented_key(s: &str, key: &str) -> bool {
    let mut left = key.chars();
    let mut same = true;
    each_of_key(s, |c| same = same && left.next() == Some(c));
    same && left.next().is_none()
}

fn each_of_key(s: &str, mut out: impl FnMut(char)) {
    let mut tone = None;
    let mut push = |c: char| match c {
        '\u{300}' | '\u{301}' | '\u{303}' | '\u{309}' | '\u{323}' => tone = Some(c),
        '\u{302}'..='\u{36f}' => out(c),
        'ð' => out('đ'),
        _ if is_invisible(c) => {}
        _ if c.is_alphanumeric() => out(c),
        _ => {
            if let Some(t) = tone.take() {
                out(t);
            }
        }
    };
    for c in s.chars() {
        if c.is_ascii() {
            push(c.to_ascii_lowercase());
        } else if let Some(parts) = key_parts(c) {
            parts
                .iter()
                .take_while(|c| **c != '\0')
                .for_each(|c| push(*c));
        } else {
            c.to_lowercase().nfkd().for_each(&mut push);
        }
    }
    if let Some(t) = tone {
        out(t);
    }
}

fn key_parts(c: char) -> Option<&'static [char; 4]> {
    let i = c as usize;
    if i < LATIN_END {
        KEY_PARTS.get(i)
    } else {
        KEY_PARTS.get(LATIN_END + i.checked_sub(VIET_START)?)
    }
}

/// Dạng phân rã, chữ thường, của hai khối chữ mà [`STRIPPED`] phủ; ô thừa là `\0`.
static KEY_PARTS: LazyLock<Vec<[char; 4]>> = LazyLock::new(|| {
    (0..LATIN_END as u32)
        .chain(VIET_START as u32..VIET_END as u32)
        .map(|i| {
            let mut parts = ['\0'; 4];
            let c = char::from_u32(i).unwrap_or_default();
            for (slot, part) in parts.iter_mut().zip(c.to_lowercase().nfkd()) {
                *slot = part;
            }
            parts
        })
        .collect()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lookup_table_agrees_with_unicode_everywhere() {
        for c in ('\0'..=char::MAX).filter(|c| !c.is_ascii()) {
            assert_eq!(strip_char_cased(c), strip_by_unicode(c), "{c:?}");
        }
    }

    #[test]
    fn the_shortcuts_agree_with_unicode_everywhere() {
        for c in '\0'..=char::MAX {
            assert_eq!(is_letter(c), c.is_alphabetic(), "{c:?}");
            let s = c.to_string();
            if is_plain_latin(&s) {
                assert!(c.to_lowercase().eq([lower_latin(c)]), "{c:?}");
            }
            if let Some(parts) = key_parts(c).filter(|_| c != '\0') {
                let parts = parts.iter().take_while(|c| **c != '\0');
                assert!(c.to_lowercase().nfkd().eq(parts.copied()), "{c:?}");
            }
        }
    }

    #[test]
    fn a_key_can_be_compared_without_building_it() {
        let words = [
            "Hoà",
            "HÒA",
            "Hùng",
            "Hưng",
            "Ðặng",
            "Nguye\u{302}\u{303}n",
            "a-b",
            "",
            "H'Hen",
        ];
        for a in words {
            for b in words {
                let key = accented_key(b);
                assert_eq!(has_accented_key(a, &key), accented_key(a) == key, "{a} {b}");
            }
        }
    }

    #[test]
    fn every_position_maps_back_like_a_plain_search() {
        let text = "Nguye\u{302}\u{303}n Thị Ánh \u{200b}\u{200b} — số 12 ".repeat(20)
            + &"\u{200b}".repeat(100)
            + "hết";
        for n in [
            Normalized::new(&text),
            Normalized::new(&"a".repeat(64)),
            Normalized::new(""),
            Normalized::new_decoding_percent(&"%E1%BA%A7 x".repeat(30)),
        ] {
            for pos in 0..n.original_len + 200 {
                let plain = n.starts.partition_point(|&s| (s as usize) < pos);
                assert_eq!(n.from_original(pos), plain, "{pos}");
            }
        }
    }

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

    /// Đường tắt chỉ đúng khi nó luôn cho cùng kết quả với phép chuẩn hóa đầy đủ.
    #[test]
    fn plain_latin_shortcut_agrees_with_full_nfc() {
        for c in (0..=0x24ff_u32).filter_map(char::from_u32) {
            let s = c.to_string();
            if is_plain_latin(&s) {
                let short: String = s.chars().flat_map(char::to_lowercase).collect();
                assert_eq!(
                    short,
                    lower_nfc(&s).collect::<String>(),
                    "U+{:04X}",
                    c as u32
                );
            }
        }
        assert!(!is_plain_latin("Ho\u{0300}a"));
    }

    #[test]
    fn plain_latin_needs_no_nfc() {
        for c in ('\0'..'\u{300}').chain('\u{1e00}'..='\u{1eff}') {
            for s in [format!("{c}"), format!("a{c}e")] {
                let slow: String = s.to_lowercase().nfc().collect();
                assert_eq!(nfc_lower(&s), slow, "{c:?}");
            }
        }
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

    /// Cờ hoa/thường đọc **dạng cơ sở**, nên dấu không che được nó.
    ///
    /// Đây là chỗ dễ hỏng lặng lẽ nhất của phép gộp: `Đ` không phân rã được nên
    /// nó đi qua một nhánh riêng, và nhánh ấy trước đây trả thẳng `'d'` — mất
    /// sạch hoa/thường. Mất cờ `capitalized` thì `name_shaped` trả `false` và
    /// **mọi cái tên mở đầu bằng Đ biến khỏi kết quả**, không một test nào khác
    /// đỏ. Xem mục 44 của `docs/verification.md`.
    #[test]
    fn case_flags_survive_the_diacritics() {
        let cases: &[(&str, bool, bool)] = &[
            // nguyên văn, capitalized, all_caps
            ("Đặng", true, false),
            ("ĐẶNG", true, true),
            ("đặng", false, false),
            ("Ðặng", true, false), // `Ð` U+00D0 (eth), nhìn y hệt
            ("Nguyễn", true, false),
            ("NGUYỄN", true, true),
            ("Ễ", true, false),   // một chữ cái: `all_caps` đòi hơn một
            ("ＡＢ", true, true), // fullwidth, bỏ dấu ra `ab`
            ("a1", false, false),
        ];
        for (raw, capitalized, all_caps) in cases {
            let t = Normalized::scan(raw, false).1;
            assert_eq!(t.len(), 1, "{raw:?} phải là một token: {t:?}");
            assert_eq!(t[0].capitalized, *capitalized, "capitalized của {raw:?}");
            assert_eq!(t[0].all_caps, *all_caps, "all_caps của {raw:?}");
        }
    }

    #[test]
    fn mangled_caps_are_marked_once_for_the_whole_text() {
        let (plain, plain_toks) = Normalized::scan("Công việc tuần này đã xong", false);
        assert!(!plain.any_internal_caps());
        assert!(plain_toks.iter().all(|t| !t.internal_caps));

        let (mangled, mangled_toks) = Normalized::scan("VÕ thị HỒNG nhUNG", false);
        assert!(mangled.any_internal_caps());
        let marked: Vec<bool> = mangled_toks.iter().map(|t| t.internal_caps).collect();
        assert_eq!(marked, vec![false, false, false, true]);

        // Ký tự không hiện hình chen giữa chữ thường và chữ hoa **không** xóa
        // được dấu vết: mắt không thấy nó, nên phép so khớp cũng không được
        // thấy — cùng luật mà `is_invisible` theo. Bản cũ đọc nguyên văn nên một
        // dấu nối mềm của Word là đủ làm `nhUNG` trông lành lặn.
        let hidden = Normalized::new("nh\u{00ad}UNG");
        assert!(hidden.any_internal_caps());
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
