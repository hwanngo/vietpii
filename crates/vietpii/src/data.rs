//! Bảng dữ liệu tham chiếu, nhúng sẵn vào binary.
//!
//! Mỗi bảng ghi rõ nguồn văn bản pháp luật ngay trong file CSV ở `crates/vietpii/data/`
//! và trạng thái đã đối chiếu hay chưa. Quy tắc thiết kế: **bảng sai chỉ làm giảm
//! độ chính xác, không làm mất kết quả** — recognizer không loại bỏ một ứng viên
//! chỉ vì mã của nó không có trong bảng, nó chỉ trừ điểm. Lý do: theo kế hoạch,
//! bỏ sót PII nguy hiểm hơn che nhầm.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::sync::LazyLock;

const PROVINCE_CODES_CSV: &str = include_str!("../data/province_codes.csv");
const PROVINCE_CODES_2D_CSV: &str = include_str!("../data/province_codes_2digit.csv");
const PHONE_PREFIXES_CSV: &str = include_str!("../data/phone_prefixes.csv");
const PLATE_CODES_CSV: &str = include_str!("../data/plate_codes.csv");
const ADMIN_UNITS_CSV: &str = include_str!("../data/admin_units.csv");
const SURNAMES_TXT: &str = include_str!("../data/surnames.txt");
const ETHNIC_SURNAMES_TXT: &str = include_str!("../data/surnames_ethnic.txt");
const AMBIGUOUS_SURNAMES_TXT: &str = include_str!("../data/surnames_ambiguous.txt");
const HONORIFICS_TXT: &str = include_str!("../data/honorifics.txt");
const ADDRESS_CUES_TXT: &str = include_str!("../data/address_cues.txt");
const ORG_FILLERS_TXT: &str = include_str!("../data/org_fillers.txt");
const ROLE_PREFIXES_TXT: &str = include_str!("../data/role_prefixes.txt");
const MIDDLE_NAMES_TXT: &str = include_str!("../data/middle_names.txt");
const GIVEN_NAMES_TXT: &str = include_str!("../data/given_names.txt");

/// Đọc CSV rất đơn giản: bỏ dòng trống, dòng `#`, và dòng tiêu đề đầu tiên.
fn rows(csv: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    csv.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .skip(1)
        .map(|l| l.split(',').map(str::trim).collect())
}

fn words(txt: &'static str) -> impl Iterator<Item = &'static str> {
    txt.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Mã tỉnh 3 số -> tên tỉnh, dùng cho 3 chữ số đầu của số định danh cá nhân.
pub static PROVINCE_CODES: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| rows(PROVINCE_CODES_CSV).map(|r| (r[0], r[1])).collect());

/// Mã tỉnh **2 chữ số** (hệ Tổng cục Thống kê), dùng trong số GPLX và thẻ BHYT.
///
/// Khác hẳn [`PROVINCE_CODES`] (3 chữ số, dùng trong CCCD): Hà Nội là `01` ở đây
/// nhưng `001` ở kia, TP.HCM là `79` và `079`. Dùng nhầm bảng thì mã nào cũng
/// "không tìm thấy" và điểm tụt im lặng.
pub static PROVINCE_CODES_2D: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| rows(PROVINCE_CODES_2D_CSV).map(|r| (r[0], r[1])).collect());

/// Tên tỉnh **hiện nay** của những mã mà tên đã đổi sau sắp xếp 01/7/2025.
///
/// Theo Điều 3 QĐ 19/2025/QĐ-TTg, khi nhập tỉnh thì mã của tỉnh đặt trụ sở UBND
/// được giữ, mã còn lại *bị đóng và không cấp lại cho đơn vị hành chính khác*.
/// Nên mã không bao giờ bị dùng lại cho một tỉnh khác — chỉ có tên đổi. Ví dụ
/// mã `15` vẫn là mã ấy, trước là Yên Bái, nay thuộc tỉnh Lào Cai.
///
/// Dùng để giải thích cho người đọc, không dùng để chấm điểm.
pub static PROVINCE_2D_RENAMED_2025: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        rows(PROVINCE_CODES_2D_CSV)
            .filter(|r| r.len() > 2 && !r[2].is_empty())
            .map(|r| (r[0], r[2]))
            .collect()
    });

/// Loại đầu số điện thoại.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneKind {
    /// Đầu số di động 3 chữ số, thuê bao 10 số.
    Mobile,
    /// Mã vùng điện thoại cố định.
    Landline,
}

/// Đầu số -> (loại, nhà mạng hoặc tỉnh).
pub static PHONE_PREFIXES: LazyLock<HashMap<&'static str, (PhoneKind, &'static str)>> =
    LazyLock::new(|| {
        rows(PHONE_PREFIXES_CSV)
            .map(|r| {
                let kind = match r[1] {
                    "mobile" => PhoneKind::Mobile,
                    _ => PhoneKind::Landline,
                };
                (r[0], (kind, r[2]))
            })
            .collect()
    });

/// Mã vùng cố định, sắp theo độ dài giảm dần để khớp dài nhất trước.
pub static LANDLINE_CODES: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    let mut v: Vec<_> = PHONE_PREFIXES
        .iter()
        .filter(|(_, (k, _))| *k == PhoneKind::Landline)
        .map(|(p, _)| *p)
        .collect();
    v.sort_unstable_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    v
});

