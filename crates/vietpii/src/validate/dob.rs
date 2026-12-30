//! Kiểm tra ngày sinh.
//!
//! **Nguồn:** Luật Bảo vệ dữ liệu cá nhân 91/2025/QH15 (hiệu lực 01/01/2026)
//! định nghĩa "dữ liệu cá nhân cơ bản" nhưng **danh mục cụ thể do Chính phủ ban
//! hành**, tại Nghị định 356/2025/NĐ-CP. Ngày sinh nằm trong nhóm cơ bản.
//!
//! ⚠️ Danh mục chưa đối chiếu bản gốc — xem `docs/verification.md`.
//!
//! # Vì sao ngày sinh bắt buộc phải có từ khóa
//!
//! Một ngày tháng tự nó **không phải** dữ liệu cá nhân: ngày lập hóa đơn, hạn
//! hợp đồng, ngày giao hàng đều là ngày tháng. Chỉ khi gắn với một người thì nó
//! mới thành ngày sinh.
//!
//! Đây chính là chỗ Presidio sai nhiều nhất trong bảng so sánh của dự án: nó báo
//! **288 lần** `DATE_TIME` thừa trên 400 mẫu, và đó là nguyên nhân lớn nhất kéo
//! precision của nó xuống 0,136. Nhận mọi ngày tháng thì che hỏng cả văn bản mà
//! không bảo vệ thêm được gì.

/// Ngày sinh đã kiểm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dob {
    /// Ngày trong tháng, 1–31, đã xét số ngày thực của tháng đó.
    pub day: u32,
    /// Tháng, 1–12.
    pub month: u32,
    /// Năm đầy đủ bốn chữ số.
    pub year: u32,
}

/// Tuổi lớn nhất coi là hợp lý. Người sống thọ nhất từng ghi nhận là 122 tuổi.
const MAX_AGE: u32 = 125;

/// Số ngày của tháng, có xét năm nhuận theo lịch Gregory.
fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

/// Kiểm một bộ ba ngày/tháng/năm có phải ngày sinh hợp lý không.
///
/// Loại ngày không có thật (31/02), ngày ở tương lai, và năm quá xa.
///
/// ```
/// use vietpii::validate::check_dob;
/// assert!(check_dob(15, 3, 1985).is_some());
/// assert!(check_dob(29, 2, 2000).is_some());  // 2000 là năm nhuận
/// assert!(check_dob(29, 2, 1900).is_none());  // 1900 thì không
/// assert!(check_dob(31, 4, 1990).is_none());  // tháng 4 có 30 ngày
/// ```
pub fn check_dob(day: u32, month: u32, year: u32) -> Option<Dob> {
    if !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    check_birth_year(year)?;
    Some(Dob { day, month, year })
}

/// Năm sinh đứng một mình ("sinh năm 1985").
pub fn check_birth_year(year: u32) -> Option<u32> {
    // Sinh từ 1950 thì trước năm 2075 chưa ai quá `MAX_AGE`: khỏi phải xem đồng hồ.
    if (1950..=super::BUILD_YEAR).contains(&year) {
        return Some(year);
    }
    let now = super::current_year();
    (year <= now && year + MAX_AGE >= now).then_some(year)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_ordinary_birthdays() {
        assert_eq!(
            check_dob(15, 3, 1985),
            Some(Dob {
                day: 15,
                month: 3,
                year: 1985
            })
        );
        assert!(check_dob(1, 1, 1950).is_some());
    }

    #[test]
    fn leap_years_follow_the_gregorian_rule() {
        assert!(check_dob(29, 2, 2000).is_some()); // chia hết 400
        assert!(check_dob(29, 2, 2024).is_some()); // chia hết 4
        assert!(check_dob(29, 2, 1900).is_none()); // chia hết 100, không chia hết 400
        assert!(check_dob(29, 2, 2023).is_none());
    }

    #[test]
    fn rejects_impossible_dates() {
        for (d, m) in [(31, 4), (31, 6), (32, 1), (0, 5), (15, 13), (15, 0)] {
            assert!(check_dob(d, m, 1990).is_none(), "{d}/{m}");
        }
    }

    #[test]
    fn rejects_future_and_ancient() {
        let now = super::super::current_year();
        assert!(check_dob(1, 1, now + 1).is_none());
        assert!(check_dob(1, 1, now - MAX_AGE - 1).is_none());
        assert!(check_dob(1, 1, now).is_some());
    }

    #[test]
    fn birth_year_alone() {
        let now = super::super::current_year();
        assert_eq!(check_birth_year(1985), Some(1985));
        assert!(check_birth_year(now + 1).is_none());
        assert!(check_birth_year(1800).is_none());
    }
}
