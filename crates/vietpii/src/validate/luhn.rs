//! Thuật toán Luhn, dùng cho số thẻ ngân hàng.

/// `true` nếu dãy chữ số thỏa thuật toán Luhn (ISO/IEC 7812-1).
///
/// Chuỗi phải chỉ gồm chữ số ASCII; ký tự khác làm hàm trả `false`.
pub fn luhn_ok(digits: &str) -> bool {
    if digits.len() < 2 {
        return false;
    }
    let mut sum = 0u32;
    let mut double = false;
    for b in digits.bytes().rev() {
        if !b.is_ascii_digit() {
            return false;
        }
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
    sum % 10 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_test_numbers() {
        // Số test công khai của các tổ chức thẻ, không phải thẻ thật.
        assert!(luhn_ok("4111111111111111"));
        assert!(luhn_ok("5555555555554444"));
        assert!(luhn_ok("378282246310005"));
        assert!(!luhn_ok("4111111111111112"));
        assert!(!luhn_ok("1234567890123456"));
    }

    #[test]
    fn rejects_garbage() {
        assert!(!luhn_ok(""));
        assert!(!luhn_ok("4"));
        assert!(!luhn_ok("41111111111x1111"));
    }
}
