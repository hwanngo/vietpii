//! Kiểm tra cấu trúc số giấy phép lái xe (GPLX).
//!
//! **Nguồn:** Thông tư 35/2024/TT-BGTVT (hiệu lực 01/01/2025), bản gốc trên Cổng
//! TTĐT Chính phủ. Từ 01/3/2025 Bộ Công an cấp GPLX theo Thông tư 12/2025/TT-BCA
//! (khoản 3 Điều 26 giữ 12 chữ số), rồi Thông tư 108/2026/TT-BCA từ 01/7/2026 (chưa đọc).
//!
//! # Đã đối chiếu bản gốc: thông tư KHÔNG quy định cấu trúc bên trong
//!
//! Đọc toàn văn 69 trang: thông tư chốt **12 chữ số** (trang 46, trong phần giấy
//! phép lái xe quốc tế: mã `VN` + 12 chữ số là số GPLX quốc gia), nhưng **không
//! có một chữ nào** về mã tỉnh, giới tính, thế kỷ hay năm sát hạch — tìm cả ba
//! cụm đó đều ra 0 kết quả.
//!
//! Nghĩa là cách chia `tỉnh + giới tính&thế kỷ + năm + số thứ tự` dưới đây chỉ
//! đến từ **nguồn thứ cấp** (trang hướng dẫn của trung tâm sát hạch), và các
//! nguồn ấy còn mâu thuẫn nhau về cách mã hóa giới tính. Nó có thể là quy ước kỹ
//! thuật nội bộ của hệ thống cấp bằng chứ không phải quy phạm pháp luật.
//!
//! Hệ quả cho code: **chỉ độ dài 12 chữ số mới được phép loại một ứng viên.**
//! Mọi phần còn lại chỉ dùng để cộng điểm. Một bảng tra hay một giả định chưa
//! kiểm chứng không bao giờ được làm mất recall.
//!
//! Điều 31 cũng xác nhận: Mẫu số 01 Phụ lục XXIV dùng đến hết 31/12/2025, Mẫu
//! số 02 từ 01/01/2026 — tức mẫu hiện hành. Thông tư không nói số có đổi cấu
//! trúc theo mẫu hay không.
//!
//! # Cấu trúc 12 chữ số
//!
//! | Phần | Dài | Nghĩa |
//! |---|---|---|
//! | mã tỉnh | 2 | nơi cấp, **hệ mã 2 chữ số** (01 Hà Nội, 79 TP.HCM) |
//! | thế kỷ + giới tính | 1 | TK20: nam 0, nữ 1 · TK21: nam 2, nữ 3 |
//! | năm trúng tuyển | 2 | hai số cuối của năm sát hạch |
//! | số thứ tự | 7 | định danh |
//!
//! # Vì sao recognizer bắt buộc phải có từ khóa
//!
//! GPLX **cũng 12 chữ số**, y hệt số định danh cá nhân và mã số thuế cá nhân.
//! Hai số đầu của GPLX (01–96) luôn nằm trong ba số đầu của một CCCD hợp lệ, nên
//! **không có cách nào phân biệt bằng cấu trúc**. Chỉ từ khóa ở gần quyết định
//! được, và khi không có từ khóa thì CCCD là phán đoán đúng hơn vì nó phổ biến
//! hơn nhiều trong văn bản có PII.

use crate::data::PROVINCE_CODES_2D;

/// Kết quả soi một số GPLX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriverLicenseInfo {
    /// Mã tỉnh 2 chữ số.
    pub province_code: String,
    /// Tên tỉnh, nếu mã có trong bảng.
    pub province: Option<&'static str>,
    /// Năm sát hạch suy ra từ hai chữ số — **theo nguồn thứ cấp**, thông tư
    /// không quy định. `None` khi hai chữ số đó không ra năm nào hợp lý.
    pub exam_year: Option<u32>,
    /// Chữ số thế kỷ + giới tính nằm trong 0–3.
    pub century_sex_ok: bool,
}

