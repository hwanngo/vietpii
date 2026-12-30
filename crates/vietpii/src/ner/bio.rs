//! Giải mã nhãn BIO thành span.
//!
//! Đây là phần dễ sai nhất của đường NER, và cũng là phần duy nhất kiểm tra được
//! mà **không cần mô hình**: nó chỉ nhận vào (nhãn, điểm, khoảng byte của token)
//! và trả ra span. Mọi lỗi lệch một token, lỗi `I-` mồ côi, lỗi nối hai thực thể
//! liền nhau thành một — đều nằm ở đây.
//!
//! Quy ước: nhãn dạng `B-PERSON`, `I-PERSON`, `O`. Một `I-X` không có `B-X` ngay
//! trước được **mở thành thực thể mới** chứ không bị bỏ: mô hình đã nói ở đây có
//! PII, và theo kế hoạch thì bỏ sót nguy hiểm hơn che nhầm.

use crate::entity::Entity;
use std::str::FromStr;

/// Một token đã được mô hình gán nhãn.
#[derive(Debug, Clone, Copy)]
pub struct LabeledToken {
    /// Byte bắt đầu của token trong văn bản gốc.
    pub start: usize,
    /// Byte kết thúc (exclusive).
    pub end: usize,
    /// Chỉ số nhãn do mô hình chọn.
    pub label: usize,
    /// Điểm của nhãn đó, trong `[0, 1]`.
    pub score: f32,
}

/// Một span đã giải mã.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// Thực thể.
    pub entity: Entity,
    /// Byte bắt đầu.
    pub start: usize,
    /// Byte kết thúc (exclusive).
    pub end: usize,
    /// Điểm nhỏ nhất trong các token của span — thận trọng hơn điểm trung bình.
    pub score: f32,
}

/// Một nhãn BIO đã phân tích.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tag {
    Outside,
    Begin(Entity),
    Inside(Entity),
}

/// Phân tích một nhãn dạng `B-PERSON`.
///
/// Nhãn lạ hoặc thực thể không biết thì coi như `O`: một mô hình huấn luyện với
/// bộ nhãn khác không được làm engine panic.
fn parse_tag(label: &str) -> Tag {
    let label = label.trim();
    if label.is_empty() || label == "O" || label == "o" {
        return Tag::Outside;
    }
    // Nhãn không có tiền tố BIO: coi như mở thực thể mới. Hỏi trước, vì tên thực thể cũng có
    // gạch dưới (`NATIONAL_ID`).
    if let Ok(entity) = Entity::from_str(label) {
        return Tag::Begin(entity);
    }
    let Some((prefix, rest)) = label.split_once(['-', '_']) else {
        return Tag::Outside;
    };
    let Ok(entity) = Entity::from_str(rest) else {
        return Tag::Outside;
    };
    match prefix {
        // `S`, `U`: thực thể gồm đúng một token.
        "B" | "b" | "S" | "s" | "U" | "u" => Tag::Begin(entity),
        "I" | "i" | "E" | "e" | "L" | "l" => Tag::Inside(entity),
        _ => Tag::Outside,
    }
}

