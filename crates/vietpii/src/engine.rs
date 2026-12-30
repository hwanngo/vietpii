//! Engine: nơi lắp các recognizer lại và chạy.

use crate::context::Context;
use crate::entity::Entity;
use crate::error::{Error, Result};
use crate::finding::{Finding, resolve_overlaps};
use crate::normalize::{Normalized, accented_key, fold};
use crate::operators::{Mapping, Operator, Redaction, Replacer};
use crate::recognizers::{self, Doc, Recognizer};
use crate::validate::inspect_phone;
use std::collections::{HashMap, HashSet};

/// Che mọi lần lặp lại của một số đã nhận ra.
///
/// `TK 1023456712 … CT tu 1023456712`: lần sau không có nhãn nên trước đây lọt lưới,
/// mà một số còn sót thì việc che các lần kia vô nghĩa. Chỉ xét dãy từ 9 chữ số, đủ dài
/// để trùng nhau không phải tình cờ.
fn repeat_known_numbers(runs: &[recognizers::DigitRun<'_>], found: &mut Vec<Finding>) {
    const MIN_DIGITS: usize = 9;
    let mut missed = Vec::new();
    let mut covered = Vec::new();
    let mut i = 0;
    for r in runs.iter().filter(|r| r.digits.len() >= MIN_DIGITS) {
        while found.get(i).is_some_and(|f| f.end <= r.start) {
            i += 1;
        }
        match found.get(i) {
            Some(f) if f.start == r.start && f.end == r.end => covered.push((r, i)),
            Some(f) if f.start < r.end => {}
            _ => missed.push(r),
        }
    }
    if missed.is_empty() || covered.is_empty() {
        return;
    }
    let mut known: HashMap<&str, Option<usize>> =
        missed.iter().map(|r| (r.digits.as_str(), None)).collect();
    for (r, i) in covered {
        if let Some(at) = known.get_mut(r.digits.as_str()) {
            *at = Some(i);
        }
    }
    let before = found.len();
    for r in missed {
        if let Some(Some(i)) = known.get(r.digits.as_str()) {
            let (entity, score) = (found[*i].entity, found[*i].score);
            found.push(
                Finding::new(entity, r.start..r.end, score, r.raw, "repeated-number")
                    .note("trùng khớp một số đã nhận ra ở chỗ khác trong văn bản"),
            );
        }
    }
    if found.len() > before {
        found.sort_by_key(|f| (f.start, f.end));
    }
}

/// Những giá trị không bao giờ che.
#[derive(Default)]
struct AllowList {
    /// Dạng bỏ dấu, bỏ ký tự phân cách; và dạng chuẩn hóa.
    folded: HashSet<String>,
    /// Dạng bỏ dấu của riêng những giá trị khai không dấu.
    unaccented: HashSet<String>,
    /// Dạng còn dấu của những giá trị khai có dấu.
    accented: HashSet<String>,
}

impl AllowList {
    fn squash(value: &str) -> String {
        fold(value)
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }

    fn insert(&mut self, value: &str) {
        let squashed = Self::squash(value);
        let accented = accented_key(value);
        if accented.is_ascii() {
            self.unaccented.insert(squashed.clone());
        } else {
            self.accented.insert(accented);
        }
        // `0912 345 678` cũng là `+84 912 345 678`.
        if squashed.bytes().all(|b| b.is_ascii_digit())
            && let Some(phone) = inspect_phone(&squashed, value.trim_start().starts_with('+'))
        {
            self.folded.insert(phone.e164);
        }
        self.folded.insert(squashed);
        self.folded.insert(value.to_string());
    }

    fn contains(&self, f: &Finding) -> bool {
        let squashed = Self::squash(&f.text);
        let accented = accented_key(&f.text);
        if !accented.is_ascii() {
            // Chỉ khác dấu là khác người.
            return self.accented.contains(&accented) || self.unaccented.contains(&squashed);
        }
        self.folded.contains(&squashed)
            || f.normalized
                .as_ref()
                .is_some_and(|n| self.folded.contains(n))
    }

    /// Bỏ những kết quả được phép, cùng mọi thứ nằm trọn trong chúng: cho phép một địa chỉ
    /// rồi che tên đường của nó thành tên người thì vẫn là che.
    fn drop_allowed(&self, found: &mut Vec<Finding>) {
        if self.folded.is_empty() {
            return;
        }
        let mut allowed: Vec<(usize, usize)> = found
            .iter()
            .filter(|f| self.contains(f))
            .map(|f| (f.start, f.end))
            .collect();
        if allowed.is_empty() {
            return;
        }
        allowed.sort_unstable();
        // Điểm cuối xa nhất của những đoạn mở đầu từ đó trở về trước.
        let mut reach = 0;
        for a in &mut allowed {
            reach = reach.max(a.1);
            a.1 = reach;
        }
        found.retain(|f| {
            let before = allowed.partition_point(|a| a.0 <= f.start);
            before == 0 || allowed[before - 1].1 < f.end
        });
    }
}

/// Ngưỡng điểm mặc định.
///
/// Chọn theo nguyên tắc của kế hoạch: bỏ sót PII nguy hiểm hơn che nhầm, nên
/// ngưỡng đặt thấp. Với dữ liệu nhiều số (hóa đơn, log) hãy nâng lên 0.5–0.6.
pub const DEFAULT_THRESHOLD: f32 = 0.40;

/// Nguồn nhận diện tên người và địa chỉ bằng model.
///
/// Core không phụ thuộc vào runtime nào: bật feature `ner` để dùng ONNX Runtime
/// qua `crate::ner::OnnxNer` (chỉ có với feature `ner`, nên để nguyên văn chứ
/// không liên kết: rustdoc chạy không feature sẽ không giải được), hoặc tự cài
/// trait này để gọi sang dịch vụ khác.
pub trait NerEngine: Send + Sync {
    /// Trả về các thực thể tìm được, span tính theo byte trên `text` gốc.
    fn predict(&self, text: &str) -> Vec<(Entity, usize, usize, f32)>;

    /// Tên để ghi vào [`Finding::recognizer`].
    fn name(&self) -> &'static str {
        "ner"
    }
}

