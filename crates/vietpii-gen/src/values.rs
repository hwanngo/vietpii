//! Sinh giá trị cho từng loại thực thể.
//!
//! Mọi giá trị đều **tổng hợp**: đúng về cấu trúc, ngẫu nhiên về nội dung. Không
//! có dòng nào trong đây lấy từ dữ liệu cá nhân thật, kể cả dữ liệu đang công khai.

use rand::Rng;
use rand::seq::IndexedRandom;
use vietpii::data;
use vietpii::normalize::fold;

/// Bỏ dấu một phần hoặc toàn bộ chuỗi, mô phỏng người gõ không dấu.
pub fn maybe_unaccent<R: Rng>(rng: &mut R, s: &str, p: f64) -> String {
    if rng.random_bool(p) {
        fold(s).to_string()
    } else {
        s.to_string()
    }
}

/// Viết hoa mỗi từ của một chuỗi đã bỏ dấu.
fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Số định danh cá nhân 12 số.
///
/// `valid = false` sinh số **sai cấu trúc** (mã tỉnh không tồn tại hoặc năm sinh
/// ở tương lai) để đo xem phần kiểm tra có loại được chúng không.
pub fn national_id<R: Rng>(rng: &mut R, valid: bool) -> String {
    let codes = data::province_code_list();
    let (code, century_digit, yy) = if valid {
        let code = codes.choose(rng).unwrap().0.to_string();
        // Thế kỷ 20 (nam 0 / nữ 1) hoặc 21 (nam 2 / nữ 3), năm sinh trong quá khứ.
        let (d, yy) = if rng.random_bool(0.6) {
            (rng.random_range(0..2), rng.random_range(40..100))
        } else {
            (rng.random_range(2..4), rng.random_range(0..25))
        };
        (code, d, yy)
    } else if rng.random_bool(0.5) {
        // Mã tỉnh không có trong Phụ lục III.
        (
            format!("{:03}", rng.random_range(97..100)),
            rng.random_range(0..4),
            rng.random_range(0..90),
        )
    } else {
        // Năm sinh ở tương lai: thế kỷ 21 nhưng yy > năm hiện tại.
        (
            codes.choose(rng).unwrap().0.to_string(),
            rng.random_range(2..4),
            rng.random_range(40..99),
        )
    };
    format!(
        "{code}{century_digit}{yy:02}{:06}",
        rng.random_range(0..1_000_000)
    )
}

/// Mã số thuế cá nhân kiểu cũ, 10 số.
pub fn personal_tax_id_old<R: Rng>(rng: &mut R) -> String {
    format!("{:010}", rng.random_range(1_000_000_000u64..9_999_999_999))
}

/// Mã số thuế doanh nghiệp, 10 số hoặc 10-3.
pub fn company_tax_id<R: Rng>(rng: &mut R) -> String {
    let base = format!("{:010}", rng.random_range(100_000_000u64..999_999_999));
    if rng.random_bool(0.25) {
        format!("{base}-{:03}", rng.random_range(1..999))
    } else {
        base
    }
}

/// CMND 9 số.
pub fn old_id_card<R: Rng>(rng: &mut R) -> String {
    format!("{:09}", rng.random_range(10_000_000u64..999_999_999))
}

/// Hộ chiếu: 1 chữ cái + 7 số.
pub fn passport<R: Rng>(rng: &mut R) -> String {
    let letter = ['B', 'C', 'D', 'N', 'P'].choose(rng).unwrap();
    format!("{letter}{:07}", rng.random_range(0..10_000_000))
}

