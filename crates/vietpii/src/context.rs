//! Tìm từ khóa ngữ cảnh trong một lượt quét.
//!
//! Nhiều thực thể tiếng Việt không có checksum (số định danh, số tài khoản), nên
//! ngữ cảnh quyết định độ tin cậy: "0123456789" một mình là vô nghĩa, nhưng
//! "STK 0123456789" thì gần như chắc chắn là số tài khoản.
//!
//! Dùng Aho-Corasick để quét hàng trăm từ khóa trong một lượt trên bản đã bỏ dấu,
//! nên "CCCD", "cccd", "Căn cước" và "can cuoc" đều khớp.

use crate::entity::Entity;
use crate::normalize::Normalized;
use aho_corasick::{AhoCorasick, AhoCorasickKind, MatchKind};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, OnceLock};

/// Một từ khóa ngữ cảnh: văn bản đã bỏ dấu, thực thể nó gợi ý, và trọng số.
pub(crate) struct Keyword {
    pub text: &'static str,
    pub entity: Entity,
    pub weight: f32,
}

macro_rules! kw {
    ($entity:ident, $weight:expr, [$($t:literal),* $(,)?]) => {
        &[ $( Keyword { text: $t, entity: Entity::$entity, weight: $weight } ),* ]
    };
}

/// Bảng từ khóa. Văn bản phải viết ở dạng **đã bỏ dấu, chữ thường**.
pub(crate) static KEYWORDS: LazyLock<Vec<&'static Keyword>> = LazyLock::new(|| {
    let groups: &[&[Keyword]] = &[
        kw!(
            NationalId,
            0.40,
            [
                "cccd",
                "cmnd/cccd",
                "can cuoc cong dan",
                "can cuoc",
                "the can cuoc",
                "so dinh danh ca nhan",
                "so dinh danh",
                "dinh danh ca nhan",
                "so cccd",
                "ma so cccd",
                "giay to tuy than",
                "so the",
                "vneid",
            ]
        ),
        kw!(
            PersonalTaxId,
            0.40,
            [
                "mst",
                "ma so thue",
                "ma so thue ca nhan",
                "mst ca nhan",
                "mstcn",
                "personal tax code",
                "ma so thue cua",
                "thue tncn",
                "pit code",
                "nguoi phu thuoc",
            ]
        ),
        kw!(
            CompanyTaxId,
            0.35,
            [
                "ma so thue doanh nghiep",
                "mst cong ty",
                "giay chung nhan dang ky doanh nghiep",
                "ma so doanh nghiep",
                "dkkd",
            ]
        ),
        // Ngữ cảnh doanh nghiệp: dùng để phân biệt MST 10 số của doanh nghiệp
        // với MST cá nhân, vì bản thân từ "MST" không nói đó là của ai.
        kw!(
            CompanyTaxId,
            0.30,
            [
                "cong ty",
                "cty",
                "doanh nghiep",
                "tnhh",
                "co phan",
                "xuat hoa don",
                "hoa don",
                "ben b",
                "chi nhanh",
                "to chuc",
                "don vi",
            ]
        ),
        kw!(
            OldIdCard,
            0.45,
            [
                "cmnd",
                "cmt",
                "identity card",
                "id card",
                "chung minh nhan dan",
                "chung minh thu",
                "so cmnd",
                "giay cmnd",
                "so chung minh",
                "giay chung minh",
                "cmtnd",
                "so giay to",
                // Viết sai chính tả, rất hay gặp.
                "trung minh nhan dan",
            ]
        ),
        kw!(
            Passport,
            0.45,
            [
                "ho chieu",
                "passport",
                "so ho chieu",
                "hc so",
                "so hc",
                "hc",
                "pp no",
                "pp"
            ]
        ),
        kw!(
            Phone,
            0.30,
            [
                "dien thoai",
                "so dien thoai",
                "sdt",
                "so dt",
                "dt",
                "mobile",
                "di dong",
                "hotline",
                "lien he",
                "zalo",
                "goi cho",
                "fax",
                "so lien lac",
                "tel",
            ]
        ),
        // "thẻ" đứng một mình đã là tín hiệu, nhưng yếu: sau khi bỏ dấu nó
        // trùng với "thế", và với "the" trong văn bản lẫn tiếng Anh.
        kw!(BankCard, 0.25, ["the"]),
        kw!(
            BankCard,
            0.40,
            [
                "the tin dung",
                "the ghi no",
                "so the",
                "the atm",
                "the visa",
                "visa",
                "mastercard",
                "jcb",
                "napas",
                "the ngan hang",
                "the thanh toan",
            ]
        ),
        kw!(
            DriverLicense,
            0.55,
            [
                "gplx",
                "so gplx",
                "giay phep lai xe",
                "so giay phep lai xe",
                "bang lai",
                "bang lai xe",
                "so bang lai",
                "giay phep lai xe so",
                "gplx so",
            ]
        ),
        kw!(
            DateOfBirth,
            0.50,
            [
                "ngay sinh",
                "sinh ngay",
                "ngay thang nam sinh",
                "nam sinh",
                "sinh nam",
                "dob",
                "date of birth",
                "ngay/thang/nam sinh",
                "sinh nhat",
            ]
        ),
        kw!(
            DeviceId,
            0.40,
            [
                "imei",
                "so imei",
                "dia chi mac",
                "mac address",
                "ma thiet bi",
                "device id",
                "dinh danh thiet bi",
                "so may",
            ]
        ),
        kw!(
            SocialInsurance,
            0.50,
            [
                "bhxh",
                "so bhxh",
                "ma so bhxh",
                "ma bhxh",
                "so so bhxh",
                "so so bao hiem",
                "bao hiem xa hoi",
                "ma so bao hiem xa hoi",
                "so bao hiem xa hoi",
            ]
        ),
        kw!(
            HealthInsurance,
            0.50,
            [
                "bhyt",
                "the bhyt",
                "so the bhyt",
                "ma the bhyt",
                "bao hiem y te",
                "the bao hiem y te",
                "so the bao hiem y te",
                "the bao hiem",
            ]
        ),
        kw!(
            BankAccount,
            0.45,
            [
                "stk",
                "so tai khoan",
                "tai khoan",
                "tk",
                "so tk",
                "chu tai khoan",
                "vietcombank",
                "vietinbank",
                "techcombank",
                "bidv",
                "agribank",
                "mbbank",
                "mb bank",
                "acb",
                "vpbank",
                "tpbank",
                "sacombank",
                "vib",
                "shb",
                "hdbank",
                "ocb",
                "msb",
                "seabank",
                "eximbank",
                "lpbank",
                "bac a bank",
                "nam a bank",
                "pvcombank",
                "abbank",
                "cake",
                "timo",
                "momo",
                "vnpay",
                "zalopay",
                "chuyen khoan",
                "so hieu tai khoan",
                "bank acc",
                "beneficiary account",
                // Sổ tiết kiệm mang một số tài khoản như mọi tài khoản khác;
                // `so` đứng đầu vì "sổ" và "số" bỏ dấu đều thành `so`, nên một
                // mục khớp cả "Sổ tiết kiệm 04…" lẫn "Sổ tiết kiệm số 04…".
                "so tiet kiem",
                "vcb",
                "tcb",
                "ck vao",
                "chuyen tien vao",
                "chuyen vao",
            ]
        ),
        kw!(
            LicensePlate,
            0.35,
            [
                "bien so",
                "bien kiem soat",
                "bks",
                "bien so xe",
                "xe bien so",
                "dang ky xe",
                "chu xe",
                "oto",
                "o to",
                "xe may",
            ]
        ),
        kw!(
            Person,
            0.35,
            [
                "ho va ten",
                "ho ten",
                "ten khach hang",
                "ten nguoi",
                "ten:",
                "nguoi ky",
                "ben a",
                "ben b",
                "benh nhan",
                "khach hang",
                "nhan vien",
                "hoc sinh",
                "sinh vien",
                "chu ho",
                "hoi vien:",
                // Chữ ký cuối thư: `Em cảm ơn, Ngọc Mai`.
                "cam on,",
                "tran trong,",
                "than ai,",
                "nguoi dai dien",
                "kinh gui",
                "than gui",
                "nguoi nhan",
                "nguoi gui",
                "ky ten",
                "day la",
                "toi la",
                "em la",
                "minh la",
                // Danh sách từng có đủ các dạng với "là" nhưng thiếu hẳn dạng
                // với "tên", dù "em tên Ksor Hniu" là cách tự giới thiệu rất
                // thường gặp. Thiếu chúng thì sau khi hạ điểm nền của nhánh
                // "không có họ dẫn đầu", mỗi câu như vậy thành một ca bỏ sót.
                "toi ten",
                "em ten",
                "minh ten",
                "ten toi",
                "ten em",
                "ten minh",
                "ho va ten:",
            ]
        ),
        // Từ xưng hô: trọng số thấp vì nhiều từ trùng với từ thường
        // ("anh" cũng là tên Ánh). `boost` bỏ qua từ khóa nằm trong lòng span
        // nên một cái tên không tự khuếch đại chính nó.
        kw!(
            Person,
            0.15,
            [
                "anh", "chi", "ong", "ba", "co", "chu", "bac", "thay", "chau", "ngai", "quy ong",
                "quy ba", "ms", "mr", "mrs",
            ]
        ),
        kw!(
            Address,
            0.35,
            [
                "dia chi",
                "dc",
                "thuong tru",
                "tam tru",
                "noi o",
                "noi sinh",
                "que quan",
                "nguyen quan",
                "tru quan",
                "sinh quan",
                "giao den",
                "giao hang",
                "nhan hang",
                "noi cap",
            ]
        ),
        kw!(Email, 0.20, ["email", "thu dien tu", "mail", "e-mail"]),
        kw!(IpAddress, 0.20, ["dia chi ip", "ip", "ipv4", "may chu"]),
        // Khóa tiếng Anh của dữ liệu có cấu trúc.
        //
        // Bảng trên viết bằng tiếng Việt, đúng cho văn xuôi. Nhưng JSON và log
        // của hệ thống Việt Nam đặt khóa bằng tiếng Anh, và khi ấy nhãn duy nhất
        // nói giá trị kia là gì lại nằm ngoài bảng:
        //
        //     {"driver":{…,"license":"790123456789"}}
        //     DEBUG payload {"acc":"19036886612013","amt":5000000}
        //
        // Trọng số thấp hơn nhãn tiếng Việt tương ứng (0.55 và 0.45) là chủ ý:
        // `số tài khoản` không thể hiểu khác, còn `account` trong văn bản phần
        // mềm còn nghĩa "tài khoản người dùng" và `license` còn nghĩa "giấy phép
        // phần mềm". Tin ít hơn, nhưng đủ qua ngưỡng.
        //
        // Chỉ những khóa **đo được** là gây bỏ sót trên `eval/external`. `plate`
        // và `name` KHÔNG có ở đây: biển số và tên người đã được nhận bằng mẫu
        // và từ điển, thêm từ khóa cho chúng chỉ là thêm bề mặt báo thừa. Biến
        // thể gạch dưới (`driver_license`, `bank_account`) do `PATTERNS` sinh ra,
        // không cần liệt kê.
        kw!(
            DriverLicense,
            0.40,
            [
                "license",
                "licence",
                "driver license",
                "driving license",
                "driver license no",
                "driver license number",
            ]
        ),
        kw!(
            BankAccount,
            0.40,
            [
                "acc",
                "account",
                "bank account",
                "account number",
                "account no",
                "acct no",
                "bank account number",
            ]
        ),
        kw!(
            DateOfBirth,
            0.45,
            ["birthday", "birthdate", "birth date", "bday"]
        ),
        kw!(Passport, 0.45, ["passport no", "passport number"]),
        kw!(
            SocialInsurance,
            0.45,
            ["social insurance", "social insurance number"]
        ),
        // Toạ độ vị trí.
        //
        // `lat` và `lon` KHÔNG có ở đây, dù chúng là khóa JSON phổ biến nhất.
        // Đếm trên `eval/external`: `lat` khớp 14 lần và `lon` 4 lần, không lần
        // nào là toạ độ — chúng là dạng đã bỏ dấu của `Lạt` (Đà Lạt), `Lát`,
        // `Lon`. Biên từ không cứu được, vì đó là **cả** từ. Nhận ra toạ độ dựa
        // vào khoảng giá trị và hình dạng phần thập phân, nên thiếu hai khóa này
        // không làm mất gì ở dạng JSON thường gặp; thêm vào thì mỗi lần nhắc Đà
        // Lạt lại là một lần cộng điểm sai chỗ.
        //
        // `vi tri` thì giữ, dù "vị trí công việc" cũng là tiếng Việt thường: từ
        // khóa không bao giờ **dựng** ra kết quả, nó chỉ cộng điểm cho một cặp
        // số đã qua được cổng cấu trúc, mà "vị trí thứ 3" không qua nổi cổng ấy.
        kw!(
            GeoLocation,
            0.40,
            [
                "toa do",
                "vi tri",
                "gps",
                "vi do",
                "kinh do",
                "latitude",
                "longitude",
                "geolocation",
                "dinh vi",
                "toa do gps",
                "vi tri hien tai"
            ]
        ),
    ];
    groups.iter().flat_map(|g| g.iter()).collect()
});

