//! Nhận dạng thực thể bằng mô hình (NER), sau feature `ner`.
//!
//! # Vì sao là tùy chọn
//!
//! Chế độ chỉ-luật đã đạt F1 0,95 cho PERSON và 0,94 cho ADDRESS trên bộ test
//! tổng hợp (xem `docs/evaluation.md`), chạy được trong WASM và không cần tải
//! mô hình. NER thêm vào để xử lý những trường hợp luật không thấy: tên không
//! có trong từ điển, địa chỉ viết tự do, câu thiếu từ khóa dẫn.
//!
//! Vì vậy NER **cộng thêm** chứ không thay thế: [`crate::Engine`] chạy luật
//! trước, rồi hợp kết quả của mô hình vào và để bước giải quyết chồng lấn quyết
//! định.
//!
//! # Trạng thái
//!
//! Đường suy luận này **chưa chạy với mô hình thật**: tại thời điểm viết, chưa
//! có mô hình nào được fine-tune cho bộ nhãn của vietpii (script huấn luyện ở
//! `python/ner-train/`). Phần giải mã nhãn ([`bio`]) và đường ghép vào engine
//! thì đã có test. Xem `docs/ner.md`.
//!
//! # Cách dùng
//!
//! ```no_run
//! use vietpii::{Engine, ner::OnnxNer};
//!
//! let ner = OnnxNer::from_dir("models/vietpii-ner")?;
//! let engine = Engine::builder().ner(ner).build()?;
//! let found = engine.analyze("Anh Nguyễn Văn An ở 12 Lê Lợi");
//! assert!(!found.is_empty());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! `onnxruntime` được nạp động (feature `load-dynamic` của `ort`), nên biến môi
//! trường `ORT_DYLIB_PATH` phải trỏ tới `libonnxruntime`. Làm vậy để `cargo
//! build` không phải tải về một thư viện C++ hàng trăm MB khi người dùng không
//! bật `ner`.

pub mod bio;

use crate::engine::NerEngine;
use crate::entity::Entity;
use crate::error::{Error, Result};
use bio::LabeledToken;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokenizers::Tokenizer;

/// Số byte tối đa giữa hai token mà vẫn nối liền một span.
const MAX_TOKEN_GAP: usize = 4;

/// Độ dài chuỗi tối đa mô hình nhận. Văn bản dài hơn được cắt thành cửa sổ.
const DEFAULT_MAX_LEN: usize = 256;

/// Số token gối nhau giữa hai cửa sổ liền kề.
///
/// Cắt cứng sẽ chia đôi một thực thể nằm đúng chỗ cắt. Phần gối cho mô hình thấy
/// trọn thực thể ở ít nhất một cửa sổ.
const DEFAULT_STRIDE: usize = 48;

/// Mô hình NER dạng ONNX.
///
/// `Session::run` của `ort` cần `&mut self`, còn [`NerEngine::predict`] nhận
/// `&self` để engine dùng được từ nhiều luồng; nên session nằm trong [`Mutex`].
/// Suy luận một văn bản vì thế là tuần tự — song song hóa ở mức *văn bản*
/// ([`crate::Engine::analyze_batch`]) chứ không ở mức câu.
pub struct OnnxNer {
    session: Mutex<Session>,
    tokenizer: Tokenizer,
    /// Bộ nhãn, tra theo chỉ số đầu ra của mô hình.
    labels: Vec<String>,
    max_len: usize,
    stride: usize,
    /// Dưới điểm này thì bỏ, trước cả khi engine áp ngưỡng của nó.
    min_score: f32,
    /// Tên thư mục mô hình, chỉ để hiện trong log và `Debug`.
    model_name: String,
}

/// Tên recognizer ghi vào [`crate::Finding::recognizer`].
///
/// Cố định chứ không lấy theo tên mô hình: `Finding::recognizer` là
/// `&'static str`, đổi thành `String` sẽ thêm một lần cấp phát cho **mỗi** kết
/// quả. Tên mô hình lấy qua [`OnnxNer::model_name`].
const NER_NAME: &str = "ner-onnx";

impl std::fmt::Debug for OnnxNer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnnxNer")
            .field("model", &self.model_name)
            .field("labels", &self.labels.len())
            .field("max_len", &self.max_len)
            .finish_non_exhaustive()
    }
}

