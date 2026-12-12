//! Đo chất lượng nhận diện của `vietpii`.
//!
//! Hai cách khớp được báo **riêng**, vì chúng trả lời hai câu hỏi khác nhau:
//!
//! - **Khớp chính xác**: span trùng từng byte. Đây là con số để so sánh với
//!   Presidio và để chặn hồi quy trong CI.
//! - **Khớp một phần**: chỉ cần giao nhau. Đây là con số đúng cho mục đích che
//!   dữ liệu: bắt được "Nguyễn Văn" của "Nguyễn Văn An" thì vẫn còn lộ "An",
//!   nhưng bắt được "số 12 Lê Lợi, Quận 1" của một địa chỉ dài hơn thì phần lộ
//!   ra thường vô hại. Dùng cả hai để biết recall thấp là do bỏ sót hẳn hay do
//!   lệch biên.
//!
//! **Recall là chỉ số chính.** Bỏ sót PII nguy hiểm hơn che nhầm, nên ngưỡng và
//! cấu hình luôn được chọn theo recall trước, precision sau.
//!
//! Một giới hạn phải nói rõ: dữ liệu tự sinh dễ hơn dữ liệu thật. Mọi con số ở
//! đây là **chặn trên** của chất lượng thực tế.

pub mod external;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use vietpii::{Engine, Entity, Finding};
use vietpii_gen::{Sample, Span};

/// Đếm thô cho một thực thể.
#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Counts {
    /// Đúng: nhãn vàng có, engine bắt được.
    pub tp: usize,
    /// Thừa: engine báo nhưng nhãn vàng không có.
    pub fp: usize,
    /// Thiếu: nhãn vàng có, engine bỏ sót.
    pub fn_: usize,
}

impl Counts {
    /// Precision; không có dự đoán nào thì coi là 1.0.
    pub fn precision(&self) -> f64 {
        let d = self.tp + self.fp;
        if d == 0 {
            1.0
        } else {
            self.tp as f64 / d as f64
        }
    }

    /// Recall; không có nhãn vàng nào thì coi là 1.0.
    pub fn recall(&self) -> f64 {
        let d = self.tp + self.fn_;
        if d == 0 {
            1.0
        } else {
            self.tp as f64 / d as f64
        }
    }

    /// F1.
    pub fn f1(&self) -> f64 {
        let (p, r) = (self.precision(), self.recall());
        if p + r == 0.0 {
            0.0
        } else {
            2.0 * p * r / (p + r)
        }
    }

    /// Số nhãn vàng.
    pub fn support(&self) -> usize {
        self.tp + self.fn_
    }

    fn add(&mut self, o: Counts) {
        self.tp += o.tp;
        self.fp += o.fp;
        self.fn_ += o.fn_;
    }
}

/// Kết quả cho một thực thể, cả hai cách khớp.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityReport {
    /// Nhãn thực thể.
    pub entity: String,
    /// Khớp chính xác từng byte.
    pub strict: Counts,
    /// Khớp một phần (chỉ cần giao nhau).
    pub partial: Counts,
}

/// Báo cáo đầy đủ của một lần đánh giá.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    /// Seed của bộ sinh dữ liệu.
    pub seed: u64,
    /// Số mẫu.
    pub samples: usize,
    /// Tổng số byte đã quét.
    pub bytes: usize,
    /// Ngưỡng điểm đã dùng.
    pub threshold: f32,
    /// Có dùng model NER không.
    pub ner: bool,
    /// Thời gian phân tích, không tính thời gian sinh dữ liệu.
    pub analyze_ms: f64,
    /// Thông lượng MB/giây ở chế độ đang đo.
    pub mb_per_sec: f64,
    /// Theo từng thực thể, sắp theo nhãn.
    pub per_entity: Vec<EntityReport>,
    /// Gộp mọi thực thể (micro).
    pub micro_strict: Counts,
    /// Gộp mọi thực thể, khớp một phần.
    pub micro_partial: Counts,
    /// Trung bình F1 không trọng số qua các thực thể có nhãn vàng.
    pub macro_f1_strict: f64,
    /// Trung bình recall không trọng số.
    pub macro_recall_strict: f64,
}