/// Mẫu đưa vào Aho-Corasick, và chủ sở hữu của từng mẫu trong `KEYWORDS`.
///
/// Mỗi từ khóa nhiều chữ được đăng ký thêm một biến thể viết dính bằng gạch
/// dưới: query string, khóa JSON và tên cột log viết nhãn dạng `ngay_sinh`,
/// `so_dien_thoai`, `so_so_bhxh` — cùng chữ như văn xuôi, khác đúng dấu nối.
/// Không có biến thể này thì `ngay sinh 1985-03-15` được nhận còn
/// `ngay_sinh=1985-03-15` thì không, và thực thể nào **bắt buộc** có từ khóa
/// đứng trước (`DateOfBirth`, `SocialInsurance`, `OldIdCard`) biến mất hẳn ở
/// đúng loại dữ liệu rò rỉ PII nhiều nhất.
///
/// Cách rẻ hơn — biến `_` thành dấu cách ngay lúc chuẩn hóa — là sai: chuỗi
/// chuẩn hóa dùng chung cho mọi recognizer, và phần local của email
/// (`mai_khuyen84@example.com`) dựa vào `_` còn nguyên.
///
/// Biên từ vẫn do `scan` kiểm, nên `xngay_sinhx` không khớp: `_` là ký tự từ
/// (xem `word_starts_at`), nhưng hai đầu mẫu thì không được giáp ký tự từ.
static PATTERNS: LazyLock<(Vec<String>, Vec<u32>)> = LazyLock::new(|| {
    let mut texts = Vec::with_capacity(KEYWORDS.len() * 2);
    let mut owner = Vec::with_capacity(KEYWORDS.len() * 2);
    for (i, k) in KEYWORDS.iter().enumerate() {
        texts.push(k.text.to_string());
        owner.push(i as u32);
        if k.text.contains(' ') {
            texts.push(k.text.replace(' ', "_"));
            owner.push(i as u32);
            // `ngaySinh`, `soTaiKhoan`: chuẩn hóa hạ hết chữ hoa, nên khóa viết
            // liền kiểu lạc đà và kiểu thường ra cùng một chuỗi.
            if names_a_field(k) {
                texts.push(k.text.replace(' ', ""));
                owner.push(i as u32);
            }
        }
    }
    (texts, owner)
});