/// Detects and redacts personal data in Vietnamese text.
///
/// Bộ phát hiện và che PII.
pub struct Engine {
    entities: HashSet<Entity>,
    recognizers: Vec<Box<dyn Recognizer>>,
    threshold: f32,
    entity_threshold: HashMap<Entity, f32>,
    allow: AllowList,
    default_operator: Operator,
    entity_operator: HashMap<Entity, Operator>,
    ner: Option<Box<dyn NerEngine>>,
    decode_percent: bool,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut entities: Vec<&str> = self.entities.iter().map(|e| e.label()).collect();
        entities.sort_unstable();
        f.debug_struct("Engine")
            .field("entities", &entities)
            .field("threshold", &self.threshold)
            .field("ner", &self.ner.as_ref().map(|n| n.name()))
            .finish()
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::rules_only()
    }
}

impl Engine {
    /// A rules-only engine with the default entity set: no model, no I/O.
    ///
    /// Engine chỉ dùng luật, bật bộ thực thể mặc định. Không cần model, không cần I/O.
    pub fn rules_only() -> Self {
        Self::builder()
            .build()
            .expect("cấu hình mặc định luôn hợp lệ")
    }

    /// Starts building a configured engine.
    ///
    /// Bắt đầu cấu hình.
    pub fn builder() -> EngineBuilder {
        EngineBuilder::default()
    }

    /// The entity kinds this engine has enabled.
    ///
    /// Những thực thể đang bật.
    pub fn entities(&self) -> Vec<Entity> {
        let mut v: Vec<Entity> = self.entities.iter().copied().collect();
        v.sort_unstable();
        v
    }