/// Ký hiệu địa phương 2 số của biển số xe -> tên tỉnh.
pub static PLATE_CODES: LazyLock<HashMap<&'static str, &'static str>> =
    LazyLock::new(|| rows(PLATE_CODES_CSV).map(|r| (r[0], r[1])).collect());

/// Tên đơn vị hành chính đã bỏ dấu, chữ thường (tỉnh, quận/huyện, thành phố).
pub static ADMIN_UNITS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    rows(ADMIN_UNITS_CSV)
        .map(|r| crate::normalize::fold(r[2]))
        .collect()
});

/// Tên đơn vị hành chính: (dạng đã bỏ dấu, các cách viết có dấu), dài nhất trước.
///
/// Giữ cả hai dạng vì nhiều tên đơn vị hành chính chỉ khác một cái tên người ở
/// dấu: "Huế" (tỉnh) và "Huệ" (tên gọi), "Vinh" (thành phố) và "Vinh" (tên).
/// So khớp trên bản đã bỏ dấu để chịu được văn bản gõ không dấu, rồi xác nhận
/// lại bằng dấu để không biến một cái tên thành địa danh.
pub static ADMIN_UNIT_FORMS: LazyLock<Vec<(String, Vec<String>)>> = LazyLock::new(|| {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, _, name) in admin_unit_list() {
        map.entry(crate::normalize::fold(name))
            .or_default()
            .extend(both_tone_styles(crate::normalize::nfc_lower(name)));
    }
    let mut v: Vec<(String, Vec<String>)> = map
        .into_iter()
        .map(|(k, mut vs)| {
            vs.sort_unstable();
            vs.dedup();
            (k, vs)
        })
        .collect();
    v.sort_unstable_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    v
});

/// Mức độ chắc chắn rằng `original` là một đơn vị hành chính, có xét dấu.
///
/// Trả `0.0` nếu không phải, `1.0` nếu khớp cả dấu, `0.5` nếu văn bản gốc viết
/// không dấu nên không phân biệt được. Xem [`crate::normalize::accent_confidence`].
pub fn admin_unit_confidence(original: &str) -> f32 {
    // Tra bằng HashMap: hàm này được gọi cho từng token khi nới span địa chỉ.
    static INDEX: LazyLock<HashMap<&'static str, &'static [String]>> = LazyLock::new(|| {
        ADMIN_UNIT_FORMS
            .iter()
            .map(|(f, a)| (f.as_str(), a.as_slice()))
            .collect()
    });
    match INDEX.get(crate::normalize::fold(original).as_str()) {
        Some(accented) => {
            let refs: Vec<&str> = accented.iter().map(String::as_str).collect();
            crate::normalize::accent_confidence(original, &refs)
        }
        None => 0.0,
    }
}

/// Tên dòng họ của các dân tộc thiểu số, đã bỏ dấu chữ thường.
///
/// Tách khỏi `SURNAMES` để ghi được nguồn và độ tin cậy của từng nhóm — xem đầu
/// `data/surnames_ethnic.txt`. Với bộ nhận PERSON thì hai tập này ngang nhau:
/// dùng `is_surname` thay vì tra riêng `SURNAMES`.
///
/// Mục nhiều âm tiết (`Rơ Châm`, `Buôn Krông`) giữ nguyên dấu cách; recognizer
/// tra cả cặp hai token liền nhau.
pub static ETHNIC_SURNAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    words(ETHNIC_SURNAMES_TXT)
        .map(crate::normalize::fold)
        .collect()
});

/// Họ trùng với một từ thường. Xem `data/surnames_ambiguous.txt`.
pub(crate) fn ambiguous_surnames() -> impl Iterator<Item = &'static str> {
    words(AMBIGUOUS_SURNAMES_TXT)
}

/// Dài trước, để khi khớp hậu tố thì từ khóa cụ thể nhất thắng.
fn by_len_desc(txt: &'static str) -> Vec<&'static str> {
    let mut v: Vec<&str> = words(txt).collect();
    v.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    v
}

/// Từ xưng hô đứng trước tên người, dạng đã bỏ dấu. Xem `data/honorifics.txt`.
///
/// `HashSet` vì chỗ gọi tra chính xác từng token, một lần cho mỗi token của mỗi
/// dãy ứng viên.
pub static HONORIFICS: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| words(HONORIFICS_TXT).collect());

