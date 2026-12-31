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

use super::{Doc, Recognizer, scan::DigitRun, scan::Word};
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

/// Rơ-moóc và sơ-mi rơ-moóc: sê-ri `R`, năm chữ số. Đòi đủ năm số và dấu gạch vì `80R22`
/// là cỡ lốp.
static PLATE_TRAILER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{2})(R)-(\d{3}\.?\d{2})(?:\b|_)").unwrap());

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
        r"(?i)\b(\d{{2}})([{s}]{{1,2}}|[{s}]\d)[\s\-\.‐‑–]?(\d{{3}}[\s\.\-]?\d{{2}}|\d{{3,4}})(?:\b|_)",
        s = PLATE_SERIES
    ))
    .unwrap()
});

static PLATE_SPECIAL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\b(\d{{2}})({sp})[\s\-\.‐‑–]?(\d{{3}}[\s\.\-]?\d{{2}}|\d{{2,5}})\b",
        sp = PLATE_SPECIAL
    ))
    .unwrap()
});

/// Biển xe máy viết như **in trên biển**: `29-B1` ở dòng trên, `123.45` ở dòng
/// dưới. Mã địa phương và seri cách nhau một dấu, khác với biển ô tô `51H-`.
///
/// Chỉ chữ hoa, và phải có dấu ngăn trước dãy số: `12-a1 2024` là một mã phòng.
static PLATE_MOTORBIKE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^([0-9]{{2}})[ \-‐‑–]([{s}][0-9]|(?i:[{s}]{{2}}|[{s}][0-9]))[\s\-‐‑–]([0-9]{{3}}\.[0-9]{{2}}|[0-9]{{4,5}})\b",
        s = PLATE_SERIES
    ))
    .unwrap()
});

/// Hộ chiếu: 1-2 chữ cái rồi 7 chữ số, hoặc một chữ cái rồi 8 chữ số.
static PASSPORT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b([A-Za-z]{1,2}\d{7}|[A-Za-z]\d{8})\b").unwrap());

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
            Entity::GeoLocation,
        ]
    }

    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>) {
        emails(doc, out);
        urls(doc, out);
        ips(doc, out);
        plates(doc, out);
        ipv6_addresses(doc, out);
        geo_locations(doc, out);
        written_coordinates(doc, out);

        // Năm mẫu còn lại đều bắt đầu bằng "soi từng token", nên chúng đi **một
        // lượt** chung thay vì năm lượt nối nhau.
        //
        // Không phải dọn cho gọn: `Word` nặng 72 byte, và một tệp 2 MB có chừng
        // 360 nghìn token, tức 26 MB. Năm lượt là 130 MB đọc từ bộ nhớ cho một
        // việc mà mỗi lượt chỉ cần vài byte đầu của token. Cổng vào của năm mẫu
        // loại trừ nhau gần hết — token phải có chữ số, hoặc dài đúng 2, đúng 4,
        // hoặc bỏ dấu ra `at` — nên gộp lại không làm vòng lặp này nặng thêm:
        // đo được **−3,4 ms trên 2 MB**. Xem mục 44 của `docs/verification.md`.
        for w in doc.words {
            obfuscated_email_at(doc, w, out);
            passport_at(doc, w, out);
            health_card_at(doc, w, out);
            mac_address_at(doc, w, out);
            cisco_mac_at(doc, w, out);
        }
    }
}

/// Vĩ độ của phần đất liền và biển đảo Việt Nam, làm tròn ra ngoài.
///
/// Cực bắc là Lũng Cú (Hà Giang) ở 23°23'B, cực nam là mũi Cà Mau ở 8°34'B, và
/// quần đảo Trường Sa kéo xuống dưới 7°B. Lấy 6,5..=23,5 là bao trọn với một
/// biên dự phòng.
const VN_LAT: std::ops::RangeInclusive<f64> = 6.5..=23.5;

/// Kinh độ của phần đất liền và biển đảo Việt Nam, làm tròn ra ngoài.
///
/// Đất liền từ 102°09'Đ (A Pa Chải) tới 109°28'Đ (mũi Đôi), còn Trường Sa vươn
/// sang 117°Đ+. Lấy 102,0..=118,0.
///
/// Điều đáng giá nhất ở hai khoảng này là chúng **rời nhau**: không số nào vừa
/// là vĩ độ vừa là kinh độ Việt Nam. Nhờ thế thứ tự `lat,lon` (quy ước của hầu
/// hết API) và `lon,lat` (quy ước của GeoJSON) tự phân biệt được, không phải
/// đoán và cũng không phải bắt người dùng khai.
const VN_LON: std::ops::RangeInclusive<f64> = 102.0..=118.0;

/// Phần thập phân tối thiểu để một cặp số tự nó là toạ độ, không cần từ khóa.
///
/// Bốn chữ số là khoảng 11 m — đủ hẹp để chỉ một chỗ. Cổng này tồn tại vì **dấu
/// chấm trong tiếng Việt là dấu phần nghìn**: `10.762, 106.660` đọc theo lối
/// Việt là hai số tiền "mười nghìn bảy trăm sáu hai" và "một trăm linh sáu
/// nghìn sáu trăm sáu mươi", mà đọc theo lối toạ độ lại là một điểm ở Sài Gòn.
/// Ba chữ số sau dấu chấm là đúng hình dạng nhóm phần nghìn, nên cặp ấy thật sự
/// nhập nhằng và chỉ được nhận khi có từ khóa.
///
/// Cặp nhóm phần nghìn **đầy đủ** thì đã bị loại từ trước: `10.762.622` là một
/// dãy ba nhóm, mà cổng dưới chỉ nhận dãy đúng hai nhóm.
const GEO_MIN_FRACTION: usize = 4;

