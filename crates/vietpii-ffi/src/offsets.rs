//! Chuyển offset byte UTF-8 sang offset đơn vị mã UTF-16.
//!
//! Vì sao cần: Rust đếm byte, `java.lang.String` đếm đơn vị mã UTF-16. Với
//! tiếng Việt hai con số này **luôn** khác nhau — "Nguyễn" là 6 ký tự, 6 đơn vị
//! UTF-16, nhưng 8 byte UTF-8. Nếu Java dùng offset byte làm chỉ số
//! `substring()` thì nó cắt sai chỗ, và kết quả vẫn trông như một chuỗi hợp lệ
//! nên lỗi đi rất xa trước khi có ai nhận ra.
//!
//! Việc chuyển đổi đặt ở tầng C, không ở từng binding: đây là nơi duy nhất còn
//! giữ cả văn bản gốc lẫn danh sách offset, nên làm một lượt quét là đủ. Tính
//! riêng cho từng kết quả sẽ là `O(n²)`.

/// Offset UTF-16 tương ứng với từng offset byte trong `bytes`.
///
/// `bytes` phải tăng dần (không giảm). Offset vượt độ dài văn bản được kẹp về
/// tổng số đơn vị mã của cả chuỗi.
pub(crate) fn to_utf16(text: &str, bytes: &[usize]) -> Vec<usize> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut iter = text.char_indices();
    let mut next = iter.next();
    let mut units = 0usize;
    for &target in bytes {
        while let Some((b, c)) = next {
            if b >= target {
                break;
            }
            units += c.len_utf16();
            next = iter.next();
        }
        out.push(units);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vietnamese_diacritics_shift_the_offsets() {
        let text = "Anh Nguyễn Văn An gọi 0912345678";
        let at = text.find("0912").unwrap();
        // Java: "Anh Nguyễn Văn An gọi 0912345678".indexOf("0912") == 22
        assert_eq!(to_utf16(text, &[at])[0], 22);
        // Byte thì khác: "ễ", "ă", "ọ" mỗi cái nhiều hơn một byte.
        assert_eq!(at, 27);
    }

    #[test]
    fn ascii_offsets_are_unchanged() {
        let text = "call 0912345678";
        assert_eq!(to_utf16(text, &[0, 5, text.len()]), vec![0, 5, 15]);
    }

    #[test]
    fn astral_char_counts_as_two_units() {
        let text = "🙂 0912345678";
        let at = text.find("0912").unwrap();
        // 1 ký tự, 4 byte, 2 đơn vị UTF-16; cộng dấu cách = 3.
        assert_eq!(to_utf16(text, &[at])[0], 3);
        assert_eq!(at, 5);
    }

    #[test]
    fn offsets_past_the_end_are_clamped() {
        let text = "Nguyễn";
        let total: usize = text.chars().map(char::len_utf16).sum();
        assert_eq!(to_utf16(text, &[usize::MAX])[0], total);
    }

    #[test]
    fn empty_text_gives_zero() {
        assert_eq!(to_utf16("", &[0, 0]), vec![0, 0]);
    }

    #[test]
    fn matches_a_naive_per_offset_computation() {
        let text = "Chị Lê Thị Hoà, CCCD 001199012345, mail hoa@vd.vn";
        let positions: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let fast = to_utf16(text, &positions);
        for (k, &b) in positions.iter().enumerate() {
            let slow: usize = text[..b].chars().map(char::len_utf16).sum();
            assert_eq!(fast[k], slow, "lệch tại byte {b}");
        }
    }
}
