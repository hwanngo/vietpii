//! Các cách che PII và cách khôi phục lại.
//!
//! Với LLM, cách hữu ích nhất là **bí danh nhất quán**: cùng một giá trị luôn
//! thành cùng một nhãn trong một lần che, nên model vẫn phân biệt được
//! `<PERSON_1>` với `<PERSON_2>`, và câu trả lời của model được khôi phục về
//! giá trị thật ở phía người dùng.
//!
//! ```
//! use vietpii::{Engine, Operator};
//!
//! let engine = Engine::rules_only();
//! let out = engine.redact(
//!     "Anh Nguyễn Văn An, SĐT 0912345678, gọi lại cho Nguyễn Văn An nhé",
//!     &Operator::Pseudonymize { key: None },
//! );
//! // Cùng một người -> cùng một bí danh
//! assert_eq!(out.text.matches("<PERSON_1>").count(), 2);
//! // Khôi phục câu trả lời của model
//! let answer = out.restore_in("Đã gọi <PERSON_1> ở số <PHONE_1>.");
//! assert!(answer.contains("Nguyễn Văn An"));
//! ```

use crate::entity::Entity;
use crate::finding::Finding;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::{HashMap, HashSet};

/// Cách thay thế một giá trị PII.
///
/// `Debug` được viết tay để **không in khóa HMAC**: xem `impl fmt::Debug for Operator`.
#[derive(Clone, PartialEq)]
pub enum Operator {
    /// Thay bằng nhãn loại: `<PHONE>`.
    Label,
    /// Xóa hẳn.
    Remove,
    /// Che một phần, giữ lại `keep_last` ký tự cuối: `*******1234`.
    ///
    /// Luôn che ít nhất một nửa: `1985` với `keep_last: 4` ra `**85`.
    Mask {
        /// Số ký tự cuối giữ lại, nhiều nhất là một nửa giá trị.
        keep_last: usize,
        /// Ký tự dùng để che.
        ch: char,
    },
    /// Băm có khóa, nhãn dạng `<PHONE:3f9a1c>`.
    ///
    /// Cùng một giá trị cho cùng một mã băm ở **mọi văn bản** dùng cùng khóa, nên
    /// dùng được để đối chiếu giữa các bản ghi đã ẩn danh. Không khôi phục được.
    ///
    /// Tên người và địa chỉ được băm theo dạng **bỏ dấu**: bản ghi gõ không dấu vẫn khớp
    /// bản có dấu, đổi lại `Hùng` và `Hưng` ra cùng một mã.
    Hash {
        /// Khóa HMAC. Giữ bí mật: ai có khóa có thể thử lại toàn bộ không gian giá trị.
        key: Vec<u8>,
        /// Số ký tự hex giữ lại (1..=64).
        len: usize,
    },
    /// Bí danh nhất quán: `<PERSON_1>`, `<PERSON_2>`.
    ///
    /// Không có khóa: số thứ tự theo lần xuất hiện đầu tiên, nhất quán trong một
    /// lần che. Có khóa: hậu tố là mã băm ngắn, nên bí danh nhất quán **giữa các
    /// văn bản** (`<PERSON_a3f19c2b07d4e815>`). Cả hai đều khôi phục được qua bảng ánh xạ.
    Pseudonymize {
        /// Khóa HMAC, nếu muốn bí danh ổn định giữa các văn bản.
        key: Option<Vec<u8>>,
    },
}

impl std::fmt::Debug for Operator {
    /// In khóa HMAC thành `<khóa đã ẩn>` thay vì các byte của nó.
    ///
    /// Bản `derive` in thẳng `key: [115, 105, 101, 117, ...]`, nên chỉ cần một
    /// dòng `tracing::debug!(?config)` hay một `unwrap()` báo lỗi kèm cấu hình
    /// là khóa nằm trong log. Mà khóa ấy là thứ duy nhất ngăn người đọc log thử
    /// lại toàn bộ không gian giá trị: một số di động Việt Nam chỉ có chừng
    /// 10^9 khả năng, dò hết bằng HMAC-SHA256 là việc của vài phút trên máy để
    /// bàn. Có khóa thì `<PHONE:3f9a1c>` trở lại thành số thật.
    ///
    /// Độ dài khóa vẫn in ra: nó giúp dò lỗi "quên đặt khóa" mà không nói gì về
    /// nội dung.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Label => f.write_str("Label"),
            Self::Remove => f.write_str("Remove"),
            Self::Mask { keep_last, ch } => f
                .debug_struct("Mask")
                .field("keep_last", keep_last)
                .field("ch", ch)
                .finish(),
            Self::Hash { key, len } => f
                .debug_struct("Hash")
                .field("key", &RedactedKey(Some(key.len())))
                .field("len", len)
                .finish(),
            Self::Pseudonymize { key } => f
                .debug_struct("Pseudonymize")
                .field("key", &RedactedKey(key.as_ref().map(Vec::len)))
                .finish(),
        }
    }
}