/// Chuỗi nằm giữa hai dãy số có đúng là một dấu ngăn của cặp toạ độ không.
///
/// Hai hình dạng được nhận, và đều phải có **một thứ gì đó** nối hai con số lại:
///
/// - một dấu phẩy: `, `, `,"lon":`, `, longitude: `, `,lng=`;
/// - hoặc một tên khóa, khi không có dấu phẩy: `lat=10.762622 lon=106.660172`.
///   Đây là cách log viết nhiều nhất, và bản đầu của cổng này — đòi đúng một dấu
///   phẩy — bỏ sót đúng một phần ba bộ sinh vì nó.
///
/// Khoảng trắng trần thì **không**: `10.7500 106.2500` không có gì nói hai số ấy
/// thuộc về nhau, và hai ô cạnh nhau trong một bảng trông y hệt thế.
///
/// Giới hạn 24 byte giữ cho nó không với qua nửa câu để ghép hai con số chẳng
/// liên quan.
fn geo_gap(gap: &str) -> bool {
    // `12.71264N, 108.07739E`: chữ chỉ hướng dính vào con số, không phải tên khóa.
    let gap = &gap[compass(gap)..];
    // Tên khóa tiếng Việt có dấu: `vĩ độ 15.8472 kinh độ 109.6315`.
    let named = ["kinh độ", "Kinh độ", "vĩ độ", "Vĩ độ"]
        .iter()
        .find_map(|k| gap.split_once(k));
    if let Some((before, after)) = named {
        let filler = |s: &str| {
            s.len() <= 4
                && s.bytes().all(|b| {
                    b.is_ascii_whitespace() || matches!(b, b',' | b';' | b':' | b'=' | b'-')
                })
        };
        return filler(before) && filler(after);
    }
    if gap.len() > 24 {
        return false;
    }
    let commas = gap.bytes().filter(|b| *b == b',').count();
    if commas > 1 {
        return false;
    }
    let shape_ok = gap
        .bytes()
        .all(|b| b == b',' || b == b'=' || b.is_ascii_whitespace() || is_geo_key_byte(b));
    let named = gap.bytes().any(|b| b.is_ascii_alphabetic());
    shape_ok && (commas == 1 || named)
}

/// Độ dài của phần chỉ hướng đứng ngay sau một toạ độ: `°N`, `N`, `° E`, `Đ`.
fn compass(after: &str) -> usize {
    let rest = after.strip_prefix('°').unwrap_or(after);
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let mut chars = rest.chars();
    match chars.next() {
        Some(c @ ('N' | 'S' | 'E' | 'W' | 'B' | 'Đ'))
            if !chars.next().is_some_and(char::is_alphanumeric) =>
        {
            after.len() - rest.len() + c.len_utf8()
        }
        _ if after.starts_with('°') => '°'.len_utf8(),
        _ => 0,
    }
}

/// Ký tự được phép trong phần tên khóa của dấu ngăn.
fn is_geo_key_byte(b: u8) -> bool {
    b.is_ascii_alphabetic() || matches!(b, b'"' | b'\'' | b':' | b'_' | b'-')
}

/// Đọc một dãy đúng hai nhóm thành số thực, kèm độ dài phần thập phân.
///
/// Trả `None` cho mọi hình dạng khác, kể cả `10.762.622` (ba nhóm, tức nhóm
/// phần nghìn) và `192.168` — cái sau có hai nhóm nhưng đi qua `ips` trước.
fn geo_number(run: &DigitRun<'_>) -> Option<(f64, usize)> {
    if run.groups.len() != 2 {
        return None;
    }
    let (int, frac) = run.raw.split_once('.')?;
    if frac.contains('.') || int.is_empty() || frac.is_empty() {
        return None;
    }
    Some((run.raw.parse::<f64>().ok()?, frac.len()))
}

