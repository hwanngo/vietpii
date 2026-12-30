//! Kết quả nhận diện.

use crate::entity::Entity;
use std::collections::BTreeMap;
use std::ops::Range;

/// Một thực thể PII tìm được trong văn bản.
///
/// `start`/`end` là byte offset trên văn bản **gốc** truyền vào, luôn nằm trên
/// biên ký tự UTF-8, nên `&text[f.start..f.end]` luôn hợp lệ.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Finding {
    /// Loại thực thể.
    pub entity: Entity,
    /// Byte bắt đầu trong văn bản gốc.
    pub start: usize,
    /// Byte kết thúc (exclusive) trong văn bản gốc.
    pub end: usize,
    /// Độ tin cậy trong [0.0, 1.0].
    pub score: f32,
    /// Đoạn văn bản gốc đã khớp.
    pub text: String,
    /// Dạng chuẩn hóa của giá trị, nếu có (ví dụ số điện thoại về E.164).
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub normalized: Option<String>,
    /// Recognizer nào tìm ra.
    pub recognizer: &'static str,
    /// Vì sao điểm như vậy: kết quả kiểm tra, từ khóa ngữ cảnh đã thấy.
    ///
    /// Dùng khi gỡ lỗi và khi phải giải trình với bộ phận pháp chế.
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Vec::is_empty", default)
    )]
    pub explanation: Vec<String>,
}

impl Finding {
    pub(crate) fn new(
        entity: Entity,
        span: Range<usize>,
        score: f32,
        text: &str,
        recognizer: &'static str,
    ) -> Self {
        Self {
            entity,
            start: span.start,
            end: span.end,
            score: score.clamp(0.0, 1.0),
            text: text.to_string(),
            normalized: None,
            recognizer,
            explanation: Vec::new(),
        }
    }

    pub(crate) fn with_normalized(mut self, v: impl Into<String>) -> Self {
        self.normalized = Some(v.into());
        self
    }

    pub(crate) fn note(mut self, msg: impl Into<String>) -> Self {
        self.explanation.push(msg.into());
        self
    }

    pub(crate) fn add_score(mut self, delta: f32) -> Self {
        self.score = (self.score + delta).clamp(0.0, 1.0);
        self
    }

    /// The span on the original text.
    ///
    /// Span trên văn bản gốc.
    #[inline]
    pub fn span(&self) -> Range<usize> {
        self.start..self.end
    }

    /// Số byte.
    #[inline]
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Span rỗng.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Phần của kết quả này nằm trong `span`, bỏ dấu câu ở rìa. `None` khi chẳng còn gì đáng che.
    fn within(&self, span: Range<usize>) -> Option<Finding> {
        const LEAST: usize = 2;
        let start = self.start.max(span.start);
        let part = self
            .text
            .get(start - self.start..self.end.min(span.end).checked_sub(self.start)?)?;
        let edge = |c: char| !c.is_alphanumeric();
        let left = part.trim_start_matches(edge);
        let start = start + part.len() - left.len();
        let text = left.trim_end_matches(|c: char| edge(c) && !crate::normalize::is_mark(c));
        // Một chữ lẻ của cái tên (`MAC`, `cong`) không nói được đó là ai.
        let enough = text.chars().filter(|c| c.is_alphanumeric()).count() >= LEAST
            && (self.entity != Entity::Person || text.contains(char::is_whitespace));
        enough.then(|| Finding {
            start,
            end: start + text.len(),
            text: text.to_string(),
            normalized: None,
            ..self.clone()
        })
    }

    /// Whether two findings overlap.
    ///
    /// Hai kết quả có chồng lấn nhau không.
    #[inline]
    pub fn overlaps(&self, other: &Finding) -> bool {
        self.start < other.end && other.start < self.end
    }

    /// Giá trị dùng để cấp bí danh.
    ///
    /// Khác [`Self::identity_key`] ở tên người và địa chỉ có dấu: `Hùng` và `Hưng` là
    /// hai người, gộp lại thì khôi phục trả tên người này vào chỗ người kia.
    pub(crate) fn alias_key(&self) -> String {
        if matches!(self.entity, Entity::Person | Entity::Address) {
            let key = crate::normalize::accented_key(&self.text);
            if !key.is_ascii() {
                return key;
            }
        }
        self.identity_key()
    }