/// Giải mã chuỗi token đã gán nhãn thành span.
///
/// `labels` là bộ nhãn của mô hình, tra theo [`LabeledToken::label`].
/// `max_gap`: số byte tối đa giữa hai token mà vẫn nối liền span (khoảng trắng,
/// dấu câu). Token cách xa hơn thì cắt span, dù nhãn vẫn là `I-`.
pub fn decode(tokens: &[LabeledToken], labels: &[String], max_gap: usize) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut open: Option<Span> = None;

    for t in tokens {
        let tag = labels.get(t.label).map_or(Tag::Outside, |l| parse_tag(l));

        match tag {
            Tag::Outside => {
                if let Some(s) = open.take() {
                    out.push(s);
                }
            }
            Tag::Begin(entity) => {
                if let Some(s) = open.take() {
                    out.push(s);
                }
                open = Some(Span {
                    entity,
                    start: t.start,
                    end: t.end,
                    score: t.score,
                });
            }
            Tag::Inside(entity) => match open.as_mut() {
                // Nối tiếp span đang mở, nếu cùng thực thể và đủ gần.
                Some(s) if s.entity == entity && t.start.saturating_sub(s.end) <= max_gap => {
                    s.end = t.end;
                    s.score = s.score.min(t.score);
                }
                // `I-` mồ côi, hoặc đổi thực thể, hoặc cách quá xa: mở span mới.
                _ => {
                    if let Some(s) = open.take() {
                        out.push(s);
                    }
                    open = Some(Span {
                        entity,
                        start: t.start,
                        end: t.end,
                        score: t.score,
                    });
                }
            },
        }
    }
    if let Some(s) = open {
        out.push(s);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels() -> Vec<String> {
        [
            "O",
            "B-PERSON",
            "I-PERSON",
            "B-ADDRESS",
            "I-ADDRESS",
            "B-KHONG_BIET",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    fn toks(spec: &[(usize, usize, usize, f32)]) -> Vec<LabeledToken> {
        spec.iter()
            .map(|&(start, end, label, score)| LabeledToken {
                start,
                end,
                label,
                score,
            })
            .collect()
    }

    #[test]
    fn parses_tags() {
        assert_eq!(parse_tag("O"), Tag::Outside);
        assert_eq!(parse_tag(""), Tag::Outside);
        assert_eq!(parse_tag("B-PERSON"), Tag::Begin(Entity::Person));
        assert_eq!(parse_tag("I-PERSON"), Tag::Inside(Entity::Person));
        assert_eq!(parse_tag("B_ADDRESS"), Tag::Begin(Entity::Address));
        // Nhãn không có tiền tố: coi như mở thực thể.
        assert_eq!(parse_tag("PERSON"), Tag::Begin(Entity::Person));
        // Thực thể lạ: coi như O, không panic.
        assert_eq!(parse_tag("B-KHONG_BIET"), Tag::Outside);
    }

    #[test]
    fn joins_one_entity() {
        let t = toks(&[(0, 6, 1, 0.98), (7, 10, 2, 0.95), (11, 13, 2, 0.91)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].start..got[0].end, 0..13);
        assert_eq!(got[0].entity, Entity::Person);
        // Điểm là min, không phải trung bình.
        assert!((got[0].score - 0.91).abs() < 1e-6);
    }

    #[test]
    fn labels_without_a_prefix_or_for_one_token_open_an_entity() {
        for (label, entity) in [
            ("NATIONAL_ID", Entity::NationalId),
            ("PERSON", Entity::Person),
            ("S-PERSON", Entity::Person),
            ("U-DATE_OF_BIRTH", Entity::DateOfBirth),
            ("B-NATIONAL_ID", Entity::NationalId),
        ] {
            assert_eq!(parse_tag(label), Tag::Begin(entity), "{label}");
        }
        assert_eq!(parse_tag("MISC"), Tag::Outside);
    }

    #[test]
    fn two_adjacent_people_stay_apart() {
        // B I B I: hai người cạnh nhau, không được nối thành một.
        let t = toks(&[
            (0, 6, 1, 0.9),
            (7, 10, 2, 0.9),
            (11, 15, 1, 0.9),
            (16, 19, 2, 0.9),
        ]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].start..got[0].end, 0..10);
        assert_eq!(got[1].start..got[1].end, 11..19);
    }

    #[test]
    fn orphan_inside_opens_an_entity() {
        // Mô hình nói có PII mà thiếu B-: vẫn phải báo, vì bỏ sót nguy hiểm hơn.
        let t = toks(&[(0, 3, 0, 1.0), (4, 10, 2, 0.8)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0].start..got[0].end, 4..10);
    }

    #[test]
    fn outside_closes_the_span() {
        let t = toks(&[(0, 6, 1, 0.9), (7, 10, 0, 1.0), (11, 17, 2, 0.9)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].start..got[0].end, 0..6);
        assert_eq!(got[1].start..got[1].end, 11..17);
    }

    #[test]
    fn changing_entity_mid_span_starts_a_new_one() {
        let t = toks(&[(0, 6, 1, 0.9), (7, 12, 4, 0.9)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].entity, Entity::Person);
        assert_eq!(got[1].entity, Entity::Address);
    }

    #[test]
    fn a_large_gap_cuts_the_span() {
        // Hai token cùng nhãn nhưng cách nhau 40 byte: không phải một thực thể.
        let t = toks(&[(0, 6, 1, 0.9), (46, 52, 2, 0.9)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 2, "{got:?}");
    }

    #[test]
    fn unknown_label_index_is_outside() {
        let t = toks(&[(0, 6, 99, 0.9)]);
        assert!(decode(&t, &labels(), 4).is_empty());
    }

    #[test]
    fn empty_input() {
        assert!(decode(&[], &labels(), 4).is_empty());
    }

    #[test]
    fn span_at_the_very_end_is_emitted() {
        let t = toks(&[(0, 3, 0, 1.0), (4, 10, 1, 0.9)]);
        let got = decode(&t, &labels(), 4);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].start..got[0].end, 4..10);
    }
}