/// Từ chỉ loại địa chỉ / tổ chức. Xem `data/address_cues.txt`.
/// Tín hiệu địa chỉ / tổ chức: (dạng đã bỏ dấu, các cách viết có dấu).
///
/// Sắp dài trước theo độ dài **dạng bỏ dấu**, vì phép khớp chạy trên bản bỏ dấu
/// và cần từ khóa cụ thể nhất thắng ("khu pho" trước "pho").
///
/// Giữ cả hai dạng vì bỏ dấu xong nhiều tín hiệu trùng đúng một từ thường: "tổ"
/// trùng "tờ" (giấy tờ), "bản" trùng "bạn", "quán" trùng "quan", "tỉnh" trùng
/// "tình". Khớp trên bản bỏ dấu để chịu được văn bản gõ không dấu, rồi xác nhận
/// lại bằng dấu để không chặn oan một cái tên thật — y như [`ADMIN_UNIT_FORMS`].
/// Xem `data/address_cues.txt`.
pub static ADDRESS_CUE_FORMS: LazyLock<Vec<(String, Vec<String>)>> = LazyLock::new(|| {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for cue in words(ADDRESS_CUES_TXT) {
        map.entry(crate::normalize::fold(cue))
            .or_default()
            .push(crate::normalize::nfc_lower(cue));
    }
    let mut v: Vec<(String, Vec<String>)> = map
        .into_iter()
        .map(|(k, mut vs)| {
            vs.sort_unstable();
            vs.dedup();
            (k, vs)
        })
        .collect();
    v.sort_unstable_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    v
});

/// Từ đệm trong tên doanh nghiệp. Xem `data/org_fillers.txt`.
pub static ORG_FILLERS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| by_len_desc(ORG_FILLERS_TXT));

/// Chức danh. Xem `data/role_prefixes.txt`.
pub static ROLE_PREFIXES: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| by_len_desc(ROLE_PREFIXES_TXT));

/// Chữ đầu, đã bỏ dấu, của những họ nhiều âm tiết trong `ETHNIC_SURNAMES`.
///
/// Chỉ để tránh cấp phát: `two_token_surname` phải nối hai token thành một
/// chuỗi mới để tra, mà việc đó nằm trên đường quét token. Hiện chỉ có 4 chữ đầu
/// (`ro`, `rah`, `nie`, `buon`), nên phép kiểm này loại gần hết lời gọi trước
/// khi phải cấp phát. Dựng từ dữ liệu, không ghi tay, để thêm họ mới vào file là
/// tự đúng.
static ETHNIC_SURNAME_HEADS: LazyLock<HashSet<String>> = LazyLock::new(|| {
    ETHNIC_SURNAMES
        .iter()
        .filter_map(|s| s.split_once(' '))
        .map(|(head, _)| head.to_string())
        .collect()
});

/// Token này có thể là âm tiết đầu của một họ nhiều âm tiết không.
///
/// Trả `false` thì chắc chắn không, nên người gọi khỏi phải nối chuỗi.
pub fn starts_multiword_surname(folded: &str) -> bool {
    ETHNIC_SURNAME_HEADS.contains(folded)
}

/// Token (hoặc cặp token đã nối bằng dấu cách) có phải một họ không.
///
/// Gộp họ người Kinh và họ các dân tộc thiểu số. Bộ nhận PERSON phải dùng hàm
/// này: tra riêng `SURNAMES` là bỏ rơi 53 dân tộc.
pub fn is_surname(folded: &str) -> bool {
    SURNAMES.contains(folded) || ETHNIC_SURNAMES.contains(folded)
}

/// Họ người Kinh, đã bỏ dấu chữ thường.
///
/// Bộ nhận PERSON nên dùng `is_surname`, không tra thẳng tập này.
pub static SURNAMES: LazyLock<HashSet<String>> =
    LazyLock::new(|| words(SURNAMES_TXT).map(crate::normalize::fold).collect());

/// Tên đệm, đã bỏ dấu chữ thường.
pub static MIDDLE_NAMES: LazyLock<HashSet<String>> = LazyLock::new(|| {
    words(MIDDLE_NAMES_TXT)
        .map(crate::normalize::fold)
        .collect()
});

/// Tên gọi, đã bỏ dấu chữ thường.
pub static GIVEN_NAMES: LazyLock<HashSet<String>> =
    LazyLock::new(|| words(GIVEN_NAMES_TXT).map(crate::normalize::fold).collect());

/// Hai lối đặt dấu thanh cho cùng một chữ: `thùy` và `thuỳ`, `hòa` và `hoà`.
///
/// Bộ gõ để mặc định khác nhau nên cả hai đều có trong dữ liệu thật; từ điển chỉ ghi
/// một. Chỉ khác nhau ở âm tiết mở kết thúc bằng `oa`, `oe`, `uy`.
fn both_tone_styles(form: String) -> impl Iterator<Item = String> {
    const PAIRS: &[(&str, &str)] = &[
        ("òa", "oà"),
        ("óa", "oá"),
        ("ỏa", "oả"),
        ("õa", "oã"),
        ("ọa", "oạ"),
        ("òe", "oè"),
        ("óe", "oé"),
        ("ỏe", "oẻ"),
        ("õe", "oẽ"),
        ("ọe", "oẹ"),
        ("ùy", "uỳ"),
        ("úy", "uý"),
        ("ủy", "uỷ"),
        ("ũy", "uỹ"),
        ("ụy", "uỵ"),
    ];
    // Hầu hết từ không có âm tiết nào như thế.
    let two_ways = form
        .split(' ')
        .any(|w| PAIRS.iter().any(|(a, _)| w.ends_with(a)));
    let other = two_ways.then(|| {
        form.split(' ')
            .map(|w| {
                PAIRS
                    .iter()
                    .find_map(|(a, b)| w.strip_suffix(a).map(|stem| format!("{stem}{b}")))
                    .unwrap_or_else(|| w.to_string())
            })
            .collect::<Vec<_>>()
            .join(" ")
    });
    std::iter::once(form).chain(other)
}