    /// Giá trị dùng để gộp các lần xuất hiện của cùng một người/số.
    ///
    /// Dựa trên dạng chuẩn hóa nếu có, nếu không thì bỏ dấu và bỏ ký tự phân
    /// cách, nên "0912 345 678" và "0912.345.678" gộp thành một bí danh.
    pub fn identity_key(&self) -> String {
        match &self.normalized {
            Some(v) => v.clone(),
            None => crate::normalize::fold(&self.text)
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect(),
        }
    }
}

impl Finding {}

/// Giải quyết chồng lấn.
///
/// Hai bước, theo thứ tự:
///
/// 1. **Bao trùm thì giữ cái rộng hơn**, bất kể điểm. Một kết quả nằm trọn trong
///    một kết quả khác là thừa đối với việc che: span rộng đã phủ nó. Nếu làm
///    ngược lại — giữ cái điểm cao hơn — thì một PERSON ("Nguyễn Huệ") nằm trong
///    một ADDRESS ("25 Nguyễn Huệ, Quận 1") sẽ loại cả địa chỉ, và phần còn lại
///    của địa chỉ bị lộ. Đổi lại, nhãn có thể rộng hơn thực tế; theo kế hoạch,
///    bỏ sót nguy hiểm hơn che nhầm nên đây là chiều đánh đổi đúng.
/// 2. **Chồng lấn một phần thì giữ điểm cao hơn**, rồi span dài hơn. Bên thua vẫn che phần
///    không ai phủ: bỏ hẳn nó thì `SĐT 0912 345 678 đường Lê Lợi, quận 1` lộ cả địa chỉ.
///
/// Cả hai bước đều là `O(n log n)`. Cách làm hiển nhiên — so từng cặp — là
/// `O(n²)`, và với một file 2 MB thì có hàng chục nghìn kết quả: đo được 5,9
/// giây cho 2 MB trước khi sửa, so với 0,04 giây sau khi sửa.
///
/// Trả về danh sách đã sắp theo `start`.
pub(crate) fn resolve_overlaps(findings: Vec<Finding>) -> Vec<Finding> {
    if findings.len() <= 1 {
        return findings;
    }
    let (survivors, swallowed) = drop_contained(findings);
    let (mut kept, lost) = keep_best_of_overlaps(survivors);
    if lost.is_empty() {
        return kept;
    }
    // Kết quả bị bên thua nuốt ở bước 1 cũng được xét lại: container của nó không còn.
    let inside_a_loser = |f: &Finding| {
        let next = lost.partition_point(|l| l.end < f.end);
        lost.get(next).is_some_and(|l| l.start <= f.start)
    };
    let left_over: Vec<Finding> = lost
        .iter()
        .chain(swallowed.iter().filter(|f| inside_a_loser(f)))
        .filter_map(|f| {
            let next = kept.partition_point(|k| k.end <= f.start);
            let from = kept
                .get(next)
                .filter(|k| k.start <= f.start)
                .map_or(f.start, |k| k.end);
            let to = kept[next..]
                .iter()
                .find(|k| k.start >= from)
                .map_or(f.end, |k| k.start.min(f.end));
            (from < to).then(|| f.within(from..to)).flatten()
        })
        .collect();
    // Phần còn lại không chạm vào cái nào đã giữ, nên chỉ phải xếp chúng với nhau.
    if !left_over.is_empty() {
        kept.extend(resolve_overlaps(left_over));
        kept.sort_by_key(|f| (f.start, f.end));
    }
    kept
}