/// Từ khóa này có thể là **tên trường** của một loại giấy tờ không.
///
/// Khóa dữ liệu ghép thêm chữ quanh nó (`stk_nhan`, `ma_bhxh`, `customer_dob`),
/// nên `_` cạnh nó được tính là biên từ. Chỉ cho những thực thể sống bằng nhãn:
/// `ba`, `co`, `the`, `ip` mà cũng được thế thì tên biến nào cũng thành ngữ cảnh.
fn names_a_field(k: &Keyword) -> bool {
    // `aws_account`, `service_account_id`, `product_license`: trong tên trường thì
    // hai từ này là tài khoản người dùng và giấy phép phần mềm.
    !matches!(k.text, "acc" | "account" | "license" | "licence")
        && k.text.len() >= 3
        && k.weight >= 0.40
        && matches!(
            k.entity,
            Entity::NationalId
                | Entity::OldIdCard
                | Entity::Passport
                | Entity::BankAccount
                | Entity::DriverLicense
                | Entity::SocialInsurance
                | Entity::HealthInsurance
                | Entity::DateOfBirth
                | Entity::PersonalTaxId
        )
}

/// Phần còn lại của tên trường, bắt đầu từ `_` tại `at`, có giữ nguyên nghĩa của
/// từ khóa đứng trước nó không.
///
/// Phần đuôi mới là thứ quyết định trường ấy chứa gì: `stk_nhan` là một số tài
/// khoản, còn `tai_khoan_so_du` là một số tiền, `ngay_sinh_cap_nhat` là một dấu
/// thời gian. Đuôi lạ thì coi như đổi nghĩa, nên đây là danh sách **cho phép**.
fn tail_keeps_meaning(text: &str, at: usize) -> bool {
    const NEUTRAL: &[&str] = &[
        "nhan", "gui", "no", "num", "number", "so", "cu", "moi", "kh", "khach", "nv", "chu",
        "chinh", "phu", "value", "1", "2",
    ];
    let rest = &text[at..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    rest[..end]
        .split('_')
        .all(|w| w.is_empty() || NEUTRAL.contains(&w))
}

// `Standard` cho phép khớp chồng lấn.
static AC: LazyLock<Matcher> =
    LazyLock::new(|| Matcher::new(MatchKind::Standard, PATTERNS.0.clone()));

/// Một bảng từ khóa với hai máy tìm cho cùng một kết quả.
///
/// DFA quét nhanh nhất nhưng dựng lâu gấp ba NFA, nên tiến trình chỉ đọc vài câu (dòng
/// lệnh, hàm serverless) trả giá mà không kịp hưởng. DFA chỉ được dựng khi đã đọc đủ nhiều.
/// Số đo ở `docs/performance.md`.
pub(crate) struct Matcher {
    kind: MatchKind,
    patterns: Vec<String>,
    small: OnceLock<AhoCorasick>,
    fast: OnceLock<AhoCorasick>,
    read: AtomicUsize,
}

impl Matcher {
    /// Số byte phải đọc trước khi DFA đáng dựng.
    const WORTH_IT: usize = 128 * 1024;

    pub fn new(kind: MatchKind, patterns: Vec<String>) -> Self {
        Self {
            kind,
            patterns,
            small: OnceLock::new(),
            fast: OnceLock::new(),
            read: AtomicUsize::new(0),
        }
    }

    /// Máy tìm hợp với một văn bản dài `len` byte.
    pub fn for_text(&self, len: usize) -> &AhoCorasick {
        if let Some(fast) = self.fast.get() {
            return fast;
        }
        if self.read.fetch_add(len, Ordering::Relaxed) + len >= Self::WORTH_IT {
            self.fast.get_or_init(|| self.build(AhoCorasickKind::DFA))
        } else {
            self.small
                .get_or_init(|| self.build(AhoCorasickKind::ContiguousNFA))
        }
    }

    fn build(&self, kind: AhoCorasickKind) -> AhoCorasick {
        AhoCorasick::builder()
            .match_kind(self.kind)
            .kind(Some(kind))
            .build(&self.patterns)
            .expect("bảng từ khóa dựng được")
    }
}

/// Một lần từ khóa xuất hiện. Vị trí đã được ánh xạ về **văn bản gốc**, để mọi
/// recognizer dùng chung một hệ toạ độ.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit {
    pub keyword: u32,
    pub start: usize,
    pub end: usize,
}