impl OnnxNer {
    /// Nạp mô hình từ một thư mục chứa `model.onnx`, `tokenizer.json`, `labels.txt`.
    ///
    /// `labels.txt`: mỗi dòng một nhãn, theo đúng thứ tự đầu ra của mô hình
    /// (`O`, `B-PERSON`, `I-PERSON`, ...). Dòng trống và dòng bắt đầu bằng `#`
    /// được bỏ qua.
    pub fn from_dir(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref();
        Self::new(
            dir.join("model.onnx"),
            dir.join("tokenizer.json"),
            dir.join("labels.txt"),
        )
    }

    /// Nạp mô hình từ ba đường dẫn cụ thể.
    pub fn new(
        model: impl AsRef<Path>,
        tokenizer: impl AsRef<Path>,
        labels: impl AsRef<Path>,
    ) -> Result<Self> {
        let model = model.as_ref().to_path_buf();
        let name = model
            .parent()
            .and_then(|p| p.file_name())
            .map_or_else(|| "onnx".to_string(), |s| s.to_string_lossy().into_owned());

        let labels = read_labels(labels.as_ref())?;
        if labels.is_empty() {
            return Err(Error::Ner("labels.txt rỗng".into()));
        }

        let mut tokenizer = Tokenizer::from_file(tokenizer.as_ref())
            .map_err(|e| Error::Ner(format!("không đọc được tokenizer: {e}")))?;
        // `tokenizer.json` xuất từ lúc huấn luyện cắt văn bản ở 256 token; việc chia cửa sổ là
        // của `predict_inner`, nên phần sau đó từng bị bỏ mà không ai hay.
        tokenizer
            .with_truncation(None)
            .map_err(|e| Error::Ner(format!("tokenizer: {e}")))?;
        tokenizer.with_padding(None);

        let session = Session::builder()
            .map_err(|e| Error::Ner(format!("không dựng được session: {e}")))?
            .with_optimization_level(GraphOptimizationLevel::Level3)
            .map_err(|e| Error::Ner(e.to_string()))?
            .with_intra_threads(1)
            .map_err(|e| Error::Ner(e.to_string()))?
            .commit_from_file(&model)
            .map_err(|e| Error::Ner(format!("không nạp được {}: {e}", model.display())))?;

        Ok(Self {
            session: Mutex::new(session),
            tokenizer,
            labels,
            max_len: DEFAULT_MAX_LEN,
            stride: DEFAULT_STRIDE,
            min_score: 0.5,
            model_name: name,
        })
    }

    /// Đổi độ dài cửa sổ và phần gối (tính theo token).
    pub fn with_window(mut self, max_len: usize, stride: usize) -> Self {
        self.max_len = max_len.max(16);
        self.stride = stride.min(self.max_len / 2);
        self
    }

    /// Đổi điểm sàn: dưới mức này mô hình coi như không nói gì.
    pub fn with_min_score(mut self, min_score: f32) -> Self {
        self.min_score = min_score.clamp(0.0, 1.0);
        self
    }

    /// Tên thư mục mô hình đang dùng.
    pub fn model_name(&self) -> &str {
        &self.model_name
    }

    /// Bộ nhãn đang dùng.
    pub fn labels(&self) -> &[String] {
        &self.labels
    }

    /// Chạy mô hình trên một cửa sổ token, trả về (nhãn, điểm) cho từng token.
    fn run_window(&self, ids: &[i64], mask: &[i64]) -> Result<Vec<(usize, f32)>> {
        let n = ids.len();
        let shape = vec![1i64, n as i64];
        let input_ids = Tensor::from_array((shape.clone(), ids.to_vec()))
            .map_err(|e| Error::Ner(format!("input_ids: {e}")))?;
        let attention_mask = Tensor::from_array((shape, mask.to_vec()))
            .map_err(|e| Error::Ner(format!("attention_mask: {e}")))?;

        let mut session = self
            .session
            .lock()
            .map_err(|_| Error::Ner("session bị poisoned".into()))?;
        let outputs = session
            .run(ort::inputs![
                "input_ids" => input_ids,
                "attention_mask" => attention_mask,
            ])
            .map_err(|e| Error::Ner(format!("suy luận thất bại: {e}")))?;

        // Đầu ra tên "logits" là quy ước của token-classification trong
        // transformers; nếu mô hình đặt tên khác thì lấy đầu ra đầu tiên.
        let key: String = if outputs.contains_key("logits") {
            "logits".to_string()
        } else {
            outputs
                .keys()
                .next()
                .map(ToString::to_string)
                .ok_or_else(|| Error::Ner("mô hình không trả về đầu ra nào".into()))?
        };
        let (shape, data) = outputs[key.as_str()]
            .try_extract_tensor::<f32>()
            .map_err(|e| Error::Ner(format!("đầu ra không phải tensor f32: {e}")))?;

        let n_labels = *shape
            .last()
            .ok_or_else(|| Error::Ner("đầu ra rỗng".into()))? as usize;
        if n_labels != self.labels.len() {
            return Err(Error::Ner(format!(
                "mô hình có {n_labels} nhãn, labels.txt có {}",
                self.labels.len()
            )));
        }
        if data.len() < n * n_labels {
            return Err(Error::Ner(format!(
                "đầu ra chỉ có {} giá trị, cần {}",
                data.len(),
                n * n_labels
            )));
        }

        Ok((0..n)
            .map(|i| argmax_softmax(&data[i * n_labels..(i + 1) * n_labels]))
            .collect())
    }
}

