//! Kiểm tra cấu trúc số bảo hiểm xã hội và thẻ bảo hiểm y tế.
//!
//! **Nguồn:** Quyết định 1351/QĐ-BHXH và các văn bản hướng dẫn của Bảo hiểm xã
//! hội Việt Nam về cấu trúc mã số BHXH và số thẻ BHYT.
//!
//! ⚠️ **CHƯA đối chiếu văn bản gốc** — xem `docs/verification.md`. Vì vậy cả hai
//! hàm ở đây chỉ **cộng điểm**, không bao giờ loại ứng viên: bảng sai thì mất
//! precision, không mất recall.
//!
//! # Cấu trúc
//!
//! **Mã số BHXH**: 10 chữ số, **không có chữ số kiểm tra**. Từ 2018 mã này là
//! duy nhất cho mỗi người và trùng với 10 số cuối của số thẻ BHYT. Không có
//! cấu trúc nội tại nào kiểm được, nên recognizer buộc phải dựa vào từ khóa.
//!
//! **Số thẻ BHYT**: 15 ký tự, `AA` `B` `CC` `DDDDDDDDDD`
//!
//! | Phần | Dài | Nghĩa |
//! |---|---|---|
//! | `AA` | 2 chữ cái | mã đối tượng tham gia (DN, HS, SV, TE…) |
//! | `B` | 1 chữ số | mức hưởng, 1–5 |
//! | `CC` | 2 chữ số | mã tỉnh nơi phát hành (01–99) |
//! | `DDDDDDDDDD` | 10 chữ số | mã số BHXH |

/// Mã đối tượng tham gia hay gặp. Danh sách **chưa đầy đủ**: chỉ dùng để cộng
/// điểm khi khớp, không dùng để loại.
const KNOWN_GROUPS: &[&str] = &[
    "DN", "HX", "CH", "NN", "TK", "TB", "NO", "CT", "XK", "TN", "CS", "XB", "TQ", "MS", "CC", "CK",
    "CB", "KC", "HD", "TE", "BT", "HN", "DT", "DK", "XD", "TS", "CN", "QN", "CA", "CY", "HS", "SV",
    "GB", "GD", "LS", "PV", "XN", "HC", "TA", "TY",
];

/// Kết quả soi một số thẻ BHYT.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCard {
    /// Mã đối tượng, 2 chữ cái in hoa.
    pub group: String,
    /// Mã đối tượng nằm trong danh sách đã biết.
    pub group_known: bool,
    /// Mức hưởng 1–5.
    pub benefit: u8,
    /// Mã tỉnh phát hành, 01–99.
    pub province: u8,
    /// 10 số cuối: chính là mã số BHXH.
    pub social_id: String,
}

/// Soi một chuỗi 15 ký tự xem có đúng dạng số thẻ BHYT không.
///
/// Trả `None` khi độ dài hoặc kiểu ký tự sai — đó là sai **cấu trúc**, không
/// phải thiếu dữ liệu tra cứu, nên loại được.
///
/// ```
/// use vietpii::validate::inspect_health_card;
/// let c = inspect_health_card("HS4010112345678").unwrap();
/// assert_eq!(c.group, "HS");
/// assert_eq!(c.benefit, 4);
/// assert_eq!(c.province, 1);
/// assert_eq!(c.social_id, "0112345678");
/// assert!(inspect_health_card("HS40101234567").is_none()); // thiếu ký tự
/// ```
pub fn inspect_health_card(s: &str) -> Option<HealthCard> {
    if s.len() != 15 || !s.is_ascii() {
        return None;
    }
    let b = s.as_bytes();
    if !b[..2].iter().all(|c| c.is_ascii_alphabetic()) || !b[2..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let benefit = b[2] - b'0';
    if !(1..=5).contains(&benefit) {
        return None;
    }
    let province = (b[3] - b'0') * 10 + (b[4] - b'0');
    if province == 0 {
        return None;
    }
    let group = s[..2].to_ascii_uppercase();
    Some(HealthCard {
        group_known: KNOWN_GROUPS.contains(&group.as_str()),
        group,
        benefit,
        province,
        social_id: s[5..].to_string(),
    })
}

/// Một dãy 10 chữ số có thể là mã số BHXH hay không.
///
/// Không có checksum nào để kiểm, nên hàm này chỉ xác nhận độ dài và loại dãy
/// toàn số 0. Mọi sức nặng còn lại dồn vào từ khóa ngữ cảnh.
pub fn looks_like_social_id(digits: &str) -> bool {
    digits.len() == 10
        && digits.bytes().all(|c| c.is_ascii_digit())
        && digits.bytes().any(|c| c != b'0')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_well_formed_cards() {
        let c = inspect_health_card("DN2797123456789").unwrap();
        assert_eq!(c.group, "DN");
        assert!(c.group_known);
        assert_eq!(c.benefit, 2);
        assert_eq!(c.province, 79);
        assert_eq!(c.social_id, "7123456789");
    }

    #[test]
    fn unknown_group_still_parses() {
        // Danh sách mã đối tượng chưa đầy đủ: mã lạ vẫn phải nhận, chỉ không
        // được cộng điểm. Bảng thiếu không bao giờ được làm mất recall.
        let c = inspect_health_card("ZZ1010112345678").unwrap();
        assert!(!c.group_known);
    }

    #[test]
    fn rejects_structural_errors() {
        for bad in [
            "",
            "HS401011234567",   // 14 ký tự
            "HS40101123456789", // 16 ký tự
            "H14010112345678",  // chỉ 1 chữ cái
            "HSA010112345678",  // mức hưởng không phải số
            "HS0010112345678",  // mức hưởng 0
            "HS6010112345678",  // mức hưởng 6
            "HS4000112345678",  // mã tỉnh 00
        ] {
            assert!(inspect_health_card(bad).is_none(), "lẽ ra phải loại: {bad}");
        }
    }

    #[test]
    fn social_id_shape() {
        assert!(looks_like_social_id("0112345678"));
        assert!(!looks_like_social_id("011234567"));
        assert!(!looks_like_social_id("0000000000"));
        assert!(!looks_like_social_id("01123456x8"));
    }
}
