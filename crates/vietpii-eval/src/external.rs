//! Nạp bộ dữ liệu kiểm thử **viết tay**, không do `vietpii-gen` sinh ra.
//!
//! # Vì sao cần bộ dữ liệu ngoài
//!
//! `vietpii-gen` và bộ nhận dùng chung giả định: bộ sinh bốc tên từ đúng cái từ
//! điển mà recognizer tra, dựng câu từ đúng những khuôn mà context keyword biết.
//! Nên recall 0.95x nó báo chỉ đo được *những gì ta đã nghĩ tới*. Lỗi
//! `Trần Tài` lọt lưới vì đúng lý do này: 20 000 mẫu không chứa nổi **một** ca
//! tên ngoài từ điển.
//!
//! Bộ dữ liệu viết tay phá được vòng lặp đó, vì nó không biết gì về cách cài
//! đặt. Điểm số trên nó thường **thấp hơn hẳn** điểm trên dữ liệu sinh — và con
//! số thấp hơn ấy mới là con số thật.
//!
//! # Định dạng
//!
//! Mỗi dòng một mẫu. PII đánh dấu bằng `[[NHÃN|giá trị]]`:
//!
//! ```text
//! Chị [[PERSON|Trần Thị Mai]] gọi [[PHONE|0912345678]] nhé.
//! Hóa đơn HD-8838 ngày 10/12/2026 trị giá 5.000.000 đồng.
//! ```
//!
//! Dòng thứ hai không có nhãn nào: đó là **mẫu âm**, và nó đo precision —
//! thứ mà một bộ dữ liệu toàn mẫu dương không bao giờ đo được.

use std::path::Path;

use vietpii::Entity;
use vietpii_gen::{Sample, Span};

/// Lỗi khi đọc file dữ liệu.
#[derive(Debug)]
pub struct ParseError {
    /// Tên file.
    pub file: String,
    /// Số dòng, đếm từ 1.
    pub line: usize,
    /// Chuyện gì sai.
    pub what: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.what)
    }
}

impl std::error::Error for ParseError {}

/// Tách một dòng có dấu `[[NHÃN|giá trị]]` thành văn bản sạch và nhãn vàng.
///
/// ```
/// use vietpii_eval::external::parse_line;
/// let (text, spans) = parse_line("Gọi [[PHONE|0912345678]] nhé").unwrap();
/// assert_eq!(text, "Gọi 0912345678 nhé");
/// assert_eq!(spans[0].start, "Gọi ".len());
/// assert_eq!(spans[0].text, "0912345678");
/// ```
pub fn parse_line(line: &str) -> Result<(String, Vec<Span>), String> {
    let mut text = String::with_capacity(line.len());
    let mut spans = Vec::new();
    let mut rest = line;

    while let Some(open) = rest.find("[[") {
        text.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        let close = after
            .find("]]")
            .ok_or_else(|| "mở `[[` nhưng không có `]]` đóng".to_string())?;
        let inner = &after[..close];
        let (label, value) = inner
            .split_once('|')
            .ok_or_else(|| format!("thiếu dấu `|` trong `[[{inner}]]`"))?;
        let label = label.trim();
        if value.is_empty() {
            return Err(format!("nhãn `{label}` không có giá trị"));
        }
        // Crate lõi chưa có `Entity::from_label`, nên tra thẳng qua `Entity::ALL`.
        let entity = Entity::ALL
            .iter()
            .copied()
            .find(|e| e.label() == label)
            .ok_or_else(|| format!("nhãn lạ: `{label}`"))?;
        let start = text.len();
        text.push_str(value);
        spans.push(Span {
            entity,
            start,
            end: text.len(),
            text: value.to_string(),
        });
        rest = &after[close + 2..];
    }
    text.push_str(rest);

    if text.contains("[[") || text.contains("]]") {
        return Err("còn sót `[[` hoặc `]]` sau khi tách".to_string());
    }
    Ok((text, spans))
}