impl Hit {
    fn names_a_person(&self) -> bool {
        let k = KEYWORDS[self.keyword as usize];
        k.entity == Entity::Person && k.weight >= 0.35
    }
}

/// Bảng từ khóa đã tìm thấy trong một văn bản, sắp theo vị trí.
#[derive(Debug, Default)]
pub(crate) struct Context {
    hits: Vec<Hit>,
    /// Từ khóa **dán liền** vào một dãy số, sắp theo `end`: `sđt0912345678`.
    ///
    /// Để riêng khỏi `hits` vì chúng chỉ nói về đúng dãy số chúng dính vào. Cho
    /// vào chung thì `DT` của thẻ BHYT `DT4660123456789` thành nhãn "điện thoại"
    /// và cộng điểm cho mọi dãy số trong cửa sổ quanh nó.
    glued: Vec<Hit>,
    /// Các bảng CSV/TSV có dòng tiêu đề. Xem [`crate::delimited`].
    tables: Vec<crate::delimited::Table>,
}

/// Số chữ số ít nhất sau một từ khóa để coi hai thứ là dán liền.
///
/// Dưới mức này thì `tel2000`, `momo2026`, `tk12` là tên và mã, không phải nhãn
/// cộng giá trị. Tám là cổng dưới của thực thể số ngắn nhất.
const GLUED_MIN_DIGITS: usize = 8;

/// Từ khóa kết thúc tại `end` có dán liền vào một giá trị số không.
///
/// Đếm qua cả dấu ngăn đơn, để `sđt0912 345 678` cũng được tính. Ngày sinh thì
/// chỉ cần một chữ số: giá trị của nó bị `/` cắt thành nhóm hai số, và chính
/// `date_of_birth` đã kiểm phần còn lại có phải một ngày hợp lệ không.
fn glued_to_number(text: &[u8], end: usize, entity: Entity) -> bool {
    if !text.get(end).is_some_and(u8::is_ascii_digit) {
        return false;
    }
    if entity == Entity::DateOfBirth {
        return true;
    }
    let mut n = 0;
    let mut i = end;
    while i < text.len() && n < GLUED_MIN_DIGITS {
        if text[i].is_ascii_digit() {
            n += 1;
        } else if !(matches!(text[i], b' ' | b'.' | b'-')
            && text.get(i + 1).is_some_and(u8::is_ascii_digit))
        {
            break;
        }
        i += 1;
    }
    n >= GLUED_MIN_DIGITS
}

/// Chỗ `at` có phải là ranh giới từ không, trên chuỗi đã chuẩn hóa.
///
/// Chỉ gọi khi một phía đã biết là ký tự từ; hàm hỏi phía còn lại. ASCII trả lời
/// bằng một byte, còn lại thì phải đọc **cả ký tự**: coi mọi byte từ 0x80 trở lên
/// là chữ thì `“STK”`, `•STK` và `STK👉` đều thành từ khác, và nhãn biến mất.
pub(crate) fn word_starts_at(text: &str, at: usize) -> bool {
    match at.checked_sub(1).map(|i| text.as_bytes()[i]) {
        None => true,
        Some(b) if b < 0x80 => !(b.is_ascii_alphanumeric() || b == b'_'),
        Some(_) => !text[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric),
    }
}