/// Toạ độ vị trí: một cặp số thập phân đọc được thành vĩ độ và kinh độ.
///
/// Điều 4 NĐ 356/2025/NĐ-CP xếp *"vị trí của cá nhân được xác định qua dịch vụ
/// định vị"* vào dữ liệu cá nhân **nhạy cảm**, và chỗ nó rò rỉ nhiều nhất là
/// đúng loại dữ liệu thư viện này nhắm tới: log của ứng dụng di động, payload
/// JSON, bản ghi chuyến xe.
///
/// # Hai mức bằng chứng
///
/// Cặp **trong khung Việt Nam** với từ bốn chữ số thập phân trở lên tự nó là đủ:
/// hai khoảng giá trị rời nhau, nên một cặp rơi đúng vào chúng theo một trong
/// hai thứ tự là chuyện khó xảy ra tình cờ. Đây là cùng một lối nghĩ đã dùng cho
/// CCCD: cấu trúc hợp lệ là bằng chứng, không phải từ khóa.
///
/// Cặp **ngoài khung** chỉ được nhận khi có từ khóa. Người Việt đi nước ngoài
/// thì toạ độ của họ vẫn là dữ liệu vị trí của họ, nên bỏ hẳn là sai; nhưng
/// `|vĩ độ| <= 90, |kinh độ| <= 180` thì rộng đến mức gần như mọi cặp số thập
/// phân đều lọt, nên tự nó không thể là bằng chứng.
///
/// # Chưa nhận
///
/// Một con số lẻ không có con số kia bên cạnh. Các cách viết cho người đọc, kể cả
/// độ-phút-giây, do [`written_coordinates`] lo.
fn geo_locations(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for pair in doc.runs.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let Some((mut x, fx)) = geo_number(a) else {
            continue;
        };
        let Some((mut y, fy)) = geo_number(b) else {
            continue;
        };
        if !geo_gap(&doc.text[a.end..b.start]) {
            continue;
        }

        // Dấu trừ ngay trước một dãy thuộc về con số. Chỉ cần cho mức toàn cầu:
        // khung Việt Nam nằm trọn ở bắc bán cầu và đông bán cầu.
        let start = if a.left == Some('-') {
            doc.text[..a.start].rfind('-').unwrap_or(a.start)
        } else {
            a.start
        };
        if start < a.start {
            x = -x;
        }
        if b.left == Some('-') {
            y = -y;
        }
        // Hai đầu của cặp không được giáp chữ hoặc số: `v1.2345, 6.7890` là số
        // phiên bản dính vào tên, không phải một vị trí.
        let left = doc.text[..start].chars().next_back();
        if left.is_some_and(char::is_alphanumeric)
            || b.right.is_some_and(char::is_alphanumeric) && compass(&doc.text[b.end..]) == 0
        {
            continue;
        }

        let in_vn = (VN_LAT.contains(&x) && VN_LON.contains(&y))
            || (VN_LON.contains(&x) && VN_LAT.contains(&y));
        let plausible = (-90.0..=90.0).contains(&x) && (-180.0..=180.0).contains(&y)
            || (-180.0..=180.0).contains(&x) && (-90.0..=90.0).contains(&y);

        let (base, note) = if in_vn && fx >= GEO_MIN_FRACTION && fy >= GEO_MIN_FRACTION {
            (0.55, "cặp vĩ độ/kinh độ nằm trong khung Việt Nam")
        } else if plausible && fx >= 2 && fy >= 2 {
            (
                0.20,
                "cặp số đọc được thành vĩ độ/kinh độ, ngoài khung Việt Nam",
            )
        } else {
            continue;
        };

        // Một cặp, **hai** kết quả — mỗi con số một span.
        //
        // Một span phủ cả cặp đọc xuôi hơn trong văn xuôi, nhưng nó nuốt cả phần
        // nằm giữa, và phần ấy có khi là cấu trúc của tài liệu:
        // `{"lat":10.762622,"lon":106.660172}` sẽ ra
        // `{"lat":<GEO_LOCATION_1>}` — **mất hẳn khóa `"lon"`**, tức bản đã che
        // không còn nói được rằng ở đó từng có một kinh độ. Hai span thì ra
        // `{"lat":<GEO_LOCATION_1>,"lon":<GEO_LOCATION_2>}`: cả hai khóa còn
        // nguyên, ai đọc cũng thấy cái gì đã bị che ở đâu.
        //
        // Nói cho đúng: bản đã che **không** còn là JSON phân tích được, vì nhãn
        // nằm ở chỗ một số không có nháy. Nhưng đó đúng với mọi trường số của
        // thư viện này, không riêng toạ độ, và chữa nó là việc của người gọi.
        // Cái hai span chữa được là mất khóa — chuyện chỉ toạ độ mới gặp, vì chỉ
        // toạ độ mới là một thực thể trải trên hai trường.
        //
        // Quyết định vẫn là của **cặp**: một con số đứng một mình không bao giờ
        // ra kết quả, nó chỉ thừa hưởng điểm của cặp mà nó thuộc về.
        let whole = start..b.end;
        let (boost, which) = kw(doc, Entity::GeoLocation, whole);
        for span in [start..a.end, b.start..b.end] {
            let mut f = Finding::new(
                Entity::GeoLocation,
                span.clone(),
                base + boost,
                &doc.text[span],
                NAME,
            )
            .note(note);
            if let Some(n) = which.clone() {
                f = f.note(n);
            }
            out.push(f);
        }
    }
}

/// Một tọa độ ở ngay đầu chuỗi: `10.7298`, `10,7298`, `21°02'09.7"N`.
static COORDINATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"^(?:([0-9]{1,3})[.,]([0-9]{4,9})|([0-9]{1,3}) ?° ?([0-9]{1,2}) ?['’′] ?([0-9]{1,2}(?:[.,][0-9]{1,4})?) ?(?:"|”|″|''|’’)?(?: ?[NEBĐnebđ]\b)?)"#,
    )
    .unwrap()
});

/// Phần giữa hai con số: dấu ngăn, chữ chỉ hướng, tên khóa.
static BETWEEN_COORDINATES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?i:[\s,;:/|()=.-]|°|\b(?:độ|do|vĩ|vi|kinh|bắc|bac|đông|dong|lat|lon|lng|long|latitude|longitude|n|e|b|đ|l|x|y)\b){1,40}",
    )
    .unwrap()
});