/// Hàm băm cho khóa ngắn lấy từ dữ liệu nhúng, nơi không ai dựng được khóa để gây trùng.
/// `SipHash` mặc định chiếm vài phần trăm thời gian phân tích chỉ để băm từng chữ.
#[derive(Default)]
struct ShortKey(u64);

impl std::hash::Hasher for ShortKey {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut word = [0; 8];
            word[..part.len()].copy_from_slice(part);
            self.0 = (self.0.rotate_left(5) ^ u64::from_le_bytes(word))
                .wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }

    // Byte chốt cuối của `str`; độ dài không cần vì chữ không chứa byte 0.
    fn write_u8(&mut self, _: u8) {}

    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 32)
    }
}

/// Những gì từ điển tên biết về một chữ đã bỏ dấu.
#[derive(Default)]
struct NameEntry {
    /// Các cách viết có dấu, khi là họ, đệm hay tên.
    any: Vec<String>,
    /// Các cách viết có dấu, khi là họ.
    surname: Vec<String>,
    middle: bool,
    given: bool,
}

/// Thành tố tên người, theo dạng đã bỏ dấu.
///
/// Giữ các cách viết có dấu vì nhiều từ chỉ cấp hành chính trùng tên người sau khi bỏ dấu:
/// "Quận" / "Quân", "Huế" / "Huệ", "Tổ" / "Tô". Khớp trên bản bỏ dấu để chịu
/// được văn bản gõ không dấu, rồi xác nhận lại bằng dấu.
static NAMES: LazyLock<HashMap<String, NameEntry, BuildHasherDefault<ShortKey>>> =
    LazyLock::new(|| {
        #[derive(PartialEq)]
        enum Entry {
            Surname,
            Middle,
            Given,
        }
        let mut map: HashMap<String, NameEntry, _> = HashMap::default();
        for (text, kind) in [
            (SURNAMES_TXT, Entry::Surname),
            (ETHNIC_SURNAMES_TXT, Entry::Surname),
            (MIDDLE_NAMES_TXT, Entry::Middle),
            (GIVEN_NAMES_TXT, Entry::Given),
        ] {
            for w in words(text) {
                let entry = map.entry(crate::normalize::fold(w)).or_default();
                for form in both_tone_styles(crate::normalize::nfc_lower(w)) {
                    if kind == Entry::Surname {
                        entry.surname.push(form.clone());
                    }
                    entry.any.push(form);
                }
                entry.middle |= kind == Entry::Middle;
                entry.given |= kind == Entry::Given;
            }
        }
        for entry in map.values_mut() {
            for forms in [&mut entry.any, &mut entry.surname] {
                forms.sort_unstable();
                forms.dedup();
            }
        }
        map
    });

/// `MIDDLE_NAMES.contains(folded)`.
pub(crate) fn is_middle_name(folded: &str) -> bool {
    NAMES.get(folded).is_some_and(|e| e.middle)
}

/// `GIVEN_NAMES.contains(folded)`.
pub(crate) fn is_given_name(folded: &str) -> bool {
    NAMES.get(folded).is_some_and(|e| e.given)
}

/// Độ chắc chắn là thành tố tên và là họ, trong một lần tra: xem [`name_token_confidence`] và
/// [`surname_confidence`].
pub(crate) fn confidences(folded: &str, original: &str) -> (f32, f32) {
    let Some(entry) = NAMES.get(folded) else {
        return (0.0, 0.0);
    };
    let any = confidence_in(Some(&entry.any), folded, original);
    // Họ là tập con của mọi thành tố: không khớp ở kia thì cũng không khớp ở đây.
    let surname = if any == 0.0 || entry.surname.is_empty() {
        0.0
    } else if any < 1.0 {
        any
    } else {
        confidence_in(Some(&entry.surname), folded, original)
    };
    (any, surname)
}

/// Mức độ chắc chắn rằng `original` là một **họ**, có xét dấu.
///
/// Thang như [`name_token_confidence`]. Cần riêng vì `is_surname` chỉ tra bản đã
/// bỏ dấu, nên `Phòng` khớp họ `Phong` và `Hòa` khớp `Hoa` — hai cái đó không
/// phải họ, chỉ là trùng sau khi bỏ dấu.
pub fn surname_confidence(original: &str) -> f32 {
    surname_confidence_folded(&crate::normalize::fold(original), original)
}

/// Như [`surname_confidence`], nhưng nhận sẵn dạng đã bỏ dấu.
///
/// Người gọi nằm trên đường quét token thường đã có `Word::folded`, nên dùng bản
/// này để khỏi `fold()` lại (mỗi lần `fold` là một lần cấp phát).
pub fn surname_confidence_folded(folded: &str, original: &str) -> f32 {
    confidence_in(NAMES.get(folded).map(|e| &*e.surname), folded, original)
}