/// Như [`word_starts_at`], hỏi ký tự đứng ngay sau.
pub(crate) fn word_ends_at(text: &str, at: usize) -> bool {
    match text.as_bytes().get(at) {
        None => true,
        Some(&b) if b < 0x80 => !(b.is_ascii_alphanumeric() || b == b'_'),
        Some(_) => !text[at..].chars().next().is_some_and(char::is_alphanumeric),
    }
}

/// `Cao Công Tý`, `Hoa Đơn`: tên người mà bỏ dấu thì thành `công ty`, `hóa đơn`, và số
/// điện thoại đứng sau bị đọc thành mã số thuế của công ty.
fn is_a_name_instead(keyword: &str, raw: &str) -> bool {
    let accented = match keyword {
        "cong ty" => "công ty",
        "hoa don" => "hóa đơn",
        _ => return false,
    };
    !raw.is_ascii()
        && raw != accented
        && crate::normalize::accented_key(raw) != crate::normalize::accented_key(accented)
}

impl Context {
    /// Quét toàn bộ từ khóa trên chuỗi đã chuẩn hóa.
    pub fn scan(original: &str, norm: &Normalized) -> Self {
        let text = norm.text().as_bytes();
        let mut hits: Vec<Hit> = Vec::new();
        let mut glued: Vec<Hit> = Vec::new();
        for m in AC.for_text(text.len()).find_overlapping_iter(norm.text()) {
            // Biên từ: không khớp giữa lòng một từ dài hơn. Từ khóa kết thúc
            // bằng dấu (`ten:`) thì không cần kiểm tra biên phải.
            // `pattern()` đánh số theo PATTERNS, không theo KEYWORDS: một từ
            // khóa nhiều chữ chiếm hai mẫu.
            let keyword = PATTERNS.1[m.pattern().as_usize()];
            // `word_starts_at(end)`: ký tự cuối của từ khóa không phải chữ.
            let right_ok =
                word_starts_at(norm.text(), m.end()) || word_ends_at(norm.text(), m.end());
            let entity = KEYWORDS[keyword as usize].entity;
            let field = names_a_field(KEYWORDS[keyword as usize]);
            // `sđt0912345678zalo0987654321`: kẹp giữa hai dãy số dài thì vẫn là nhãn.
            let between_numbers = m.len() >= 3
                && m.start() >= GLUED_MIN_DIGITS
                && text[m.start() - GLUED_MIN_DIGITS..m.start()]
                    .iter()
                    .all(u8::is_ascii_digit)
                && glued_to_number(text, m.end(), entity);
            if !(word_starts_at(norm.text(), m.start())
                || field && text[m.start() - 1] == b'_'
                || between_numbers)
            {
                continue;
            }
            // `stk_19036886612013`: gạch dưới nối khóa với giá trị. Đòi đủ dãy số
            // phía sau, để `tel_2` vẫn là tên một cột.
            let joined = text.get(m.end()) == Some(&b'_')
                && (field && tail_keeps_meaning(norm.text(), m.end())
                    || m.end() + 1 < text.len() && glued_to_number(text, m.end() + 1, entity));
            let into = if right_ok || joined {
                &mut hits
            } else if glued_to_number(text, m.end(), entity) {
                &mut glued
            } else {
                continue;
            };
            let span = norm.to_original(m.start()..m.end());
            if is_a_name_instead(KEYWORDS[keyword as usize].text, &original[span.clone()]) {
                continue;
            }
            into.push(Hit {
                keyword,
                start: span.start,
                end: span.end,
            });
        }
        hits.sort_unstable_by_key(|h| (h.start, h.end));
        glued.sort_unstable_by_key(|h| h.end);
        let tables = crate::delimited::find(original, hits.iter().map(|h| h.start..h.end));
        Self {
            hits,
            glued,
            tables,
        }
    }

    /// Các từ khóa dán liền ngay trước byte `at` của văn bản gốc.
    pub fn glued_at(&self, at: usize) -> impl Iterator<Item = &'static Keyword> + '_ {
        let from = self.glued.partition_point(|h| h.end < at);
        self.glued[from..]
            .iter()
            .take_while(move |h| h.end == at)
            .map(|h| KEYWORDS[h.keyword as usize])
    }

