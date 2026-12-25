//! Tên gõ thường giữa câu, không có từ dẫn nào đứng trước, và tên có dạng riêng của người
//! Tây Nguyên. Mọi tên ở đây là tự đặt.

use vietpii::{Engine, Entity};

fn names(text: &str) -> Vec<String> {
    Engine::rules_only()
        .analyze(text)
        .into_iter()
        .filter(|f| f.entity == Entity::Person)
        .map(|f| f.text)
        .collect()
}

#[track_caller]
fn one(text: &str, want: &str) {
    assert_eq!(names(text), [want], "{text}");
}

#[track_caller]
fn none(text: &str) {
    assert!(names(text).is_empty(), "{text}: {:?}", names(text));
}

#[test]
fn a_full_name_needs_no_leading_word() {
    one("kỳ này nguyễn tấn khải hốt, bỏ 15k", "nguyễn tấn khải");
    one("nội dung 800m nữ, phạm ngọc yến về nhất", "phạm ngọc yến");
    one(
        "đồng hồ nhà trịnh công khang quay nhanh",
        "trịnh công khang",
    );
}

#[test]
fn streets_and_common_words_in_lower_case_are_not_names() {
    none("kẹt xe ở đường nguyễn thái học từ sáng");
    none("ghé 12 nguyễn thái học lấy đồ");
    none("quần áo trần trụi, trần nhà thấp, phạm vi rộng, bùi ngùi");
    none("đội vũ trang tuần tra, võ thuật cổ truyền, dương tính");
}

#[test]
fn an_unmistakable_surname_after_a_title_needs_only_one_more_word() {
    one("em là trần mẫn bên bảo hiểm", "trần mẫn");
    one("ông phạm toản được hưởng phụ cấp", "phạm toản");
    one("- trịnh toàn: 2 thùng bia", "trịnh toàn");
    none("ông phạm luật bị phạt");
    none("anh vũ trang đầy đủ");
}

#[test]
fn an_apostrophe_marks_a_name_wherever_it_stands() {
    one("chủ đất bà h'lan kđoh, giấy tay", "h'lan kđoh");
    one(
        "- rơ mah h'nhung (nhà cuối xóm) thiếu 20k",
        "rơ mah h'nhung",
    );
}

#[test]
fn a_rare_surname_in_capitals_after_a_title() {
    one(
        "THCS thông báo: em Liêu Ngọc Phan vắng tiết 2",
        "Liêu Ngọc Phan",
    );
    one("Hộ Liêu Ngọc Phan thuê 1,7 ha đất", "Liêu Ngọc Phan");
    one("PH bé Quản Tuyết ơi, bé quên bình nước", "Quản Tuyết");
}

#[test]
fn numbers_and_labels_after_the_name_vouch_for_it() {
    one("Chang A Páo, 1981, 066 081 535 373", "Chang A Páo");
    one("Họ và tên / Full name: A-RẤT NHÍP", "A-RẤT NHÍP");
    one("Hồ Klung - 05/05/2004 - Nam", "Hồ Klung");
    one(
        "chuyen 734.000d den vuong thanh khoi so tk 1171640081",
        "vuong thanh khoi",
    );
    one("| tài lâm thanh tiến | gplx 740159544430", "lâm thanh tiến");
    one("đơn của anh nguyễn khoát số cũ 0876908604", "nguyễn khoát");
    one("sale: hồ bá tuấn.", "hồ bá tuấn");
}