fn coordinate_at(text: &str) -> Option<(f64, usize)> {
    let mut to = text.len().min(40);
    while !text.is_char_boundary(to) {
        to -= 1;
    }
    // Cổng rẻ: sau phần nguyên phải là bốn chữ số lẻ hoặc dấu độ.
    let b = text.as_bytes();
    let head = b.iter().take_while(|x| x.is_ascii_digit()).count();
    let shaped = match b.get(head..)? {
        [b'.' | b',', frac @ ..] => frac.iter().take_while(|x| x.is_ascii_digit()).count() >= 4,
        rest => rest
            .strip_prefix(b" ")
            .unwrap_or(rest)
            .starts_with("°".as_bytes()),
    };
    if !shaped {
        return None;
    }
    let c = COORDINATE.captures(&text[..to])?;
    let len = c.get(0)?.end();
    let after = &text.as_bytes()[len..];
    if after.first().is_some_and(u8::is_ascii_digit)
        || matches!(after, [b'.', b'0'..=b'9', ..])
        || c.get(1).is_none() && after.first().is_some_and(u8::is_ascii_alphanumeric)
    {
        return None;
    }
    let g = |i: usize| c.get(i)?.as_str().replace(',', ".").parse::<f64>().ok();
    let value = match c.get(2) {
        Some(f) => format!("{}.{}", &c[1], f.as_str()).parse().ok()?,
        None => {
            let (minutes, seconds) = (g(4)?, g(5)?);
            if minutes >= 60.0 || seconds >= 60.0 {
                return None;
            }
            g(3)? + minutes / 60.0 + seconds / 3600.0
        }
    };
    Some((value, len))
}

/// Trong 48 byte đứng trước `at` có chữ chỉ một vị trí.
fn speaks_of_a_place(doc: &Doc<'_>, at: usize) -> bool {
    const PLACES: &[&str] = &[
        "toa do", "vi tri", "dinh vi", "diem", "ghim", "gps", "ban do", "map", "vi do", "km",
        "location",
    ];
    let from = super::floor_boundary(doc.text, at.saturating_sub(48));
    let left = doc.folded(from..at);
    PLACES.iter().any(|w| left.contains(w))
}

/// Cặp tọa độ viết cho người đọc: `vĩ độ 10,7107; kinh độ 106,7120`, `10.82 / 106.70` đủ
/// bốn chữ số lẻ, `21°02'09.7"N, 105°54'29.1"E`.
///
/// Dấu ngăn thì tự do, nên bằng chứng nằm ở chính cặp số: vĩ độ trước, kinh độ sau, cả hai
/// trong khung Việt Nam. Cặp nào [`geo_locations`] đã nhận thì thôi.
fn written_coordinates(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    let text = doc.text;
    let known: Vec<usize> = out
        .iter()
        .filter(|f| f.entity == Entity::GeoLocation)
        .map(|f| f.start)
        .collect();
    let mut done = 0;
    for run in doc.runs {
        let b = &text.as_bytes()[run.start..];
        let head = b.iter().take(4).take_while(|c| c.is_ascii_digit()).count();
        // Vĩ độ Việt Nam có một hay hai chữ số, rồi dấu lẻ hoặc dấu độ.
        if run.start < done
            || !matches!(head, 1 | 2)
            || !matches!(b.get(head), Some(b'.' | b',' | b' ' | 0xC2))
            || run
                .left
                .is_some_and(|c| c.is_alphanumeric() || "-.,".contains(c))
            || known.binary_search(&run.start).is_ok()
        {
            continue;
        }
        let Some((x, len)) = coordinate_at(&text[run.start..]) else {
            continue;
        };
        let first = run.start..run.start + len;
        let mut to = text.len().min(first.end + 60);
        while !text.is_char_boundary(to) {
            to -= 1;
        }
        let Some(gap) = BETWEEN_COORDINATES.find(&text[first.end..to]) else {
            continue;
        };
        let at = first.end + gap.end();
        if gap.as_str().matches('\n').count() > 1 {
            continue;
        }
        let Some((y, len)) = coordinate_at(&text[at..]) else {
            continue;
        };
        if !VN_LAT.contains(&x) || !VN_LON.contains(&y) {
            continue;
        }
        let second = at..at + len;
        // Hai ô cạnh nhau trong một bảng trông y hệt, nên cần một chữ chỉ vị trí.
        let cells = gap
            .as_str()
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, '|' | '/'));
        if cells && !text[first.clone()].contains('°') && !speaks_of_a_place(doc, first.start) {
            continue;
        }
        done = second.end;
        let (boost, which) = kw(doc, Entity::GeoLocation, first.start..second.end);
        for span in [first, second] {
            let mut f = Finding::new(
                Entity::GeoLocation,
                span.clone(),
                0.55 + boost,
                &text[span],
                NAME,
            )
            .note("cặp vĩ độ/kinh độ nằm trong khung Việt Nam");
            if let Some(n) = which.clone() {
                f = f.note(n);
            }
            out.push(f);
        }
    }
}