/// Soi một dãy 12 chữ số xem có đúng dạng số GPLX không.
///
/// Trả `None` **chỉ khi không phải 12 chữ số** — đó là điều duy nhất thông tư
/// quy định. Mã tỉnh lạ hay năm sát hạch vô lý đều vẫn được nhận, chỉ không cộng
/// điểm: cách chia các phần bên trong chưa được văn bản nào xác nhận, nên không
/// được phép dùng để loại.
///
/// ```
/// use vietpii::validate::inspect_driver_license;
/// let d = inspect_driver_license("790221234567").unwrap();
/// assert_eq!(d.province_code, "79");
/// assert_eq!(d.province, Some("Thành phố Hồ Chí Minh"));
/// assert_eq!(d.exam_year, Some(2022));
/// assert!(inspect_driver_license("79022123456").is_none()); // 11 số
/// ```
pub fn inspect_driver_license(digits: &str) -> Option<DriverLicenseInfo> {
    if digits.len() != 12 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let b = digits.as_bytes();
    let century_sex = b[2] - b'0';
    let yy = ((b[3] - b'0') as u32) * 10 + (b[4] - b'0') as u32;

    // Hai chữ số, nên phải đoán thế kỷ. Thông tư KHÔNG quy định đây là năm sát
    // hạch, nên kết quả vô lý chỉ làm mất điểm thưởng, không loại ứng viên.
    // Sàn 1960: trước đó chưa có hệ thống cấp GPLX như hiện nay.
    const EARLIEST_EXAM_YEAR: u32 = 1960;
    let now = super::current_year();
    let candidate = if 2000 + yy <= now {
        2000 + yy
    } else {
        1900 + yy
    };
    let exam_year = (candidate <= now && candidate >= EARLIEST_EXAM_YEAR).then_some(candidate);

    let province_code = digits[..2].to_string();
    Some(DriverLicenseInfo {
        province: PROVINCE_CODES_2D.get(province_code.as_str()).copied(),
        province_code,
        exam_year,
        century_sex_ok: century_sex <= 3,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_parts() {
        let d = inspect_driver_license("010019876543").unwrap();
        assert_eq!(d.province_code, "01");
        assert_eq!(d.province, Some("Hà Nội"));
        assert_eq!(d.exam_year, Some(2001));
        assert!(d.century_sex_ok);
    }

    #[test]
    fn unknown_province_still_accepted() {
        // 03 không phải mã tỉnh hợp lệ, nhưng bảng của ta chưa chắc đã đủ.
        let d = inspect_driver_license("030021234567").unwrap();
        assert_eq!(d.province, None);
    }

    #[test]
    fn rejects_structural_errors() {
        for bad in ["", "0100198765", "01001987654321", "01001987654a"] {
            assert!(inspect_driver_license(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn implausible_exam_year_loses_the_bonus_but_is_still_accepted() {
        // Thông tư không nói hai chữ số này là năm sát hạch, nên một giá trị vô
        // lý KHÔNG được phép loại số GPLX — chỉ mất phần điểm thưởng.
        let yy = (super::super::current_year() + 1) % 100;
        // 2 (tỉnh) + 1 (thế kỷ&giới tính) + 2 (năm) + 7 (số thứ tự) = 12.
        let s = format!("010{yy:02}1234567");
        assert_eq!(s.len(), 12, "chính chuỗi test phải đúng 12 chữ số: {s}");
        let d = inspect_driver_license(&s).unwrap_or_else(|| panic!("bị loại oan: {s}"));
        assert_eq!(d.exam_year, None);
        assert_eq!(d.province, Some("Hà Nội"), "mã tỉnh vẫn đọc được");

        assert_eq!(
            inspect_driver_license("010951234567").unwrap().exam_year,
            Some(1995)
        );
    }

    #[test]
    fn only_the_length_can_reject() {
        // Điều duy nhất thông tư quy định là 12 chữ số. Mọi dãy 12 chữ số đều
        // phải được nhận, kể cả toàn số 0 hay mã tỉnh không tồn tại.
        for s in ["000000000000", "999999999999", "030991234567"] {
            assert!(inspect_driver_license(s).is_some(), "bị loại oan: {s}");
        }
    }

    #[test]
    fn overlaps_national_id_by_design() {
        // Cùng một dãy 12 số vừa là GPLX hợp lệ vừa là CCCD hợp lệ. Đây là lý do
        // recognizer GPLX bắt buộc phải có từ khóa.
        let s = "079201234567";
        assert!(inspect_driver_license(s).is_some());
        assert!(crate::validate::inspect_national_id(s).is_some());
    }
}