impl Report {
    /// Bản sao dùng làm **báo cáo nền**, với hai trường đo thời gian bị xoá về 0.
    ///
    /// Cổng chất lượng chỉ đọc `per_entity` (xem [`recall_regressions`]), nên
    /// `analyze_ms` và `mb_per_sec` không hề tham gia vào việc so sánh — chúng
    /// chỉ đi nhờ trong cùng một struct. Nhưng thông lượng phụ thuộc vào máy
    /// đang đo: cùng một commit cho 68 MB/s trên máy phát triển và 36 MB/s trên
    /// runner của GitHub. Nếu để nguyên hai trường đó trong file nền thì nó khác
    /// đi sau **mỗi** lần chạy dù chất lượng không đổi một ly, và CI sẽ đẩy lên
    /// `main` một commit "cập nhật baseline" rỗng nghĩa mỗi lần.
    ///
    /// Số đo thông lượng thật nằm ở `docs/performance.md`, đo có chủ đích trên
    /// một máy xác định — chứ không phải nhặt từ runner dùng chung.
    pub fn as_baseline(&self) -> Report {
        Report {
            analyze_ms: 0.0,
            mb_per_sec: 0.0,
            ..self.clone()
        }
    }

    /// Recall chặt của một thực thể, nếu có trong báo cáo.
    pub fn recall_of(&self, entity: &str) -> Option<f64> {
        self.per_entity
            .iter()
            .find(|e| e.entity == entity)
            .map(|e| e.strict.recall())
    }

    /// Bảng markdown, dùng để comment vào pull request.
    pub fn markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "### Đánh giá vietpii — {} mẫu, seed {}, ngưỡng {:.2}{}\n\n",
            self.samples,
            self.seed,
            self.threshold,
            if self.ner {
                ", có NER"
            } else {
                ", chỉ dùng luật"
            }
        ));
        out.push_str(
            "| Thực thể | Nhãn vàng | P | R | F1 | P (một phần) | R (một phần) | F1 (một phần) |\n",
        );
        out.push_str("| --- | --: | --: | --: | --: | --: | --: | --: |\n");
        for e in &self.per_entity {
            out.push_str(&format!(
                "| `{}` | {} | {:.3} | **{:.3}** | {:.3} | {:.3} | {:.3} | {:.3} |\n",
                e.entity,
                e.strict.support(),
                e.strict.precision(),
                e.strict.recall(),
                e.strict.f1(),
                e.partial.precision(),
                e.partial.recall(),
                e.partial.f1(),
            ));
        }
        out.push_str(&format!(
            "| **micro** | {} | {:.3} | **{:.3}** | {:.3} | {:.3} | {:.3} | {:.3} |\n",
            self.micro_strict.support(),
            self.micro_strict.precision(),
            self.micro_strict.recall(),
            self.micro_strict.f1(),
            self.micro_partial.precision(),
            self.micro_partial.recall(),
            self.micro_partial.f1(),
        ));
        out.push_str(&format!(
            "\nmacro F1 {:.3} · macro recall {:.3} · {:.1} MB/s ({:.0} ms cho {:.2} MB)\n",
            self.macro_f1_strict,
            self.macro_recall_strict,
            self.mb_per_sec,
            self.analyze_ms,
            self.bytes as f64 / 1e6,
        ));
        out.push_str(
            "\n> Dữ liệu tự sinh dễ hơn dữ liệu thật: coi đây là chặn trên, không phải điểm thực tế.\n",
        );
        out
    }
}

/// Một thực thể bị bỏ sót hoặc báo thừa, để xem lại bằng mắt.
#[derive(Debug, Clone)]
pub struct Mistake {
    /// Loại lỗi.
    pub kind: MistakeKind,
    /// Thực thể.
    pub entity: Entity,
    /// Đoạn văn bản liên quan.
    pub text: String,
    /// Toàn bộ mẫu, để thấy ngữ cảnh.
    pub sample: String,
    /// Điểm, nếu là báo thừa.
    pub score: Option<f32>,
}