/// Đọc một file dữ liệu. Dòng trống và dòng bắt đầu bằng `#` bị bỏ qua.
pub fn load_file(path: &Path) -> Result<Vec<Sample>, Box<dyn std::error::Error>> {
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let body = std::fs::read_to_string(path)?;
    let scenario: &'static str = Box::leak(name.clone().into_boxed_str());

    let mut out = Vec::new();
    // Khối nhiều dòng: các dòng giữa `<<<` và `>>>` thành MỘT mẫu.
    //
    // Mặc định mỗi dòng là một mẫu, và điều đó khiến bộ đo **không thể** đo ngữ
    // cảnh trải nhiều dòng. Một bảng bị xé thành từng hàng rời: hàng
    // `| 3 | Ksor Hniu | 15.03.1985 | 0309887766 | |` đứng một mình không chứa
    // dấu hiệu nào nói cột thứ tư là BHXH, vì dòng tiêu đề đã bị tách sang mẫu
    // khác. Nhãn vàng ở đó đòi thông tin mà chính mẫu không mang.
    //
    // Đánh dấu tường minh chứ không gộp theo dòng trống: gộp theo dòng trống sẽ
    // đổi nghĩa mọi file sẵn có cùng lúc. Chỉ chỗ nào bọc mới đổi.
    let mut block: Option<(usize, Vec<&str>)> = None;
    for (i, raw) in body.lines().enumerate() {
        let line = raw.trim_end();
        let trimmed = line.trim();

        if let Some((_, lines)) = &mut block {
            if trimmed == ">>>" {
                let (first, lines) = block.take().expect("vừa kiểm là Some");
                let joined = lines.join("\n");
                let (text, spans) = parse_line(&joined).map_err(|what| ParseError {
                    file: name.clone(),
                    line: first,
                    what,
                })?;
                out.push(Sample {
                    id: out.len(),
                    scenario,
                    text,
                    spans,
                });
            } else if !trimmed.starts_with('#') {
                lines.push(line);
            }
            continue;
        }

        if trimmed == "<<<" {
            block = Some((i + 1, Vec::new()));
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (text, spans) = parse_line(line).map_err(|what| ParseError {
            file: name.clone(),
            line: i + 1,
            what,
        })?;
        out.push(Sample {
            id: out.len(),
            scenario,
            text,
            spans,
        });
    }
    if let Some((first, _)) = block {
        return Err(Box::new(ParseError {
            file: name.clone(),
            line: first,
            what: "khối `<<<` không có `>>>` đóng lại".to_string(),
        }));
    }
    Ok(out)
}

/// Một nhóm mẫu: tên file và các mẫu trong đó.
pub type Group = (String, Vec<Sample>);

/// Đọc mọi file `.txt` trong một thư mục, sắp theo tên.
pub fn load_dir(dir: &Path) -> Result<Vec<Group>, Box<dyn std::error::Error>> {
    let mut files: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("không có file .txt nào trong {}", dir.display()).into());
    }
    files
        .into_iter()
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            load_file(&p).map(|s| (name, s))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_line_has_no_spans() {
        let (t, s) = parse_line("Hóa đơn HD-8838 ngày 10/12/2026.").unwrap();
        assert_eq!(t, "Hóa đơn HD-8838 ngày 10/12/2026.");
        assert!(s.is_empty());
    }

    #[test]
    fn offsets_are_bytes_not_chars() {
        // "Chị " có chữ `ị` dài 3 byte: nếu ai đó tính theo ký tự thì lệch 2.
        let (t, s) = parse_line("Chị [[PERSON|Mai]] ơi").unwrap();
        assert_eq!(t, "Chị Mai ơi");
        assert_eq!(s[0].start, "Chị ".len());
        assert_eq!(&t[s[0].start..s[0].end], "Mai");
    }

    #[test]
    fn several_spans_on_one_line() {
        let (t, s) = parse_line("[[PERSON|An]] - [[PHONE|0912345678]] - [[EMAIL|a@b.vn]]").unwrap();
        assert_eq!(s.len(), 3);
        for sp in &s {
            assert_eq!(&t[sp.start..sp.end], sp.text, "span trỏ sai chỗ");
        }
    }

    #[test]
    fn rejects_broken_markup() {
        for bad in [
            "thiếu đóng [[PERSON|An",
            "thiếu gạch [[PERSON An]]",
            "nhãn lạ [[KHONG_CO|x]]",
            "rỗng [[PERSON|]]",
        ] {
            assert!(parse_line(bad).is_err(), "đáng lẽ phải lỗi: {bad}");
        }
    }
}