/// Chỗ đứng của một khóa trong bản in `Debug`.
struct RedactedKey(Option<usize>);

impl std::fmt::Debug for RedactedKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Some(n) => write!(f, "<khóa đã ẩn, {n} byte>"),
            None => f.write_str("None"),
        }
    }
}

impl Default for Operator {
    fn default() -> Self {
        Self::Pseudonymize { key: None }
    }
}

impl Operator {
    /// Giá trị gốc có khôi phục lại được từ nhãn hay không.
    pub fn is_reversible(&self) -> bool {
        matches!(self, Self::Label | Self::Pseudonymize { .. })
    }
}

/// Một giá trị đã bị thay thế.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Mapping {
    /// Chuỗi đã chèn vào văn bản.
    pub placeholder: String,
    /// Loại thực thể.
    pub entity: Entity,
    /// Giá trị gốc.
    pub original: String,
    /// Vị trí trong văn bản **gốc**.
    pub start: usize,
    /// Vị trí kết thúc trong văn bản gốc.
    pub end: usize,
    /// Có khôi phục được từ nhãn này không (`Mask`, `Hash`, `Remove` thì không).
    pub restorable: bool,
}

/// Kết quả của [`crate::Engine::redact`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Redaction {
    /// Văn bản đã che.
    pub text: String,
    /// Bảng ánh xạ, theo thứ tự xuất hiện trong văn bản gốc.
    pub mapping: Vec<Mapping>,
}

impl Redaction {
    /// Khôi phục mọi nhãn trong `text` về giá trị gốc.
    ///
    /// Dùng cho câu trả lời của LLM: model trả về văn bản còn chứa `<PERSON_1>`,
    /// hàm này đưa giá trị thật trở lại. Nhãn không khôi phục được (`Mask`,
    /// `Hash`) giữ nguyên.
    /// # Một giá trị viết nhiều cách thì chỉ còn một cách
    ///
    /// Bí danh được cấp theo **giá trị**, không theo cách viết: `0912345678` và
    /// `+84 912 345 678` là cùng một số nên dùng cùng một nhãn — đó chính là mục
    /// đích của [`Operator::Pseudonymize`]. Hệ quả là khi khôi phục, mọi chỗ
    /// mang nhãn đó nhận lại **một** cách viết (cách gặp đầu tiên), nên văn bản
    /// khôi phục đúng về giá trị nhưng có thể khác bản gốc từng byte:
    ///
    /// ```
    /// # use vietpii::{Engine, Operator};
    /// let engine = Engine::rules_only();
    /// let r = engine.redact("Gọi 0912345678 hoặc +84912345678", &Operator::default());
    /// assert_eq!(r.text, "Gọi <PHONE_1> hoặc <PHONE_1>");
    /// assert_eq!(r.restore(), "Gọi 0912345678 hoặc 0912345678");
    /// ```
    ///
    /// Nếu cần đúng từng byte thì đừng gộp bí danh: dùng [`Operator::Label`] khi
    /// mỗi loại chỉ xuất hiện một lần, hoặc giữ văn bản gốc bên cạnh.
    pub fn restore_in(&self, text: &str) -> String {
        let mut values: HashMap<&str, &str> = HashMap::new();
        for m in self.mapping.iter().filter(|m| m.restorable) {
            values.entry(&m.placeholder).or_insert(&m.original);
        }
        // Một lượt duy nhất: giá trị vừa trả vào không bị đọc lại như một nhãn.
        let mut out = String::with_capacity(text.len());
        let mut done = 0;
        for (at, label) in labels_in(text) {
            if let Some(value) = values.get(label) {
                out.push_str(&text[done..at]);
                out.push_str(value);
                done = at + label.len();
            }
        }
        out.push_str(&text[done..]);
        out
    }

    /// Khôi phục chính văn bản đã che.
    ///
    /// Trả về đúng văn bản gốc khi mọi operator đều khôi phục được.
    pub fn restore(&self) -> String {
        self.restore_in(&self.text)
    }

    /// Mọi giá trị đều khôi phục được.
    ///
    /// Khôi phục được nghĩa là lấy lại đúng **giá trị**; xem [`Self::restore_in`]
    /// về trường hợp một giá trị viết nhiều cách. [`Operator::Label`] dùng chung `<PHONE>`
    /// cho mọi số, nên chỉ khôi phục được khi mỗi loại có một giá trị.
    pub fn is_fully_reversible(&self) -> bool {
        let mut labels: HashMap<Entity, &str> = HashMap::new();
        self.mapping.iter().all(|m| {
            m.restorable
                && (m.placeholder.trim_matches(['<', '>']) != m.entity.label()
                    || *labels.entry(m.entity).or_insert(&m.original) == m.original)
        })
    }