fn confidence_in(forms: Option<&[String]>, folded: &str, original: &str) -> f32 {
    match forms.filter(|f| !f.is_empty()) {
        // Các dạng trong từ điển đã được `nfc_lower` khi dựng, và `folded` do người
        // gọi đưa sẵn, nên bản `_prepared` khỏi chuẩn hóa lại và khỏi cấp phát.
        Some(accented) => crate::normalize::accent_confidence_prepared(original, folded, accented),
        None => 0.0,
    }
}

/// Mức độ chắc chắn rằng `original` là một thành tố tên người, **có xét dấu**.
///
/// `1.0` khớp cả dấu, `0.5` văn bản gốc viết không dấu nên không phân biệt được,
/// `0.0` không phải. Xem [`crate::normalize::accent_confidence`].
pub fn name_token_confidence(original: &str) -> f32 {
    name_token_confidence_folded(&crate::normalize::fold(original), original)
}

/// Như [`name_token_confidence`], nhưng nhận sẵn dạng đã bỏ dấu.
pub fn name_token_confidence_folded(folded: &str, original: &str) -> f32 {
    confidence_in(NAMES.get(folded).map(|e| &*e.any), folded, original)
}

/// Có phải một thành tố tên người (họ, tên đệm hoặc tên gọi) không.
pub fn is_name_token(folded: &str) -> bool {
    SURNAMES.contains(folded) || MIDDLE_NAMES.contains(folded) || GIVEN_NAMES.contains(folded)
}

/// Token đã bỏ dấu có đúng dạng **một âm tiết tiếng Việt** hay không.
///
/// Từ điển tên người Việt là **tập mở**: cha mẹ đặt tên mới, chưa kể tên dân tộc
/// thiểu số và tên Việt kiều. Một thiết kế chỉ tin vào từ điển sẽ bỏ sót đúng ở
/// chỗ dữ liệu thật khác dữ liệu tổng hợp — và tệ hơn, bộ đo không thấy được,
/// vì bộ sinh bốc tên từ chính cái từ điển ấy.
///
/// Hàm này cho recognizer một tín hiệu **không phụ thuộc từ điển**: âm tiết
/// tiếng Việt có cấu trúc rất chặt, nên nó loại được phần lớn từ nước ngoài và
/// từ viết hoa không phải tên:
///
/// | Qua | Trượt | Vì sao |
/// |---|---|---|
/// | `tai`, `thy`, `khanh` | `invoice`, `manager` | `r` không bao giờ là âm cuối |
/// | `nguyen`, `phuong` | `bank`, `list` | `k`, `st` không phải âm cuối hợp lệ |
/// | `vy`, `quy` | `fax`, `jazz`, `web` | f, j, w, z không có trong tiếng Việt |
///
/// Chỉ xét chữ cái ASCII, vì sau khi bỏ dấu mọi âm tiết tiếng Việt đều là ASCII.
pub fn is_viet_syllable(folded: &str) -> bool {
    let n = folded.len();
    if !(1..=7).contains(&n) || !folded.is_ascii() {
        return false;
    }
    let b = folded.as_bytes();
    if !b.iter().all(|c| c.is_ascii_lowercase()) {
        return false;
    }
    // f, j, w, z không có trong chính tả tiếng Việt.
    if b.iter().any(|c| matches!(c, b'f' | b'j' | b'w' | b'z')) {
        return false;
    }
    let is_vowel = |c: u8| matches!(c, b'a' | b'e' | b'i' | b'o' | b'u' | b'y');

    // Âm đầu, thử tổ hợp dài trước ("ngh" trước "ng" trước "n").
    const ONSETS: [&str; 26] = [
        "ngh", "ng", "nh", "ch", "gh", "gi", "kh", "ph", "qu", "th", "tr", "b", "c", "d", "g", "h",
        "k", "l", "m", "n", "p", "r", "s", "t", "v", "x",
    ];
    let rest = ONSETS
        .iter()
        .find(|o| folded.starts_with(*o) && folded.len() > o.len())
        .map_or(folded, |o| &folded[o.len()..]);

    // Âm cuối: tám phụ âm cuối hợp lệ, hoặc không có.
    const CODAS: [&str; 8] = ["ngh", "ng", "nh", "ch", "c", "m", "n", "p"];
    let nucleus = CODAS
        .iter()
        .chain(["t"].iter())
        .find(|c| rest.ends_with(*c) && rest.len() > c.len())
        .map_or(rest, |c| &rest[..rest.len() - c.len()]);

    // Phần còn lại là **vần**: phải có, và phải toàn nguyên âm. Chính điều kiện
    // này loại `invoice` (còn `nv` ở giữa) và `admin` (còn `dm`).
    if nucleus.is_empty() || !nucleus.bytes().all(is_vowel) || nucleus.len() > 3 {
        return false;
    }
    // Nguyên âm (đã bỏ dấu) của tiếng Việt là **tập đóng**. Liệt kê ra thì loại
    // được mojibake VNI, thứ mà kiểm từng ký tự không bắt nổi vì mỗi ký tự đều
    // hợp lệ: `vieat` (= "Việt"), `tuaan` (= "Tuấn"), `duoong` (= "Dương").
    const NUCLEI: &[&str] = &[
        "a", "e", "i", "o", "u", "y", "ai", "ao", "au", "ay", "eo", "eu", "ia", "ie", "iu", "oa",
        "oe", "oi", "oo", "ua", "ue", "ui", "uo", "uu", "uy", "ya", "ye", "ieu", "oai", "oay",
        "oeo", "uai", "uay", "uoi", "uou", "uya", "uye", "uyu", "yeu",
    ];
    if !NUCLEI.contains(&nucleus) {
        return false;
    }
    // Vần đóng bằng `nh`/`ch` chỉ nhận sáu nguyên âm. `khaunh` (mojibake của
    // "Khánh") trượt ở đây, dù `au` là nguyên âm đôi có thật.
    if rest.ends_with("nh") || rest.ends_with("ch") {
        return matches!(nucleus, "a" | "i" | "e" | "y" | "oa" | "uy" | "uye");
    }
    true
}

