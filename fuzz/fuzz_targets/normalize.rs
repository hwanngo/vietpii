//! Bảng ánh xạ vị trí phải đúng với mọi đầu vào.
//!
//! Chuẩn hóa là nơi dễ sai nhất: tiếng Việt trộn NFC/NFD, có dấu kết hợp đứng
//! một mình, và một ký tự gốc có thể dài 1–4 byte. Nếu ánh xạ sai, mọi span của
//! recognizer tìm trên bản đã bỏ dấu đều trỏ sai chỗ.

#![no_main]

use libfuzzer_sys::fuzz_target;
use vietpii::normalize::Normalized;

fuzz_target!(|text: &str| {
    let n = Normalized::new(text);

    // Chuỗi chuẩn hóa chỉ còn chữ thường, không dài hơn bản gốc.
    assert!(n.len() <= text.len(), "bản chuẩn hóa dài hơn bản gốc");

    // Mọi span trên bản chuẩn hóa phải ánh xạ về một span hợp lệ ở bản gốc.
    let norm_len = n.len();
    let probes = [0, 1, norm_len / 3, norm_len / 2, norm_len.saturating_sub(1), norm_len];
    for a in probes {
        for b in probes {
            let (lo, hi) = (a.min(b), a.max(b));
            let span = n.to_original(lo..hi);
            assert!(span.start <= span.end, "span ngược: {span:?}");
            assert!(span.end <= text.len(), "span vượt độ dài: {span:?}");
            assert!(text.is_char_boundary(span.start), "đầu lệch biên: {span:?}");
            assert!(text.is_char_boundary(span.end), "cuối lệch biên: {span:?}");
            // Cắt được mà không panic là điều kiện cuối.
            let _ = &text[span];
        }
    }
});