/// Số điện thoại, đủ các cách viết hay gặp.
pub fn phone<R: Rng>(rng: &mut R) -> String {
    let prefixes = data::mobile_prefix_list();
    let p = prefixes.choose(rng).unwrap();
    let rest: String = (0..7)
        .map(|_| char::from(b'0' + rng.random_range(0..10u8)))
        .collect();
    let plain = format!("{p}{rest}");
    // Nửa đầu là các cách viết gọn; nửa sau là các cách chia nhóm khác người ta vẫn
    // dùng. Trước 0.1.0 chỉ có nửa đầu, nên `+84 912345678` lọt mà bộ đo không thấy.
    match rng.random_range(0..16) {
        0 | 6 => plain,
        1 => format!("{} {} {}", &plain[0..4], &plain[4..7], &plain[7..10]),
        2 => format!("{}.{}.{}", &plain[0..4], &plain[4..7], &plain[7..10]),
        3 => format!("{}-{}-{}", &plain[0..4], &plain[4..7], &plain[7..10]),
        4 => format!("+84{}", &plain[1..]),
        5 => format!("+84 {} {} {}", &plain[1..4], &plain[4..7], &plain[7..10]),
        7 => format!("+84 {}", &plain[1..]),
        8 => format!("(+84) {} {} {}", &plain[1..4], &plain[4..7], &plain[7..10]),
        9 => format!("84{}", &plain[1..]),
        10 => format!("{} {}", &plain[0..4], &plain[4..10]),
        11 => format!("{} {} {}", &plain[0..3], &plain[3..6], &plain[6..10]),
        12 => format!("{} {} {}", &plain[0..3], &plain[3..7], &plain[7..10]),
        13 => format!(
            "{} {} {} {}",
            &plain[0..4],
            &plain[4..6],
            &plain[6..8],
            &plain[8..10]
        ),
        14 => format!("{}.{}", &plain[0..4], &plain[4..10]),
        _ => format!("{} {} {}", &plain[0..2], &plain[2..6], &plain[6..10]),
    }
}

/// Số điện thoại cố định.
pub fn landline<R: Rng>(rng: &mut R) -> String {
    let codes = ["024", "028", "0236", "0225", "0292", "0251", "0256"];
    let code = codes.choose(rng).unwrap();
    // Số thuê bao cố định: bảy chữ số sau mã vùng bốn số, tám chữ số sau mã vùng ba số.
    let n = 11 - code.len();
    let rest: String = (0..n)
        .map(|_| char::from(b'0' + rng.random_range(0..10u8)))
        .collect();
    let (a, b) = rest.split_at(n - 4);
    match rng.random_range(0..6) {
        0 => format!("{code} {rest}"),
        1 => format!("{code}{rest}"),
        2 => format!("{code} {a} {b}"),
        3 => format!("({code}) {a} {b}"),
        4 => format!("{code}.{a}.{b}"),
        _ => format!("+84 {} {a} {b}", &code[1..]),
    }
}

/// Tên gọi **cố ý không có** trong `given_names.txt`.
///
/// Nếu bộ sinh chỉ bốc tên từ đúng cái từ điển mà recognizer tra, thì mọi mẫu
/// PERSON đều khớp từ điển 100%, và **bộ đo mù hoàn toàn** với trường hợp tên
/// nằm ngoài từ điển — đúng cái trường hợp hay gặp nhất trong dữ liệu thật, vì
/// tên người Việt là tập mở.
///
/// Lỗi này đã có thật: "Người nhận: Trần Tài" chỉ được 0.79 và trượt ngưỡng
/// 0.80, trong khi bộ đo vẫn báo recall PERSON 0.956.
///
/// **Không bao giờ thêm những tên này vào `given_names.txt`** — có test canh.
const HELD_OUT_GIVENS: [&str; 22] = [
    "Nghi", "Doanh", "Khuê", "Diễm", "Nhiên", "Thuyên", "Tuyền", "Khiêm", "Chuyên", "Thoan",
    "Thiêm", "Quyên", "Miên", "Chiêu", "Duyện", "Nhuận", "Liêm", "Tiệp", "Xuyến", "Chuẩn", "Biên",
    "Khuyên",
];

