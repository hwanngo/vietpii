//! Tên người mà bỏ dấu đi thì trùng một từ trong bảng loại trừ.

use vietpii::{Engine, Entity};

fn found(text: &str, entity: Entity) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == entity)
        .map(|f| f.text)
        .collect()
}

#[test]
fn a_name_is_not_the_word_it_looks_like_without_accents() {
    for name in [
        "Đỗ Thái",
        "Lương Thắng",
        "Triệu Tiến",
        "Nguyễn Đan",
        "Nguyễn Mộng",
        "Hoàng Đệ",
        "Phó Đoan Trang",
        "Phó Thu Hà",
        "Chu Kỳ Anh",
        "Nguyễn Văn Giúp",
        "Trần Thị Nhẹ",
        "NGUYEN VAN GIUP",
        "NGUYEN VAN THANH TOAN",
        "LE THI DONG TIEN",
    ] {
        let text = format!("Khách hàng: {name}");
        assert_eq!(found(&text, Entity::Person), [name]);
    }
    assert_eq!(found("KHACH HANG: DO THAI", Entity::Person), ["DO THAI"]);
}

#[test]
fn the_words_themselves_are_still_not_people() {
    for text in [
        "người Do Thái",
        "Lương Tháng 13",
        "Bắc Triều Tiên",
        "Phó Thủ tướng",
        "tỉnh Sơn Đông",
        "cộng đồng Do Thái: lịch sử",
        "Tết Nguyên Đán",
        "Phó Đoàn trưởng",
        "SHIP VỀ HÀ NỘI GIÚP EM",
        "đền Trần Hưng Đạo",
    ] {
        assert!(found(text, Entity::Person).is_empty(), "{text}");
    }
}

#[test]
fn compensating_someone_is_not_a_temple() {
    for text in [
        "phải đền Nguyễn Văn An 5 triệu",
        "xét nghiệm bạch cầu Nguyễn Văn An bình thường",
    ] {
        assert_eq!(found(text, Entity::Person), ["Nguyễn Văn An"]);
    }
}

#[test]
fn a_birthday_after_a_name_that_looks_like_an_event() {
    let table = "STT\tHọ tên\tNgày sinh\n1\tNguyễn Văn Hiếu\t15/03/1985\n2\tNguyễn Ngọc Hân\t12/02/1990\n3\tLê Văn Lập\t01/02/1991\n4\tTrần Thị Thắm\t01/02/1992\n";
    assert_eq!(
        found(table, Entity::DateOfBirth),
        ["15/03/1985", "12/02/1990", "01/02/1991", "01/02/1992"]
    );
    for text in [
        "bà Trần Thị Giang sinh năm 1980",
        "chồng đã qua đời, DOB 1980",
    ] {
        assert_eq!(found(text, Entity::DateOfBirth), ["1980"], "{text}");
    }
    for text in [
        "Mùa Giáng sinh năm 1980",
        "mua Giang sinh nam 1980",
        "Ngày sinh: 15/03/1985, Ngày Cấp 01/02/2001",
    ] {
        assert!(
            !found(text, Entity::DateOfBirth)
                .iter()
                .any(|d| d == "1980" || d == "01/02/2001"),
            "{text}"
        );
    }
}
