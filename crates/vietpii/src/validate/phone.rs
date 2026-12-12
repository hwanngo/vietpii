//! Phân loại và chuẩn hóa số điện thoại Việt Nam.
//!
//! Đầu số di động lấy theo quy hoạch kho số sau đợt chuyển 11 số về 10 số (2018);
//! mã vùng cố định theo Quyết định 2036/QĐ-BTTTT. Bảng nằm ở
//! `crates/vietpii/data/phone_prefixes.csv`.
//!
//! Một đầu số **không có trong bảng** không bị loại: kho số được cấp thêm theo
//! thời gian, và bỏ sót một số điện thoại tệ hơn là báo thừa. Số đó chỉ nhận
//! điểm thấp hơn.

use crate::data::{LANDLINE_CODES, PHONE_PREFIXES, PhoneKind};

/// Số điện thoại thuộc loại nào.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneClass {
    /// Di động 10 số, đầu số có trong quy hoạch.
    MobileKnown,
    /// Di động 10 số, đầu số chưa có trong bảng nhưng đúng dạng (`0[3,5,7,8,9]x`).
    MobileUnknownPrefix,
    /// Di động 11 số kiểu cũ (01xx), chỉ còn trong dữ liệu lịch sử.
    MobileLegacy11,
    /// Cố định, mã vùng có trong bảng.
    LandlineKnown,
    /// Cố định, mã vùng chưa có trong bảng.
    LandlineUnknownPrefix,
}

impl PhoneClass {
    /// Điểm nền đề xuất cho loại này.
    pub fn base_score(self) -> f32 {
        match self {
            Self::MobileKnown => 0.75,
            Self::MobileUnknownPrefix => 0.55,
            Self::MobileLegacy11 => 0.50,
            Self::LandlineKnown => 0.65,
            Self::LandlineUnknownPrefix => 0.35,
        }
    }
}

/// Kết quả soi một dãy chữ số.
#[derive(Debug, Clone, PartialEq)]
pub struct PhoneInfo {
    /// Loại số.
    pub class: PhoneClass,
    /// Dạng E.164, ví dụ `+84912345678`.
    pub e164: String,
    /// Dạng nội địa, ví dụ `0912345678`.
    pub national: String,
    /// Nhà mạng hoặc tỉnh, nếu tra được.
    pub operator: Option<&'static str>,
}

/// Soi một dãy chữ số đã bỏ hết ký tự phân cách.
///
/// `had_plus` cho biết trong văn bản gốc dãy số có dấu `+` ở ngay trước hay không,
/// vì `84...` chỉ nên hiểu là mã quốc gia khi có `+` hoặc `0084`.
///
/// ```
/// # use vietpii::validate::{inspect_phone, PhoneClass};
/// let p = inspect_phone("0912345678", false).unwrap();
/// assert_eq!(p.e164, "+84912345678");
/// assert_eq!(p.class, PhoneClass::MobileKnown);
/// assert_eq!(inspect_phone("84912345678", true).unwrap().national, "0912345678");
/// ```
pub fn inspect_phone(digits: &str, had_plus: bool) -> Option<PhoneInfo> {
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }

    // Đưa về dạng nội địa bắt đầu bằng 0.
    let national: String = if let Some(rest) = digits.strip_prefix("0084") {
        format!("0{rest}")
    } else if digits.starts_with("84") && (had_plus || digits.len() == 11 || digits.len() == 12) {
        // "84" + 9 số (di động) hoặc + 9-10 số (cố định)
        let rest = &digits[2..];
        if rest.starts_with('0') {
            return None;
        }
        format!("0{rest}")
    } else if digits.starts_with('0') {
        digits.to_string()
    } else {
        return None;
    };

    let class = classify(&national)?;
    let operator = match class {
        PhoneClass::MobileKnown => PHONE_PREFIXES.get(&national[0..3]).map(|v| v.1),
        PhoneClass::LandlineKnown => LANDLINE_CODES
            .iter()
            .find(|c| national.starts_with(**c))
            .and_then(|c| PHONE_PREFIXES.get(*c).map(|v| v.1)),
        _ => None,
    };

    let e164 = format!("+84{}", &national[1..]);
    Some(PhoneInfo {
        class,
        e164,
        national,
        operator,
    })
}

