//! Bộ sinh dữ liệu test và train cho `vietpii`.
//!
//! Mọi giá trị được sinh ra: đúng cấu trúc, nội dung ngẫu nhiên. Tên người ghép từ
//! từ điển của `vietpii`; nguồn các âm tiết ghi ở đầu `given_names.txt`.
//!
//! Hai thứ làm bộ này khác một đoạn script sinh dữ liệu thông thường:
//!
//! 1. **Nhiễu có chủ ý.** Mẫu câu cố tình chứa số tiền, mã đơn hàng, ngày tháng
//!    và số định danh sai cấu trúc, không gán nhãn. Không có chúng thì precision
//!    đo được chỉ là ảo.
//! 2. **Seed cố định.** Cùng seed cho đúng cùng bộ dữ liệu, nên bảng F1 trong CI
//!    so sánh được giữa các lần chạy.
//!
//! ```
//! use vietpii_gen::Generator;
//!
//! let mut generator = Generator::new(42);
//! let s = generator.sample();
//! for span in &s.spans {
//!     // span trỏ đúng vào văn bản
//!     assert_eq!(&s.text[span.start..span.end], span.text);
//! }
//! // Cùng seed -> cùng dữ liệu
//! assert_eq!(Generator::new(1).sample().text, Generator::new(1).sample().text);
//! ```

pub mod templates;
pub mod values;

use rand::SeedableRng;
use rand::seq::IndexedRandom;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use vietpii::Entity;

/// Một thực thể đã được gán nhãn trong mẫu sinh ra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// Loại thực thể.
    pub entity: Entity,
    /// Byte bắt đầu.
    pub start: usize,
    /// Byte kết thúc (exclusive).
    pub end: usize,
    /// Đoạn văn bản.
    pub text: String,
}

/// Một mẫu dữ liệu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    /// Số thứ tự trong lần sinh.
    pub id: usize,
    /// Tình huống (chat, email, hồ sơ y tế...), để phân tích theo nhóm.
    pub scenario: &'static str,
    /// Văn bản.
    pub text: String,
    /// Nhãn vàng, đã sắp theo vị trí.
    pub spans: Vec<Span>,
}

impl Sample {
    /// Nhãn BIO theo token tách bằng khoảng trắng, để fine-tune NER.
    ///
    /// Token nào giao với một span sẽ nhận `B-<ENTITY>` nếu bắt đầu span, còn lại
    /// `I-<ENTITY>`; token không thuộc span nào nhận `O`.
    pub fn bio(&self) -> (Vec<String>, Vec<String>) {
        let mut tokens = Vec::new();
        let mut labels = Vec::new();
        let mut i = 0usize;
        let bytes = self.text.as_bytes();

        while i < bytes.len() {
            if self.text[i..].starts_with(char::is_whitespace) {
                i += self.text[i..].chars().next().unwrap().len_utf8();
                continue;
            }
            let start = i;
            while i < bytes.len() && !self.text[i..].starts_with(char::is_whitespace) {
                i += self.text[i..].chars().next().unwrap().len_utf8();
            }
            let end = i;
            tokens.push(self.text[start..end].to_string());
            labels.push(
                match self.spans.iter().find(|s| s.start < end && start < s.end) {
                    Some(s) if start <= s.start => format!("B-{}", s.entity.label()),
                    Some(s) => format!("I-{}", s.entity.label()),
                    None => "O".to_string(),
                },
            );
        }
        (tokens, labels)
    }
}

/// Bộ sinh dữ liệu, xác định theo seed.
pub struct Generator {
    rng: ChaCha8Rng,
    next_id: usize,
    /// Tỉ lệ địa chỉ dùng tên đơn vị hành chính sau sắp xếp 2025.
    pub post_2025_ratio: f64,
}