impl NerEngine for OnnxNer {
    fn name(&self) -> &'static str {
        NER_NAME
    }

    fn predict(&self, text: &str) -> Vec<(Entity, usize, usize, f32)> {
        match self.predict_inner(text) {
            Ok(v) => v,
            // Lỗi suy luận không được làm sập `analyze`: chế độ luật vẫn phải
            // trả về kết quả. Mất mô hình là mất recall, không phải mất dịch vụ.
            Err(_e) => {
                #[cfg(debug_assertions)]
                eprintln!("vietpii: NER thất bại, chỉ dùng luật: {_e}");
                Vec::new()
            }
        }
    }
}

impl OnnxNer {
    fn predict_inner(&self, text: &str) -> Result<Vec<(Entity, usize, usize, f32)>> {
        if text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let enc = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| Error::Ner(format!("tokenize thất bại: {e}")))?;

        let ids: Vec<i64> = enc.get_ids().iter().map(|&i| i64::from(i)).collect();
        let mask: Vec<i64> = enc
            .get_attention_mask()
            .iter()
            .map(|&i| i64::from(i))
            .collect();
        let offsets = enc.get_offsets();
        let special = enc.get_special_tokens_mask();

        // Mỗi token chỉ được gán nhãn một lần, bởi cửa sổ đặt nó xa biên nhất.
        let mut best: Vec<Option<(usize, f32, usize)>> = vec![None; ids.len()];

        for (from, to) in windows(ids.len(), self.max_len, self.stride) {
            let out = self.run_window(&ids[from..to], &mask[from..to])?;
            let mid = (from + to) / 2;
            for (k, (label, score)) in out.into_iter().enumerate() {
                let i = from + k;
                // Khoảng cách tới biên cửa sổ: càng xa biên, ngữ cảnh càng đủ.
                let margin = (i - from).min(to - 1 - i) + usize::from(i == mid);
                let better = best[i].is_none_or(|(_, _, m)| margin > m);
                if better {
                    best[i] = Some((label, score, margin));
                }
            }
        }

        let tokens: Vec<LabeledToken> = best
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let (label, score, _) = (*slot)?;
                // Token đặc biệt ([CLS], [SEP], padding) không trỏ vào văn bản.
                if special.get(i).copied() == Some(1) {
                    return None;
                }
                let (a, b) = offsets.get(i).copied()?;
                if b <= a {
                    return None;
                }
                let (start, end) = clamp_span(text, a, b)?;
                Some(LabeledToken {
                    start,
                    end,
                    label,
                    score,
                })
            })
            .collect();

        Ok(bio::decode(&tokens, &self.labels, MAX_TOKEN_GAP)
            .into_iter()
            .filter(|s| s.score >= self.min_score)
            .map(|s| (s.entity, s.start, s.end, s.score))
            .collect())
    }
}

/// Chuẩn hóa khoảng byte do tokenizer trả về về biên ký tự của `text`.
///
/// Offset của `tokenizers` phụ thuộc vào normalizer của từng mô hình và không
/// phải lúc nào cũng rơi đúng biên ký tự UTF-8 của văn bản gốc. Hàm này co span
/// về biên gần nhất và loại span vô nghĩa, để một mô hình lạ làm giảm chất lượng
/// chứ không làm panic.
fn clamp_span(text: &str, start: usize, end: usize) -> Option<(usize, usize)> {
    if start >= text.len() {
        return None;
    }
    let mut a = start.min(text.len());
    while a > 0 && !text.is_char_boundary(a) {
        a -= 1;
    }
    let mut b = end.min(text.len());
    while b > a && !text.is_char_boundary(b) {
        b -= 1;
    }
    (b > a).then_some((a, b))
}