    /// Khôi phục sẽ ra đúng văn bản gốc từng byte.
    ///
    /// Đúng khi mọi nhãn chỉ ứng với một cách viết duy nhất, và văn bản gốc không có
    /// sẵn chữ nào trùng với nhãn. Xem [`Self::restore_in`].
    pub fn is_byte_exact(&self) -> bool {
        // Nhãn → cách viết, và số lần nhãn ấy phải có mặt trong văn bản đã che.
        let mut seen: HashMap<&str, (&str, usize)> = HashMap::new();
        for m in self.mapping.iter().filter(|m| m.restorable) {
            let (original, count) = seen.entry(&m.placeholder).or_insert((&m.original, 0));
            if *original != m.original {
                return false;
            }
            *count += 1;
        }
        for (_, label) in labels_in(&self.text) {
            if let Some((_, count)) = seen.get_mut(label) {
                let Some(left) = count.checked_sub(1) else {
                    return false;
                };
                *count = left;
            }
        }
        true
    }
}

/// Mọi đoạn trông như một nhãn (`<PHONE>`, `<PERSON_1>`), kèm vị trí.
fn labels_in(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.match_indices('<').filter_map(|(at, _)| {
        let body = &text.as_bytes()[at + 1..];
        let len = body
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
            .count();
        (len > 0 && body.get(len) == Some(&b'>')).then(|| (at, &text[at..at + len + 2]))
    })
}

/// Các bí danh cùng một dạng bỏ dấu.
struct Unaccented {
    /// Bí danh đầu tiên của dạng này.
    placeholder: String,
    /// Đã có một tên có dấu nhận bí danh đó.
    claimed: bool,
    /// Đã gặp từ hai tên có dấu trở lên, nên tên không dấu không thuộc về ai.
    ambiguous: bool,
}

/// Số ký tự hex của bí danh có khóa. Tám ký tự thì 200.000 số điện thoại đã có ba cặp trùng
/// nhãn, và khôi phục trả số của người này vào chỗ người kia.
const ALIAS_HEX: usize = 16;

/// Sinh nhãn thay thế, giữ trạng thái bí danh trong một lần che.
pub(crate) struct Replacer<'a> {
    default_op: &'a Operator,
    per_entity: &'a HashMap<Entity, Operator>,
    /// (entity, alias_key) -> nhãn đã cấp.
    aliases: HashMap<(Entity, String), String>,
    /// (entity, dạng bỏ dấu) -> bí danh của những tên có dạng ấy.
    unaccented: HashMap<(Entity, String), Unaccented>,
    /// Nhãn vốn có trong văn bản gốc, không được cấp lại.
    taken: HashSet<&'a str>,
    /// Số bí danh đã cấp cho từng entity.
    counters: HashMap<Entity, usize>,
}

impl<'a> Replacer<'a> {
    pub fn new(
        text: &'a str,
        default_op: &'a Operator,
        per_entity: &'a HashMap<Entity, Operator>,
    ) -> Self {
        Self {
            default_op,
            per_entity,
            aliases: HashMap::new(),
            unaccented: HashMap::new(),
            taken: labels_in(text).map(|(_, label)| label).collect(),
            counters: HashMap::new(),
        }
    }

    fn op_for(&self, entity: Entity) -> &Operator {
        self.per_entity.get(&entity).unwrap_or(self.default_op)
    }

    pub fn replace(&mut self, f: &Finding) -> (String, bool) {
        let op = self.op_for(f.entity).clone();
        match op {
            Operator::Label => (format!("<{}>", f.entity.label()), true),
            Operator::Remove => (String::new(), false),
            Operator::Mask { keep_last, ch } => (mask(&f.text, keep_last, ch), false),
            Operator::Hash { key, len } => {
                let tag = hmac_hex(&key, f.entity, &f.identity_key(), len.clamp(1, 64));
                (format!("<{}:{}>", f.entity.label(), tag), false)
            }
            Operator::Pseudonymize { key } => {
                let id = (f.entity, f.alias_key());
                if let Some(existing) = self.aliases.get(&id) {
                    return (existing.clone(), true);
                }
                let placeholder = match &key {
                    Some(k) => {
                        format!(
                            "<{}_{}>",
                            f.entity.label(),
                            hmac_hex(k, f.entity, &id.1, ALIAS_HEX)
                        )
                    }
                    None => self.numbered(f, !id.1.is_ascii()),
                };
                self.aliases.insert(id, placeholder.clone());
                (placeholder, true)
            }
        }
    }

