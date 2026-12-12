//! Property test: những bất biến phải đúng với mọi đầu vào.
//!
//! Chuẩn hóa và ánh xạ vị trí là phần dễ sai âm thầm nhất của thư viện, nên
//! chúng được kiểm bằng property test chứ không chỉ bằng ví dụ.

use proptest::prelude::*;
use vietpii::normalize::{Normalized, fold};
use vietpii::{Engine, Operator};

/// Sinh chuỗi trộn chữ Việt có dấu, không dấu, chữ số và dấu câu.
fn vietnamese_ish() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            3 => prop::sample::select(vec![
                "a", "ă", "â", "e", "ê", "i", "o", "ô", "ơ", "u", "ư", "y", "đ",
                "á", "à", "ả", "ã", "ạ", "ế", "ề", "ể", "ễ", "ệ", "ố", "ồ", "ổ",
                "Ng", "Nguyễn", "Trần", "Lê", "Thị", "Văn", "An",
            ]),
            2 => prop::sample::select(vec!["0", "1", "5", "9", "84", "0912345678", "001199012345"]),
            2 => prop::sample::select(vec![" ", ",", ".", "-", ":", "\n", "+", "/", "(", ")"]),
            1 => prop::sample::select(vec![
                "CCCD", "MST", "SĐT", "STK", "địa chỉ", "phường", "quận", "@vd.vn",
                "\u{0301}", "\u{0303}",
            ]),
        ],
        0..60,
    )
    .prop_map(|parts| parts.concat())
}

proptest! {
    /// Span trả về luôn cắt được, và cắt ra đúng chuỗi đã báo.
    #[test]
    fn findings_always_slice_cleanly(text in vietnamese_ish()) {
        let engine = Engine::rules_only();
        let found = engine.analyze(&text);
        let mut prev_end = 0usize;
        for f in &found {
            prop_assert!(text.is_char_boundary(f.start));
            prop_assert!(text.is_char_boundary(f.end));
            prop_assert_eq!(&text[f.start..f.end], f.text.as_str());
            prop_assert!((0.0..=1.0).contains(&f.score));
            prop_assert!(f.start >= prev_end, "kết quả chồng lấn: {:?}", f);
            prev_end = f.end;
        }
    }

    /// Ánh xạ vị trí không bao giờ sinh ra span lệch biên ký tự.
    #[test]
    fn offset_map_round_trips(text in vietnamese_ish()) {
        let n = Normalized::new(&text);
        let len = n.len();
        for i in 0..=len {
            if !n.text().is_char_boundary(i) {
                continue;
            }
            let span = n.to_original(i..len);
            prop_assert!(text.is_char_boundary(span.start));
            prop_assert!(text.is_char_boundary(span.end));
            prop_assert!(span.end <= text.len());
        }
    }

    /// `fold` luôn cho chuỗi ASCII chữ thường cho phần chữ Việt, và không dài hơn.
    #[test]
    fn fold_is_idempotent(text in vietnamese_ish()) {
        let once = fold(&text);
        prop_assert_eq!(fold(&once), once.clone());
        prop_assert!(once.len() <= text.len());
    }

    /// Che rồi khôi phục bằng bí danh ra đúng bản gốc, khi mỗi nhãn chỉ ứng với
    /// một cách viết. Một giá trị viết nhiều cách thì gộp về một cách — xem
    /// `Redaction::restore_in`.
    #[test]
    fn pseudonymize_round_trips(text in vietnamese_ish()) {
        let engine = Engine::rules_only();
        let r = engine.redact(&text, &Operator::Pseudonymize { key: None });
        // Nhãn vietpii sinh ra có thể trùng chuỗi vốn có trong bản gốc; bỏ qua
        // những trường hợp đó vì khi ấy không thể khôi phục từng byte.
        let collides = r.mapping.iter().any(|m| text.contains(m.placeholder.as_str()));
        if !collides && r.is_byte_exact() {
            prop_assert_eq!(r.restore(), text.clone());
        }
        // Dù có gộp hay không, mỗi chỗ che phải nhận lại một giá trị đã từng
        // xuất hiện trong bản gốc.
        for m in &r.mapping {
            prop_assert!(text.contains(m.original.as_str()));
        }
    }

    /// Phân tích theo lô cho cùng kết quả với phân tích từng cái.
    #[test]
    fn batch_equals_single(a in vietnamese_ish(), b in vietnamese_ish()) {
        let engine = Engine::rules_only();
        let batch = engine.analyze_batch(&[a.as_str(), b.as_str()]);
        prop_assert_eq!(&batch[0], &engine.analyze(&a));
        prop_assert_eq!(&batch[1], &engine.analyze(&b));
    }

    /// Nâng ngưỡng không bao giờ làm xuất hiện thêm kết quả.
    #[test]
    fn higher_threshold_is_monotonic(text in vietnamese_ish()) {
        let low = Engine::builder().threshold(0.3).build().unwrap();
        let high = Engine::builder().threshold(0.8).build().unwrap();
        let n_low = low.analyze(&text).len();
        let n_high = high.analyze(&text).len();
        prop_assert!(n_high <= n_low, "{n_high} > {n_low}");
    }
}