// Năm hàm dưới đây chỉ phục vụ bộ sinh dữ liệu, mà bộ sinh gọi chúng **một lần
// cho mỗi giá trị sinh ra**. Khi còn trả về `Vec`, mỗi lần gọi là một lần đọc
// lại file nhúng và cấp phát lại: đo trên `vietpii-eval` thì ~74% thời gian mỗi
// lần đo là việc đó, không phải việc phân tích. Giữ sau `LazyLock` và trả lát
// cắt `&'static` để chi phí chỉ trả một lần cho cả tiến trình.

static NAME_POOLS: LazyLock<(Vec<&str>, Vec<&str>, Vec<&str>)> = LazyLock::new(|| {
    (
        words(SURNAMES_TXT).collect(),
        words(MIDDLE_NAMES_TXT).collect(),
        words(GIVEN_NAMES_TXT).collect(),
    )
});

/// Danh sách họ, tên đệm, tên gọi dạng đã bỏ dấu (dùng cho bộ sinh dữ liệu).
pub fn name_pools() -> (
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
) {
    let (s, m, g) = &*NAME_POOLS;
    (s, m, g)
}

static PROVINCE_CODE_LIST: LazyLock<Vec<(&str, &str)>> =
    LazyLock::new(|| rows(PROVINCE_CODES_CSV).map(|r| (r[0], r[1])).collect());

/// Mã tỉnh kèm tên, dùng cho bộ sinh dữ liệu.
pub fn province_code_list() -> &'static [(&'static str, &'static str)] {
    &PROVINCE_CODE_LIST
}

static MOBILE_PREFIX_LIST: LazyLock<Vec<&str>> = LazyLock::new(|| {
    rows(PHONE_PREFIXES_CSV)
        .filter(|r| r[1] == "mobile")
        .map(|r| r[0])
        .collect()
});

/// Đầu số di động, dùng cho bộ sinh dữ liệu.
pub fn mobile_prefix_list() -> &'static [&'static str] {
    &MOBILE_PREFIX_LIST
}

static PLATE_CODE_LIST: LazyLock<Vec<&str>> =
    LazyLock::new(|| rows(PLATE_CODES_CSV).map(|r| r[0]).collect());

/// Mã biển số, dùng cho bộ sinh dữ liệu.
pub fn plate_code_list() -> &'static [&'static str] {
    &PLATE_CODE_LIST
}

static ADMIN_UNIT_LIST: LazyLock<Vec<(&str, &str, &str)>> =
    LazyLock::new(|| rows(ADMIN_UNITS_CSV).map(|r| (r[0], r[1], r[2])).collect());

