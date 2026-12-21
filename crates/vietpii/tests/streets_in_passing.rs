//! Tên đường nhắc tới giữa câu: giao lộ, số nhà không kèm chữ `đường`.

use vietpii::{Engine, Entity};

fn found(text: &str) -> Vec<(Entity, String)> {
    Engine::default()
        .analyze(text)
        .into_iter()
        .map(|f| (f.entity, f.text))
        .collect()
}

#[test]
fn the_two_streets_of_a_junction_are_not_people() {
    for t in [
        "vượt đèn đỏ tại ngã tư Hùng Vương - Nguyễn Trãi, phạt 5 triệu",
        "giao lộ Lê Văn Sỹ - Trần Huy Liệu",
        "nút giao Nguyễn Văn Linh – Nguyễn Hữu Thọ",
        "ngã ba Trần Hưng Đạo và Nguyễn Trãi",
    ] {
        assert_eq!(found(t), [], "{t}");
    }
}

#[test]
fn a_person_next_to_a_junction_is_still_found() {
    for t in [
        "Shop ngã tư Hàng Xanh - Nguyễn Văn An - 0912345678",
        "ngã tư Hùng Vương - Nguyễn Văn An (0912345678)",
        "ngã tư Hùng Vương, gặp anh Nguyễn Văn An",
        "chị Nga Nam - Nguyễn Văn An",
        "Đoàn Thị Hoa - Nguyễn Văn An",
        "đoạn Nguyễn Văn An kể lại",
    ] {
        let got = found(t);
        assert!(
            got.contains(&(Entity::Person, "Nguyễn Văn An".into())),
            "{t}: {got:?}"
        );
    }
}

#[test]
fn a_house_number_after_a_word_of_place_belongs_to_the_street() {
    for (t, want) in [
        ("chị ra số 7 Trần Cao Vân giúp em", "số 7 Trần Cao Vân"),
        ("em ở 15 Lý Tự Trọng", "15 Lý Tự Trọng"),
        ("giao đến 12/3A Nguyễn Trãi nhé", "12/3A Nguyễn Trãi"),
    ] {
        assert_eq!(found(t), [(Entity::Address, want.to_string())], "{t}");
        let only = Engine::builder()
            .entities([Entity::Address])
            .build()
            .unwrap()
            .analyze(t);
        assert_eq!(only.len(), 1, "{t}");
    }
    for t in [
        "cầu thủ số 7 Nguyễn Văn Quyết",
        "gặp thí sinh số 12 Trần Văn Bình",
        "đến 1975 Nguyễn Văn Bình về quê",
    ] {
        let got = found(t);
        assert!(
            got.iter().all(|(e, _)| *e == Entity::Person),
            "{t}: {got:?}"
        );
        assert_eq!(got.len(), 1, "{t}: {got:?}");
    }
}
