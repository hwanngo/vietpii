//! Các loại dữ liệu cá nhân mà thư viện nhận diện.

use std::fmt;
use std::str::FromStr;

/// Mức độ nhạy cảm theo cách phân loại của pháp luật Việt Nam.
///
/// Nhãn này chỉ để người dùng tự đặt chính sách, **không phải kết luận pháp lý**.
/// Việc đối chiếu từng thực thể với danh mục dữ liệu cá nhân cơ bản / nhạy cảm
/// của Nghị định 356/2025/NĐ-CP còn là việc phải làm; xem `docs/verification.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Sensitivity {
    /// Không phải dữ liệu cá nhân (ví dụ mã số thuế doanh nghiệp).
    NotPersonal,
    /// Dữ liệu cá nhân **cơ bản** — Điều 3 NĐ 356/2025/NĐ-CP.
    ///
    /// "Cơ bản" **không** có nghĩa là ít quan trọng hay được phép bỏ qua: cả hai
    /// nhóm đều được pháp luật bảo vệ. Khác biệt nằm ở yêu cầu khi xử lý, không
    /// ở việc có phải che hay không.
    Basic,
    /// Dữ liệu cá nhân **nhạy cảm** — Điều 4 NĐ 356/2025/NĐ-CP.
    Sensitive,
}

macro_rules! entities {
    ($( $variant:ident = $label:literal, $sens:ident, $default:literal, $vi:literal; )*) => {
        /// One kind of personal data this library recognises.
        ///
        /// Một loại thực thể PII.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[non_exhaustive]
        pub enum Entity {
            $( #[doc = $vi] $variant, )*
        }

        impl Entity {
            /// The stable label used in redacted text and in JSON.
            ///
            /// Nhãn ổn định dùng trong văn bản đã che và trong JSON.
            pub const fn label(self) -> &'static str {
                match self { $( Self::$variant => $label, )* }
            }

            /// Mô tả tiếng Việt.
            pub const fn description(self) -> &'static str {
                match self { $( Self::$variant => $vi, )* }
            }

            /// The suggested sensitivity level.
            ///
            /// Mức nhạy cảm đề xuất.
            pub const fn sensitivity(self) -> Sensitivity {
                match self { $( Self::$variant => Sensitivity::$sens, )* }
            }

            /// Whether it belongs to the default set.
            ///
            /// Có nằm trong bộ bật sẵn hay không.
            pub const fn in_default_set(self) -> bool {
                match self { $( Self::$variant => $default, )* }
            }

            /// Every entity kind the library knows.
            ///
            /// Toàn bộ thực thể thư viện biết.
            pub const ALL: &'static [Entity] = &[ $( Self::$variant, )* ];
        }
    };
}

entities! {
    NationalId    = "NATIONAL_ID",     Basic,       true,  "Số định danh cá nhân / CCCD 12 số";
    PersonalTaxId = "PERSONAL_TAX_ID", Basic,       true,  "Mã số thuế cá nhân";
    CompanyTaxId  = "COMPANY_TAX_ID",  NotPersonal, false, "Mã số thuế doanh nghiệp (10 hoặc 13 số)";
    OldIdCard     = "OLD_ID_CARD",     Basic,       true,  "Số CMND 9 số (định dạng cũ)";
    Passport      = "PASSPORT",        Basic,       true,  "Số hộ chiếu";
    Phone         = "PHONE",           Basic,       true,  "Số điện thoại";
    Email         = "EMAIL",           Basic,       true,  "Địa chỉ email";
    Url           = "URL",             NotPersonal, false, "URL";
    IpAddress     = "IP_ADDRESS",      Basic,       true,  "Địa chỉ IP";
    BankCard      = "BANK_CARD",       Sensitive,   true,  "Số thẻ ngân hàng";
    BankAccount   = "BANK_ACCOUNT",    Sensitive,   true,  "Số tài khoản ngân hàng";
    DriverLicense = "DRIVER_LICENSE",  Basic,       true,  "Số giấy phép lái xe (12 số)";
    DateOfBirth   = "DATE_OF_BIRTH",   Basic,       true,  "Ngày sinh";
    DeviceId      = "DEVICE_ID",       Basic,       true,  "Định danh thiết bị (IMEI, địa chỉ MAC)";
    SocialInsurance = "SOCIAL_INSURANCE", Basic,     true, "Mã số bảo hiểm xã hội (10 số)";
    HealthInsurance = "HEALTH_INSURANCE", Sensitive, true, "Số thẻ bảo hiểm y tế (15 ký tự)";
    LicensePlate  = "LICENSE_PLATE",   Basic,       true,  "Biển số xe";
    Person        = "PERSON",          Basic,       true,  "Tên người";
    Address       = "ADDRESS",         Basic,       true,  "Địa chỉ";
    GeoLocation   = "GEO_LOCATION",    Sensitive,   true,  "Toạ độ vị trí (vĩ độ, kinh độ)";
}

