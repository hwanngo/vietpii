//! Kiểm tra cấu trúc số định danh cá nhân (CCCD 12 số).
//!
//! Cấu trúc theo Luật Căn cước 26/2023/QH15, Nghị định 70/2024/NĐ-CP và
//! Thông tư 17/2024/TT-BCA (hiệu lực 01/07/2024), Phụ lục I:
//!
//! Chuỗi văn bản: TT 07/2016/TT-BCA → TT 59/2021/TT-BCA (01/07/2021) →
//! TT 17/2024/TT-BCA (01/07/2024). Hai văn bản đầu **đã hết hiệu lực**; cấu
//! trúc 12 số thì không đổi qua cả ba.
//!
//! ⚠️ Trích dẫn cũ ở đây ghi "Phụ lục III" là **sai**: mã tỉnh nằm ở **Phụ lục
//! I**, mã quốc gia ở Phụ lục II, còn Phụ lục III là mã thế kỷ + giới tính +
//! năm sinh.
//!
//! | Vị trí | Ý nghĩa |
//! |--------|---------|
//! | 1–3    | Mã tỉnh/thành nơi đăng ký khai sinh, hoặc mã quốc gia nếu sinh ở nước ngoài |
//! | 4      | Mã thế kỷ sinh + giới tính |
//! | 5–6    | Hai số cuối của năm sinh |
//! | 7–12   | Dãy số ngẫu nhiên |
//!
//! Mã ở vị trí 4: thế kỷ 20 → nam 0, nữ 1; thế kỷ 21 → nam 2, nữ 3;
//! thế kỷ 22 → nam 4, nữ 5; thế kỷ 23 → nam 6, nữ 7; thế kỷ 24 → nam 8, nữ 9.
//!
//! **Số định danh không có checksum.** Một dãy 12 số đúng cấu trúc vẫn có thể là
//! số vô nghĩa. Vì vậy ngữ cảnh mới là yếu tố quyết định độ tin cậy.

use crate::data::PROVINCE_CODES;

/// Giới tính suy ra từ chữ số thứ tư.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sex {
    /// Nam: chữ số thứ tư là số chẵn.
    Male,
    /// Nữ: chữ số thứ tư là số lẻ.
    Female,
}

/// Kết quả soi một dãy 12 chữ số.
#[derive(Debug, Clone, PartialEq)]
pub struct NationalIdInfo {
    /// Mã tỉnh khớp bảng Thông tư 17/2024/TT-BCA, Phụ lục I (mã quốc gia không nằm trong bảng này).
    pub province: Option<&'static str>,
    /// Mã 3 số đầu, nguyên văn.
    pub area_code: String,
    /// Thế kỷ sinh (20..=24) nếu chữ số thứ tư hợp lệ.
    pub century: Option<u32>,
    /// Giới tính suy ra.
    pub sex: Option<Sex>,
    /// Năm sinh đầy đủ, nếu suy ra được.
    pub birth_year: Option<u32>,
    /// Năm sinh không ở tương lai.
    pub year_plausible: bool,
}

impl NationalIdInfo {
    /// Toàn bộ cấu trúc hợp lệ: mã tỉnh có trong bảng, thế kỷ/giới tính và năm đều hợp lý.
    pub fn is_structurally_valid(&self) -> bool {
        self.province.is_some() && self.century.is_some() && self.year_plausible
    }
}

/// Soi cấu trúc một dãy 12 chữ số.
///
/// Trả `None` nếu không phải đúng 12 chữ số ASCII.
///
/// ```
/// # use vietpii::validate::inspect_national_id;
/// // 001 = Hà Nội, 1 = nữ sinh thế kỷ 20, 99 = sinh năm 1999
/// let info = inspect_national_id("001199012345").unwrap();
/// assert_eq!(info.province, Some("Hà Nội"));
/// assert_eq!(info.birth_year, Some(1999));
/// assert!(info.is_structurally_valid());
/// ```
pub fn inspect_national_id(digits: &str) -> Option<NationalIdInfo> {
    if digits.len() != 12 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let area_code = &digits[0..3];
    let province = PROVINCE_CODES.get(area_code).copied();

    let d4 = digits.as_bytes()[3] - b'0';
    let century = Some(20 + u32::from(d4) / 2).filter(|c| *c <= 24);
    let sex = century.map(|_| if d4 % 2 == 0 { Sex::Male } else { Sex::Female });

    let yy: u32 = digits[4..6].parse().ok()?;
    let birth_year = century.map(|c| (c - 1) * 100 + yy);
    let year_plausible = match birth_year {
        // Cho biên độ 1 năm vì `current_year` chỉ là xấp xỉ.
        Some(y) => super::is_past_or_present(y.saturating_sub(1)),
        None => false,
    };

    Some(NationalIdInfo {
        province,
        area_code: area_code.to_string(),
        century,
        sex,
        birth_year,
        year_plausible,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_structure() {
        let i = inspect_national_id("079203123456").unwrap();
        assert_eq!(i.province, Some("Hồ Chí Minh"));
        assert_eq!(i.century, Some(21));
        assert_eq!(i.sex, Some(Sex::Male));
        assert_eq!(i.birth_year, Some(2003));
        assert!(i.is_structurally_valid());

        let f = inspect_national_id("001399123456").unwrap();
        assert_eq!(f.sex, Some(Sex::Female));
        assert_eq!(f.century, Some(21));
        assert_eq!(f.birth_year, Some(2099));
        assert!(!f.year_plausible, "năm 2099 ở tương lai");
        assert!(!f.is_structurally_valid());
    }

    #[test]
    fn unknown_province_code_is_reported_not_rejected() {
        // 999 không có trong bảng mã tỉnh; có thể là mã quốc gia, có thể là số rác.
        let i = inspect_national_id("999201123456").unwrap();
        assert_eq!(i.province, None);
        assert_eq!(i.area_code, "999");
        assert_eq!(i.century, Some(21));
        assert!(!i.is_structurally_valid());
    }

    #[test]
    fn wrong_length_or_non_digits() {
        assert!(inspect_national_id("00119901234").is_none());
        assert!(inspect_national_id("0011990123456").is_none());
        assert!(inspect_national_id("00119901234x").is_none());
        assert!(inspect_national_id("").is_none());
    }

    #[test]
    fn century_20_male_and_female() {
        assert_eq!(
            inspect_national_id("001085123456").unwrap().birth_year,
            Some(1985)
        );
        assert_eq!(
            inspect_national_id("001085123456").unwrap().sex,
            Some(Sex::Male)
        );
        assert_eq!(
            inspect_national_id("001185123456").unwrap().sex,
            Some(Sex::Female)
        );
    }
}
