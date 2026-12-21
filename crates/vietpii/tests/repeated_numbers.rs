//! Một số đã bị che thì mọi lần lặp lại của nó cũng phải bị che, và vài dạng viết
//! của vé máy bay, tin nhắn ngân hàng, đơn giao hàng.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text.to_string()))
        .collect()
}

fn has(text: &str, entity: Entity, value: &str) {
    let got = found(text);
    assert!(
        got.iter().any(|(e, t)| *e == entity && t == value),
        "{text:?}: {got:?}"
    );
}

#[test]
fn every_copy_of_a_known_number_is_found() {
    let text =
        "STK 1023456712 đã nhận tiền.\n\n\nĐối soát xong, xem dòng 1023456712 và 102.345.6712.";
    let n = found(text)
        .iter()
        .filter(|(e, _)| *e == Entity::BankAccount)
        .count();
    assert_eq!(n, 3, "{:?}", found(text));
    // Số khác thì không liên quan.
    let other = found("STK 1023456712 đã nhận tiền.\n\n\nĐối soát xong, xem dòng 1023456799 nhé.");
    assert_eq!(other.len(), 1, "{other:?}");
}

#[test]
fn both_ends_of_a_transfer_message() {
    let text = "TK 1023456712 -2,500,000VND luc 15:22 18-11-2026. Ref MBVCB.7719203341.CT tu 1023456712 LE HONG PHUC toi 19036612340011";
    has(text, Entity::BankAccount, "19036612340011");
    has(text, Entity::Person, "LE HONG PHUC");
}

#[test]
fn airline_passenger_names() {
    has(
        "Hành khách: NGUYEN/THI HONG VAN MS",
        Entity::Person,
        "NGUYEN/THI HONG VAN",
    );
    has("PAX 1: TRAN/QUOC BAO MR", Entity::Person, "TRAN/QUOC BAO");
    assert!(found("VO/CHONG, HA/NOI, MAI/TRUA").is_empty());
}

#[test]
fn an_address_stops_at_the_next_field() {
    has(
        "Đ/c: ngõ 158 Nguyễn Khánh Toàn, Quan Hoa, Cầu Giấy, Hà Nội - Thu hộ: 459.000đ",
        Entity::Address,
        "ngõ 158 Nguyễn Khánh Toàn, Quan Hoa, Cầu Giấy, Hà Nội",
    );
    has(
        "ở 12 Lê Lợi, Quận 1 - Tp Hồ Chí Minh",
        Entity::Address,
        "12 Lê Lợi, Quận 1 - Tp Hồ Chí Minh",
    );
}

#[test]
fn bridges_companies_and_clubs_are_not_people() {
    for t in [
        "Cây cầu Trần Thị Lý và cầu Nguyễn Văn Trỗi nằm cạnh nhau",
        "Công ty TNHH Thương mại Dịch vụ Hoàng Gia Phát thông báo",
        "Thể Công Viettel gặp Hoàng Anh Gia Lai trên sân Hàng Đẫy",
    ] {
        let got = found(t);
        assert!(
            got.iter().all(|(e, _)| *e != Entity::Person),
            "{t}: {got:?}"
        );
    }
    has(
        "Theo yêu cầu Nguyễn Văn Trỗi bổ sung hồ sơ",
        Entity::Person,
        "Nguyễn Văn Trỗi",
    );
}