/// Bước 1: bỏ mọi kết quả nằm trọn trong một kết quả khác.
///
/// Sắp theo `start` tăng rồi `end` giảm, sau đó quét một lượt và chỉ cần nhớ
/// "container tốt nhất đã gặp". Quan hệ bao trùm có tính bắc cầu nên một lượt
/// là đủ: a ⊃ b ⊃ c thì cũng có a ⊃ c.
///
/// Trả về những cái còn lại và những cái đã bỏ.
fn drop_contained(mut findings: Vec<Finding>) -> (Vec<Finding>, Vec<Finding>) {
    findings.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));

    let mut out: Vec<Finding> = Vec::with_capacity(findings.len());
    let mut dropped = Vec::new();
    // (end, start) của kết quả có `end` lớn nhất đã gặp.
    let mut best: Option<(usize, usize)> = None;

    for f in findings {
        let swallowed = match best {
            // Rộng hơn thật sự: hoặc phủ xa hơn, hoặc bắt đầu sớm hơn ở cùng điểm cuối.
            Some((end, start)) => end > f.end || (end == f.end && start < f.start),
            None => false,
        };
        // `Entity::Url` là **chú thích bao**, không phải một tuyên bố cạnh tranh:
        // nó khai "đoạn này là một URL", chứ không khai "đoạn này là của tôi".
        // Để nó làm container thì nó nuốt sạch PII nằm trong query string, rồi
        // chính nó lại bị `retain` loại ra ở `analyze` vì URL không nằm trong bộ
        // mặc định — nên `?sdt=0912345678&cccd=079123456789` ra **rỗng**, dù cả
        // hai giá trị đều được nhận đúng khi tắt URL đi. Query string là một
        // trong những đường rò PII phổ biến nhất, nên đây là mất mát thật.
        //
        // Bỏ nó khỏi vai trò container là đủ, không cần đụng gì thêm:
        // `keep_best_of_overlaps` xếp theo điểm giảm dần, nên PHONE 1,00 và
        // NATIONAL_ID 0,95 được nhận trước, còn URL 0,70 chồng lên cả hai nên tự
        // rụng. Đầu ra vẫn không chồng lấn, đúng hợp đồng của `analyze`.
        //
        // Một URL không chứa PII thì vẫn là kết quả duy nhất ở đó và vẫn ra.
        if f.entity != Entity::Url {
            match best {
                Some((end, _)) if f.end <= end => {}
                _ => best = Some((f.end, f.start)),
            }
        }
        if swallowed {
            dropped.push(f);
        } else {
            out.push(f);
        }
    }
    (out, dropped)
}

/// Bước 2: với các kết quả chồng lấn một phần, giữ điểm cao hơn.
///
/// Sau bước 1 không còn kết quả nào bao trùm kết quả nào, nên tập đã nhận luôn
/// rời nhau và chỉ hai kết quả kề nhau mới có thể chồng lấn một ứng viên mới.
/// Dùng `BTreeMap` theo `start` để tìm hai cái kề đó trong `O(log n)`.
///
/// Trả về bên thắng và bên thua. URL thua thì bỏ hẳn: nó chỉ là chú thích.
fn keep_best_of_overlaps(findings: Vec<Finding>) -> (Vec<Finding>, Vec<Finding>) {
    // `findings` đã sắp theo `start`. Hầu hết không chồng lên ai, nên chỉ từng nhóm chồng
    // nhau mới phải xếp hạng; hai nhóm rời nhau không ảnh hưởng gì tới nhau.
    let mut keep = vec![true; findings.len()];
    let mut from = 0;
    while from < findings.len() {
        let mut end = findings[from].end;
        let mut to = from + 1;
        while to < findings.len() && findings[to].start < end {
            end = end.max(findings[to].end);
            to += 1;
        }
        if to - from > 1 {
            pick_from_group(&findings[from..to], &mut keep[from..to]);
        }
        from = to;
    }
    let (mut kept, mut lost) = (Vec::with_capacity(findings.len()), Vec::new());
    for (f, keep) in findings.into_iter().zip(keep) {
        if keep {
            kept.push(f);
        } else if f.entity != Entity::Url {
            lost.push(f);
        }
    }
    (kept, lost)
}

