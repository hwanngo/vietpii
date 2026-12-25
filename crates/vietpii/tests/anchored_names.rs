//! Tên người nhận ra nhờ chỗ đứng, khi từ điển không biết hết các chữ trong tên.
//!
//! Mọi tên ở đây là tự đặt.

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
fn a_label_vouches_for_the_whole_cell() {
    one(
        "Người bị kiện: Đồng Trịnh Khắc Toại; địa chỉ: Hà Nội",
        "Đồng Trịnh Khắc Toại",
    );
    one(
        "Người được bảo hiểm: Cil Múp\nNgày sinh: 12/06/1972",
        "Cil Múp",
    );
    one(
        "ho ten bo: than anh dieu lam – dt 0396335625",
        "than anh dieu lam",
    );
    one(
        "Họ, chữ đệm, tên người cha: Rmah Kreng   Năm sinh: 1983",
        "Rmah Kreng",
    );
    one(
        "họ tên bé: hà duy thoát   biệt danh: cà rốt",
        "hà duy thoát",
    );
}

#[test]
fn a_cell_before_papers_is_a_name() {
    one("2 | Alăng Brom | 0943302381 | thôn 2", "Alăng Brom");
    one("3/ lù văn ẻn hộ chiếu k1529791", "lù văn ẻn");
    one("- từ thu vỹ (order) 0868 103 131", "từ thu vỹ");
    one("2 pc-kd07 trà mạnh hoành 192.168.10.23", "trà mạnh hoành");
    one(
        "chuyen vao tk 320852076 - ocb - tran tien hoanh noi dung ghi ten be",
        "tran tien hoanh",
    );
}

#[test]
fn a_leading_word_may_be_followed_by_a_name_in_lower_case() {
    one(
        "thuyền trưởng khúc quang lượng, 58 tuổi, gió cấp 6",
        "khúc quang lượng",
    );
    one(
        "hang b2 cua tran ngoc rinh ho chieu q6139996",
        "tran ngoc rinh",
    );
    one(
        "ai di chung thuyen a phan sy hoi thi alo 0792.510.500",
        "phan sy hoi",
    );
}

#[test]
fn an_honorific_stays_out_of_the_name() {
    one(
        "Kính gửi: Ông Đặng Gia Chiến - Phòng kinh doanh",
        "Đặng Gia Chiến",
    );
    one("Người nhận: Anh Nguyễn Tám, 136/17D", "Nguyễn Tám");
}

#[test]
fn the_next_field_stays_out_of_the_name() {
    one(
        "Người lái Lưu Đăng Khanh GPLX 380092657817",
        "Lưu Đăng Khanh",
    );
    one("nd: thao thi say chuyen tien", "thao thi say");
}

#[test]
fn common_words_after_a_leading_word_are_not_names() {
    none("Viet Nam co kha nang vo no lon, chi phi van tai cao, tai Dong Duong");
    none("chau phi thong nhat, co su phat trien manh me va da dap ung");
    none("Khách lưu trú đêm 28/07/2023");
    none("sinh viên y khoa học tập và thực tập");
    none("tài nguyên thiên nhiên, tài hoa, thuộc về Hoa Kỳ, Úc");
    none("cây có hoa trong họ đào kim nương, học sinh nông thôn.");
    none("Người nhận: Phòng Kế Toán");
    none("từ năm 2000-2007, từ ngày 1/7/2025 cả nước còn 34 tỉnh");
}
