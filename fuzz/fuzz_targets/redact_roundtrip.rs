//! Với operator khôi phục được, che rồi khôi phục phải ra đúng văn bản gốc.
//!
//! Đây là bất biến mà luồng dùng với LLM dựa vào: văn bản đi ra đã che, câu trả
//! lời đi về được khôi phục. Sai một byte là trả về dữ liệu sai cho người dùng.

#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use vietpii::{Engine, Operator};

static ENGINE: LazyLock<Engine> = LazyLock::new(Engine::rules_only);

fuzz_target!(|text: &str| {
    for op in [Operator::Label, Operator::Pseudonymize { key: None }] {
        let r = ENGINE.redact(text, &op);
        assert!(r.mapping.iter().all(|m| m.restorable), "operator này phải khôi phục được");

        // Mọi giá trị trong bảng ánh xạ phải là đúng đoạn văn bản gốc.
        for m in &r.mapping {
            assert!(text.is_char_boundary(m.start) && text.is_char_boundary(m.end));
            assert_eq!(&text[m.start..m.end], m.original, "bảng ánh xạ sai: {m:?}");
        }

        // Nhãn do vietpii sinh ra có thể trùng chuỗi vốn đã có trong văn bản gốc
        // (ví dụ người dùng tự viết "<PHONE_1>"); khi đó khôi phục không thể
        // đúng từng byte. `is_byte_exact` loại thêm trường hợp một giá trị được
        // viết nhiều cách và gộp về cùng một nhãn.
        let collides = r
            .mapping
            .iter()
            .any(|m| text.contains(m.placeholder.as_str()));
        if !collides && r.is_byte_exact() {
            assert_eq!(r.restore(), text, "khôi phục không ra bản gốc với {op:?}");
        }
    }
});
