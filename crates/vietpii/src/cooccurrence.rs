//! Dấu hiệu đồng hiện diện: một giấy tờ không từ khóa, cạnh một người đã xác nhận.
//!
//! Bảy nhóm bỏ sót trên bộ viết tay trông rời rạc nhưng là **một** cơ chế. Số
//! giấy tờ trần trụi không có cấu trúc nào tự kiểm được, nên mỗi recognizer bắt
//! buộc phải thấy từ khóa (`CMND`, `ngày sinh`, `hộ chiếu`) mới dám báo. Không
//! có cổng ấy thì mọi mã đơn chín chữ số đều thành CMND. Nhưng cổng ấy cũng
//! đánh rơi trọn những bản ghi viết theo lối liệt kê, nơi nhãn nằm ở đâu đó
//! khác hoặc không có:
//!
//! ```text
//! Bùi Quang Thản    183774521    0345112334    tổ 4, ấp Bình Hòa
//! ```
//!
//! Đo ở `--threshold 0.15` cho thấy đây **không phải** chuyện ngưỡng: vắng từ
//! khóa thì recognizer không sinh ra ứng viên ở bất kỳ điểm nào, nên hạ ngưỡng
//! không cứu được. Cái thiếu là một **bằng chứng thứ hai**, độc lập với từ khóa.
//!
//! Bằng chứng ấy là chính cái tên đứng cạnh. Trên bộ viết tay, 61 trong 111 mẫu
//! mang nhãn giấy tờ có kèm một `PERSON`/`PHONE`/`EMAIL`, còn 96 mẫu phủ định
//! khó — nơi sinh ra mọi báo thừa kiểu "mã kệ", "số hợp đồng", "mã đơn" — cho ra
//! **đúng 0** kết quả thuộc ba nhãn ấy ở ngưỡng mặc định. Một dãy số nằm cùng
//! dòng với một người đã xác nhận thì gần như luôn là của người đó; một dãy số
//! trong bảng tồn kho thì không có ai bên cạnh cả.
//!
//! # Vì sao hẹp đến thế
//!
//! Bằng chứng đồng hiện diện chỉ nói "dãy này là **về một người**". Nó không nói
//! dãy ấy là **loại giấy tờ nào**. Với những hình dạng mà nhiều nhãn cùng nhận —
//! mười chữ số trần trụi vừa là mã số thuế cá nhân, vừa là số sổ BHXH, vừa là số
//! tài khoản — nâng điểm chỉ đổi một bỏ sót lấy một nhãn sai. Nên lượt này chỉ
//! chạm vào các thực thể mà **hình dạng đã chốt nhãn**: hộ chiếu (chữ cái +
//! 7 số), CMND (đúng 9 số), ngày sinh (cấu trúc ngày, đã qua `check_dob`). Ba
//! nhóm mười chữ số nằm ngoài, có chủ ý.
//!
//! # Vì sao bó trong một dòng
//!
//! Cửa sổ từ khóa của `date_of_birth` đã co vào trong dòng hiện tại từ trước, vì
//! cùng một lý do: trong biểu mẫu toàn dòng ngắn, bằng chứng ở dòng khác là bằng
//! chứng của bản ghi khác. Một tài liệu nghìn dòng có một cái tên ở đầu trang
//! không được phép nâng mọi con số phía dưới.

use crate::entity::Entity;
use crate::finding::Finding;

/// Cộng vào điểm một ứng viên khi cùng dòng có người đã xác nhận.
///
/// Đủ để đưa điểm nền 0.25 của một ứng viên không từ khóa lên 0.43 — qua ngưỡng
/// mặc định 0.40, nhưng vẫn thấp hơn hẳn cùng một dãy số khi **có** từ khóa.
/// Bằng chứng gián tiếp thì điểm phải nói rõ là gián tiếp.
pub(crate) const BOOST: f32 = 0.18;

