//! Số và ngày sinh mà nhãn đứng xa, đọc nhờ chủ đề của đoạn văn.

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
fn a_number_belongs_to_what_the_passage_is_about() {
    each(
        Entity::PersonalTaxId,
        &[
            (
                "Em tra trên trang thuế rồi. Mã của mình là 8461902735, cấp năm 2016",
                &["8461902735"],
            ),
            ("Em gửi chị mã đơn 8126640398, thuế VAT em tính sau.", &[]),
            ("Thuế tháng này đã nộp\nMST 8126640398", &[]),
            ("Thuế của công ty em đây chị: 8126640398", &[]),
        ],
    );
    each(
        Entity::SocialInsurance,
        &[
            (
                "Sổ bảo hiểm của dì em tra rồi. Của dì là 8318094752 nha",
                &["8318094752"],
            ),
            ("Sổ bảo hiểm nộp rồi, mã hồ sơ 7412589630", &[]),
        ],
    );
    each(
        Entity::DriverLicense,
        &[(
            "Đổi bằng cũ chưa? Dạ rồi, bằng A1 của em đây, 701205839164.",
            &["701205839164"],
        )],
    );
    each(
        Entity::BankAccount,
        &[
            ("về cái Vietin của tôi, 711A24068139", &["711A24068139"]),
            ("tk 0021 0003 8475 6 vcb", &["0021 0003 8475 6"]),
        ],
    );
}

#[test]
fn birth_dates_told_in_a_story_or_read_aloud() {
    each(
        Entity::DateOfBirth,
        &[
            ("Bé chào đời lúc 4h sáng ngày 17/9/2023", &["17/9/2023"]),
            ("Mẫu xe này ra đời ngày 14/06/2017", &[]),
            ("bé sinh năm 2k18 ạ", &["2k18"]),
            (
                "sinh ngày hai mươi ba tháng bảy năm một nghìn chín trăm tám mươi tư.",
                &["hai mươi ba tháng bảy năm một nghìn chín trăm tám mươi tư"],
            ),
            ("học sinh năm hai ba bốn năm lớp", &[]),
        ],
    );
}

#[test]
fn women_typed_without_accents_and_the_national_motto() {
    each(
        Entity::Person,
        &[
            (
                "toi ten giap thi ngoc ly, hoi truoc lam ben may",
                &["giap thi ngoc ly"],
            ),
            ("CONG HOA XA HOI CHU NGHIA VIET NAM", &[]),
            ("LÝ LỊCH TRÍCH NGANG", &[]),
        ],
    );
}
