//! Văn bản bị cắt ở chỗ bất kỳ: không được sập, và span phải nằm trong văn bản.

use vietpii::Engine;

const SAMPLES: &[&str] = &[
    "<table><tr><th>Ngày sinh</th><th>STK</th></tr>\n<tr><td>12/03/1984</td><td><b>19034477120013</b></td></tr></table>",
    "INSERT INTO kh (`ngay_sinh`, `ho_ten`) VALUES\n('1984-03-12', N'Võ Thị ''Nhung'''), (\"a\", (1,2));",
    " id | ngay_sinh\n----+------\n 1 | 1984-03-12\n+--+--+\r\n| 1 | 12/03/1984 |",
    r#"{"msg":"Kh\u00e1ch:\nV\\u00f5 Thị Nhung\tNgày sinh:\n12/03/1984\r\n"}"#,
    "Quê quán / Place of origin:\nPhước Sơn, Tuy Phước, Bình Định\nSố thẻ BHYT: GD 4 95 9521008834",
    "ở 285/7 Cách Mạng Tháng 8, P.12, Q.10, 0283 868 1122 (SN 1984) (Nam, 1982)",
    "Hồ Văn Thuyền144B Ngõ 32 Đường Số 7, P5, 40 Ba Tháng Hai, Q.10",
    "Tháng 5, Hà Nội vào hè. Tháng Tám, quận 1.",
    "STT  Họ tên      Ngày sinh   SĐT\n1    Lã Văn Quý  11/01/1979  O9１2\u{200b}345678",
];

#[test]
fn any_slice_of_a_document_can_be_analyzed() {
    let engine = Engine::default();
    for text in SAMPLES {
        let cuts: Vec<usize> = (0..=text.len())
            .filter(|i| text.is_char_boundary(*i))
            .collect();
        let slices = cuts
            .iter()
            .flat_map(|&c| [&text[..c], &text[c..]])
            .map(str::to_string)
            // Mất một ký tự ở giữa cũng là một kiểu hỏng thường gặp.
            .chain(
                cuts.windows(2)
                    .map(|w| text[..w[0]].to_string() + &text[w[1]..]),
            );
        for s in slices {
            let mut end = 0;
            for f in engine.analyze(&s) {
                assert!(end <= f.start && f.start < f.end, "{s:?}");
                assert_eq!(f.text, s[f.start..f.end], "{s:?}");
                end = f.end;
            }
        }
    }
}

/// Văn bản dài bốn lần thì tốn khoảng bốn lần thời gian, kể cả khi viết liền một dòng.
/// Trước đây hai câu này tốn gấp mười sáu lần.
#[test]
fn one_long_line_takes_linear_time() {
    let engine = Engine::default();
    let time = |s: &str, times: usize| {
        let text = s.repeat(times);
        (0..3)
            .map(|_| {
                let t = std::time::Instant::now();
                engine.analyze(&text);
                t.elapsed()
            })
            .min()
            .unwrap()
    };
    for s in [
        "Chuyển khoản qua MoMo số 0707 334 891 tên LUU GIA HUY ",
        "N2214573 Dương Minh, ",
    ] {
        let (short, long) = (time(s, 2_000), time(s, 8_000));
        assert!(long < short * 10, "{s:?}: {short:?} → {long:?}");
    }
}
