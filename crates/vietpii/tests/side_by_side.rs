//! Hai giá trị cạnh nhau: cái này không được làm hỏng cái kia.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text.to_string()))
        .collect()
}

#[track_caller]
fn has(text: &str, want: &[(Entity, &str)]) {
    let got = found(text);
    for (e, t) in want {
        assert!(
            got.iter().any(|(ge, gt)| ge == e && gt == t),
            "{text:?}: thiếu {e:?} {t:?}, có {got:?}"
        );
    }
}

/// Nhãn đã có giá trị của nó thì không gọi tên con số kế bên.
#[test]
fn a_label_does_not_reach_past_its_own_value() {
    use Entity::*;
    has(
        "số BHXH 7912345678, SĐT: 098 765 4321",
        &[(SocialInsurance, "7912345678"), (Phone, "098 765 4321")],
    );
    has(
        "STK 19036612340011, 0912345678",
        &[(BankAccount, "19036612340011"), (Phone, "0912345678")],
    );
    has(
        "079185004418, GPLX 790123456789",
        &[
            (NationalId, "079185004418"),
            (DriverLicense, "790123456789"),
        ],
    );
    has(
        "số BHXH 7912345678, IP 113.161.72.44",
        &[
            (SocialInsurance, "7912345678"),
            (IpAddress, "113.161.72.44"),
        ],
    );
    // Hai số tài khoản chung một nhãn thì vẫn là hai số tài khoản.
    has(
        "STK: 0071001234567, 19036612340011",
        &[
            (BankAccount, "0071001234567"),
            (BankAccount, "19036612340011"),
        ],
    );
}

/// Địa chỉ dừng ở trường kế bên, cả hai phía.
#[test]
fn an_address_stops_at_the_next_field() {
    use Entity::*;
    const HOME: &str = "12 Lê Lợi, phường 5, quận 3, TP.HCM";
    for (left, e, v) in [
        ("SĐT: 098 765 4321", Phone, "098 765 4321"),
        ("+84 912 345 678", Phone, "+84 912 345 678"),
        ("sinh ngày 15/03/1985", DateOfBirth, "15/03/1985"),
        ("BKS 59X3-123.45", LicensePlate, "59X3-123.45"),
    ] {
        has(&format!("{left}, {HOME}"), &[(e, v), (Address, HOME)]);
    }
    for (right, e, v) in [
        ("SĐT: 098 765 4321", Phone, "098 765 4321"),
        ("Họ tên: Lê Thị Thu Nguyệt", Person, "Lê Thị Thu Nguyệt"),
        ("Trần Quốc Bảo", Person, "Trần Quốc Bảo"),
    ] {
        has(&format!("{HOME}, {right}"), &[(e, v), (Address, HOME)]);
    }
    // Tên đường và tên phường trông như tên người.
    has(
        "số 5 ngõ 120 Hoàng Quốc Việt",
        &[(Address, "số 5 ngõ 120 Hoàng Quốc Việt")],
    );
}

/// Hai tên kề nhau, ngăn bằng tab hay dấu cách, từng bị bỏ cả hai.
#[test]
fn two_names_in_a_row_are_both_kept() {
    for sep in ["\t", " "] {
        has(
            &format!("Lê Thị Thu Nguyệt{sep}Trần Quốc Bảo"),
            &[
                (Entity::Person, "Lê Thị Thu Nguyệt"),
                (Entity::Person, "Trần Quốc Bảo"),
            ],
        );
    }
    has(
        "Trần Quốc Bảo Địa chỉ: 45/2 Nguyễn Trãi, P.7, Q.5",
        &[(Entity::Person, "Trần Quốc Bảo")],
    );
    // `Hồ và` không phải `Họ và tên`.
    has(
        "hợp đồng giữa Triệu Quí Tú Hồ và Vưu Trúc Danh",
        &[(Entity::Person, "Triệu Quí Tú Hồ")],
    );
}