    /// Tên các recognizer đang chạy, theo thứ tự.
    ///
    /// Hữu ích khi gỡ lỗi: [`Finding::recognizer`] trả về một trong các tên này.
    pub fn recognizer_names(&self) -> Vec<&'static str> {
        let mut v: Vec<&'static str> = self
            .recognizers
            .iter()
            .filter(|r| r.entities().iter().any(|e| self.entities.contains(e)))
            .map(|r| r.name())
            .collect();
        if let Some(n) = &self.ner {
            v.push(n.name());
        }
        v
    }

    /// Whether this engine runs the NER model.
    ///
    /// Có đang dùng model NER không.
    pub fn has_ner(&self) -> bool {
        self.ner.is_some()
    }

    fn threshold_for(&self, e: Entity) -> f32 {
        *self.entity_threshold.get(&e).unwrap_or(&self.threshold)
    }

    /// Tìm mọi thực thể PII trong `text`.
    ///
    /// Kết quả đã sắp theo vị trí và không chồng lấn nhau.
    pub fn analyze(&self, text: &str) -> Vec<Finding> {
        if text.is_empty() || self.entities.is_empty() {
            return Vec::new();
        }
        let Some(plain) = crate::disguise::Plain::of(text) else {
            return self.analyze_plain(text);
        };
        let mut found = self.analyze_plain(&plain.text);
        for f in &mut found {
            (f.start, f.end) = plain.to_original(f.start, f.end);
            f.text = text[f.start..f.end].to_string();
        }
        found
    }

    fn analyze_plain(&self, text: &str) -> Vec<Finding> {
        let (norm, spans) = Normalized::scan(text, self.decode_percent);
        let ctx = Context::scan(text, &norm);
        let runs = recognizers::digit_runs(text, &ctx);
        let words = recognizers::words(text, &norm, &spans);
        // Biên token là giàn giáo cho đúng dòng trên; thả ngay để nó không nằm
        // trong đỉnh bộ nhớ cạnh các `Vec<Finding>`. `Vec<Word>` mượn `text` và
        // `norm`, không mượn `spans`.
        drop(spans);
        let doc = Doc {
            text,
            norm: &norm,
            ctx: &ctx,
            runs: &runs,
            words: &words,
        };

        let mut raw = Vec::new();
        for r in &self.recognizers {
            if r.entities().iter().any(|e| self.entities.contains(e)) {
                r.recognize(&doc, &mut raw);
            }
        }
        if let Some(ner) = &self.ner {
            for (entity, start, end, score) in ner.predict(text) {
                if !self.entities.contains(&entity) || start >= end || end > text.len() {
                    continue;
                }
                if !text.is_char_boundary(start) || !text.is_char_boundary(end) {
                    continue;
                }
                raw.push(
                    Finding::new(entity, start..end, score, &text[start..end], ner.name())
                        .note("model NER"),
                );
            }
        }

        // Bằng chứng gián tiếp trước khi lọc: một ứng viên dưới vạch có người
        // đã xác nhận cùng dòng thì được nâng. Xem `cooccurrence`.
        crate::cooccurrence::apply(text, &mut raw, |e| self.threshold_for(e));

        // Lọc theo ngưỡng trước, nhưng CHƯA lọc theo entity đang bật: một thực
        // thể không bật vẫn là bằng chứng. "MST 0342027564" trông y hệt một số
        // di động; chỉ khi để COMPANY_TAX_ID cùng tham gia giải quyết chồng lấn
        // thì nhãn PHONE mới bị loại, dù COMPANY_TAX_ID không được báo ra.
        raw.retain(|f| f.score >= self.threshold_for(f.entity) && !f.is_empty());
        self.allow.drop_allowed(&mut raw);
        if !self.entities.contains(&Entity::Email) {
            // `0912345678@zalo.vn` khi chỉ cần số điện thoại: email không được báo ra thì
            // cũng không được nuốt con số.
            let mut phones: Vec<usize> = raw
                .iter()
                .filter(|f| f.entity == Entity::Phone)
                .map(|f| f.start)
                .collect();
            phones.sort_unstable();
            raw.retain(|f| {
                let next = phones.partition_point(|at| *at < f.start);
                f.entity != Entity::Email || phones.get(next).is_none_or(|at| *at >= f.end)
            });
        }
        let mut resolved = resolve_overlaps(raw);
        repeat_known_numbers(&runs, &mut resolved);
        if self.entities.contains(&Entity::Person) {
            let bar = self.threshold_for(Entity::Person);
            crate::siblings::add(text, &runs, &mut resolved, bar);
        }
        if self.entities.contains(&Entity::DateOfBirth) {
            let bar = self.threshold_for(Entity::DateOfBirth);
            crate::listed_births::add(text, &mut resolved, bar);
        }
        crate::named_codes::add(&doc, &runs, &mut resolved, |e| {
            self.entities.contains(&e).then(|| self.threshold_for(e))
        });
        crate::topics::add(&doc, &runs, &mut resolved, |e| {
            self.entities.contains(&e).then(|| self.threshold_for(e))
        });
        // Các bước thêm ở trên có thể lấn sang kết quả đứng cạnh.
        if resolved.windows(2).any(|p| p[0].overlaps(&p[1])) {
            resolved = resolve_overlaps(resolved);
        }
        self.allow.drop_allowed(&mut resolved);
        resolved.retain(|f| self.entities.contains(&f.entity));
        resolved
    }

    /// Phân tích nhiều văn bản.
    ///
    /// Với feature `parallel`, chạy song song trên mọi nhân qua rayon.
    pub fn analyze_batch(&self, texts: &[&str]) -> Vec<Vec<Finding>> {
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            texts.par_iter().map(|t| self.analyze(t)).collect()
        }
        #[cfg(not(feature = "parallel"))]
        {
            texts.iter().map(|t| self.analyze(t)).collect()
        }
    }

    /// Redacts `text` with `op`, returning the redacted text and its mapping.
    ///
    /// Che PII trong `text` bằng `op`, trả về văn bản đã che và bảng ánh xạ.
    pub fn redact(&self, text: &str, op: &Operator) -> Redaction {
        self.redact_findings(text, &self.analyze(text), op)
    }

    /// Che bằng operator đã cấu hình sẵn cho từng thực thể ([`EngineBuilder::operator`]).
    pub fn redact_default(&self, text: &str) -> Redaction {
        let op = self.default_operator.clone();
        self.redact_findings(text, &self.analyze(text), &op)
    }

    /// Che theo một danh sách kết quả cho trước.
    ///
    /// Dùng khi muốn xem lại / chỉnh kết quả của [`Engine::analyze`] trước khi che.
    /// Kết quả chồng lấn nhau sẽ được tách ra; kết quả không trỏ vào một đoạn của `text`
    /// thì bị bỏ qua.
    pub fn redact_findings(&self, text: &str, findings: &[Finding], op: &Operator) -> Redaction {
        let mut fs: Vec<Finding> = findings.to_vec();
        fs = resolve_overlaps(fs);

        let mut replacer = Replacer::new(text, op, &self.entity_operator);
        let mut out = String::with_capacity(text.len());
        let mut mapping = Vec::with_capacity(fs.len());
        let mut cursor = 0usize;

        for f in &fs {
            if f.start < cursor || f.is_empty() || text.get(f.span()).is_none() {
                continue;
            }
            out.push_str(&text[cursor..f.start]);
            let (placeholder, restorable) = replacer.replace(f);
            out.push_str(&placeholder);
            mapping.push(Mapping {
                placeholder,
                entity: f.entity,
                original: text[f.start..f.end].to_string(),
                start: f.start,
                end: f.end,
                restorable,
            });
            cursor = f.end;
        }
        out.push_str(&text[cursor..]);
        Redaction { text: out, mapping }
    }
}