    /// Bí danh đánh số cho một giá trị chưa gặp.
    ///
    /// Tên không dấu dùng chung bí danh với tên có dấu **duy nhất** khớp với nó; từ
    /// hai người trở lên thì nó đứng riêng.
    fn numbered(&mut self, f: &Finding, accented: bool) -> String {
        if !matches!(f.entity, Entity::Person | Entity::Address) {
            return self.next_number(f.entity);
        }
        let id = (f.entity, f.identity_key());
        if let Some(same) = self.unaccented.get_mut(&id) {
            let joins = if accented {
                !std::mem::replace(&mut same.claimed, true)
            } else {
                !same.ambiguous
            };
            if joins {
                return same.placeholder.clone();
            }
            same.ambiguous = true;
            return self.next_number(f.entity);
        }
        let placeholder = self.next_number(f.entity);
        self.unaccented.insert(
            id,
            Unaccented {
                placeholder: placeholder.clone(),
                claimed: accented,
                ambiguous: false,
            },
        );
        placeholder
    }

    fn next_number(&mut self, entity: Entity) -> String {
        let n = self.counters.entry(entity).or_insert(0);
        loop {
            *n += 1;
            let label = format!("<{}_{n}>", entity.label());
            if !self.taken.contains(label.as_str()) {
                return label;
            }
        }
    }
}

fn mask(text: &str, keep_last: usize, ch: char) -> String {
    let chars: Vec<char> = text.chars().collect();
    let keep = keep_last.min(chars.len() / 2);
    let hidden = chars.len() - keep;
    let mut out: String = std::iter::repeat_n(ch, hidden).collect();
    out.extend(&chars[hidden..]);
    out
}

fn hmac_hex(key: &[u8], entity: Entity, value: &str, len: usize) -> String {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC-SHA256 nhận khóa mọi độ dài");
    mac.update(entity.label().as_bytes());
    mac.update(&[0]);
    mac.update(value.as_bytes());
    let bytes = mac.finalize().into_bytes();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    hex[..len.min(hex.len())].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_keeps_tail() {
        assert_eq!(mask("9704123456789012", 4, '*'), "************9012");
        assert_eq!(mask("abc", 10, '*'), "**c");
        assert_eq!(mask("1985", 4, '*'), "**85");
        assert_eq!(mask("a", 4, '*'), "*");
        assert_eq!(mask("Nguyễn", 2, '#'), "####ễn");
    }

    #[test]
    fn hmac_is_stable_and_entity_scoped() {
        let a = hmac_hex(b"k", Entity::Phone, "+84912345678", 8);
        let b = hmac_hex(b"k", Entity::Phone, "+84912345678", 8);
        let c = hmac_hex(b"k", Entity::BankAccount, "+84912345678", 8);
        let d = hmac_hex(b"other", Entity::Phone, "+84912345678", 8);
        assert_eq!(a, b);
        assert_ne!(a, c, "cùng giá trị khác loại phải khác mã");
        assert_ne!(a, d, "khóa khác phải cho mã khác");
        assert_eq!(a.len(), 8);
    }

    #[test]
    fn restore_handles_double_digit_aliases() {
        let r = Redaction {
            text: "<PERSON_1> và <PERSON_11>".into(),
            mapping: vec![
                Mapping {
                    placeholder: "<PERSON_1>".into(),
                    entity: Entity::Person,
                    original: "A".into(),
                    start: 0,
                    end: 1,
                    restorable: true,
                },
                Mapping {
                    placeholder: "<PERSON_11>".into(),
                    entity: Entity::Person,
                    original: "B".into(),
                    start: 2,
                    end: 3,
                    restorable: true,
                },
            ],
        };
        assert_eq!(r.restore(), "A và B");
    }

    #[test]
    fn debug_never_prints_the_key() {
        let shown = format!(
            "{:?}",
            Operator::Hash {
                key: b"sieu-bi-mat".to_vec(),
                len: 8,
            }
        );
        assert!(!shown.contains("sieu-bi-mat"), "{shown}");
        assert!(
            !shown.contains("115"),
            "byte của khóa cũng không được lọt: {shown}"
        );
        assert!(shown.contains("11 byte"), "{shown}");

        let aliased = format!(
            "{:?}",
            Operator::Pseudonymize {
                key: Some(vec![7; 32])
            }
        );
        assert!(!aliased.contains('7'), "{aliased}");
        assert!(aliased.contains("32 byte"), "{aliased}");
        assert_eq!(
            format!("{:?}", Operator::Pseudonymize { key: None }),
            "Pseudonymize { key: None }"
        );
    }

    #[test]
    fn reversibility_flags() {
        assert!(Operator::Label.is_reversible());
        assert!(Operator::Pseudonymize { key: None }.is_reversible());
        assert!(
            !Operator::Mask {
                keep_last: 4,
                ch: '*'
            }
            .is_reversible()
        );
        assert!(
            !Operator::Hash {
                key: vec![1],
                len: 8
            }
            .is_reversible()
        );
        assert!(!Operator::Remove.is_reversible());
    }
}
