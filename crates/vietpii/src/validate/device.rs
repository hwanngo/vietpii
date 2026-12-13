//! Kiểm tra định danh thiết bị: IMEI và địa chỉ MAC.
//!
//! **Nguồn:** IMEI theo 3GPP TS 23.003 — đây là chuẩn kỹ thuật quốc tế, không
//! phải văn bản pháp luật Việt Nam, nên **không cần xác minh pháp lý**.
//!
//! Định danh thiết bị là dữ liệu cá nhân khi gắn được với một người: nó theo
//! người dùng qua mọi phiên, mọi ứng dụng, và không đổi được như địa chỉ IP.
//!
//! # IMEI
//!
//! 15 chữ số, **chữ số cuối là chữ số kiểm tra Luhn** — giống số thẻ ngân hàng.
//! Nhờ vậy IMEI tự đứng được, không cần từ khóa: một dãy 15 số qua được Luhn
//! gần như chắc chắn không phải ngẫu nhiên.
//!
//! IMEISV dài 16 chữ số và **không** có chữ số kiểm tra, nên không nhận ở đây:
//! 16 chữ số qua Luhn là số thẻ ngân hàng, và nhầm hai thứ này thì tệ hơn là bỏ
//! sót IMEISV.

use super::luhn_ok;

/// Một dãy chữ số có phải IMEI hợp lệ không (15 số, qua Luhn).
///
/// ```
/// use vietpii::validate::is_imei;
/// assert!(is_imei("490154203237518"));   // IMEI mẫu của GSMA
/// assert!(!is_imei("490154203237519"));  // sai chữ số kiểm tra
/// assert!(!is_imei("49015420323751"));   // 14 số
/// ```
pub fn is_imei(digits: &str) -> bool {
    digits.len() == 15 && digits.bytes().all(|c| c.is_ascii_digit()) && luhn_ok(digits)
}

/// Địa chỉ MAC: 6 cặp chữ số hex, ngăn bằng `:` hoặc `-`.
///
/// Chỉ nhận đúng dạng chuẩn hóa 17 ký tự. Dạng Cisco `aabb.ccdd.eeff` không
/// nhận: nó trùng hình dạng với nhiều mã nội bộ khác.
///
/// ```
/// use vietpii::validate::is_mac_address;
/// assert!(is_mac_address("00:1A:2B:3C:4D:5E"));
/// assert!(is_mac_address("00-1a-2b-3c-4d-5e"));
/// assert!(!is_mac_address("00:1A:2B:3C:4D"));      // 5 cặp
/// assert!(!is_mac_address("00:1A:2B:3C:4D:5G"));   // G không phải hex
/// ```
pub fn is_mac_address(s: &str) -> bool {
    if s.len() != 17 || !s.is_ascii() {
        return false;
    }
    let b = s.as_bytes();
    let sep = b[2];
    if sep != b':' && sep != b'-' {
        return false;
    }
    for (i, c) in b.iter().enumerate() {
        let ok = if i % 3 == 2 {
            *c == sep
        } else {
            c.is_ascii_hexdigit()
        };
        if !ok {
            return false;
        }
    }
    true
}

/// Chuỗi này có phải một địa chỉ IPv6 **đáng coi là địa chỉ** không.
///
/// Phép phân tích để `std::net::Ipv6Addr` lo, vì viết tay một bộ phân tích IPv6
/// đúng — tám nhóm, rút gọn `::`, đuôi IPv4 nhúng — là tự chuốc lấy lỗi. Phần
/// việc ở đây là **thu hẹp** lại những gì bộ phân tích chấp nhận.
///
/// Lý do cần thu hẹp: `Ipv6Addr` nhận cả những chuỗi mà trong văn bản thật
/// không phải địa chỉ. `d::` parse thành `000d::` hoàn toàn hợp lệ — mà `d::`
/// là đoạn nằm giữa `std::net` trong bất kỳ mã Rust nào. Không có hàng rào này
/// thì mọi đường dẫn module trong một đoạn mã dán vào đều bị che.
///
/// Hai điều kiện thêm:
/// - ít nhất hai dấu `:`, để `12:30` và `1.2.3.4` không lọt vào;
/// - ít nhất bốn chữ số hex, đủ loại `d::`, `::1`, `a::b`.
///
/// Giá phải trả: `::1` (loopback) bị bỏ qua. Chấp nhận được — địa chỉ loopback
/// không định danh ai, còn một đoạn mã bị che nhầm thì hỏng hẳn văn bản.
///
/// ```
/// use vietpii::validate::is_ipv6_address;
/// assert!(is_ipv6_address("2001:db8:0:1234::9f2a"));
/// assert!(is_ipv6_address("fe80::1ff:fe23:4567:890a"));
/// assert!(!is_ipv6_address("d::"));         // nằm trong `std::net`
/// assert!(!is_ipv6_address("::1"));         // loopback, quá ít hex
/// assert!(!is_ipv6_address("10:30:45"));    // giờ phút giây
/// assert!(!is_ipv6_address("192.168.1.1")); // IPv4 đi đường khác
/// ```
pub fn is_ipv6_address(s: &str) -> bool {
    if s.bytes().filter(|b| *b == b':').count() < 2 {
        return false;
    }
    if s.bytes().filter(|b| b.is_ascii_hexdigit()).count() < 4 {
        return false;
    }
    s.parse::<std::net::Ipv6Addr>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imei_needs_a_valid_check_digit() {
        assert!(is_imei("490154203237518"));
        assert!(is_imei("356938035643809"));
        for bad in ["490154203237510", "", "4901542032375", "49015420323751a"] {
            assert!(!is_imei(bad), "{bad}");
        }
    }

    #[test]
    fn imeisv_is_not_accepted() {
        // 16 chữ số: để BANK_CARD lo, vì nhầm thẻ thành thiết bị tệ hơn.
        assert!(!is_imei("4901542032375180"));
    }

    #[test]
    fn mac_shapes() {
        assert!(is_mac_address("FF:FF:FF:FF:FF:FF"));
        assert!(is_mac_address("00-00-00-00-00-00"));
        for bad in [
            "00:1A:2B:3C:4D",
            "00:1A:2B:3C:4D:5E:6F",
            "001A2B3C4D5E",
            "aabb.ccdd.eeff",
            "00:1A-2B:3C:4D:5E",
            "",
        ] {
            assert!(!is_mac_address(bad), "{bad}");
        }
    }
}