impl Generator {
    /// Tạo bộ sinh với seed cho trước.
    pub fn new(seed: u64) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            next_id: 0,
            post_2025_ratio: 0.4,
        }
    }

    /// Sinh một mẫu.
    pub fn sample(&mut self) -> Sample {
        let scenario = templates::SCENARIOS.choose(&mut self.rng).unwrap();
        let template = scenario.templates.choose(&mut self.rng).unwrap();
        let id = self.next_id;
        self.next_id += 1;
        self.render(id, scenario.name, template)
    }

    /// Sinh `n` mẫu.
    pub fn samples(&mut self, n: usize) -> Vec<Sample> {
        (0..n).map(|_| self.sample()).collect()
    }

    fn render(&mut self, id: usize, scenario: &'static str, template: &str) -> Sample {
        let mut text = String::with_capacity(template.len() * 2);
        let mut spans: Vec<Span> = Vec::new();
        let mut rest = template;

        while let Some(i) = rest.find('{') {
            text.push_str(&rest[..i]);
            let j = rest[i..]
                .find('}')
                .map(|k| k + i)
                .expect("mẫu phải đóng ngoặc nhọn");
            let name = &rest[i + 1..j];
            rest = &rest[j + 1..];

            let (value, entity) = self.value_for(name);
            let start = text.len();
            text.push_str(&value);
            if let Some(entity) = entity {
                spans.push(Span {
                    entity,
                    start,
                    end: text.len(),
                    text: value,
                });
            }
        }
        text.push_str(rest);
        spans.sort_by_key(|s| (s.start, s.end));
        Sample {
            id,
            scenario,
            text,
            spans,
        }
    }

    /// Trả về (giá trị, nhãn). `None` nghĩa là giá trị gây nhiễu, không gán nhãn.
    fn value_for(&mut self, name: &str) -> (String, Option<Entity>) {
        let r = &mut self.rng;
        match name {
            "PERSON" => (values::person(r), Some(Entity::Person)),
            "PHONE" => (values::phone(r), Some(Entity::Phone)),
            "LANDLINE" => (values::landline(r), Some(Entity::Phone)),
            "NATIONAL_ID" => (values::national_id(r, true), Some(Entity::NationalId)),
            "OLD_ID" => (values::old_id_card(r), Some(Entity::OldIdCard)),
            "PASSPORT" => (values::passport(r), Some(Entity::Passport)),
            "COMPANY_TAX" => (values::company_tax_id(r), Some(Entity::CompanyTaxId)),
            "TAX_OLD" => (values::personal_tax_id_old(r), Some(Entity::PersonalTaxId)),
            // Từ 01/7/2025 MST cá nhân chính là số định danh cá nhân
            // (TT 86/2024/TT-BTC, nay là TT 90/2026/TT-BTC), nên giá trị giống NATIONAL_ID nhưng nhãn khác:
            // mẫu câu luôn đặt từ khóa "MST" trước nó.
            "PERSONAL_TAX" => (values::national_id(r, true), Some(Entity::PersonalTaxId)),
            "EMAIL" => (values::email(r), Some(Entity::Email)),
            "URL" => (values::url(r), Some(Entity::Url)),
            "IP" => (values::ip(r), Some(Entity::IpAddress)),
            "BANK_CARD" => (values::bank_card(r), Some(Entity::BankCard)),
            "BANK_ACCOUNT" => (values::bank_account(r), Some(Entity::BankAccount)),
            "SOCIAL_INSURANCE" => (values::social_insurance(r), Some(Entity::SocialInsurance)),
            "HEALTH_INSURANCE" => (values::health_insurance(r), Some(Entity::HealthInsurance)),
            "DRIVER_LICENSE" => (values::driver_license(r), Some(Entity::DriverLicense)),
            "DATE_OF_BIRTH" => (values::date_of_birth(r), Some(Entity::DateOfBirth)),
            "DEVICE_ID" => (values::device_id(r), Some(Entity::DeviceId)),
            "PLATE" => (values::plate(r), Some(Entity::LicensePlate)),
            // Toạ độ là thực thể duy nhất trải trên **hai** trường, nên mẫu viết
            // nó thành hai chỗ cần điền và mỗi chỗ là một nhãn vàng riêng —
            // đúng bằng hai kết quả mà engine trả về cho một cặp.
            "GEO_LAT" => (values::geo_lat(r), Some(Entity::GeoLocation)),
            "GEO_LON" => (values::geo_lon(r), Some(Entity::GeoLocation)),
            "ADDRESS" => {
                let post = rand::Rng::random_bool(r, self.post_2025_ratio);
                (values::address(r, post), Some(Entity::Address))
            }
            // Nhiễu: không gán nhãn.
            "AMOUNT" => (values::amount(r), None),
            "ORDER" => (values::order_id(r), None),
            "DATE" => (values::date(r), None),
            "MISC" => (values::misc_number(r), None),
            // Không sinh nhãn vàng: tên doanh nghiệp không phải dữ liệu cá nhân.
            "COMPANY_NAME" => (values::company_name(r), None),
            "AGE" => (values::age(r), None),
            "BANK" => (values::bank_name(r), None),
            "ID_BAD" => (values::national_id(r, false), None),
            other => panic!("chỗ cần điền `{other}` chưa được định nghĩa"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_point_at_the_text() {
        let mut g = Generator::new(123);
        for s in g.samples(2000) {
            for sp in &s.spans {
                assert!(s.text.is_char_boundary(sp.start), "{s:?}");
                assert!(s.text.is_char_boundary(sp.end), "{s:?}");
                assert_eq!(&s.text[sp.start..sp.end], sp.text, "{s:?}");
            }
        }
    }

    #[test]
    fn spans_never_overlap() {
        let mut g = Generator::new(5);
        for s in g.samples(2000) {
            for w in s.spans.windows(2) {
                assert!(w[0].end <= w[1].start, "span chồng lấn trong {:?}", s.text);
            }
        }
    }

    #[test]
    fn deterministic_for_a_seed() {
        let a = Generator::new(99).samples(50);
        let b = Generator::new(99).samples(50);
        assert_eq!(a, b);
        let c = Generator::new(100).samples(50);
        assert_ne!(a, c);
    }

    #[test]
    fn bio_labels_line_up() {
        let mut g = Generator::new(7);
        for s in g.samples(300) {
            let (tokens, labels) = s.bio();
            assert_eq!(tokens.len(), labels.len());
            // Mỗi span phải có ít nhất một token B-
            for sp in &s.spans {
                let label = format!("B-{}", sp.entity.label());
                assert!(labels.contains(&label), "thiếu {label} cho {:?}", s.text);
            }
            // I- không bao giờ đứng đầu một thực thể mới
            for (i, l) in labels.iter().enumerate() {
                if let Some(e) = l.strip_prefix("I-") {
                    let prev = &labels[i.saturating_sub(1)];
                    assert!(
                        i > 0 && (prev == &format!("B-{e}") || prev == &format!("I-{e}")),
                        "nhãn I- treo: {labels:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn distractors_are_not_labelled() {
        let mut g = Generator::new(11);
        let samples = g.samples(3000);
        let noise: Vec<&Sample> = samples
            .iter()
            .filter(|s| s.scenario == "nhieu_khong_pii")
            .collect();
        assert!(!noise.is_empty(), "phải có mẫu toàn nhiễu");
        let personal = Entity::default_set();
        for s in noise {
            // URL được gán nhãn nhưng không phải dữ liệu cá nhân, nên vẫn hợp lệ
            // trong mẫu nhiễu; không được có thực thể nào thuộc bộ che sẵn.
            for sp in &s.spans {
                assert!(
                    !personal.contains(&sp.entity),
                    "mẫu nhiễu chứa PII {}: {:?}",
                    sp.entity.label(),
                    s.text
                );
            }
        }
    }

    #[test]
    fn covers_every_default_entity() {
        let mut g = Generator::new(2026);
        let samples = g.samples(4000);
        let seen: std::collections::HashSet<Entity> = samples
            .iter()
            .flat_map(|s| s.spans.iter().map(|sp| sp.entity))
            .collect();
        for e in Entity::default_set() {
            assert!(seen.contains(&e), "chưa sinh mẫu nào cho {}", e.label());
        }
    }
}