/// Bỏ sót hay báo thừa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MistakeKind {
    /// Nhãn vàng có, engine không báo.
    Missed,
    /// Engine báo, nhãn vàng không có.
    Spurious,
}

/// Khớp dự đoán với nhãn vàng cho một mẫu.
fn score_sample(
    gold: &[Span],
    pred: &[Finding],
    enabled: &[Entity],
    strict: &mut BTreeMap<Entity, Counts>,
    partial: &mut BTreeMap<Entity, Counts>,
    mistakes: &mut Vec<Mistake>,
    sample_text: &str,
) {
    let gold: Vec<&Span> = gold
        .iter()
        .filter(|g| enabled.contains(&g.entity))
        .collect();
    let pred: Vec<&Finding> = pred
        .iter()
        .filter(|p| enabled.contains(&p.entity))
        .collect();

    // --- khớp chính xác ---
    let mut pred_used = vec![false; pred.len()];
    let mut gold_hit = vec![false; gold.len()];
    for (gi, g) in gold.iter().enumerate() {
        if let Some(pi) = pred.iter().enumerate().position(|(pi, p)| {
            !pred_used[pi] && p.entity == g.entity && p.start == g.start && p.end == g.end
        }) {
            pred_used[pi] = true;
            gold_hit[gi] = true;
            strict.entry(g.entity).or_default().tp += 1;
        }
    }
    for (gi, g) in gold.iter().enumerate() {
        if !gold_hit[gi] {
            strict.entry(g.entity).or_default().fn_ += 1;
        }
    }
    for (pi, p) in pred.iter().enumerate() {
        if !pred_used[pi] {
            strict.entry(p.entity).or_default().fp += 1;
        }
    }

    // --- khớp một phần: bắt đầu lại, cho phép chỉ giao nhau ---
    let mut pred_used = vec![false; pred.len()];
    let mut gold_hit = vec![false; gold.len()];
    // Ưu tiên span trùng khít, rồi mới đến span giao nhau nhiều nhất.
    for (gi, g) in gold.iter().enumerate() {
        let best = pred
            .iter()
            .enumerate()
            .filter(|(pi, p)| {
                !pred_used[*pi] && p.entity == g.entity && p.start < g.end && g.start < p.end
            })
            .max_by_key(|(_, p)| p.end.min(g.end).saturating_sub(p.start.max(g.start)));
        if let Some((pi, _)) = best {
            pred_used[pi] = true;
            gold_hit[gi] = true;
            partial.entry(g.entity).or_default().tp += 1;
        }
    }
    for (gi, g) in gold.iter().enumerate() {
        if !gold_hit[gi] {
            partial.entry(g.entity).or_default().fn_ += 1;
            mistakes.push(Mistake {
                kind: MistakeKind::Missed,
                entity: g.entity,
                text: g.text.clone(),
                sample: sample_text.to_string(),
                score: None,
            });
        }
    }
    for (pi, p) in pred.iter().enumerate() {
        if !pred_used[pi] {
            partial.entry(p.entity).or_default().fp += 1;
            mistakes.push(Mistake {
                kind: MistakeKind::Spurious,
                entity: p.entity,
                text: p.text.clone(),
                sample: sample_text.to_string(),
                score: Some(p.score),
            });
        }
    }
}