/// Thực thể đủ sức làm neo: thấy một trong ba là biết bản ghi nói về một người.
///
/// Cả ba đều tự đứng được không cần từ khóa, nên chúng không bao giờ phụ thuộc
/// ngược lại vào lượt này — không có vòng lặp bằng chứng.
const ANCHORS: &[Entity] = &[Entity::Person, Entity::Phone, Entity::Email];

/// Thực thể được nâng: chỉ những nhãn mà hình dạng đã chốt sẵn.
const BOOSTABLE: &[Entity] = &[Entity::Passport, Entity::OldIdCard];

/// Ghi chú gắn vào kết quả được nâng, để `--explain` giải trình được.
const NOTE: &str = "không có từ khóa ngữ cảnh, nhưng cùng dòng có người đã xác nhận";

/// Nâng điểm các ứng viên dưới ngưỡng có neo đồng hiện diện cùng dòng.
///
/// `threshold` trả về ngưỡng đang áp cho một thực thể; chỉ ứng viên **dưới**
/// ngưỡng mới được xét, nên một kết quả đã tự qua vạch không bao giờ bị lượt này
/// đụng vào. Gọi trước bước lọc ngưỡng trong [`crate::engine`].
pub(crate) fn apply(text: &str, findings: &mut [Finding], threshold: impl Fn(Entity) -> f32) {
    // Hai lượt quét rẻ trước khi làm bất cứ việc gì: phần lớn văn bản không có
    // cả neo lẫn ứng viên, và khi ấy hàm này không được phép tốn gì.
    let mut anchors: Vec<usize> = Vec::new();
    let mut any_candidate = false;
    for f in findings.iter() {
        if ANCHORS.contains(&f.entity) && f.score >= threshold(f.entity) {
            anchors.push(f.start);
        } else if BOOSTABLE.contains(&f.entity) && f.score < threshold(f.entity) {
            any_candidate = true;
        }
    }
    if anchors.is_empty() || !any_candidate {
        return;
    }
    anchors.sort_unstable();

    // Dòng vừa dò. Ứng viên kế tiếp thường nằm cùng dòng, và dò lại cho từng ứng viên
    // khiến một dòng dài 1 MB tốn thời gian theo bình phương.
    let mut line = (0, 0);
    let mut one_line = false;
    for f in findings.iter_mut() {
        if !BOOSTABLE.contains(&f.entity) || f.score >= threshold(f.entity) {
            continue;
        }
        if !one_line || f.start < line.0 || f.end > line.1 {
            line = line_bounds(text, f.start, f.end);
            one_line = !text[f.start..f.end].contains('\n');
        }
        // Một neo nằm **trong** ứng viên không phải bằng chứng độc lập: đó là
        // cùng một dãy ký tự được hai recognizer đọc hai kiểu.
        let has_anchor =
            anchors.partition_point(|&a| a < line.0)..anchors.partition_point(|&a| a < line.1);
        if anchors[has_anchor]
            .iter()
            .any(|&a| a < f.start || a >= f.end)
        {
            f.score = (f.score + BOOST).clamp(0.0, 1.0);
            f.explanation.push(NOTE.to_string());
        }
    }
}