    /// Điểm cộng lớn nhất cho `entity` từ các từ khóa nằm trong cửa sổ quanh span.
    ///
    /// `span` tính trên văn bản gốc. Cửa sổ bên trái rộng hơn bên phải vì
    /// tiếng Việt hầu như luôn đặt nhãn trước giá trị ("CCCD: 001...").
    ///
    /// Trọng số **giảm theo khoảng cách**: từ khóa dán liền giá trị được tính
    /// đủ điểm, từ khóa ở mép cửa sổ chỉ còn một nửa. Không có phần này thì
    /// `"CCCD 0703..., MST 0562..."` bị gán sai: cả hai số đều nhận đủ điểm từ
    /// cả hai từ khóa, và nhãn thắng là nhãn may mắn chứ không phải nhãn gần.
    ///
    /// Từ khóa đứng **sau** giá trị chỉ được tính 60%: tiếng Việt đặt nhãn
    /// trước giá trị, nên một từ khóa ở sau thường là nhãn của giá trị kế tiếp.
    pub fn boost(
        &self,
        entity: Entity,
        span: std::ops::Range<usize>,
        left: usize,
        right: usize,
    ) -> (f32, Option<&'static str>) {
        let lo = span.start.saturating_sub(left);
        let hi = span.end + right;
        let mut best = 0.0f32;
        let mut which = None;
        // `hits` đã sắp theo `start`. Nhảy thẳng tới cửa sổ bằng tìm nhị phân:
        // quét từ đầu danh sách cho mỗi ứng viên là `O(hit × ứng viên)`, và một
        // file 2 MB có hàng chục nghìn của cả hai.
        let from = self.hits.partition_point(|h| h.start < lo);
        for h in &self.hits[from..] {
            if h.start > hi {
                break;
            }
            if h.end > hi {
                continue;
            }
            // Từ khóa nằm trong lòng span thì không tính (ví dụ "tk" trong một dãy chữ).
            if h.start >= span.start && h.end <= span.end {
                continue;
            }
            let k = KEYWORDS[h.keyword as usize];
            if k.entity != entity {
                continue;
            }
            let (gap, window) = if h.end <= span.start {
                (span.start - h.end, left)
            } else if h.start >= span.end {
                (h.start - span.end, right)
            } else {
                (0, left)
            };
            let mut decay = if window == 0 {
                1.0
            } else {
                1.0 - 0.5 * (gap as f32 / window as f32).min(1.0)
            };
            if h.start >= span.end {
                decay *= 0.6;
            }
            let w = k.weight * decay;
            if w > best {
                best = w;
                which = Some(k.text);
            }
        }
        // Dán liền là khoảng cách bằng không, nên đủ trọng số.
        for k in self.glued_at(span.start) {
            if k.entity == entity && k.weight > best {
                best = k.weight;
                which = Some(k.text);
            }
        }
        (best, which)
    }

    /// Boost lấy từ **tiêu đề cột** của một bảng gạch đứng.
    ///
    /// `boost` tìm từ khóa trong một cửa sổ byte quanh span, và `LEFT_WINDOW` là
    /// 56 byte. Trong bảng thì nhãn của giá trị nằm ở dòng tiêu đề, cách xa hơn
    /// thế rất nhiều: với `| STT | Nhân viên | Ngày sinh | BHXH | GPLX |`, hàng
    /// ngay dưới vẫn lọt cửa sổ, nhưng hàng thứ ba thì không — và `0309887766`
    /// quay về thành `PHONE 0,55`, vừa bị tính bỏ sót `SOCIAL_INSURANCE` vừa bị
    /// tính báo thừa `PHONE`. Nới `LEFT_WINDOW` sẽ chữa ca này và làm hỏng mọi
    /// ca khác: một từ khóa cách 200 byte trong văn xuôi không còn là ngữ cảnh.
    ///
    /// Bảng thì khác: vị trí cột mang nghĩa. Nên tra đúng ô tiêu đề của **cùng
    /// cột**, không nới cửa sổ.
    ///
    /// Hệ số 0,8: tiêu đề cột là ngữ cảnh *định nghĩa* — nó nói cột này chứa gì —
    /// nên không đáng phạt nặng theo khoảng cách; nhưng nó vẫn yếu hơn một nhãn
    /// viết ngay cạnh giá trị, vì bảng có thể lệch cột.
    pub fn table_context(
        &self,
        text: &str,
        entity: Entity,
        span: std::ops::Range<usize>,
    ) -> Option<TableContext> {
        /// Không truy ngược quá xa: một bảng dài không nên gán tiêu đề cho dòng
        /// cách nó hàng trăm hàng, nơi rất có thể đã sang bảng khác.
        const MAX_ROWS_BACK: usize = 24;

        if !self.tables.is_empty()
            && let Some((cell, header)) = crate::delimited::lookup(&self.tables, text, &span)
        {
            return Some(TableContext {
                cell,
                header: Some(self.best_hit_in(header, entity, 0.8)),
            });
        }

        // Điều kiện rẻ, chặn trước mọi phép quét. Trong một hàng gạch đứng, dấu
        // `|` mở ô nằm sát ngay trước nội dung ô — `| 0309887766 |` cách đúng
        // hai byte — kể cả khi các ô khác trên hàng rất rộng, vì mỗi giá trị nằm
        // trong ô của nó. 32 byte dư cho khoảng trắng căn lề.
        //
        // Không có nó thì mỗi dãy số trong một văn bản không có bảng nào vẫn
        // trả giá cho `MAX_LINE_SCAN` của `row_cells`: 280 KB không xuống dòng
        // mất 153 ms thay vì 28 ms.
        //
        // Điều kiện này thuộc về ĐÂY, không thuộc `row_cells`: nó hỏi "dãy số có
        // nằm trong một ô không", còn `row_cells` còn được gọi để tách hàng
        // theo **đầu dòng**, nơi `at` trỏ vào chính dấu `|` đầu tiên và byte
        // đứng trước nó là đuôi dòng trên — vô nghĩa với câu hỏi này, và rỗng ở
        // dòng đầu file. Đặt nhầm vào trong `row_cells` làm hỏng đúng tính năng
        // mà nó phục vụ.
        const CELL_BAR_LOOKBACK: usize = 32;
        let before = span.start.saturating_sub(CELL_BAR_LOOKBACK);
        if !text.as_bytes()[before..span.start].contains(&b'|') {
            return None;
        }

        let (mut line_start, cells) = row_cells(text, span.start)?;
        let col = column_at(&cells, span.start)?;
        let cell = cells.get(col)?.clone();

        // Lùi từng dòng tìm hàng tiêu đề: cùng số ô, và ô ở cột ấy có chữ cái —
        // điều kiện sau loại luôn hàng kẻ ngang `|---|---|`.
        let mut header = None;
        for _ in 0..MAX_ROWS_BACK {
            if line_start == 0 {
                break;
            }
            let prev_start = text[..line_start - 1].rfind('\n').map_or(0, |i| i + 1);
            let Some((_, prev)) = row_cells(text, prev_start) else {
                break;
            };
            if prev.len() == cells.len()
                && let Some(hc) = prev.get(col)
                && text[hc.clone()].chars().any(char::is_alphabetic)
            {
                header = Some(self.best_hit_in(hc.clone(), entity, 0.8));
                break;
            }
            line_start = prev_start;
        }
        Some(TableContext { cell, header })
    }