fn kw(doc: &Doc<'_>, e: Entity, span: std::ops::Range<usize>) -> (f32, Option<String>) {
    super::numeric::boost_in(doc, e, span, LEFT_WINDOW, RIGHT_WINDOW)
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
            spaced_email_at(doc, at, out);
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

/// `mai.khuyen84 @gmail.com`: một dấu cách lọt vào cạnh `@`.
///
/// Chỉ với vài nhà cung cấp hộp thư cá nhân, và chỉ khi phần trước có số hay
/// dấu chấm: `mua tại @ tiki.vn` và `gặp @lan` cũng là chữ, dấu cách, rồi `@`.
fn spaced_email_at(doc: &Doc<'_>, at: usize, out: &mut Vec<Finding>) {
    const MAILBOXES: &[&str] = &[
        "gmail.com",
        "yahoo.com.vn",
        "yahoo.com",
        "hotmail.com",
        "outlook.com",
        "icloud.com",
    ];
    let b = doc.text.as_bytes();
    let from = at + 1 + usize::from(b.get(at + 1) == Some(&b' '));
    let Some(host) = MAILBOXES.iter().find(|h| {
        b.get(from..from + h.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(h.as_bytes()))
            && !b
                .get(from + h.len())
                .is_some_and(|c| is_domain_byte(*c) && *c != b'.')
    }) else {
        return;
    };
    let hi = at - usize::from(at > 0 && b[at - 1] == b' ');
    let mut lo = hi;
    while lo > 0 && is_local_byte(b[lo - 1]) {
        lo -= 1;
    }
    let local = &b[lo..hi];
    if local.len() < 4
        || !local[0].is_ascii_alphanumeric()
        || !local
            .iter()
            .any(|c| c.is_ascii_digit() || matches!(c, b'.' | b'_'))
        || !local.iter().any(u8::is_ascii_alphabetic)
        || lo > 0 && b[lo - 1] >= 0x80
    {
        return;
    }
    let span = lo..from + host.len();
    out.push(
        Finding::new(Entity::Email, span.clone(), 0.60, &doc.text[span], NAME)
            .with_normalized(format!("{}@{host}", doc.text[lo..hi].to_lowercase()))
            .note("địa chỉ email có dấu cách lọt vào cạnh `@`"),
    );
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
fn obfuscated_email_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    let text = doc.text;
    let b = text.as_bytes();

    if w.folded != "at" || w.start == 0 {
        return;
    }
    let close = match b[w.start - 1] {
        b'(' => b')',
        b'[' => b']',
        _ => return,
    };
    if b.get(w.end) != Some(&close) {
        return;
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
        return;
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
        return;
    }

    let address = format!("{}@{}", &text[lo..local_end], domain);
    let full = EMAIL
        .find(&address)
        .is_some_and(|m| m.start() == 0 && m.end() == address.len());
    if !full {
        return;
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

fn urls(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    // Văn bản ngắn thì tìm chuỗi rẻ hơn nhiều so với dựng mẫu; văn bản dài thì mẫu tự lọc.
    if doc.text.len() < 4096 && !doc.text.contains("://") && !doc.norm.text().contains("www.") {
        return;
    }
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
        if run.groups.len() < 4 {
            continue;
        }
        // `arp 192.168.100.228 3C-05-…`: chữ số của trường sau dính vào dãy qua dấu cách.
        let raw = run.raw.split(' ').next().unwrap_or(run.raw);
        let cut = raw.len() < run.raw.len();
        // `\b` của regex cũ: hai đầu không được là chữ/số.
        if run.left.is_some_and(|c| c.is_alphanumeric())
            || !cut && run.right.is_some_and(|c| c.is_alphanumeric())
        {
            continue;
        }
        let parts: Vec<&str> = raw.split('.').collect();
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
        // `7.240.000.000`: số tiền tính bằng tỷ. Không ai viết octet bằng `000`.
        if parts[1..].contains(&"000") {
            continue;
        }
        let m = Span {
            start: run.start,
            end: run.start + raw.len(),
            text: raw,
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
                "mã địa phương {code} không có trong bảng TT 51/2025/TT-BCA"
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

fn motorbike_plate_at(doc: &Doc<'_>, run: &DigitRun<'_>, out: &mut Vec<Finding>) {
    // Cổng rẻ: một dấu ngăn, rồi một chữ cái hoa.
    let rest = &doc.text[run.end..];
    let mut next = rest.chars();
    if !next
        .next()
        .is_some_and(|c| c == ' ' || c == '-' || super::scan::is_dash(c))
        || !next.next().is_some_and(|c| c.is_ascii_alphabetic())
        || run.left.is_some_and(|c| c.is_alphanumeric())
    {
        return;
    }
    let hi = super::scan::floor_boundary(doc.text, run.start + PLATE_WINDOW);
    let Some(c) = PLATE_MOTORBIKE.captures(&doc.text[run.start..hi]) else {
        return;
    };
    let g = |i: usize| c.get(i).unwrap().as_str();
    let span = run.start..run.start + g(0).len();
    // Dấu chấm giữa ba và hai số là cách viết riêng của biển số. Thiếu nó thì
    // `mục 29 B1 12345` trông y hệt, nên phải có nhãn đứng trước.
    let labelled = doc
        .ctx
        .has_before(Entity::LicensePlate, span.clone(), LEFT_WINDOW)
        || super::numeric::header_names(doc, Entity::LicensePlate, span.clone())
        || doc
            .folded(span.start.saturating_sub(12)..span.start)
            .ends_with(" bien ");
    let hyphen = !rest.starts_with(' ');
    let usual = g(2).as_bytes()[0].is_ascii_uppercase() && g(2).as_bytes()[1].is_ascii_digit();
    // `29-B1` là cách viết trên biển; hai chữ cái hay chữ thường thì phải có thêm gạch nối.
    if !(usual || hyphen) {
        return;
    }
    let vouched = labelled
        || hyphen
            && (beside_a_vehicle(doc, &span)
                || out
                    .iter()
                    .rev()
                    .take(8)
                    .any(|f| f.entity == Entity::LicensePlate));
    if !crate::data::PLATE_CODES.contains_key(g(1)) || !(g(3).contains('.') || vouched) {
        return;
    }
    out.push(plate_finding(doc, span, g(1), g(2), g(3), false));
}

/// `xe Honda Lead 38-D5 7535`, `20-B2 2177 màu trắng`.
fn beside_a_vehicle(doc: &Doc<'_>, span: &std::ops::Range<usize>) -> bool {
    let lo = super::floor_boundary(doc.text, span.start.saturating_sub(40));
    let hi = super::floor_boundary(doc.text, doc.text.len().min(span.end + 16));
    let has = |text: &str, words: &[&str]| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|w| words.contains(&w))
    };
    has(
        doc.folded(lo..span.start),
        &[
            "xe", "honda", "yamaha", "suzuki", "vinfast", "sym", "piaggio",
        ],
    ) || doc.folded(span.end..hi).trim_start().starts_with("mau ")
}

fn plates(doc: &Doc<'_>, out: &mut Vec<Finding>) {
    for run in doc.runs {
        if run.digits.len() == 2 && run.raw.len() == 2 {
            motorbike_plate_at(doc, run, out);
        }
        // Mã địa phương là đúng 2 chữ số, ngay sau là ký hiệu seri (chữ cái).
        if run.digits.len() != 2 || !run.right.is_some_and(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        // `\b` của regex cũ ở đầu mẫu.
        if run.left.is_some_and(|c| c.is_alphanumeric()) {
            continue;
        }
        // `thép phi 17a139`: đường kính và khoảng cách cốt thép.
        if doc.text[..run.start].ends_with("phi ") {
            continue;
        }
        plate_at(doc, run.start, out);
    }
}

fn plate_at(doc: &Doc<'_>, mut start: usize, out: &mut Vec<Finding>) {
    'plates: loop {
        let hi = super::scan::floor_boundary(doc.text, start + PLATE_WINDOW);
        let cand = &doc.text[start..hi];

        for (re, special) in [
            (&*PLATE, false),
            (&*PLATE_SPECIAL_RE, true),
            (&*PLATE_TRAILER, false),
        ] {
            let Some(c) = re.captures(cand) else { continue };
            let m = c.get(0).unwrap();
            if m.start() != 0 {
                continue;
            }
            // `anh_59A-123.45_truoc.jpg`: dấu gạch dưới ngăn biển số với tên tệp, không thuộc nó.
            let end = m.end() - usize::from(m.as_str().ends_with('_'));
            // `12AB-1234_5`: còn chữ số sau dấu gạch dưới thì đó là một mã dài hơn.
            if cand[m.end()..].starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            // `18th 2005`: hậu tố thứ tự của tiếng Anh, không phải seri.
            if matches!(c.get(2).unwrap().as_str(), "th" | "st" | "nd" | "rd") {
                continue;
            }
            out.push(plate_finding(
                doc,
                start..start + end,
                c.get(1).unwrap().as_str(),
                c.get(2).unwrap().as_str(),
                c.get(3).unwrap().as_str(),
                special,
            ));
            // `29a 524.00 28e-992.92`: mã địa phương của biển sau dính vào dãy số của biển trước.
            if let [b' ', b'0'..=b'9', b'0'..=b'9', c, ..] = cand.as_bytes()[end..]
                && c.is_ascii_alphabetic()
                && m.as_str().contains('.')
            {
                start += end + 1;
                continue 'plates;
            }
            return;
        }
        return;
    }
}

/// `hộ chiếu C 1234567`: chữ cái và phần số cách nhau một dấu cách, có nhãn đứng sát.
fn spaced_passport_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    let Some(head) = doc.text[..w.start].strip_suffix(' ') else {
        return;
    };
    let letter = head.len().saturating_sub(1);
    if !head.ends_with(|c: char| c.is_ascii_uppercase())
        || head[..letter].ends_with(char::is_alphanumeric)
    {
        return;
    }
    let span = letter..w.end;
    if !doc.ctx.has_before(Entity::Passport, span.clone(), 24) {
        return;
    }
    let (b, note) = kw(doc, Entity::Passport, span.clone());
    let mut f = Finding::new(
        Entity::Passport,
        span.clone(),
        (0.20 + b).clamp(0.0, 1.0),
        &doc.text[span],
        NAME,
    )
    .note("chữ cái và bảy chữ số cách nhau một dấu cách, có nhãn hộ chiếu đứng trước");
    if let Some(n) = note {
        f = f.note(n);
    }
    out.push(f);
}

/// Bảng điểm có cột đầu là mã sinh viên: `MSSV⇥Họ tên⏎B6954037⇥Doãn Tuyết Thúy`.
fn in_a_column_of_codes(doc: &Doc<'_>, at: usize) -> bool {
    /// Không truy ngược quá xa, để một bảng dài không tốn thời gian.
    const BACK: usize = 1500;
    if at == 0 || doc.text.as_bytes()[at - 1] != b'\n' {
        return false;
    }
    let from = super::floor_boundary(doc.text, at.saturating_sub(BACK));
    doc.folded(from..at).lines().any(|line| {
        ["mssv", "ma sv", "ma sinh vien", "ma nv", "ma nhan vien"]
            .iter()
            .filter_map(|k| line.strip_prefix(k))
            .any(|rest| rest.starts_with(['\t', '|', ',', ';', ' ']))
    })
}

fn passport_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    if w.raw.len() == 7 && w.raw.bytes().all(|b| b.is_ascii_digit()) {
        spaced_passport_at(doc, w, out);
        return;
    }
    // `\b...\b` của regex cũ nghĩa là mẫu phủ trọn một token chữ-số.
    if !w.has_digit || !(8..=9).contains(&w.raw.len()) {
        return;
    }
    let Some(c) = PASSPORT.captures(w.raw) else {
        return;
    };
    let m = c.get(0).unwrap();
    if m.start() != 0 || m.end() != w.raw.len() {
        return;
    }
    let m = Span {
        start: w.start,
        end: w.end,
        text: w.raw,
    };
    let letters = w.raw.trim_end_matches(|c: char| c.is_ascii_digit());
    // Chữ thường (`c1234567`) hay tám chữ số (`P01234567`) thì trông như mọi mã khác, nên
    // nhãn phải đứng sát nó.
    if (letters.bytes().any(|b| b.is_ascii_lowercase()) || w.raw.len() - letters.len() == 8)
        && !doc.ctx.has_before(Entity::Passport, m.start()..m.end(), 36)
        && !super::numeric::header_names(doc, Entity::Passport, m.start()..m.end())
    {
        return;
    }
    // `K9233005 (đi bằng hộ chiếu)`: nhìn bên phải xa hơn các loại số khác, vì chữ cái đầu
    // cùng bảy chữ số đã là một dạng khá riêng.
    let (b, note) =
        super::numeric::boost_in(doc, Entity::Passport, m.start()..m.end(), LEFT_WINDOW, 36);
    if b == 0.0 && in_a_column_of_codes(doc, m.start()) {
        return;
    }
    let mut score = 0.20 + b;
    let mut f = Finding::new(
        Entity::Passport,
        m.start()..m.end(),
        score,
        m.as_str(),
        NAME,
    )
    .note("định dạng hộ chiếu hiện hành CHƯA được xác minh: xem docs/verification.md");
    if letters.len() == 1 && "BCDNP".contains(&letters.to_ascii_uppercase()) {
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

/// Hai chữ cái rồi đúng mười ba chữ số, giữa chúng chỉ có dấu cách hoặc gạch đơn.
fn loosely_grouped_card(text: &str, w: &Word<'_>) -> Option<(String, std::ops::Range<usize>)> {
    if !w.raw.is_ascii()
        || !w
            .raw
            .as_bytes()
            .get(..2)?
            .iter()
            .all(u8::is_ascii_alphabetic)
    {
        return None;
    }
    let b = text.as_bytes();
    let mut compact = w.raw[..2].to_string();
    let mut i = w.start + 2;
    while compact.len() < 15 {
        i += usize::from(matches!(b.get(i), Some(b' ' | b'-' | b'.')));
        compact.push(char::from(*b.get(i).filter(|x| x.is_ascii_digit())?));
        i += 1;
    }
    (!b.get(i).is_some_and(u8::is_ascii_alphanumeric)).then_some((compact, w.start..i))
}

fn health_card_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    // `dn 4 79 …`: hai chữ cái đứng riêng thì ngay sau phải là chữ số.
    let detached = w.raw.len() == 2
        && doc
            .text
            .as_bytes()
            .get(w.end + 1)
            .is_some_and(u8::is_ascii_digit);
    if !w.has_digit && !detached {
        return;
    }
    let Some((compact, span)) = health_card_span(doc.text, w).or_else(|| {
        // `GD 4 95 9521008834`, `DN-4-79-…`: mỗi nơi ngắt nhóm một kiểu, nên cần nhãn.
        let loose = loosely_grouped_card(doc.text, w)?;
        doc.ctx
            .has_before(Entity::HealthInsurance, loose.1.clone(), LEFT_WINDOW)
            .then_some(())
            .or_else(|| {
                // `có thẻ CN 3 37 3724258290`: chữ `thẻ` trơn thì mã đối tượng phải có thật.
                let label = doc
                    .folded(super::floor_boundary(doc.text, w.start.saturating_sub(16))..w.start);
                let label = format!(" {}", label.trim_end_matches([' ', ':']));
                let labelled = [
                    " the",
                    " the cu",
                    " the moi",
                    " the bh",
                    " the so",
                    " the dang la",
                ]
                .iter()
                .any(|l| label.ends_with(l));
                (labelled && crate::validate::inspect_health_card(&loose.0)?.group_known)
                    .then_some(())
            })
            .map(|()| loose)
    }) else {
        return;
    };
    let Some(card) = crate::validate::inspect_health_card(&compact) else {
        return;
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

/// Địa chỉ MAC: `00:1A:2B:3C:4D:5E` hoặc `00-1a-2b-3c-4d-5e`.
///
/// Không cần từ khóa: 17 ký tự xen kẽ hex và dấu ngăn là dạng rất riêng, hầu
/// như không trùng thứ gì khác trong văn bản tiếng Việt.
///
/// Ứng viên lấy từ lượt quét đã có — token hex đầu tiên — rồi mới kiểm trên một
/// cửa sổ 17 byte, nên không phải chạy regex qua toàn bộ văn bản.
fn mac_address_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    const MAC_LEN: usize = 17;
    let text = doc.text;
    let bytes = text.as_bytes();
    // Cặp hex đầu tiên: đúng 2 ký tự, và ngay sau là `:` hoặc `-`.
    if w.raw.len() != 2 || !w.raw.bytes().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    if w.start + MAC_LEN > bytes.len() {
        return;
    }
    if !matches!(bytes.get(w.end), Some(b':') | Some(b'-')) {
        return;
    }
    // Không bắt đầu giữa chừng một địa chỉ MAC dài hơn.
    if w.start > 0 && matches!(bytes[w.start - 1], b':' | b'-') {
        return;
    }
    let end = w.start + MAC_LEN;
    let Some(cand) = text.get(w.start..end) else {
        return;
    };
    if !crate::validate::is_mac_address(cand) {
        return;
    }
    // Không được cắt giữa một token dài hơn.
    if bytes.get(end).is_some_and(|c| c.is_ascii_hexdigit()) {
        return;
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

/// Địa chỉ MAC dạng Cisco `3c5a.b411.2233`.
///
/// Đi đường riêng chứ không gộp vào [`mac_address_at`]: ở đó token đầu dài đúng
/// **hai** ký tự và ký tự ngăn là `:` hoặc `-`, còn ở đây là bốn ký tự và dấu
/// chấm. Nhét cả hai vào một vòng lặp thì mỗi điều kiện phải rẽ nhánh hai lần.
///
/// Điểm nền **0,50**, thấp hơn 0,65 của dạng chuẩn. Đó không phải con số cho
/// đẹp: `aa:bb:cc:dd:ee:ff` gần như không thể là thứ gì khác, còn mười hai ký tự
/// hex gom `[4,4,4]` thì về lý vẫn có thể là một mã nội bộ. Cả hai đều trên
/// ngưỡng 0,40 nên tự đứng được — phải thế, vì **không ca nào** trong hai ca của
/// `eval/external` có từ khóa nào khớp bảng `DeviceId` ("MAC" trần và "thiết bị"
/// trần đều không nằm trong đó), nên cổng từ khóa sẽ bỏ sót cả hai.
///
/// Đáng nói là vì sao không thêm `mac` trần vào bảng từ khóa cho xong: bỏ dấu
/// xong `mac` trùng `mắc`, một từ tiếng Việt rất thường gặp. Xem mục 42.
fn cisco_mac_at(doc: &Doc<'_>, w: &Word<'_>, out: &mut Vec<Finding>) {
    const CISCO_LEN: usize = 14;
    let text = doc.text;
    let bytes = text.as_bytes();
    // Nhóm đầu: đúng bốn ký tự hex, ngay sau là dấu chấm.
    if w.raw.len() != 4 || !w.raw.bytes().all(|c| c.is_ascii_hexdigit()) {
        return;
    }
    if bytes.get(w.end) != Some(&b'.') {
        return;
    }
    // Không bắt đầu giữa chừng một dãy dài hơn.
    if w.start > 0 && matches!(bytes[w.start - 1], b'.' | b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F') {
        return;
    }
    let end = w.start + CISCO_LEN;
    let Some(cand) = text.get(w.start..end) else {
        return;
    };
    if !crate::validate::is_mac_address_cisco(cand) {
        return;
    }
    // Hai đầu không dính thêm hex. Dấu chấm phía sau thì được — câu kết thúc
    // bằng "…2233." rất thường — trừ khi sau nó lại là bốn ký tự hex nữa,
    // tức đây là nhóm thứ ba của một thứ bốn nhóm, không phải MAC.
    if bytes.get(end).is_some_and(u8::is_ascii_hexdigit) {
        return;
    }
    if bytes.get(end) == Some(&b'.')
        && text
            .get(end + 1..end + 5)
            .is_some_and(|t| t.len() == 4 && t.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return;
    }
    let (b, note) = kw(doc, Entity::DeviceId, w.start..end);
    let mut f = Finding::new(
        Entity::DeviceId,
        w.start..end,
        (0.50 + b).clamp(0.0, 1.0),
        cand,
        NAME,
    )
    .note("địa chỉ MAC lối Cisco: ba nhóm bốn hex");
    if let Some(n) = note {
        f = f.note(n);
    }
    out.push(f);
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
    // Ứng viên mọc ra từ dấu HAI CHẤM, không từ việc phân loại từng byte.
    //
    // `is_ipv6_address` đòi ít nhất hai dấu hai chấm, nên mọi địa chỉ đều có ít
    // nhất một, và nới ra hai bên từ đó cho đúng cùng một đoạn như lượt quét cũ.
    // Khác biệt là ở cái không phải làm: `a`–`f` đều là chữ số hex, mà cũng đều
    // là chữ cái rất thường gặp trong tiếng Việt ("ba", "cả", "đe", "cafe"), nên
    // lượt cũ dựng một ứng viên ở gần như mọi từ rồi vứt đi. Nó tốn **7,9 ms
    // trên 2 MB** — nhiều hơn tất cả các mẫu còn lại của tệp này cộng lại.
    // `match_indices` đi tìm một byte, việc mà thư viện chuẩn làm theo khối.
    // Xem mục 44 của `docs/verification.md`.
    let mut guard = 0usize;
    for (at, _) in text.match_indices(':') {
        // Dấu hai chấm thứ hai trở đi của cùng một đoạn: đoạn ấy xét rồi.
        if at < guard {
            continue;
        }
        let mut start = at;
        while start > 0 && is_candidate_byte(bytes[start - 1]) {
            start -= 1;
        }
        let mut i = at + 1;
        while i < bytes.len() && is_candidate_byte(bytes[i]) {
            i += 1;
        }
        guard = i;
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
