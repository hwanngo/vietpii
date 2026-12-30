//! Kiểm tra giá trị theo quy định, không phải theo cú pháp.
//!
//! Mỗi hàm ghi rõ nguồn văn bản pháp luật. Nguyên tắc: hàm kiểm tra trả về
//! **thông tin**, không tự quyết định loại bỏ. Recognizer mới là nơi quy đổi
//! sang điểm tin cậy, vì kế hoạch đặt recall lên trước precision.

pub mod device;
pub mod dob;
pub mod driver_license;
pub mod insurance;
pub mod luhn;
pub mod national_id;
pub mod phone;

pub use device::{is_imei, is_ipv6_address, is_mac_address, is_mac_address_cisco};
pub use dob::{Dob, check_birth_year, check_dob};
pub use driver_license::{DriverLicenseInfo, inspect_driver_license};
pub use insurance::{HealthCard, inspect_health_card, looks_like_social_id};
pub use luhn::luhn_ok;
pub use national_id::{NationalIdInfo, Sex, inspect_national_id};
pub use phone::{PhoneClass, PhoneInfo, inspect_phone};

/// Năm hiện tại, tính xấp xỉ từ đồng hồ hệ thống.
///
/// Dùng để loại số định danh có năm sinh ở tương lai. Không dùng `chrono` để
/// giữ số phụ thuộc thấp; sai số dưới một ngày là chấp nhận được ở đây, và
/// hàm gọi còn cộng thêm biên độ 1 năm.
/// Năm biên dịch, do `build.rs` ghi vào.
///
/// Dùng làm "bây giờ" ở nơi không có đồng hồ. Một bản build cũ hơn một năm sẽ
/// cho điểm thấp hơn một chút với số định danh của người sinh sau năm build —
/// chỉ ảnh hưởng trẻ nhỏ, và chỉ khi không có từ khóa dẫn ở gần.
const BUILD_YEAR: u32 = match u32::from_str_radix(env!("VIETPII_BUILD_YEAR"), 10) {
    Ok(y) => y,
    Err(_) => 2026,
};

/// Năm hiện tại, để loại số định danh có năm sinh ở tương lai.
///
/// `SystemTime::now()` **panic** trên `wasm32-unknown-unknown`: nền tảng đó
/// không cung cấp đồng hồ nào, và `std` báo lỗi bằng panic chứ không bằng
/// `Result`. Thư viện này phải chạy được trong trình duyệt, nên ở đó dùng
/// [`BUILD_YEAR`].
///
/// Lỗi này đã từng xảy ra: mọi lần `analyze` trên văn bản có dãy 12 chữ số đều
/// panic trong WASM, trong khi bản native chạy bình thường. Vì vậy có test
/// `wasm-bindgen-test` ở `crates/vietpii-wasm` để CI bắt được nó.
pub(crate) fn current_year() -> u32 {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    {
        BUILD_YEAR
    }
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        const SECS_PER_YEAR: u64 = 31_556_952; // năm Julius trung bình
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        // Đồng hồ máy đặt sai về trước 1970 thì quay về năm build.
        let y = 1970 + (secs / SECS_PER_YEAR) as u32;
        if y < BUILD_YEAR { BUILD_YEAR } else { y }
    }
}

/// `y <= current_year()`. Năm hiện tại không bao giờ trước năm build, nên phần lớn câu hỏi
/// trả lời được mà không cần xem đồng hồ.
pub(crate) fn is_past_or_present(y: u32) -> bool {
    y <= BUILD_YEAR || y <= current_year()
}

#[cfg(test)]
mod tests {
    #[test]
    fn current_year_is_sane() {
        let y = super::current_year();
        assert!((2024..2100).contains(&y), "năm tính ra là {y}");
    }

    #[test]
    fn build_year_is_sane() {
        assert!(
            (2024..2100).contains(&super::BUILD_YEAR),
            "{}",
            super::BUILD_YEAR
        );
    }

    #[test]
    fn current_year_is_never_before_build_year() {
        // Máy đặt sai đồng hồ không được làm engine coi mọi năm sinh là tương lai.
        assert!(super::current_year() >= super::BUILD_YEAR);
    }
}