/// Bộ dựng [`Engine`].
pub struct EngineBuilder {
    entities: Option<HashSet<Entity>>,
    threshold: f32,
    entity_threshold: HashMap<Entity, f32>,
    allow: AllowList,
    default_operator: Operator,
    entity_operator: HashMap<Entity, Operator>,
    ner: Option<Box<dyn NerEngine>>,
    decode_percent: bool,
}

impl Default for EngineBuilder {
    fn default() -> Self {
        Self {
            entities: None,
            threshold: DEFAULT_THRESHOLD,
            entity_threshold: HashMap::new(),
            allow: AllowList::default(),
            default_operator: Operator::default(),
            entity_operator: HashMap::new(),
            decode_percent: false,
            ner: None,
        }
    }
}

impl EngineBuilder {
    /// Chỉ bật những thực thể này. Không gọi thì dùng [`Entity::default_set`].
    pub fn entities(mut self, entities: impl IntoIterator<Item = Entity>) -> Self {
        self.entities = Some(entities.into_iter().collect());
        self
    }

    /// Bật thêm một thực thể.
    pub fn with_entity(mut self, e: Entity) -> Self {
        self.entities
            .get_or_insert_with(|| Entity::default_set().into_iter().collect())
            .insert(e);
        self
    }

    /// Ngưỡng điểm chung.
    pub fn threshold(mut self, t: f32) -> Self {
        self.threshold = t;
        self
    }

    /// Ngưỡng riêng cho một thực thể.
    pub fn entity_threshold(mut self, e: Entity, t: f32) -> Self {
        self.entity_threshold.insert(e, t);
        self
    }

    /// Danh sách giá trị không bao giờ che (hotline công ty, email hỗ trợ...).
    ///
    /// So khớp theo dạng đã bỏ dấu và bỏ ký tự phân cách, nên `1900 1234` và
    /// `19001234` là một; số điện thoại viết kiểu nào cũng được. Tên có dấu thì phải
    /// đúng dấu: cho phép `Nguyễn Văn Hùng` không thả `Nguyễn Văn Hưng`.
    pub fn allow_list(mut self, values: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        for v in values {
            self.allow.insert(v.as_ref());
        }
        self
    }

    /// Operator mặc định cho [`Engine::redact_default`].
    pub fn default_operator(mut self, op: Operator) -> Self {
        self.default_operator = op;
        self
    }

    /// Operator riêng cho một thực thể, ví dụ chỉ che một phần số thẻ.
    pub fn operator(mut self, e: Entity, op: Operator) -> Self {
        self.entity_operator.insert(e, op);
        self
    }