    /// Từ khóa mạnh nhất của `entity` nằm **trọn trong** `range`, nhân `factor`.
    fn best_hit_in(
        &self,
        range: std::ops::Range<usize>,
        entity: Entity,
        factor: f32,
    ) -> (f32, Option<&'static str>) {
        let from = self.hits.partition_point(|h| h.start < range.start);
        let mut best = 0.0f32;
        let mut which = None;
        for h in &self.hits[from..] {
            if h.start >= range.end {
                break;
            }
            if h.end > range.end {
                continue;
            }
            let k = KEYWORDS[h.keyword as usize];
            if k.entity != entity {
                continue;
            }
            let w = k.weight * factor;
            if w > best {
                best = w;
                which = Some(k.text);
            }
        }
        (best, which)
    }

    /// Số hit từ khóa đã tìm thấy. Dùng để đo hiệu năng.
    #[cfg(test)]
    pub fn hit_count(&self) -> usize {
        self.hits.len()
    }

    /// Có từ khóa của `entity` ngay trước span không (trong `left` byte).
    pub fn has_before(&self, entity: Entity, span: std::ops::Range<usize>, left: usize) -> bool {
        let lo = span.start.saturating_sub(left);
        let from = self.hits.partition_point(|h| h.start < lo);
        self.hits[from..]
            .iter()
            .take_while(|h| h.start < span.start)
            .any(|h| h.end <= span.start && KEYWORDS[h.keyword as usize].entity == entity)
            || self.glued_at(span.start).any(|k| k.entity == entity)
    }

    /// Chỗ kết thúc của mọi nhãn **chỉ tên người**.
    ///
    /// Không gồm từ xưng hô (`anh`, `chị`, trọng số 0,15): chúng đứng trước mọi
    /// thứ, không chỉ trước tên.
    pub fn name_labels(&self) -> impl Iterator<Item = usize> + '_ {
        self.hits
            .iter()
            .filter(|h| h.names_a_person())
            .map(|h| h.end)
    }

    /// Nhãn chỉ tên người gần nhất kết thúc trước `at`, trong tầm một dấu nối.
    pub fn name_label_before(&self, at: usize) -> Option<usize> {
        let to = self.hits.partition_point(|h| h.start < at);
        self.hits[..to]
            .iter()
            .rev()
            .take(4)
            .filter(|h| h.names_a_person() && h.end <= at)
            .map(|h| h.end)
            .max()
    }

    /// Mọi lần xuất hiện của từ khóa thuộc `entity`.
    #[cfg(test)]
    pub fn hits_for(&self, entity: Entity) -> impl Iterator<Item = &Hit> {
        self.hits
            .iter()
            .filter(move |h| KEYWORDS[h.keyword as usize].entity == entity)
    }
}