/// Các cửa sổ `[from, to)` phủ `len` token, mỗi cửa sổ dài tối đa `max_len`.
fn windows(len: usize, max_len: usize, stride: usize) -> Vec<(usize, usize)> {
    if len <= max_len {
        return vec![(0, len)];
    }
    let step = max_len.saturating_sub(stride).max(1);
    let mut out = Vec::new();
    let mut from = 0usize;
    loop {
        let to = (from + max_len).min(len);
        out.push((from, to));
        if to == len {
            break;
        }
        from += step;
    }
    out
}

/// Nhãn có điểm cao nhất, kèm xác suất softmax của nó.
///
/// Trừ đi max trước khi lấy `exp` để không tràn số với logit lớn.
fn argmax_softmax(logits: &[f32]) -> (usize, f32) {
    let mut best = 0usize;
    let mut max = f32::NEG_INFINITY;
    for (i, &v) in logits.iter().enumerate() {
        if v > max {
            max = v;
            best = i;
        }
    }
    let sum: f32 = logits.iter().map(|&v| (v - max).exp()).sum();
    (best, if sum > 0.0 { 1.0 / sum } else { 0.0 })
}

fn read_labels(path: &Path) -> Result<Vec<String>> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| Error::Ner(format!("không đọc được {}: {e}", path.display())))?;
    Ok(raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect())
}

/// Đường dẫn mô hình mặc định, để CLI và ví dụ dùng chung.
pub fn default_model_dir() -> PathBuf {
    std::env::var_os("VIETPII_NER_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("models/vietpii-ner"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softmax_picks_the_largest_and_does_not_overflow() {
        let (i, p) = argmax_softmax(&[1.0, 5.0, 2.0]);
        assert_eq!(i, 1);
        assert!(p > 0.9, "{p}");
        // Logit rất lớn: không được ra NaN/inf.
        let (i, p) = argmax_softmax(&[1e30, 0.0]);
        assert_eq!(i, 0);
        assert!(p.is_finite() && p > 0.99, "{p}");
        // Mọi nhãn bằng nhau: xác suất chia đều.
        let (_, p) = argmax_softmax(&[2.0, 2.0, 2.0, 2.0]);
        assert!((p - 0.25).abs() < 1e-5, "{p}");
    }

    #[test]
    fn windows_cover_everything_and_overlap() {
        assert_eq!(windows(10, 256, 48), vec![(0, 10)]);
        let w = windows(600, 256, 48);
        assert_eq!(w[0], (0, 256));
        assert_eq!(w.last().unwrap().1, 600, "cửa sổ cuối phải tới hết");
        for pair in w.windows(2) {
            assert!(
                pair[1].0 < pair[0].1,
                "hai cửa sổ liền kề phải gối nhau: {pair:?}"
            );
        }
        // Mọi token đều được phủ.
        for i in 0..600 {
            assert!(
                w.iter().any(|&(a, b)| i >= a && i < b),
                "token {i} không được phủ"
            );
        }
    }

    #[test]
    fn windows_never_loop_forever_with_a_huge_stride() {
        let w = windows(1000, 32, 64);
        assert!(w.len() < 1000);
        assert_eq!(w.last().unwrap().1, 1000);
    }

    #[test]
    fn clamp_span_snaps_to_char_boundaries() {
        let text = "Nguyễn Văn An";
        // 3 rơi vào giữa "ễ" (byte 4..7 là ễ ở NFC).
        let inside = text.char_indices().map(|(i, _)| i).collect::<Vec<_>>();
        let bad = inside[4] + 1; // chắc chắn không phải biên
        if !text.is_char_boundary(bad) {
            let (a, b) = clamp_span(text, 0, bad).unwrap();
            assert!(text.is_char_boundary(a) && text.is_char_boundary(b));
            let _ = &text[a..b];
        }
        assert_eq!(clamp_span(text, 0, text.len()), Some((0, text.len())));
        assert_eq!(clamp_span(text, text.len(), text.len() + 5), None);
        assert_eq!(clamp_span(text, 5, 5), None, "span rỗng thì bỏ");
    }

    #[test]
    fn labels_file_skips_comments_and_blanks() {
        let dir = std::env::temp_dir().join("vietpii-ner-labels-test");
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("labels.txt");
        std::fs::write(&p, "# bo nhan\nO\n\nB-PERSON\n  I-PERSON  \n").unwrap();
        assert_eq!(read_labels(&p).unwrap(), ["O", "B-PERSON", "I-PERSON"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_labels_file_is_an_error_not_a_panic() {
        assert!(read_labels(Path::new("/khong/ton/tai/labels.txt")).is_err());
    }
}