/// Biên của dòng chứa `[start, end)`, theo byte trên văn bản gốc.
///
/// Làm trên mảng byte chứ không cắt chuỗi: `\n` là một byte không bao giờ nằm
/// giữa một ký tự UTF-8, nên tìm nó theo byte luôn đúng, và hàm không thể hoảng
/// vì một biên lệch ký tự.
fn line_bounds(text: &str, start: usize, end: usize) -> (usize, usize) {
    let b = text.as_bytes();
    let left = b[..start]
        .iter()
        .rposition(|&c| c == b'\n')
        .map_or(0, |i| i + 1);
    let right = b[end..]
        .iter()
        .position(|&c| c == b'\n')
        .map_or(b.len(), |i| end + i);
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dựng một kết quả phủ đúng lần xuất hiện đầu của `needle` trong `text`.
    ///
    /// Gõ tay offset byte của chuỗi tiếng Việt là cách chắc chắn để viết sai:
    /// `Bùi Quang Thản` dài 16 byte chứ không phải 14.
    fn at(text: &str, needle: &str, entity: Entity, score: f32) -> Finding {
        let start = text.find(needle).expect("needle không có trong text");
        Finding::new(entity, start..start + needle.len(), score, needle, "test")
    }

    /// Ngưỡng phẳng, đúng mặc định của engine, cho gọn phần test.
    fn flat(_: Entity) -> f32 {
        0.40
    }

    #[test]
    fn a_person_on_the_same_line_lifts_a_keywordless_candidate() {
        let text = "Bùi Quang Thản\t183774521";
        let mut fs = vec![
            at(text, "Bùi Quang Thản", Entity::Person, 0.80),
            at(text, "183774521", Entity::OldIdCard, 0.25),
        ];
        apply(text, &mut fs, flat);
        assert!((fs[1].score - 0.43).abs() < 1e-6, "{}", fs[1].score);
        assert_eq!(fs[1].explanation, vec![NOTE.to_string()]);
    }

    #[test]
    fn a_person_on_another_line_does_not_lift_anything() {
        let text = "Bùi Quang Thản\nMã kệ 183774521";
        let mut fs = vec![
            at(text, "Bùi Quang Thản", Entity::Person, 0.80),
            at(text, "183774521", Entity::OldIdCard, 0.25),
        ];
        apply(text, &mut fs, flat);
        assert_eq!(fs[1].score, 0.25);
        assert!(fs[1].explanation.is_empty());
    }

    /// Neo phải tự qua vạch: một `PERSON` 0.30 là phỏng đoán, không phải bằng chứng.
    #[test]
    fn an_anchor_below_the_threshold_is_not_evidence() {
        let text = "HỒ SƠ SỐ 183774521";
        let mut fs = vec![
            at(text, "HỒ SƠ SỐ", Entity::Person, 0.30),
            at(text, "183774521", Entity::OldIdCard, 0.25),
        ];
        apply(text, &mut fs, flat);
        assert_eq!(fs[1].score, 0.25);
    }

    /// Mười chữ số trần trụi nằm ngoài lượt này, có chủ ý: đo thấy nâng chúng chỉ
    /// đổi một bỏ sót lấy một nhãn sai. Xem mục 46 của `docs/verification.md`.
    #[test]
    fn shapes_that_several_labels_claim_are_left_alone() {
        let text = "Nguyễn Hoàng Nghĩa 8123456789";
        let mut fs = vec![
            at(text, "Nguyễn Hoàng Nghĩa", Entity::Person, 0.80),
            at(text, "8123456789", Entity::PersonalTaxId, 0.30),
        ];
        apply(text, &mut fs, flat);
        assert_eq!(fs[1].score, 0.30);
    }

    /// Một neo chồng lên chính ứng viên là cùng một dãy đọc hai kiểu, không phải
    /// hai bằng chứng.
    #[test]
    fn an_anchor_inside_the_candidate_is_not_independent() {
        let text = "0905112233";
        let mut fs = vec![
            at(text, "0905112233", Entity::Phone, 0.75),
            at(text, "090511223", Entity::OldIdCard, 0.25),
        ];
        apply(text, &mut fs, flat);
        assert_eq!(fs[1].score, 0.25);
    }

    #[test]
    fn a_candidate_already_over_the_bar_is_untouched() {
        let text = "Bùi Quang Thản CMND 183774521";
        let mut fs = vec![
            at(text, "Bùi Quang Thản", Entity::Person, 0.80),
            at(text, "183774521", Entity::OldIdCard, 0.80),
        ];
        apply(text, &mut fs, flat);
        assert_eq!(fs[1].score, 0.80);
        assert!(fs[1].explanation.is_empty());
    }
}