impl Entity {
    /// Bộ thực thể bật sẵn: mọi thứ là dữ liệu cá nhân.
    ///
    /// `COMPANY_TAX_ID` và `URL` nằm ngoài bộ này: chúng được nhận diện để
    /// không bị nhầm thành thực thể khác, nhưng mặc định không che.
    pub fn default_set() -> Vec<Entity> {
        Self::ALL
            .iter()
            .copied()
            .filter(|e| e.in_default_set())
            .collect()
    }
}

impl fmt::Display for Entity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// The error returned when an entity name cannot be parsed.
///
/// Lỗi khi đọc tên thực thể từ chuỗi.
#[derive(Debug, thiserror::Error)]
#[error("không có thực thể nào tên `{0}`")]
pub struct UnknownEntity(pub String);

/// JSON dùng **đúng nhãn** của [`Entity::label`], không phải tên biến thể Rust.
///
/// `derive(Serialize)` sẽ cho `"NationalId"`, trong khi mọi nơi khác — văn bản
/// đã che, CLI, binding Python/JS, tài liệu — đều nói `"NATIONAL_ID"`. Hai cách
/// gọi cho cùng một thứ là lỗi chực chờ: người dùng đọc nhãn trong văn bản đã
/// che rồi không khớp được với nhãn trong JSON của `analyze`. Lỗi này đã xảy ra
/// thật khi viết script so sánh với Presidio: mọi chỉ số ra 0 vì hai bên gọi
/// cùng một thực thể bằng hai cái tên.
#[cfg(feature = "serde")]
impl serde::Serialize for Entity {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.label())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Entity {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = std::borrow::Cow::<'de, str>::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl FromStr for Entity {
    type Err = UnknownEntity;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let want = s.trim().to_ascii_uppercase().replace('-', "_");
        Self::ALL
            .iter()
            .copied()
            .find(|e| e.label() == want)
            .ok_or_else(|| UnknownEntity(s.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_unique_and_round_trip() {
        let mut seen = std::collections::HashSet::new();
        for e in Entity::ALL {
            assert!(seen.insert(e.label()), "nhãn trùng: {}", e.label());
            assert_eq!(e.label().parse::<Entity>().unwrap(), *e);
        }
        assert_eq!(seen.len(), 20);
    }

    #[test]
    fn default_set_excludes_non_personal() {
        let d = Entity::default_set();
        assert!(!d.contains(&Entity::CompanyTaxId));
        assert!(!d.contains(&Entity::Url));
        assert!(d.contains(&Entity::NationalId));
        // Kế hoạch 0.1 nhắm 12 loại; BHXH và BHYT thêm sau khi đối chiếu với
        // một thư viện PII tiếng Việt khác và thấy đây là hai loại giấy tờ phổ
        // biến bậc nhất mà ta bỏ sót.
        assert!(d.contains(&Entity::SocialInsurance));
        assert!(d.contains(&Entity::HealthInsurance));
        assert!(d.contains(&Entity::DriverLicense));
        assert!(d.contains(&Entity::DateOfBirth));
        assert!(d.contains(&Entity::DeviceId));
        // Điều 4 NĐ 356/2025/NĐ-CP gọi tên "vị trí của cá nhân được xác định qua
        // dịch vụ định vị" là dữ liệu nhạy cảm, nên toạ độ che sẵn.
        assert!(d.contains(&Entity::GeoLocation));
        assert_eq!(d.len(), 18);
    }

    #[test]
    fn parse_is_lenient() {
        assert_eq!("national_id".parse::<Entity>().unwrap(), Entity::NationalId);
        assert_eq!("national-id".parse::<Entity>().unwrap(), Entity::NationalId);
        assert!("khong_co".parse::<Entity>().is_err());
    }
}

#[cfg(all(test, feature = "serde"))]
mod serde_tests {
    use super::Entity;

    #[test]
    fn json_uses_the_documented_label() {
        let j = serde_json::to_string(&Entity::NationalId).unwrap();
        assert_eq!(
            j, "\"NATIONAL_ID\"",
            "JSON phải dùng nhãn, không phải tên biến thể"
        );
        assert_eq!(
            serde_json::from_str::<Entity>(&j).unwrap(),
            Entity::NationalId
        );
    }

    #[test]
    fn every_entity_round_trips_through_json() {
        for e in Entity::ALL {
            let j = serde_json::to_string(e).unwrap();
            assert_eq!(j, format!("\"{}\"", e.label()));
            assert_eq!(&serde_json::from_str::<Entity>(&j).unwrap(), e);
        }
    }

    #[test]
    fn unknown_label_is_an_error() {
        assert!(serde_json::from_str::<Entity>("\"KHONG_CO\"").is_err());
    }

    /// Doc đầu `lib.rs` khẳng định số loại thực thể. Prose không tự kiểm được,
    /// nên test này là thứ duy nhất giữ nó khỏi trôi: đã từng ghi 14/12 trong
    /// khi thực tế là 19/17.
    #[test]
    fn doc_counts_match_the_crate_docs() {
        assert_eq!(
            Entity::ALL.len(),
            20,
            "đổi số này thì phải sửa cả doc đầu lib.rs và docs/evaluation.md"
        );
        assert_eq!(
            Entity::default_set().len(),
            18,
            "đổi số này thì phải sửa cả doc đầu lib.rs và docs/evaluation.md"
        );
    }
}
