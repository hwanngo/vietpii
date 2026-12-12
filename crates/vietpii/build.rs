//! Ghi năm biên dịch vào biến `VIETPII_BUILD_YEAR`.
//!
//! `validate::current_year` cần biết "bây giờ" để loại số định danh có năm sinh
//! ở tương lai. `SystemTime::now()` **panic** trên `wasm32-unknown-unknown` —
//! nền tảng đó không có đồng hồ — nên ở đó phải có một giá trị tĩnh. Lấy từ lúc
//! biên dịch thì giá trị luôn tự cập nhật theo mỗi lần build, không ai phải sửa
//! tay một hằng số.

fn main() {
    const SECS_PER_YEAR: u64 = 31_556_952; // năm Julius trung bình
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let year = 1970 + secs / SECS_PER_YEAR;
    println!("cargo::rustc-env=VIETPII_BUILD_YEAR={year}");
    println!("cargo::rerun-if-changed=build.rs");
}
