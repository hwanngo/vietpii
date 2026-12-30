//! `analyze` không được panic với bất kỳ đầu vào nào, và mọi span trả về phải
//! nằm trên biên ký tự UTF-8 của văn bản gốc.
//!
//! Đây là bất biến quan trọng nhất của thư viện: người dùng sẽ cắt chuỗi theo
//! span trả về. Một span lệch biên ký tự làm chương trình của họ panic trên dữ
//! liệu thật, ở nơi họ không kiểm soát được.

#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use vietpii::Engine;

static ENGINE: LazyLock<Engine> = LazyLock::new(Engine::rules_only);

static DECODING: LazyLock<Engine> = LazyLock::new(|| {
    Engine::builder().decode_percent_encoding(true).build().unwrap()
});

fuzz_target!(|text: &str| {
    check(&ENGINE, text);
    check(&DECODING, text);
});

fn check(engine: &Engine, text: &str) {
    let found = engine.analyze(text);
    let mut prev_end = 0usize;
    for f in &found {
        assert!(f.start <= f.end, "span ngược: {f:?}");
        assert!(f.end <= text.len(), "span vượt độ dài: {f:?}");
        assert!(text.is_char_boundary(f.start), "đầu span lệch biên ký tự: {f:?}");
        assert!(text.is_char_boundary(f.end), "cuối span lệch biên ký tự: {f:?}");
        assert_eq!(&text[f.start..f.end], f.text, "text không khớp span: {f:?}");
        assert!((0.0..=1.0).contains(&f.score), "điểm ngoài [0,1]: {f:?}");
        assert!(f.start >= prev_end, "kết quả chồng lấn hoặc chưa sắp: {f:?}");
        prev_end = f.end;
    }
}