/// `0912 345 678 2 cái áo`: dấu cách sau một số đã trọn không nối thêm gì vào nó.
#[test]
fn a_complete_number_ends_at_the_space_after_it() {
    use Entity::*;
    for (text, want) in [
        ("SĐT 0912 345 678 2 cái áo", vec![(Phone, "0912 345 678")]),
        ("0912.345.678 25 tuổi", vec![(Phone, "0912.345.678")]),
        (
            "gọi +84 912 345 678 12 giờ",
            vec![(Phone, "+84 912 345 678")],
        ),
        (
            "0912 345 678 0987 654 321",
            vec![(Phone, "0912 345 678"), (Phone, "0987 654 321")],
        ),
        (
            "CCCD 079 185 004 418 0912 345 678",
            vec![(NationalId, "079 185 004 418"), (Phone, "0912 345 678")],
        ),
        ("3 0912 345 678", vec![(Phone, "0912 345 678")]),
        ("sinh 1985 0912 345 678", vec![(Phone, "0912 345 678")]),
        (
            "IP 113.161.72.44 12 lượt",
            vec![(IpAddress, "113.161.72.44")],
        ),
        (
            "SĐT: 098 765 4321 12 Lê Lợi, phường 5, quận 3",
            vec![
                (Phone, "098 765 4321"),
                (Address, "12 Lê Lợi, phường 5, quận 3"),
            ],
        ),
        // Số dài mà mười chữ số đầu trông như số di động.
        (
            "STK 0371 000 412 345",
            vec![(BankAccount, "0371 000 412 345")],
        ),
        (
            "CCCD 0961 850 044 18",
            vec![(NationalId, "0961 850 044 18")],
        ),
        (
            "thẻ 4111 1111 1111 1111 123",
            vec![(BankCard, "4111 1111 1111 1111")],
        ),
        (
            "thẻ 4111 1111 1111 1111 003",
            vec![(BankCard, "4111 1111 1111 1111 003")],
        ),
    ] {
        has(text, &want);
    }
}

/// Mã nước hay mã vùng đứng tách, phần còn lại viết liền.
#[test]
fn a_dialling_code_joins_the_rest_of_its_number() {
    use Entity::*;
    for (text, want) in [
        ("+84 912345678", "+84 912345678"),
        ("liên hệ +84-912345678 nhé", "+84-912345678"),
        ("028 38124477", "028 38124477"),
        ("ĐT 024.38255555 ext 12", "024.38255555"),
        ("SĐT 84 912345678", "84 912345678"),
    ] {
        has(text, &[(Phone, want)]);
    }
    // Không có nhãn hay dấu cộng thì `84` chỉ là một con số.
    has("còn 84 cái, CMND 84 023456789", &[(OldIdCard, "023456789")]);
}

/// Số tiền, giờ, ngày đứng sau không thuộc về con số trước nó.
#[test]
fn an_amount_or_a_time_is_not_part_of_the_number_before_it() {
    use Entity::*;
    for (text, e, want) in [
        ("0912345678 500.000", Phone, "0912345678"),
        ("0912345678 100k", Phone, "0912345678"),
        ("CCCD 079185 004418 9h30", NationalId, "079185 004418"),
        ("số BHXH 7912 345 678 2", SocialInsurance, "7912 345 678"),
        ("MST cá nhân 8123 456 789 2", PersonalTaxId, "8123 456 789"),
        (
            "STK 1903 6612 3400 11 5 triệu",
            BankAccount,
            "1903 6612 3400 11",
        ),
        (
            "STK 0071 001 234 567 1.200.000đ",
            BankAccount,
            "0071 001 234 567",
        ),
        ("CMND 023 456 789 15/3", OldIdCard, "023 456 789"),
        ("CMND 079 185 004 418", NationalId, "079 185 004 418"),
        ("2 079 185 004 418", NationalId, "079 185 004 418"),
        ("0912 34 56 78/2", Phone, "0912 34 56 78"),
        ("5-0912 345 678", Phone, "0912 345 678"),
    ] {
        has(text, &[(e, want)]);
    }
}

/// Năm sinh, biển số, IP, tọa độ cạnh một con số ngắn.
#[test]
fn a_short_number_next_to_a_value_stays_out_of_it() {
    use Entity::*;
    for (text, e, want) in [
        ("sinh năm 1985 25 tuổi", DateOfBirth, "1985"),
        ("sinh năm 1985 2 con", DateOfBirth, "1985"),
        ("sinh năm 1985 15/3/2024", DateOfBirth, "1985"),
        ("DOB March 15, 1985 2", DateOfBirth, "March 15, 1985"),
        ("2 59A-123.45", LicensePlate, "59A-123.45"),
        ("2 59-A1 123.45", LicensePlate, "59-A1 123.45"),
        ("sinh ngày 15/03/1985/nam", DateOfBirth, "15/03/1985"),
        ("2024 59A1-123.45", LicensePlate, "59A1-123.45"),
        ("2024 113.161.72.44", IpAddress, "113.161.72.44"),
        ("2 10.776889, 106.700806", GeoLocation, "10.776889"),
        ("tọa độ 10.7768, 106.7008 25", GeoLocation, "106.7008"),
        ("SĐT 0912 345.678", Phone, "0912 345.678"),
    ] {
        has(text, &[(e, want)]);
    }
}