/// Tên đơn vị hành chính có dấu, kèm cấp và thời kỳ, dùng cho bộ sinh dữ liệu.
pub fn admin_unit_list() -> &'static [(&'static str, &'static str, &'static str)] {
    &ADMIN_UNIT_LIST
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Từ khóa được so với văn bản **đã bỏ dấu, chữ thường**, nên một mục còn
    /// dấu hoặc chữ hoa là mục **chết**: không bao giờ khớp được.
    ///
    /// Test này có vì đã từng có hai mục như thế trong `address_cues.txt` —
    /// `Nhà sách Sơn Ca` và `Quán cà phê Mai Khuê`, gần chắc là dán nhầm từ phần
    /// ghi chú xuống phần dữ liệu. Chúng ngồi đó không làm gì, lại được sắp lên
    /// đầu danh sách vì dài nhất. Xem mục 28 của `docs/verification.md`.
    ///
    /// `address_cues.txt` nay **có dấu** và được bỏ dấu lúc nạp, nên nó không còn
    /// thuộc test này; chỗ canh nó là
    /// [`every_accented_cue_really_carries_accents`].
    /// Mọi tín hiệu địa chỉ phải thật sự mang dấu, trừ mấy chữ viết tắt.
    ///
    /// Một mục bị gõ thiếu dấu không làm test nào khác đỏ: nó chỉ lặng lẽ quay về
    /// hành vi cũ, tức luôn chặn, vì `accent_confidence` trả 0,5 cho văn bản
    /// không dấu. Hỏng kiểu đó không ai thấy, nên phải canh thẳng vào dữ liệu.
    #[test]
    fn every_accented_cue_really_carries_accents() {
        // Viết tắt thì dạng gốc chính là dạng bỏ dấu; `accent_confidence` trả
        // 1,0 cho chúng, nên chúng đứng ngoài quy tắc.
        const ABBREVIATIONS: [&str; 6] = ["tp", "kp", "cty", "kcn", "thcs", "thpt"];
        for (folded, accented) in ADDRESS_CUE_FORMS.iter() {
            if ABBREVIATIONS.contains(&folded.as_str()) {
                assert_eq!(
                    accented.as_slice(),
                    std::slice::from_ref(folded),
                    "viết tắt `{folded}` phải trùng đúng dạng bỏ dấu của nó"
                );
                continue;
            }
            for a in accented {
                assert!(
                    !a.is_ascii(),
                    "`{a}` (dạng bỏ dấu `{folded}`) không mang dấu nào: \
                     tín hiệu này sẽ luôn chặn, kể cả khi văn bản viết một từ khác"
                );
                assert_eq!(
                    &crate::normalize::fold(a),
                    folded,
                    "`{a}` bỏ dấu ra khác khóa `{folded}` của chính nó"
                );
            }
        }
        // Hai tín hiệu cùng một dạng bỏ dấu là chuyện bình thường và phải giữ
        // được: "quán" (quán ăn) và "quận" (đơn vị hành chính).
        let quan = ADDRESS_CUE_FORMS
            .iter()
            .find(|(f, _)| f == "quan")
            .expect("`quan` phải có trong bảng");
        assert_eq!(quan.1, vec!["quán".to_string(), "quận".to_string()]);
    }

    #[test]
    fn folded_dictionaries_have_no_unreachable_entries() {
        for (name, set) in [
            ("org_fillers", &*ORG_FILLERS),
            ("role_prefixes", &*ROLE_PREFIXES),
        ] {
            for e in set {
                assert!(
                    e.is_ascii() && *e == e.to_lowercase(),
                    "`{name}` có mục không thể khớp: `{e}` (phải là ASCII chữ thường)"
                );
            }
        }
        for e in HONORIFICS.iter() {
            assert!(
                e.is_ascii() && *e == e.to_lowercase(),
                "`honorifics` có mục không thể khớp: `{e}`"
            );
        }
    }

    #[test]
    fn tables_parse() {
        assert_eq!(PROVINCE_CODES.len(), 63, "63 tỉnh/thành trước sắp xếp 2025");
        // 64, không phải 63: QĐ 124/2004 còn tỉnh Hà Tây (mã 28), nhập vào Hà
        // Nội năm 2008. Giấy tờ cấp trước đó vẫn mang mã 28 và vẫn phải đọc được.
        assert_eq!(PROVINCE_CODES_2D.len(), 64, "64 tỉnh theo QĐ 124/2004");
        assert_eq!(PROVINCE_CODES_2D.get("28").copied(), Some("Hà Tây"));
        // Mã không bị cấp lại cho tỉnh khác; chỉ tên đổi.
        assert_eq!(PROVINCE_2D_RENAMED_2025.get("15").copied(), Some("Lào Cai"));
        assert_eq!(PROVINCE_CODES_2D.get("15").copied(), Some("Yên Bái"));
        assert!(
            PROVINCE_2D_RENAMED_2025.get("01").is_none(),
            "Hà Nội không đổi tên"
        );
        // Hai bảng phải khác nhau: lẫn lộn chúng là lỗi im lặng.
        assert_eq!(PROVINCE_CODES.get("001").copied(), Some("Hà Nội"));
        assert_eq!(PROVINCE_CODES_2D.get("01").copied(), Some("Hà Nội"));
        assert!(PROVINCE_CODES.get("01").is_none());
        assert!(PROVINCE_CODES_2D.get("001").is_none());
        assert_eq!(PROVINCE_CODES.get("001"), Some(&"Hà Nội"));
        assert_eq!(PROVINCE_CODES.get("079"), Some(&"Hồ Chí Minh"));
        assert!(
            PROVINCE_CODES
                .keys()
                .all(|k| k.len() == 3 && k.bytes().all(|b| b.is_ascii_digit()))
        );

        assert_eq!(PHONE_PREFIXES.get("090").map(|v| v.1), Some("MobiFone"));
        assert_eq!(PHONE_PREFIXES.get("098").map(|v| v.1), Some("Viettel"));
        assert_eq!(
            PHONE_PREFIXES.get("024").map(|v| v.0),
            Some(PhoneKind::Landline)
        );
        assert!(mobile_prefix_list().len() >= 36);

        assert_eq!(PLATE_CODES.get("30"), Some(&"Hà Nội"));
        assert_eq!(PLATE_CODES.get("51"), Some(&"Hồ Chí Minh"));

        assert!(ADMIN_UNITS.contains("ha noi"));
        // Xét dấu: "Huế" là tỉnh, "Huệ" là tên gọi.
        assert_eq!(admin_unit_confidence("Huế"), 1.0);
        assert_eq!(admin_unit_confidence("Huệ"), 0.0);
        assert_eq!(
            admin_unit_confidence("Hue"),
            0.5,
            "viết không dấu thì không rõ"
        );
        assert_eq!(admin_unit_confidence("Nguyễn"), 0.0);
        assert_eq!(admin_unit_confidence("Hà Nội"), 1.0);
        assert!(ADMIN_UNITS.contains("ho chi minh"));
        assert!(ADMIN_UNITS.contains("ba ria - vung tau"));
        assert!(ADMIN_UNITS.contains("hue"), "tỉnh/thành sau sắp xếp 2025");
    }

    #[test]
    fn name_dictionaries_are_folded() {
        assert!(SURNAMES.contains("nguyen"));
        assert!(SURNAMES.contains("dang"));
        assert!(MIDDLE_NAMES.contains("thi"));
        assert!(GIVEN_NAMES.contains("tuyet"));
        assert!(is_name_token("nguyen"));
        // Xét dấu: "Quân" là tên, "Quận" là cấp hành chính.
        assert_eq!(name_token_confidence("Quân"), 1.0);
        assert_eq!(name_token_confidence("Quận"), 0.0);
        assert_eq!(name_token_confidence("Huệ"), 1.0);
        assert_eq!(name_token_confidence("Huế"), 0.0);
        assert_eq!(name_token_confidence("Tô"), 1.0);
        assert_eq!(name_token_confidence("Tổ"), 0.0);
        assert_eq!(name_token_confidence("quan"), 0.5, "không dấu thì không rõ");
        assert_eq!(name_token_confidence("Xyzzy"), 0.0);
        assert!(!is_name_token("Nguyễn"), "từ điển chỉ chứa dạng đã bỏ dấu");
        for s in SURNAMES.iter().chain(GIVEN_NAMES.iter()) {
            assert_eq!(*s, s.to_lowercase(), "{s} chưa được bỏ dấu/chữ thường");
        }
    }

    #[test]
    fn landline_codes_longest_first() {
        let v = &*LANDLINE_CODES;
        for w in v.windows(2) {
            assert!(w[0].len() >= w[1].len());
        }
    }
}