/// Những gì bảng nói về một dãy số nằm trong hàng gạch đứng.
#[derive(Debug)]
pub(crate) struct TableContext {
    /// Ô chứa chính dãy số ấy.
    pub cell: std::ops::Range<usize>,
    /// Boost từ ô tiêu đề **cùng cột**.
    ///
    /// `None` nghĩa là **không tìm thấy hàng tiêu đề** — khác hẳn với
    /// `Some((0.0, None))`, nghĩa là có tiêu đề nhưng ô ấy không chứa từ khóa
    /// nào của thực thể đang xét. Phân biệt hai ca này là điều kiện để chặn
    /// cộng điểm xuyên ô mà không phá bảng khoá–giá trị: ở đó không có hàng
    /// tiêu đề, và nhãn nằm đúng ở ô bên cạnh (`| Số BHXH | 0309887766 |`).
    pub header: Option<(f32, Option<&'static str>)>,
}

/// Các ô của hàng bảng chứa byte `at`, nếu dòng ấy trông như một hàng gạch đứng.
///
/// "Trông như một hàng": sau khi bỏ khoảng trắng đầu thì bắt đầu bằng `|` và có
/// từ ba dấu `|` trở lên, tức ít nhất hai ô. Hàng kẻ ngang (`|---|---|`) vẫn
/// được tách ở đây; loại nó là việc của bên gọi, vì nó là hàng hợp lệ, chỉ không
/// phải tiêu đề.
///
/// `at` chỉ dùng để **tìm dòng**, không cần nằm trong một ô: bên gọi truy ngược
/// bằng vị trí đầu dòng, mà vị trí ấy trỏ đúng vào dấu `|` đầu tiên — không
/// thuộc ô nào. Trộn hai việc ấy vào một hàm là lỗi tôi vừa mắc.
pub(crate) fn row_cells(text: &str, at: usize) -> Option<(usize, Vec<std::ops::Range<usize>>)> {
    /// Quét ngược tìm đầu dòng xa nhất bao nhiêu byte.
    ///
    /// Không có giới hạn này thì hàm là **O(n) mỗi lần gọi** trên văn bản không
    /// có ký tự xuống dòng, và nó được gọi cho mỗi dãy số — tức O(n²). Đo thật:
    /// một dòng 280 KB dày dãy số mất **1,57 giây**, so với 5,2 MB/s thường
    /// ngày. Phép quét đứng TRƯỚC điều kiện rẻ "dòng này có giống hàng bảng
    /// không", nên nó trả giá cả ở những văn bản không có bảng nào.
    ///
    /// 4 KiB: dài hơn mọi hàng bảng có thật, ngắn hơn hẳn một văn bản. Quá giới
    /// hạn mà chưa gặp xuống dòng thì dòng ấy quá dài để là một hàng bảng.
    const MAX_LINE_SCAN: usize = 4096;

    let at = at.min(text.len());
    let bytes = text.as_bytes();
    let from = at.saturating_sub(MAX_LINE_SCAN);
    // Tìm theo byte, không cắt chuỗi: `from` có thể rơi giữa một ký tự nhiều
    // byte, mà `\n` là ASCII nên tìm byte vẫn đúng.
    let line_start = match bytes[from..at].iter().rposition(|b| *b == b'\n') {
        Some(i) => from + i + 1,
        None if from == 0 => 0,
        None => return None,
    };
    let line_end = text[line_start..]
        .find('\n')
        .map_or(text.len(), |i| line_start + i);
    let line = &text[line_start..line_end];
    if !line.trim_start().starts_with('|') || line.bytes().filter(|b| *b == b'|').count() < 3 {
        return None;
    }

    let mut spans = Vec::new();
    let mut cell_start: Option<usize> = None;
    for (i, b) in line.bytes().enumerate() {
        if b != b'|' {
            continue;
        }
        let bar = line_start + i;
        if let Some(cs) = cell_start {
            spans.push(cs..bar);
        }
        cell_start = Some(bar + 1);
    }
    Some((line_start, spans))
}

/// Ô thứ mấy chứa byte `at`.
pub(crate) fn column_at(spans: &[std::ops::Range<usize>], at: usize) -> Option<usize> {
    spans.iter().position(|c| c.contains(&at))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Văn bản ngắn và dài đi qua hai máy tìm khác nhau, nên chúng phải khớp y như nhau.
    #[test]
    fn both_automata_find_the_same_keywords_in_the_same_order() {
        let text: String = KEYWORDS
            .iter()
            .flat_map(|k| [k.text, " ", k.text, "_"])
            .collect();
        for kind in [MatchKind::Standard, MatchKind::LeftmostLongest] {
            let m = Matcher::new(kind, PATTERNS.0.clone());
            let find = |ac: &AhoCorasick| {
                let hit = |m: aho_corasick::Match| (m.pattern().as_usize(), m.start(), m.end());
                match kind {
                    MatchKind::Standard => ac.find_overlapping_iter(&text).map(hit).collect(),
                    _ => ac.find_iter(&text).map(hit).collect::<Vec<_>>(),
                }
            };
            let short = find(m.for_text(1));
            assert!(m.fast.get().is_none() && !short.is_empty());
            assert_eq!(short, find(m.for_text(Matcher::WORTH_IT)));
            assert!(m.fast.get().is_some());
        }
    }
    use crate::normalize::Normalized;

    fn scan(text: &str) -> Context {
        Context::scan(text, &Normalized::new(text))
    }

    #[test]
    fn finds_keyword_without_diacritics() {
        let original = "Căn cước công dân số 001199012345";
        let ctx = scan(original);
        let span = original.find("001199012345").unwrap();
        let (boost, which) = ctx.boost(Entity::NationalId, span..span + 12, 40, 10);
        assert!(boost > 0.0, "phải thấy từ khóa 'can cuoc cong dan'");
        assert!(which.unwrap().contains("can cuoc"));
    }

    #[test]
    fn respects_word_boundaries() {
        // "dt" không được khớp trong "ddt" hay "dtx"
        let ctx = scan("mada dtx 0912345678");
        assert_eq!(ctx.hits_for(Entity::Phone).count(), 0);
        let ctx2 = scan("DT 0912345678");
        assert_eq!(ctx2.hits_for(Entity::Phone).count(), 1);
    }

    #[test]
    fn keyword_outside_window_does_not_boost() {
        let filler = "x".repeat(300);
        let original = format!("CCCD {filler} 001199012345");
        let ctx = scan(&original);
        let span = original.find("001199012345").unwrap();
        let (boost, _) = ctx.boost(Entity::NationalId, span..span + 12, 40, 10);
        assert_eq!(boost, 0.0);
    }

    #[test]
    fn nearer_keyword_wins() {
        let original = "Hồ sơ (CCCD 070302554870, MST 056213244521) đã nhận";
        let ctx = scan(original);

        let id_at = original.find("070302554870").unwrap();
        let tax_at = original.find("056213244521").unwrap();

        // Với số thứ nhất, CCCD gần hơn MST.
        let (id_boost, _) = ctx.boost(Entity::NationalId, id_at..id_at + 12, 56, 24);
        let (tax_boost, _) = ctx.boost(Entity::PersonalTaxId, id_at..id_at + 12, 56, 24);
        assert!(
            id_boost > tax_boost,
            "CCCD {id_boost} phải thắng MST {tax_boost}"
        );

        // Với số thứ hai, MST dán liền nên phải thắng CCCD ở xa.
        let (id_boost2, _) = ctx.boost(Entity::NationalId, tax_at..tax_at + 12, 56, 24);
        let (tax_boost2, _) = ctx.boost(Entity::PersonalTaxId, tax_at..tax_at + 12, 56, 24);
        assert!(
            tax_boost2 > id_boost2,
            "MST {tax_boost2} phải thắng CCCD {id_boost2}"
        );
    }

    #[test]
    fn adjacent_keyword_gets_full_weight() {
        let original = "CCCD 001199012345";
        let ctx = scan(original);
        let at = original.find("001199012345").unwrap();
        let (b, _) = ctx.boost(Entity::NationalId, at..at + 12, 56, 24);
        assert!(b > 0.39, "từ khóa dán liền phải gần đủ 0.40, nhận {b}");
    }

    #[test]
    fn colon_keywords_match() {
        let ctx = scan("Tên: Nguyễn Văn A");
        assert!(ctx.hits_for(Entity::Person).count() >= 1);
    }
}
