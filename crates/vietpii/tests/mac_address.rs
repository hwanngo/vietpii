//! Địa chỉ MAC, cả hai lối viết.
//!
//! Lối Cisco `3c5a.b411.2233` từng bị từ chối hẳn, với ghi chú trong
//! `validate/device.rs` rằng nó "trùng hình dạng với nhiều mã nội bộ khác". Đếm
//! lại trên ngữ liệu thì không có ca trùng nào. Xem mục 43 của
//! `docs/verification.md`.

use vietpii::{Engine, Entity, Operator};

fn devices(text: &str) -> Vec<(f32, String)> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::DeviceId)
        .map(|f| (f.score, f.text))
        .collect()
}

fn values(text: &str) -> Vec<String> {
    devices(text).into_iter().map(|(_, t)| t).collect()
}

#[test]
fn the_cisco_notation_stands_on_its_own() {
    // Cả hai ca của `eval/external`. Không ca nào có từ khóa khớp bảng `DeviceId`
    // — "MAC" trần và "thiết bị" trần đều không nằm trong đó — nên một cổng từ
    // khóa sẽ bỏ sót cả hai, và vì thế điểm nền phải tự trên ngưỡng.
    assert_eq!(
        values("Phần mềm quản trị hiển thị MAC kiểu Cisco: 3c5a.b411.2233."),
        vec!["3c5a.b411.2233"]
    );
    assert_eq!(
        values("Thiết bị trong phòng: 3c-5a-b4-11-22-33, 3c5a.b411.2233"),
        vec!["3c-5a-b4-11-22-33", "3c5a.b411.2233"]
    );
}

#[test]
fn the_standard_notation_scores_higher() {
    // 0,65 với 0,50. `aa:bb:cc:dd:ee:ff` gần như không thể là thứ gì khác, còn
    // mười hai ký tự hex gom `[4,4,4]` thì về lý vẫn có thể là một mã nội bộ.
    let std = devices("00:1a:2b:3c:4d:5e")[0].0;
    let cisco = devices("001a.2b3c.4d5e")[0].0;
    assert!(std > cisco, "chuẩn {std} phải hơn Cisco {cisco}");
    assert!(cisco > 0.40, "Cisco {cisco} phải tự trên ngưỡng");
}

#[test]
fn a_keyword_lifts_the_cisco_notation() {
    let plain = devices("3c5a.b411.2233")[0].0;
    let cued = devices("MAC address 3c5a.b411.2233")[0].0;
    assert!(cued > plain);
}

#[test]
fn numbers_that_only_look_like_it_are_left_alone() {
    // Tiền viết lối Việt gom **ba** chữ số, ngày tháng gom `[4,2,2]`, số phiên
    // bản gom một tới hai. Không cái nào chạm tới `[4,4,4]`.
    for text in [
        "Giao dịch 1.234.567 đồng đã hoàn tất",
        "Phiên bản 2026.12.18 phát hành hôm nay",
        "Phiên bản 1.2.3 của phần mềm",
        "Số 3c5ab4112233 viết liền không dấu chấm",
        "Mốc 12.34.56 trong biên bản",
    ] {
        assert!(devices(text).is_empty(), "{text}");
    }
}

#[test]
fn a_fourth_group_means_it_is_not_a_mac() {
    // `1234.5678.9012.3456` không phải MAC. Ba nhóm đầu của nó đúng hình dạng,
    // nên nếu không chốt phía sau thì nó lọt.
    assert!(devices("Mã kệ 1234.5678.9012.3456 trong kho").is_empty());
    assert!(devices("1234.5678.9012.3456").is_empty());
}

#[test]
fn a_sentence_ending_does_not_eat_the_last_group() {
    // Dấu chấm cuối câu ngay sau nhóm thứ ba là chuyện thường, và span phải dừng
    // trước nó.
    let v = devices("Thiết bị ghi 3c5a.b411.2233.");
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].1, "3c5a.b411.2233");
}

#[test]
fn two_notations_of_one_address_share_a_pseudonym() {
    // `3c-5a-b4-11-22-33` và `3c5a.b411.2233` là **cùng một** địa chỉ, gom nhóm
    // khác nhau. `identity_key` bỏ ký tự ngăn nên cùng một thiết bị được cùng
    // một bí danh — và `is_byte_exact` nói thật rằng khôi phục sẽ không ra đúng
    // từng byte, vì một nhãn ứng với hai cách viết.
    let out = Engine::rules_only().redact(
        "máy A 3c-5a-b4-11-22-33 và máy B 3c5a.b411.2233",
        &Operator::Pseudonymize { key: None },
    );
    assert_eq!(out.text, "máy A <DEVICE_ID_1> và máy B <DEVICE_ID_1>");
    assert!(out.is_fully_reversible());
    assert!(!out.is_byte_exact());
}