fn classify(national: &str) -> Option<PhoneClass> {
    let n = national.len();
    // Mọi dạng hợp lệ đều có 10 hoặc 11 chữ số. Kiểm tra trước khi đọc b[1],
    // nếu không thì đầu vào "0" làm panic.
    if !(10..=11).contains(&n) {
        return None;
    }
    let b = national.as_bytes();
    debug_assert_eq!(b[0], b'0');

    // Cố định: 02x, tổng 10 hoặc 11 chữ số.
    if b[1] == b'2' {
        return Some(if LANDLINE_CODES.iter().any(|c| national.starts_with(*c)) {
            PhoneClass::LandlineKnown
        } else {
            PhoneClass::LandlineUnknownPrefix
        });
    }

    // Di động 11 số kiểu cũ: 01xx xxx xxx.
    if b[1] == b'1' {
        return (n == 11).then_some(PhoneClass::MobileLegacy11);
    }

    // Di động 10 số: 03x, 05x, 07x, 08x, 09x.
    if matches!(b[1], b'3' | b'5' | b'7' | b'8' | b'9') {
        if n != 10 {
            return None;
        }
        return Some(match PHONE_PREFIXES.get(&national[0..3]) {
            Some((PhoneKind::Mobile, _)) => PhoneClass::MobileKnown,
            _ => PhoneClass::MobileUnknownPrefix,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_known_prefixes() {
        for (num, carrier) in [
            ("0912345678", "VinaPhone"),
            ("0987654321", "Viettel"),
            ("0901234567", "MobiFone"),
            ("0387654321", "Viettel"),
            ("0777123456", "MobiFone"),
        ] {
            let p = inspect_phone(num, false).unwrap();
            assert_eq!(p.class, PhoneClass::MobileKnown, "{num}");
            assert_eq!(p.operator, Some(carrier), "{num}");
            assert_eq!(p.e164, format!("+84{}", &num[1..]));
        }
    }

    #[test]
    fn unknown_prefix_still_accepted_with_lower_score() {
        // 031 chưa được cấp làm đầu số di động, nhưng đúng dạng 0[3579]x.
        let p = inspect_phone("0319999999", false).unwrap();
        assert_eq!(p.class, PhoneClass::MobileUnknownPrefix);
        assert!(p.class.base_score() < PhoneClass::MobileKnown.base_score());
    }

    #[test]
    fn landline_and_legacy() {
        let hn = inspect_phone("02438251234", false).unwrap();
        assert_eq!(hn.class, PhoneClass::LandlineKnown);
        assert_eq!(hn.operator, Some("Hà Nội"));

        let legacy = inspect_phone("01234567890", false).unwrap();
        assert_eq!(legacy.class, PhoneClass::MobileLegacy11);
    }

    #[test]
    fn country_code_forms() {
        assert_eq!(
            inspect_phone("84912345678", true).unwrap().national,
            "0912345678"
        );
        assert_eq!(
            inspect_phone("0084912345678", false).unwrap().national,
            "0912345678"
        );
        assert_eq!(
            inspect_phone("84912345678", false).unwrap().national,
            "0912345678"
        );
    }

    #[test]
    fn short_and_degenerate_inputs_do_not_panic() {
        for s in ["", "0", "00", "+", "8", "84", "0084", "0912"] {
            assert!(inspect_phone(s, false).is_none(), "{s:?}");
            assert!(inspect_phone(s, true).is_none(), "{s:?}");
        }
    }

    #[test]
    fn rejects_wrong_lengths() {
        assert!(inspect_phone("091234567", false).is_none(), "9 số");
        assert!(
            inspect_phone("09123456789", false).is_none(),
            "11 số bắt đầu 09"
        );
        assert!(
            inspect_phone("912345678", false).is_none(),
            "không có 0 đầu"
        );
        assert!(
            inspect_phone("0612345678", false).is_none(),
            "06x không được cấp"
        );
        assert!(inspect_phone("00123456789", false).is_none());
    }
}