/// Tên người, kèm xác suất bỏ dấu và viết hoa toàn bộ.
pub fn person<R: Rng>(rng: &mut R) -> String {
    let (surnames, middles, givens) = data::name_pools();
    let mut parts = vec![*surnames.choose(rng).unwrap()];
    // Phân bố số thành tố lấy từ một tập danh sách tên thật 8 757 người
    // (chỉ đọc để đo, không đưa dữ liệu ấy vào kho này):
    //
    //   2 thành tố  1,2 %   ·  3 thành tố  82,7 %
    //   4 thành tố 15,9 %   ·  5 thành tố   0,2 %
    //
    // Cách cũ — hai lần tung đồng xu độc lập — cho ra 18,8 % tên hai thành tố,
    // gấp **mười lăm lần** thực tế, nên bộ đo nặng về đúng loại tên ngắn và
    // khó nhất, còn loại ba thành tố phổ biến nhất thì bị đo nhẹ.
    let middles_n = match rng.random_range(0..1000u32) {
        0..=11 => 0,
        12..=838 => 1,
        839..=997 => 2,
        _ => 3,
    };
    for _ in 0..middles_n {
        parts.push(*middles.choose(rng).unwrap());
    }
    // Một phần tám số tên dùng tên gọi ngoài từ điển, để bộ đo nhìn thấy được
    // trường hợp ấy thay vì báo một con số không có thật.
    if rng.random_bool(0.125) {
        parts.push(*HELD_OUT_GIVENS.choose(rng).unwrap());
    } else {
        parts.push(*givens.choose(rng).unwrap());
    }
    let name = parts.join(" ");

    match rng.random_range(0..10) {
        0..=5 => name,
        6 | 7 => title_case(&fold(&name)),
        8 => name.to_uppercase(),
        _ => fold(&name).to_uppercase(),
    }
}

/// Tên thương mại của doanh nghiệp: **không phải PII**, cố ý trông giống tên
/// người để bộ đo nhìn thấy đúng chỗ dễ nhầm nhất.
///
/// Doanh nghiệp, kho bãi và đơn vị hành chính Việt Nam được đặt tên bằng hai âm
/// tiết mang nghĩa tốt, cùng vốn âm tiết với tên gọi của người: "Bình Minh",
/// "An Phú", "Long Thành", "Tân Thịnh". Khác biệt duy nhất là **không có họ dẫn
/// đầu** — và đó đúng là tín hiệu recognizer PERSON dùng để phân biệt.
///
/// Trước đây mẫu hợp đồng dùng `{PERSON}` làm tên công ty rồi gán nhãn vàng là
/// PERSON, trái với phân loại của chính dự án (`COMPANY_TAX_ID` là
/// `NotPersonal`). Bộ đo vì thế thưởng cho việc bắt tên doanh nghiệp, và chỗ mù
/// ấy chỉ lộ ra khi chấm trên dữ liệu viết tay.
pub fn company_name<R: Rng>(rng: &mut R) -> String {
    let (_, _, givens) = data::name_pools();
    let a = *givens.choose(rng).unwrap();
    let b = *givens.choose(rng).unwrap();
    let name = format!("{a} {b}");
    match rng.random_range(0..10) {
        0..=6 => name,
        7 | 8 => title_case(&fold(&name)),
        _ => name.to_uppercase(),
    }
}

/// Email, sinh từ một tên người cho giống thật.
pub fn email<R: Rng>(rng: &mut R) -> String {
    let (surnames, _, givens) = data::name_pools();
    let s = fold(surnames.choose(rng).unwrap());
    let g = fold(givens.choose(rng).unwrap());
    let domains = [
        "gmail.com",
        "yahoo.com",
        "outlook.com",
        "vd.vn",
        "congty.com.vn",
        "fpt.edu.vn",
    ];
    let d = domains.choose(rng).unwrap();
    match rng.random_range(0..4) {
        0 => format!("{g}.{s}@{d}"),
        1 => format!("{g}{s}{}@{d}", rng.random_range(1..999)),
        2 => format!("{s}{g}@{d}"),
        _ => format!("{g}_{s}@{d}"),
    }
}

/// URL.
pub fn url<R: Rng>(rng: &mut R) -> String {
    let hosts = [
        "example.vn",
        "shop.example.com",
        "tracuu.gov.vn",
        "www.vidu.vn",
    ];
    let h = hosts.choose(rng).unwrap();
    if rng.random_bool(0.5) {
        format!("https://{h}/don-hang/{}", rng.random_range(1000..99999))
    } else {
        format!("https://{h}")
    }
}

/// Địa chỉ IPv4.
pub fn ip<R: Rng>(rng: &mut R) -> String {
    format!(
        "{}.{}.{}.{}",
        rng.random_range(11..223),
        rng.random_range(0..256),
        rng.random_range(0..256),
        rng.random_range(1..255)
    )
}