/// Trong một nhóm chồng nhau, giữ cái điểm cao trước rồi loại những cái chồng lên nó.
fn pick_from_group(findings: &[Finding], keep: &mut [bool]) {
    keep.fill(false);
    let mut order: Vec<usize> = (0..findings.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&findings[a], &findings[b]);
        // `Entity::Url` xét SAU CÙNG, bất kể điểm. Bỏ nó khỏi vai trò container ở
        // `drop_contained` là chưa đủ: nó vẫn tranh chỗ ở đây theo điểm, và điểm
        // của nó cố định 0,70. Nên mọi PII chấm dưới 0,70 nằm trong URL vẫn biến
        // mất — `Person 0,67` thua `Url 0,70` đúng 0,03 điểm, rồi URL lại bị lọc
        // ra vì không thuộc bộ mặc định. PHONE 1,00, EMAIL 0,85, NATIONAL_ID 0,95
        // đều trên 0,70 nên lần vá trước trông như đã xong.
        //
        // URL là chú thích, không phải một tuyên bố: nó không bao giờ được quyền
        // lấy chỗ của một thực thể thật. Xếp sau thì mọi PII giành span trước, và
        // URL chỉ còn lại ở nơi không có gì chồng lên nó.
        let annotation = |f: &Finding| u8::from(f.entity == Entity::Url);
        annotation(a)
            .cmp(&annotation(b))
            .then_with(|| b.score.total_cmp(&a.score))
            .then_with(|| b.len().cmp(&a.len()))
            .then_with(|| a.start.cmp(&b.start))
            .then_with(|| a.entity.cmp(&b.entity))
    });

    let mut taken: BTreeMap<usize, usize> = BTreeMap::new();

    for i in order {
        let f = &findings[i];
        // Kết quả đã nhận có `start` lớn nhất mà không vượt `f.start`.
        if let Some((_, &end)) = taken.range(..=f.start).next_back() {
            if end > f.start {
                continue;
            }
        }
        // Kết quả đã nhận đầu tiên bắt đầu từ `f.start` trở đi.
        if let Some((&start, _)) = taken.range(f.start..).next() {
            if start < f.end {
                continue;
            }
        }
        taken.insert(f.start, f.end);
        keep[i] = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(entity: Entity, span: Range<usize>, score: f32) -> Finding {
        Finding::new(entity, span, score, "x", "test")
    }

    #[test]
    fn higher_score_wins_overlap() {
        let out = resolve_overlaps(vec![
            f(Entity::NationalId, 0..12, 0.5),
            f(Entity::PersonalTaxId, 0..12, 0.9),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].entity, Entity::PersonalTaxId);
    }

    #[test]
    fn longer_span_wins_on_tie() {
        let out = resolve_overlaps(vec![
            f(Entity::Person, 0..6, 0.8),
            f(Entity::Person, 0..16, 0.8),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].len(), 16);
    }

    #[test]
    fn container_wins_over_higher_scoring_inner() {
        // PERSON "Nguyễn Huệ" nằm trong ADDRESS "25 Nguyễn Huệ, Quận 1".
        // Giữ PERSON sẽ làm lộ phần còn lại của địa chỉ.
        let out = resolve_overlaps(vec![
            f(Entity::Person, 3..16, 0.90),
            f(Entity::Address, 0..24, 0.55),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].entity, Entity::Address);
    }

    #[test]
    fn identical_spans_fall_back_to_score() {
        let out = resolve_overlaps(vec![
            f(Entity::NationalId, 0..12, 0.60),
            f(Entity::PersonalTaxId, 0..12, 0.90),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].entity, Entity::PersonalTaxId);
    }

    #[test]
    fn containment_is_transitive() {
        let out = resolve_overlaps(vec![
            f(Entity::Person, 4..8, 0.99),
            f(Entity::Address, 2..12, 0.70),
            f(Entity::Address, 0..20, 0.50),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].span(), 0..20);
    }

    #[test]
    fn partial_overlap_still_decided_by_score() {
        let out = resolve_overlaps(vec![
            f(Entity::Person, 0..10, 0.60),
            f(Entity::Address, 5..20, 0.80),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].entity, Entity::Address);
    }

    #[test]
    fn non_overlapping_all_kept_and_sorted() {
        let out = resolve_overlaps(vec![
            f(Entity::Phone, 30..40, 0.6),
            f(Entity::Email, 0..10, 0.9),
            f(Entity::Person, 12..20, 0.7),
        ]);
        assert_eq!(out.len(), 3);
        assert!(out.windows(2).all(|w| w[0].start <= w[1].start));
    }

    #[test]
    fn adjacent_spans_do_not_overlap() {
        let out = resolve_overlaps(vec![
            f(Entity::Phone, 0..10, 0.6),
            f(Entity::Phone, 10..20, 0.6),
        ]);
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn identity_key_merges_separator_variants() {
        let mut a = Finding::new(Entity::Phone, 0..11, 0.9, "0912 345 678", "t");
        let mut b = Finding::new(Entity::Phone, 0..12, 0.9, "0912.345.678", "t");
        assert_eq!(a.identity_key(), b.identity_key());
        a.normalized = Some("+84912345678".into());
        b.normalized = Some("+84912345678".into());
        assert_eq!(a.identity_key(), b.identity_key());
    }
}