#[cfg(test)]
mod syllable_tests {
    use super::is_viet_syllable;

    #[test]
    fn accepts_real_vietnamese_syllables() {
        // `tai` và `thy` chính là hai cái tên đã lọt lưới: chúng không có trong
        // từ điển nhưng đúng dạng tiếng Việt.
        for s in [
            "tai", "thy", "nguyen", "tran", "phuong", "khanh", "vy", "quy", "hoang", "minh",
            "thich", "duc", "nghiem", "uyen", "oanh", "y",
        ] {
            assert!(is_viet_syllable(s), "lẽ ra phải nhận: {s}");
        }
    }

    #[test]
    fn rejects_foreign_and_non_name_words() {
        for s in [
            "invoice", "manager", "report", "bank", "list", "fax", "jazz", "web", "zero",
            "director", "total", "order", "email", "server", "admin", "hospital",
        ] {
            assert!(!is_viet_syllable(s), "lẽ ra phải loại: {s}");
        }
    }

    #[test]
    fn rejects_vni_mojibake() {
        // Dữ liệu tên tiếng Việt trên mạng hay bị lỗi mã hóa VNI/TCVN3 đọc nhầm
        // thành UTF-8. Từng ký tự đều hợp lệ, nên chỉ cấu trúc vần mới bắt được.
        // Gặp thật khi đối chiếu với một bộ dữ liệu tên bên ngoài.
        for s in ["khaunh", "tuaan", "vieat", "hoaang", "duoong"] {
            assert!(!is_viet_syllable(s), "mojibake lẽ ra phải loại: {s}");
        }
    }

    #[test]
    fn rejects_degenerate_input() {
        for s in ["", "ng", "xyz", "0912", "a1", "verylongtoken", "ứ"] {
            assert!(!is_viet_syllable(s), "lẽ ra phải loại: {s:?}");
        }
    }
}

#[cfg(test)]
mod dictionary_integrity {
    use super::*;

    /// Mọi mục trong từ điển tên phải là âm tiết tiếng Việt hợp lệ.
    ///
    /// Đây là tấm lưới chặn dữ liệu hỏng khi nhập từ nguồn ngoài. Lần nhập đầu
    /// tiên từ một bộ dữ liệu tên bên ngoài đã kéo theo mojibake VNI
    /// (`Khaùnh`, `Döông`, `Buøi`) — mỗi ký tự đều là ký tự tiếng Việt hợp lệ,
    /// nên chỉ cấu trúc vần mới phát hiện được.
    #[test]
    fn every_dictionary_entry_is_a_valid_syllable() {
        let mut bad = Vec::new();
        for (name, txt) in [
            ("surnames", SURNAMES_TXT),
            ("middle_names", MIDDLE_NAMES_TXT),
            ("given_names", GIVEN_NAMES_TXT),
        ] {
            for w in words(txt) {
                let f = crate::normalize::fold(w);
                if !is_viet_syllable(&f) {
                    bad.push(format!("{name}: {w} (bỏ dấu: {f})"));
                }
            }
        }
        assert!(bad.is_empty(), "mục không hợp lệ trong từ điển: {bad:#?}");
    }
}