/// Số thẻ ngân hàng hợp lệ theo Luhn.
pub fn bank_card<R: Rng>(rng: &mut R) -> String {
    let bin = if rng.random_bool(0.5) { "9704" } else { "4" };
    // Thẻ nội địa Napas có cả loại 16 và 19 số; thẻ quốc tế phát hành ở Việt Nam
    // là 16 số. Không sinh thẻ Visa 13 số: loại đó đã ngừng phát hành từ lâu, và
    // recognizer chỉ nhận 16–19 số nên sinh ra sẽ là dữ liệu vàng không bao giờ
    // bắt được — làm hỏng chỉ số chứ không đo thêm được gì.
    let len = if bin == "9704" && rng.random_bool(0.25) {
        19
    } else {
        16
    };
    let mut body: String = bin.to_string();
    while body.len() < len - 1 {
        body.push(char::from(b'0' + rng.random_range(0..10u8)));
    }
    body.push(luhn_check_digit(&body));
    if rng.random_bool(0.4) {
        body.as_bytes()
            .chunks(4)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        body
    }
}

/// Chữ số kiểm tra Luhn cho phần thân đã có.
fn luhn_check_digit(body: &str) -> char {
    let mut sum = 0u32;
    let mut double = true;
    for b in body.bytes().rev() {
        let mut d = u32::from(b - b'0');
        if double {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
        double = !double;
    }
    char::from(b'0' + ((10 - (sum % 10)) % 10) as u8)
}

/// Số tài khoản ngân hàng.
pub fn bank_account<R: Rng>(rng: &mut R) -> String {
    let n = rng.random_range(8..=14);
    let plain: String = (0..n)
        .map(|_| char::from(b'0' + rng.random_range(0..10u8)))
        .collect();
    if rng.random_bool(0.2) {
        plain
            .as_bytes()
            .chunks(4)
            .map(|c| std::str::from_utf8(c).unwrap())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        plain
    }
}

/// Tên ngân hàng, dùng làm ngữ cảnh cho số tài khoản.
pub fn bank_name<R: Rng>(rng: &mut R) -> String {
    [
        "Vietcombank",
        "BIDV",
        "Techcombank",
        "MB Bank",
        "VPBank",
        "Agribank",
        "ACB",
        "TPBank",
    ]
    .choose(rng)
    .unwrap()
    .to_string()
}

/// Biển số xe theo Thông tư 79/2024.
pub fn plate<R: Rng>(rng: &mut R) -> String {
    let codes = data::plate_code_list();
    let code = codes.choose(rng).unwrap();
    let series: Vec<char> = "ABCDEFGHKLMNPSTUVXYZ".chars().collect();
    let s = series.choose(rng).unwrap();
    let n: u32 = rng.random_range(0..100_000);
    let moto = rng.random_bool(0.3);
    let head = if moto {
        format!("{code}{s}{}", rng.random_range(1..10))
    } else {
        format!("{code}{s}")
    };
    match rng.random_range(0..3) {
        0 => format!("{head}-{:03}.{:02}", n / 100, n % 100),
        1 => format!("{head}-{n:05}"),
        _ => format!("{head} {n:05}"),
    }
}

/// Địa chỉ nhiều cấp, dùng cả tên đơn vị hành chính trước và sau sắp xếp 2025.
pub fn address<R: Rng>(rng: &mut R, post_2025: bool) -> String {
    let units = data::admin_unit_list();
    let era = if post_2025 { "post2025" } else { "pre2025" };
    let provinces: Vec<&str> = units
        .iter()
        .filter(|(l, e, _)| *l == "province" && *e == era)
        .map(|(_, _, n)| *n)
        .collect();
    let districts: Vec<&str> = units
        .iter()
        .filter(|(l, _, _)| *l == "district")
        .map(|(_, _, n)| *n)
        .collect();
    let (surnames, _, givens) = data::name_pools();
    let street = format!(
        "{} {}",
        surnames.choose(rng).unwrap(),
        givens.choose(rng).unwrap()
    );

    let mut parts = Vec::new();
    match rng.random_range(0..3) {
        0 => parts.push(format!("số {} {street}", rng.random_range(1..400))),
        1 => parts.push(format!(
            "{}/{} đường {street}",
            rng.random_range(1..200),
            rng.random_range(1..60)
        )),
        _ => parts.push(format!("ngõ {} phố {street}", rng.random_range(1..300))),
    }
    if rng.random_bool(0.8) {
        let ward = if rng.random_bool(0.5) {
            format!("phường {}", rng.random_range(1..16))
        } else {
            format!(
                "xã {} {}",
                surnames.choose(rng).unwrap(),
                givens.choose(rng).unwrap()
            )
        };
        parts.push(ward);
    }
    if rng.random_bool(0.7) {
        parts.push(format!("quận {}", districts.choose(rng).unwrap()));
    }
    let p = provinces.choose(rng).unwrap();
    parts.push(if rng.random_bool(0.5) {
        format!("TP {p}")
    } else {
        (*p).to_string()
    });

    let joined = parts.join(", ");
    maybe_unaccent(rng, &joined, 0.2)
}

// --- Giá trị gây nhiễu: KHÔNG phải PII, dùng để đo precision -----------------

/// Số tiền. Dễ bị nhầm thành số tài khoản.
pub fn amount<R: Rng>(rng: &mut R) -> String {
    let v: u64 = rng.random_range(1..1000) * 1000 * if rng.random_bool(0.5) { 1 } else { 1000 };
    let s = v.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{out} đồng")
}

/// Mã đơn hàng. Dễ bị nhầm thành số định danh.
pub fn order_id<R: Rng>(rng: &mut R) -> String {
    match rng.random_range(0..3) {
        0 => format!("DH{:012}", rng.random_range(0..1_000_000_000_000u64)),
        1 => format!(
            "{:012}",
            rng.random_range(100_000_000_000u64..999_999_999_999)
        ),
        _ => format!("HD-{:08}", rng.random_range(0..100_000_000)),
    }
}

/// Ngày tháng.
pub fn date<R: Rng>(rng: &mut R) -> String {
    format!(
        "{:02}/{:02}/{}",
        rng.random_range(1..29),
        rng.random_range(1..13),
        rng.random_range(1990..2027)
    )
}

/// Số lượng, số hiệu văn bản, mã sản phẩm.
pub fn misc_number<R: Rng>(rng: &mut R) -> String {
    match rng.random_range(0..4) {
        0 => format!("{}", rng.random_range(1..500)),
        1 => format!("SP{:06}", rng.random_range(0..1_000_000)),
        2 => format!(
            "{}/{}/QĐ-UBND",
            rng.random_range(1..3000),
            rng.random_range(2015..2027)
        ),
        _ => format!(
            "v{}.{}.{}",
            rng.random_range(0..5),
            rng.random_range(0..20),
            rng.random_range(0..30)
        ),
    }
}

/// Mã số bảo hiểm xã hội: 10 chữ số, không có chữ số kiểm tra.
pub fn social_insurance<R: Rng>(rng: &mut R) -> String {
    let mut out = String::with_capacity(10);
    // Chữ số đầu khác 0 cho giống mã thật và để không trùng dạng số tài khoản
    // viết thiếu số 0.
    out.push(char::from(b'0' + rng.random_range(1..10u8)));
    for _ in 0..9 {
        out.push(char::from(b'0' + rng.random_range(0..10u8)));
    }
    out
}

/// Số thẻ bảo hiểm y tế: 2 chữ cái + mức hưởng (1-5) + mã tỉnh + 10 số BHXH.
pub fn health_insurance<R: Rng>(rng: &mut R) -> String {
    const GROUPS: [&str; 12] = [
        "DN", "HX", "CH", "TE", "HS", "SV", "GD", "BT", "CC", "QN", "CA", "TQ",
    ];
    // Một phần mã đối tượng cố ý nằm ngoài danh sách engine biết, để đo được
    // trường hợp bảng tra cứu thiếu.
    let group = if rng.random_bool(0.15) {
        "ZX"
    } else {
        GROUPS[rng.random_range(0..GROUPS.len())]
    };
    format!(
        "{group}{}{:02}{}",
        rng.random_range(1..=5u8),
        rng.random_range(1..=99u8),
        social_insurance(rng)
    )
}

/// Vĩ độ trong khung Việt Nam, sáu chữ số thập phân.
///
/// Sáu chữ số là độ chính xác GPS của điện thoại thường thấy trong log, khoảng
/// 10 cm. Khoảng 8,2..=23,3 là đất liền, hẹp hơn khoảng mà engine chấp nhận
/// (6,5..=23,5) một chút, nên mẫu sinh ra luôn nằm trọn bên trong.
pub fn geo_lat<R: Rng>(rng: &mut R) -> String {
    format!("{:.6}", rng.random_range(8.2..23.3_f64))
}

/// Kinh độ trong khung Việt Nam, sáu chữ số thập phân.
pub fn geo_lon<R: Rng>(rng: &mut R) -> String {
    format!("{:.6}", rng.random_range(102.3..109.4_f64))
}

/// Số giấy phép lái xe: 12 chữ số theo TT 35/2024/TT-BGTVT.
///
/// `mã tỉnh (2) + thế kỷ&giới tính (1) + năm sát hạch (2) + số thứ tự (7)`.
///
/// Dùng **hệ mã tỉnh 2 chữ số**, khác hệ 3 chữ số của CCCD. Lấy thẳng từ bảng
/// của thư viện để bộ sinh không bao giờ lệch khỏi bộ nhận.
pub fn driver_license<R: Rng>(rng: &mut R) -> String {
    let codes: Vec<&&str> = vietpii::data::PROVINCE_CODES_2D.keys().collect();
    let province = codes[rng.random_range(0..codes.len())];
    let century_sex = rng.random_range(0..4u32);
    // Năm sát hạch trong vòng 25 năm gần đây, không quá năm nay.
    let year = 2026 - rng.random_range(0..25u32);
    let serial = rng.random_range(0..10_000_000u32);
    format!("{province}{century_sex}{:02}{serial:07}", year % 100)
}

/// Ngày sinh, **chỉ phần ngày tháng**.
///
/// Từ khóa (`ngày sinh`, `sinh ngày`) nằm trong **mẫu câu**, không nằm ở đây —
/// giống mọi thực thể khác, và nhờ vậy nhãn vàng bao đúng phần bộ nhận báo.
///
/// Bộ nhận còn hiểu dạng năm sinh đứng một mình (`sinh năm 1985`); dạng đó có
/// test riêng ở `vietpii` chứ không vào bộ mẫu, vì một placeholder chỉ ứng được
/// với một hình dạng.
pub fn date_of_birth<R: Rng>(rng: &mut R) -> String {
    let year = 1945 + rng.random_range(0..75u32);
    let month = 1 + rng.random_range(0..12u32);
    let day = 1 + rng.random_range(
        0..match month {
            2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        },
    );
    match rng.random_range(0..7u32) {
        4 => format!("{day:02}.{month:02}.{year}"),
        5 => format!("{day} tháng {month} năm {year}"),
        6 => format!("{day:02} {month:02} {year}"),
        0 => format!("{day:02}/{month:02}/{year}"),
        1 => format!("{day}/{month}/{year}"),
        2 => format!("{day:02}-{month:02}-{year}"),
        _ => format!("{year}-{month:02}-{day:02}"),
    }
}

/// Định danh thiết bị: IMEI 15 chữ số (có chữ số kiểm tra Luhn) hoặc địa chỉ MAC.
pub fn device_id<R: Rng>(rng: &mut R) -> String {
    if rng.random_bool(0.5) {
        // IMEI: 8 chữ số TAC + 6 chữ số số thứ tự + 1 chữ số kiểm tra Luhn.
        let mut body = String::with_capacity(15);
        for _ in 0..14 {
            body.push(char::from(b'0' + rng.random_range(0..10u8)));
        }
        body.push(luhn_check_digit(&body));
        if rng.random_bool(0.2) {
            format!(
                "{} {} {} {}",
                &body[..2],
                &body[2..8],
                &body[8..14],
                &body[14..]
            )
        } else {
            body
        }
    } else {
        let upper = rng.random_bool(0.6);
        let hex = |b: u32| {
            if upper {
                format!("{b:02X}")
            } else {
                format!("{b:02x}")
            }
        };
        let bytes: Vec<String> = (0..6).map(|_| hex(rng.random_range(0..256u32))).collect();
        // Một phần năm viết lối Cisco `3c5a.b411.2233`, cách switch Cisco, HP và
        // Aruba in ra. Giữ đúng một nhãn như hai lối kia, chỉ đổi cách gom nhóm,
        // nên số nhãn vàng của DEVICE_ID không đổi.
        if rng.random_bool(0.2) {
            bytes
                .chunks(2)
                .map(|p| p.concat())
                .collect::<Vec<_>>()
                .join(".")
        } else {
            let sep = if rng.random_bool(0.8) { ":" } else { "-" };
            bytes.join(sep)
        }
    }
}

/// Tuổi: chỗ điền trung tính, **không phải PII**.
///
/// Trước đây mẫu "`{MISC} tuổi`" dùng chỗ điền số bất kỳ và sinh ra "228 tuổi".
/// Dữ liệu test lệch khỏi thực tế thì phép đo cũng lệch theo — cùng loại lỗi đã
/// làm phân bố độ dài tên sai 15 lần.
pub fn age<R: Rng>(rng: &mut R) -> String {
    (1 + rng.random_range(0..99u32)).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;
    use vietpii::validate::{inspect_national_id, inspect_phone, luhn_ok};

    fn rng() -> ChaCha8Rng {
        ChaCha8Rng::seed_from_u64(7)
    }

    #[test]
    fn valid_national_ids_pass_validation() {
        let mut r = rng();
        for _ in 0..500 {
            let id = national_id(&mut r, true);
            let info = inspect_national_id(&id).expect("đúng 12 số");
            assert!(info.is_structurally_valid(), "{id} phải hợp lệ: {info:?}");
        }
    }

    #[test]
    fn invalid_national_ids_fail_validation() {
        let mut r = rng();
        for _ in 0..500 {
            let id = national_id(&mut r, false);
            let info = inspect_national_id(&id).expect("đúng 12 số");
            assert!(
                !info.is_structurally_valid(),
                "{id} phải sai cấu trúc: {info:?}"
            );
        }
    }

    #[test]
    fn generated_phones_are_recognised() {
        let mut r = rng();
        for _ in 0..500 {
            let p = phone(&mut r);
            let digits: String = p.chars().filter(|c| c.is_ascii_digit()).collect();
            let info = inspect_phone(&digits, p.starts_with('+')).expect(&p);
            assert_eq!(
                info.class,
                vietpii::validate::PhoneClass::MobileKnown,
                "{p}"
            );
        }
    }

    #[test]
    fn name_length_distribution_matches_reality() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(7);
        let mut three = 0;
        const N: usize = 4000;
        for _ in 0..N {
            if person(&mut rng).split_whitespace().count() == 3 {
                three += 1;
            }
        }
        let frac = three as f64 / N as f64;
        // Thực tế 82,7 %; cho sai số rộng vì còn biến thể viết hoa/bỏ dấu.
        assert!(
            (0.78..0.87).contains(&frac),
            "tên 3 thành tố chiếm {frac:.3}"
        );
    }

    #[test]
    fn held_out_given_names_stay_out_of_the_dictionary() {
        // Nếu ai đó thêm những tên này vào `given_names.txt` cho "đầy đủ hơn",
        // bộ đo sẽ lặng lẽ mù trở lại: mọi mẫu PERSON lại khớp từ điển 100%.
        // Test này là thứ duy nhất ngăn điều đó.
        let (s, m, g) = vietpii::data::name_pools();
        for name in super::HELD_OUT_GIVENS {
            let f = vietpii::normalize::fold(name);
            assert!(
                !g.contains(&f.as_str()) && !m.contains(&f.as_str()) && !s.contains(&f.as_str()),
                "`{name}` đã lọt vào từ điển — bộ đo mất khả năng thấy tên ngoài từ điển"
            );
        }
    }

    #[test]
    fn generates_both_card_lengths() {
        // Recognizer nhận 16–19 số; nếu bộ sinh chỉ ra 16 thì nhánh 19 số không
        // bao giờ được đo. Lỗi này đã có thật và clippy tìm ra (`if` hai nhánh
        // giống hệt nhau).
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(99);
        let mut lens = std::collections::BTreeSet::new();
        for _ in 0..500 {
            let c = bank_card(&mut rng);
            lens.insert(c.chars().filter(char::is_ascii_digit).count());
        }
        assert!(lens.contains(&16), "{lens:?}");
        assert!(lens.contains(&19), "{lens:?}");
        assert!(lens.iter().all(|n| (16..=19).contains(n)), "{lens:?}");
    }

    #[test]
    fn generated_driver_licences_are_valid() {
        let mut rng = rng();
        for _ in 0..500 {
            let d = driver_license(&mut rng);
            assert_eq!(d.len(), 12, "{d}");
            let info = vietpii::validate::inspect_driver_license(&d)
                .unwrap_or_else(|| panic!("bộ nhận từ chối GPLX do chính bộ sinh tạo: {d}"));
            // Mã tỉnh luôn lấy từ bảng, nên luôn tra được.
            assert!(info.province.is_some(), "{d}");
        }
    }

    #[test]
    fn generated_dobs_are_real_dates() {
        let mut rng = rng();
        let mut families = std::collections::HashSet::new();
        for _ in 0..500 {
            let d = date_of_birth(&mut rng);
            let parts: Vec<&str> = d
                .split(|c: char| !c.is_ascii_digit())
                .filter(|p| !p.is_empty())
                .collect();
            assert_eq!(parts.len(), 3, "{d}");
            // Mọi giá trị sinh ra phải qua được phép kiểm của thư viện, dù ở
            // dạng nào — nếu không thì nhãn vàng và bộ nhận lệch nhau.
            let (day, month, year) = if d.contains('/') {
                (parts[0], parts[1], parts[2])
            } else if parts[0].len() == 4 {
                (parts[2], parts[1], parts[0])
            } else {
                (parts[0], parts[1], parts[2])
            };
            let g = |x: &str| x.parse::<u32>().unwrap();
            assert!(
                vietpii::validate::check_dob(g(day), g(month), g(year)).is_some(),
                "bộ nhận từ chối ngày do chính bộ sinh tạo: {d}"
            );
            families.insert(if parts[0].len() == 4 {
                "iso"
            } else if d.contains('-') {
                "dash"
            } else if d.contains('.') {
                "dot"
            } else if d.contains("tháng") {
                "words"
            } else if d.contains(' ') {
                "space"
            } else if parts[0].len() == 2 && parts[1].len() == 2 {
                "slash-padded"
            } else {
                "slash-bare"
            });
        }
        // Cả bảy nhánh định dạng phải xuất hiện; nhánh nào không sinh ra thì
        // nhánh tương ứng của bộ nhận không bao giờ được kiểm — đúng loại lỗi
        // đã làm thẻ ngân hàng 19 số bị bỏ sót trong im lặng.
        assert_eq!(families.len(), 7, "nhánh sinh ra: {families:?}");
    }

    #[test]
    fn generated_device_ids_cover_both_kinds() {
        let mut rng = rng();
        let (mut imei, mut mac) = (0, 0);
        let mut cisco = 0;
        for _ in 0..500 {
            let d = device_id(&mut rng);
            if d.contains(':') || d.contains('-') {
                assert!(vietpii::validate::is_mac_address(&d), "{d}");
                mac += 1;
            } else if d.contains('.') {
                assert!(vietpii::validate::is_mac_address_cisco(&d), "{d}");
                cisco += 1;
            } else {
                let digits = d.replace(' ', "");
                assert!(vietpii::validate::is_imei(&digits), "{d}");
                imei += 1;
            }
        }
        assert!(imei > 150 && mac > 100, "imei {imei}, mac {mac}");
        // Một phần năm của nửa MAC, nên chừng 50 trong 500.
        assert!(cisco > 20, "cisco {cisco}");
    }

    #[test]
    fn generated_cards_pass_luhn() {
        let mut r = rng();
        for _ in 0..300 {
            let c = bank_card(&mut r);
            let digits: String = c.chars().filter(|c| c.is_ascii_digit()).collect();
            assert!(luhn_ok(&digits), "{c}");
        }
    }

    #[test]
    fn amounts_look_like_money_not_accounts() {
        let mut r = rng();
        for _ in 0..200 {
            let a = amount(&mut r);
            assert!(a.ends_with(" đồng"), "{a}");
        }
    }
}