/// Cách viết giãn chỉ được nhận khi có nhãn đứng sát.
#[test]
fn spaced_dates_and_passports_need_their_label() {
    use Entity::*;
    for (text, e, want) in [
        ("sinh ngày 15 03 1985", DateOfBirth, "15 03 1985"),
        (
            "sinh ngày 15 tháng 03, 1985",
            DateOfBirth,
            "15 tháng 03, 1985",
        ),
        ("hộ chiếu C 1234567", Passport, "C 1234567"),
        ("hộ chiếu số C 1234567 cấp 2020", Passport, "C 1234567"),
    ] {
        has(text, &[(e, want)]);
    }
    for text in ["bảng 15 03 1985", "mục C 1234567"] {
        assert!(found(text).is_empty(), "{text:?}: {:?}", found(text));
    }
}

/// Một hàng số liệu tình cờ qua được Luhn không phải số thẻ, IMEI hay số điện thoại.
#[test]
fn a_row_of_figures_is_not_an_identifier() {
    for text in [
        "173.108 161.922366 89.87",
        "19.11 2.062 163.33261 24.7131",
        "111.09230 111.49 43.408337 80",
        "0 923 0 97 829 7 2209",
        "0 88 7136 416 66",
    ] {
        assert!(found(text).is_empty(), "{text:?}: {:?}", found(text));
    }
    // Cách chia nhóm có thật thì vẫn nhận, không cần nhãn.
    for (text, e) in [
        ("4111 1111 1111 1111", Entity::BankCard),
        ("4111-1111-1111-1111", Entity::BankCard),
        ("35 693803 564380 9", Entity::DeviceId),
        ("35-693803-564380-9", Entity::DeviceId),
        ("0 912 345 678", Entity::Phone),
        ("0 9 1 2 3 4 5 6 7 8", Entity::Phone),
    ] {
        has(text, &[(e, text)]);
    }
    // Có nhãn thì chia nhóm thế nào cũng được.
    has(
        "thẻ 411 11111 1111 1111",
        &[(Entity::BankCard, "411 11111 1111 1111")],
    );
}

/// Biển số trong tên tệp: dấu gạch dưới ngăn nó với phần còn lại.
#[test]
fn a_plate_ends_at_an_underscore() {
    for (text, want) in [
        ("BKS 59A-12345_", "59A-12345"),
        ("anh_59A-123.45_truoc.jpg", "59A-123.45"),
        ("xe_30K12345_sau.png", "30K12345"),
    ] {
        has(text, &[(Entity::LicensePlate, want)]);
    }
    assert!(found("mã 12AB-1234_5").is_empty());
}

/// Đuôi biển số không nhập vào số điện thoại viết giãn đứng sau nó.
#[test]
fn a_spaced_phone_number_after_a_plate_is_found() {
    for (text, plate, phone) in [
        ("BKS 21M-78965 0596 397 722", "21M-78965", "0596 397 722"),
        (
            "BKS 71X9-951.16 0971 484 991",
            "71X9-951.16",
            "0971 484 991",
        ),
        ("BKS 93Z 70805 097 3437 290", "93Z 70805", "097 3437 290"),
        ("BKS 29X1-0512 09 2247 5428", "29X1-0512", "09 2247 5428"),
    ] {
        has(
            text,
            &[(Entity::LicensePlate, plate), (Entity::Phone, phone)],
        );
    }
    has(
        "STK 78965 0596 397 722",
        &[(Entity::BankAccount, "78965 0596 397 722")],
    );
}

/// Tên khóa có dấu và chữ chỉ hướng không làm mất cặp toạ độ.
#[test]
fn coordinates_written_the_vietnamese_way() {
    for (text, a, b) in [
        ("vĩ độ 15.8472 kinh độ 109.6315", "15.8472", "109.6315"),
        ("Vĩ độ: 15.8472, Kinh độ: 109.6315", "15.8472", "109.6315"),
        ("Kinh độ: 109.6315; Vĩ độ: 15.8472", "109.6315", "15.8472"),
        ("12.71264N, 108.07739E", "12.71264", "108.07739"),
        ("12.71264°N, 108.07739°E.", "12.71264", "108.07739"),
    ] {
        has(text, &[(Entity::GeoLocation, a), (Entity::GeoLocation, b)]);
    }
    for text in ["10.7500 106.2500", "giá 15.8472 trên mỗi độ 109.6315"] {
        assert!(found(text).is_empty(), "{text:?}: {:?}", found(text));
    }
}

/// Rơ-moóc mang sê-ri `R`; cỡ lốp thì không phải biển số.
#[test]
fn trailer_plates_use_series_r() {
    has(
        "rơ-moóc 12R-004.71",
        &[(Entity::LicensePlate, "12R-004.71")],
    );
    has("mooc 51R-12345", &[(Entity::LicensePlate, "51R-12345")]);
    for text in ["lốp 295/80R22.5", "lốp 12R-22.5", "lốp 11R 24.5"] {
        assert!(found(text).is_empty(), "{text:?}: {:?}", found(text));
    }
}