/// Chạy đánh giá và trả về báo cáo cùng danh sách lỗi.
pub fn evaluate(
    engine: &Engine,
    samples: &[Sample],
    seed: u64,
    threshold: f32,
) -> (Report, Vec<Mistake>) {
    let enabled = engine.entities();
    let texts: Vec<&str> = samples.iter().map(|s| s.text.as_str()).collect();
    let bytes: usize = texts.iter().map(|t| t.len()).sum();

    let t0 = std::time::Instant::now();
    let preds = engine.analyze_batch(&texts);
    let analyze = t0.elapsed();

    let mut strict: BTreeMap<Entity, Counts> = BTreeMap::new();
    let mut partial: BTreeMap<Entity, Counts> = BTreeMap::new();
    let mut mistakes = Vec::new();

    for (s, p) in samples.iter().zip(&preds) {
        score_sample(
            &s.spans,
            p,
            &enabled,
            &mut strict,
            &mut partial,
            &mut mistakes,
            &s.text,
        );
    }

    let mut per_entity = Vec::new();
    let mut micro_strict = Counts::default();
    let mut micro_partial = Counts::default();
    let mut f1s = Vec::new();
    let mut recalls = Vec::new();

    let mut keys: Vec<Entity> = strict.keys().chain(partial.keys()).copied().collect();
    keys.sort_unstable();
    keys.dedup();

    for e in keys {
        let s = strict.get(&e).copied().unwrap_or_default();
        let p = partial.get(&e).copied().unwrap_or_default();
        micro_strict.add(s);
        micro_partial.add(p);
        if s.support() > 0 {
            f1s.push(s.f1());
            recalls.push(s.recall());
        }
        per_entity.push(EntityReport {
            entity: e.label().to_string(),
            strict: s,
            partial: p,
        });
    }

    let secs = analyze.as_secs_f64();
    let report = Report {
        seed,
        samples: samples.len(),
        bytes,
        threshold,
        ner: engine.has_ner(),
        analyze_ms: analyze.as_secs_f64() * 1000.0,
        mb_per_sec: if secs > 0.0 {
            bytes as f64 / 1e6 / secs
        } else {
            0.0
        },
        per_entity,
        micro_strict,
        micro_partial,
        macro_f1_strict: if f1s.is_empty() {
            0.0
        } else {
            f1s.iter().sum::<f64>() / f1s.len() as f64
        },
        macro_recall_strict: if recalls.is_empty() {
            0.0
        } else {
            recalls.iter().sum::<f64>() / recalls.len() as f64
        },
    };
    (report, mistakes)
}

