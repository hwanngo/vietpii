//! Tên người nhận ra nhờ thứ đứng cạnh, và ngày sinh nhờ người hay chuyện đang được nói tới.

use vietpii::{Engine, Entity};

fn each(entity: Entity, cases: &[(&str, &[&str])]) {
    let engine = Engine::rules_only();
    for (text, want) in cases {
        let got: Vec<String> = engine
            .analyze(text)
            .into_iter()
            .filter(|f| f.entity == entity)
            .map(|f| f.text)
            .collect();
        assert_eq!(got, *want, "{text}");
    }
}

#[test]
fn an_item_reads_like_the_items_around_it() {
    each(
        Entity::Person,
        &[
            (
                "1. Nguyễn Văn An - kho\n2. Trần Thị Bé - kho\n3. Kpă H'Plen - bếp",
                &["Nguyễn Văn An", "Trần Thị Bé", "Kpă H'Plen"],
            ),
            (
                "Có mặt: Nguyễn Văn An, Chảo Sài Chiêu, Trần Thị Bé",
                &["Nguyễn Văn An", "Chảo Sài Chiêu", "Trần Thị Bé"],
            ),
            // Mục khác trong cùng danh sách không phải ai cũng là người.
            (
                "Có mặt: Nguyễn Văn An, Phòng Kế Toán, Trần Thị Bé",
                &["Nguyễn Văn An", "Trần Thị Bé"],
            ),
        ],
    );
}

#[test]
fn a_name_stands_before_a_birth_or_after_an_introduction() {
    each(
        Entity::Person,
        &[
            ("Tôi Thổ Đại Hà, sinh 23.01.1999", &["Thổ Đại Hà"]),
            ("em trai minh ten dang khoi vi, 9 tuoi", &["dang khoi vi"]),
            ("ten hang hoa bi sai roi", &[]),
            ("anh huong cua phan huu co den nang suat", &[]),
            ("BÁO CÁO: LÒ VĂN HẶC BỊ NGÃ", &["LÒ VĂN HẶC"]),
        ],
    );
}

#[test]
fn a_birth_date_belongs_to_the_person_spoken_of() {
    each(
        Entity::DateOfBirth,
        &[
            (
                "Khai sinh của cháu sai ngày, đúng là 06/09/2010 mà giấy ghi 09/06/2010",
                &["06/09/2010", "09/06/2010"],
            ),
            ("Bố: 1960. Mẹ: 1963.", &["1960", "1963"]),
            ("Cháu sinh tháng 5/2015 chị ạ", &["5/2015"]),
            ("Mai 04/3 là sinh nhật vợ em", &["04/3"]),
            ("Bà Lan sinh khoảng năm 1945", &["1945"]),
            ("Hồ sơ khai sinh nộp ngày 12/3/2019", &[]),
            ("Sinh nhật shop 3/2 giảm 20%", &[]),
            ("Phí phát sinh tháng 5/2015 là 200k", &[]),
            ("Cho em 2000, cho anh 2010, còn lại chia đều", &[]),
        ],
    );
}
