//! Tên gõ thường hoặc mang họ trùng từ thường, nhận ra nhờ chỗ đứng. Mọi tên đều bịa.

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
fn a_word_that_introduces_a_person() {
    for (text, name) in [
        ("size xl - khách trần ngọc uy - 0974217336", "trần ngọc uy"),
        (
            "nhờ em ruột phạm phan diệu lan trông coi",
            "phạm phan diệu lan",
        ),
        ("Hộ trần phú hà thuê 6,7 ha đất", "trần phú hà"),
        ("đứng sau, bỏ xa Lê Diệu Cúc hơn 15 giây", "Lê Diệu Cúc"),
        ("Tài xế Lục Quỳnh Ý không nghe máy", "Lục Quỳnh Ý"),
        (
            "TÀI XẾ TỐNG VŨ THANH NGUYÊN KHÔNG NGHE MÁY",
            "TỐNG VŨ THANH NGUYÊN",
        ),
        ("bé bùi hà diệu hường sinh 9/4/2025", "bùi hà diệu hường"),
        ("lien he ba pham bich loan 0520353528", "pham bich loan"),
    ] {
        assert_eq!(found(text, Entity::Person), [name], "{text}");
    }
}

#[test]
fn a_name_in_its_own_field() {
    for (text, name) in [
        ("Lục Quỳnh Ý SBD 30925832 Toán 8", "Lục Quỳnh Ý"),
        ("1,KHUC PHUOC HA,15569239,VietinBank", "KHUC PHUOC HA"),
        ("1 lê thị thùy thanh - 12/01/2008 - nữ", "lê thị thùy thanh"),
    ] {
        assert_eq!(found(text, Entity::Person), [name], "{text}");
    }
}

#[test]
fn ordinary_words_stay_ordinary() {
    for text in [
        "nút nguyễn thái học kẹt cứng từ 10h",
        "nơi cư trú: 307 trần cao vân, phường phú cường",
        "tp. hồ chí minh 0909",
        "dang ky tham du truoc ngay 25/04/2024",
        "ma dinh danh: 12",
        "khong co ho dan dau, moi cau nhu vay",
        "so co dinh khong chuyen duoc",
        "ho so gom truong phong ke toan",
        "tổng tiền 1.930.500 đồng, trà đá 3k",
        "Đồng Tháp 1200 ca, Quảng Nam 2383 ca",
        "Công ty Đồng Tâm 0909",
    ] {
        assert!(found(text, Entity::Person).is_empty(), "{text}");
    }
}

#[test]
fn a_birth_date_beside_a_gender_or_a_document() {
    for (text, date) in [
        (
            "BIB 0287 | NGUYEN ANH KIEU KHUE | NU | 09/12/1988 | CU LY 27KM",
            "09/12/1988",
        ),
        ("1. Lê Thị Thùy Thanh - 12/01/2008 - Nữ", "12/01/2008"),
        ("Đặng Thanh Giáp 1975 087075762141", "1975"),
        ("BN: Phạm Thị Kiều Trâm | NS: 1985 | Nữ", "1985"),
        ("tại xưởng 2, bà PHẠM LAN DIỆU LỆ (1999) bị thương", "1999"),
        ("bday: 05/03/1979", "05/03/1979"),
    ] {
        assert_eq!(found(text, Entity::DateOfBirth), [date], "{text}");
    }
}

#[test]
fn other_years_beside_a_name() {
    for text in [
        "Theo Nguyễn Văn Hùng (1999), họ là yếu tố",
        "Nguyễn Văn Hùng 2015 huy chương vàng",
        "Nguyễn Văn Hùng 1990.000 đồng",
        "Nguyễn Văn Hùng, nam 2019 chuyen ve",
    ] {
        assert!(found(text, Entity::DateOfBirth).is_empty(), "{text}");
    }
}

#[test]
fn surnames_that_are_also_words() {
    for (text, name) in [
        ("Tài xế Khuất Tấn Đại không nghe máy", "Khuất Tấn Đại"),
        ("Người nhận: Nguyễn Viết Cương", "Nguyễn Viết Cương"),
        ("khách Hải Văn Thức 0974217336", "Hải Văn Thức"),
    ] {
        assert_eq!(found(text, Entity::Person), [name], "{text}");
    }
    for text in [
        "số 427 Tỉnh lộ 10, Ba Hàng, Phổ Yên, Thái Nguyên",
        "Văn Phòng Đại Diện mở cửa 8h",
        "mã của chị, hình như là 5837221552",
        "Hàng Hóa Thiết Yếu 0974217336",
    ] {
        assert!(found(text, Entity::Person).is_empty(), "{text}");
    }
}