/// So với báo cáo nền: trả về những thực thể có recall tụt quá `max_drop`.
///
/// Đây là cổng chặn hồi quy trong CI. Chỉ xét recall, không xét precision: theo
/// kế hoạch, precision giảm là chuyện có thể đánh đổi, recall giảm thì không.
pub fn recall_regressions(base: &Report, now: &Report, max_drop: f64) -> Vec<(String, f64, f64)> {
    let mut out = Vec::new();
    for e in &base.per_entity {
        if e.strict.support() == 0 {
            continue;
        }
        let before = e.strict.recall();
        let after = now.recall_of(&e.entity).unwrap_or(0.0);
        if before - after > max_drop {
            out.push((e.entity.clone(), before, after));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietpii_gen::Generator;

    fn span(entity: Entity, start: usize, end: usize, text: &str) -> Span {
        Span {
            entity,
            start,
            end,
            text: text.to_string(),
        }
    }

    /// Hai trường thời gian phải bị xoá, và mọi thứ cổng chất lượng đọc phải
    /// còn nguyên. Nếu test này đỏ vì ai đó thêm một trường đo thời gian mới,
    /// thì việc cần làm là xoá nó trong `as_baseline` chứ không phải sửa test:
    /// mỗi trường phụ thuộc máy đo còn sót lại là một commit rác trên `main`
    /// sau mỗi lần đẩy.
    #[test]
    fn baseline_drops_timing_but_keeps_scores() {
        let engine = Engine::rules_only();
        let samples = Generator::new(7).samples(200);
        let (r, _) = evaluate(&engine, &samples, 1, 0.4);
        assert!(
            r.mb_per_sec > 0.0,
            "phép đo phải có thật thì xoá mới có nghĩa"
        );

        let b = r.as_baseline();
        assert_eq!((b.analyze_ms, b.mb_per_sec), (0.0, 0.0));
        assert_eq!(recall_regressions(&b, &r, 0.0), vec![]);
        assert_eq!(b.per_entity.len(), r.per_entity.len());
        assert_eq!(b.micro_strict.tp, r.micro_strict.tp);
        assert_eq!(b.macro_recall_strict, r.macro_recall_strict);
        assert_eq!(b.bytes, r.bytes);
    }

    #[test]
    fn counts_math() {
        let c = Counts {
            tp: 8,
            fp: 2,
            fn_: 2,
        };
        assert!((c.precision() - 0.8).abs() < 1e-9);
        assert!((c.recall() - 0.8).abs() < 1e-9);
        assert!((c.f1() - 0.8).abs() < 1e-9);
        assert_eq!(c.support(), 10);
        let empty = Counts::default();
        assert_eq!(empty.precision(), 1.0);
        assert_eq!(empty.recall(), 1.0);
    }

    #[test]
    fn exact_match_counts_as_strict_and_partial() {
        let engine = Engine::rules_only();
        let gold = vec![span(Entity::Phone, 4, 14, "0912345678")];
        let samples = vec![Sample {
            id: 0,
            scenario: "t",
            text: "SĐT 0912345678".to_string(),
            spans: gold,
        }];
        // "SĐT " là 5 byte (Đ hai byte), nên nhãn vàng ở trên lệch một byte:
        // kiểm tra lại bằng span tính đúng.
        let text = "SĐT 0912345678";
        let start = text.find("0912345678").unwrap();
        let samples = vec![Sample {
            spans: vec![span(Entity::Phone, start, start + 10, "0912345678")],
            ..samples.into_iter().next().unwrap()
        }];
        let (r, mistakes) = evaluate(&engine, &samples, 1, 0.4);
        assert_eq!(r.recall_of("PHONE"), Some(1.0));
        assert!(mistakes.is_empty(), "{mistakes:?}");
    }

    #[test]
    fn boundary_slip_is_partial_but_not_strict() {
        let engine = Engine::rules_only();
        let text = "Anh Nguyễn Văn An gọi";
        // Nhãn vàng cố tình rộng hơn một ký tự so với cái engine bắt được.
        let start = text.find("Nguyễn").unwrap();
        let samples = vec![Sample {
            id: 0,
            scenario: "t",
            text: text.to_string(),
            spans: vec![span(
                Entity::Person,
                start,
                text.find(" gọi").unwrap() + 1,
                "Nguyễn Văn An ",
            )],
        }];
        let (r, _) = evaluate(&engine, &samples, 1, 0.4);
        assert_eq!(
            r.recall_of("PERSON"),
            Some(0.0),
            "span lệch thì không tính khớp chặt"
        );
        let p = r.per_entity.iter().find(|e| e.entity == "PERSON").unwrap();
        assert_eq!(p.partial.recall(), 1.0, "nhưng vẫn tính khớp một phần");
    }

    #[test]
    fn spurious_prediction_is_a_false_positive() {
        let engine = Engine::rules_only();
        let samples = vec![Sample {
            id: 0,
            scenario: "t",
            text: "Liên hệ 0912345678".to_string(),
            spans: vec![],
        }];
        let (r, mistakes) = evaluate(&engine, &samples, 1, 0.4);
        let p = r.per_entity.iter().find(|e| e.entity == "PHONE").unwrap();
        assert_eq!(p.strict.fp, 1);
        assert_eq!(p.strict.support(), 0);
        assert_eq!(mistakes.len(), 1);
        assert_eq!(mistakes[0].kind, MistakeKind::Spurious);
    }

    #[test]
    fn regression_gate_fires_on_recall_drop() {
        let engine = Engine::rules_only();
        let samples = Generator::new(1).samples(50);
        let (base, _) = evaluate(&engine, &samples, 1, 0.4);
        let mut worse = base.clone();
        for e in &mut worse.per_entity {
            e.strict.tp = 0;
            e.strict.fn_ = e.strict.fn_.max(1);
        }
        let regs = recall_regressions(&base, &worse, 0.01);
        assert!(!regs.is_empty(), "phải phát hiện tụt recall");
        assert!(recall_regressions(&base, &base, 0.01).is_empty());
    }

    #[test]
    fn report_renders_a_table() {
        let engine = Engine::rules_only();
        let samples = Generator::new(3).samples(200);
        let (r, _) = evaluate(&engine, &samples, 3, 0.4);
        let md = r.markdown();
        assert!(md.contains("| `PHONE` |"));
        assert!(md.contains("micro"));
        assert!(r.bytes > 0 && r.samples == 200);
    }
}