    /// Giải percent-encoding trước khi phân tích (`%20`, `%E1%BA%A7`).
    ///
    /// Mặc định **tắt**. Bật khi quét log, query string hay dữ liệu form — nơi
    /// PII đi qua dạng mã hóa và `Tran%20Thi%20Mai` không được nhận. Không bật
    /// mặc định vì `%` trong văn bản thường ("giảm 20%") là chuyện bình thường,
    /// và một công cụ che PII không nên âm thầm biến đổi input.
    ///
    /// Span của kết quả vẫn trỏ vào văn bản gốc còn mã hóa, nên che thay đúng
    /// những byte đó.
    pub fn decode_percent_encoding(mut self, on: bool) -> Self {
        self.decode_percent = on;
        self
    }

    /// Gắn model NER.
    pub fn ner(mut self, ner: impl NerEngine + 'static) -> Self {
        self.ner = Some(Box::new(ner));
        self
    }

    /// Dựng engine.
    pub fn build(self) -> Result<Engine> {
        if !(0.0..=1.0).contains(&self.threshold) {
            return Err(Error::BadThreshold(self.threshold));
        }
        for (e, t) in &self.entity_threshold {
            if !(0.0..=1.0).contains(t) {
                let _ = e;
                return Err(Error::BadThreshold(*t));
            }
        }
        let entities: HashSet<Entity> = self
            .entities
            .unwrap_or_else(|| Entity::default_set().into_iter().collect());
        if entities.is_empty() {
            return Err(Error::NoEntities);
        }
        Ok(Engine {
            entities,
            recognizers: recognizers::all(),
            threshold: self.threshold,
            entity_threshold: self.entity_threshold,
            allow: self.allow,
            default_operator: self.default_operator,
            entity_operator: self.entity_operator,
            ner: self.ner,
            decode_percent: self.decode_percent,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_validates() {
        assert!(Engine::builder().threshold(1.5).build().is_err());
        assert!(Engine::builder().entities([]).build().is_err());
        assert!(Engine::builder().threshold(0.0).build().is_ok());
    }

    #[test]
    fn disabled_entity_still_blocks_a_wrong_label() {
        // MST doanh nghiệp 10 số bắt đầu bằng 03 trùng dạng đầu số Viettel.
        // COMPANY_TAX_ID mặc định không được báo, nhưng nó phải chặn PHONE.
        let e = Engine::rules_only();
        let out = e.analyze("Xuất hóa đơn cho công ty, MST 0342027564, xin cảm ơn");
        assert!(
            !out.iter().any(|f| f.entity == Entity::Phone),
            "không được báo MST là số điện thoại: {out:?}"
        );
    }

    #[test]
    fn only_enabled_entities_are_reported() {
        let e = Engine::builder().entities([Entity::Email]).build().unwrap();
        let out = e.analyze("a@b.com và SĐT 0912345678");
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].entity, Entity::Email);
    }

    #[test]
    fn allow_list_skips_values() {
        let e = Engine::builder()
            .entities([Entity::Phone])
            .allow_list(["0912 345 678"])
            .build()
            .unwrap();
        assert!(e.analyze("Hotline 0912345678").is_empty());
        assert_eq!(e.analyze("Số khác 0987654321").len(), 1);
    }

    #[test]
    fn redaction_preserves_untouched_text_and_restores() {
        let e = Engine::rules_only();
        let text = "Liên hệ 0912345678 hoặc an@vd.vn.";
        let r = e.redact(text, &Operator::Pseudonymize { key: None });
        assert!(r.text.contains("<PHONE_1>"));
        assert!(r.text.contains("<EMAIL_1>"));
        assert!(r.text.starts_with("Liên hệ "));
        assert!(r.is_fully_reversible());
        assert_eq!(r.restore(), text);
    }

    #[test]
    fn per_entity_operator() {
        let e = Engine::builder()
            .entities([Entity::Phone])
            .operator(
                Entity::Phone,
                Operator::Mask {
                    keep_last: 3,
                    ch: '*',
                },
            )
            .build()
            .unwrap();
        let r = e.redact("SĐT 0912345678", &Operator::Label);
        assert_eq!(r.text, "SĐT *******678");
        assert!(!r.is_fully_reversible());
    }

    #[test]
    fn empty_input_is_cheap_and_safe() {
        let e = Engine::rules_only();
        assert!(e.analyze("").is_empty());
        assert_eq!(e.redact("", &Operator::Label).text, "");
    }

    #[test]
    fn batch_matches_single() {
        let e = Engine::rules_only();
        let texts = ["SĐT 0912345678", "email a@b.vn", "không có gì"];
        let batch = e.analyze_batch(&texts);
        for (i, t) in texts.iter().enumerate() {
            assert_eq!(batch[i], e.analyze(t));
        }
    }
}
