//! Detect and redact personal data (PII) in Vietnamese text.
//!
//! Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.
//!
//! `vietpii` recognises **20 entity kinds, 18 of them redacted by default**:
//! national ID, tax ID, the old 9-digit ID card, passport, phone, email, IP
//! address, bank card and account numbers, licence plate, person names and
//! addresses.
//!
//! Nhận diện 20 loại thực thể, trong đó 18 loại được che sẵn. Hai con số này có
//! test giữ cho khớp code (`doc_counts_match_the_crate_docs` trong `entity.rs`):
//! thêm một `Entity` mà quên sửa dòng này thì test đỏ.
//!
//! # Rules only by default / Chế độ chỉ-luật
//!
//! The default engine **loads no model and reads no file**, so it runs inside
//! WebAssembly, in a serverless function, or on a small machine. Enable the
//! `ner` feature to add an ONNX model for person names and addresses.
//!
//! Mặc định engine không cần model và không đọc file.
//!
//! ```
//! use vietpii::{Engine, Entity, Operator};
//!
//! let engine = Engine::rules_only();
//!
//! let found = engine.analyze("Anh Nguyễn Văn An, CCCD 001199012345, SĐT 0912345678");
//! let kinds: Vec<Entity> = found.iter().map(|f| f.entity).collect();
//! assert!(kinds.contains(&Entity::NationalId));
//! assert!(kinds.contains(&Entity::Phone));
//! assert!(kinds.contains(&Entity::Person));
//!
//! let out = engine.redact(
//!     "CCCD 001199012345 của tôi",
//!     &Operator::Pseudonymize { key: None },
//! );
//! assert_eq!(out.text, "CCCD <NATIONAL_ID_1> của tôi");
//! assert_eq!(out.restore(), "CCCD 001199012345 của tôi");
//! ```
//!
//! # Using it with an LLM / Dùng với LLM
//!
//! [`Operator::Pseudonymize`] gives each value a stable alias, so the model can
//! still tell two people apart; once it answers, [`Redaction::restore_in`] puts
//! the real values back on your side of the boundary.
//!
//! Bí danh nhất quán, nên model vẫn phân biệt được hai người khác nhau; sau khi
//! model trả lời, giá trị thật được đưa trở lại ở phía bạn.
//!
//! # Warning / Cảnh báo
//!
//! This is **a technical tool, not legal advice**. Using it does not by itself
//! make a system compliant with Vietnam's personal data protection law
//! (91/2025/QH15) or decree 356/2025/NĐ-CP. No recognizer reaches 100% recall:
//! measure it on your own data before trusting it.
//!
//! Đây là công cụ kỹ thuật, không phải tư vấn pháp lý. Không recognizer nào đạt
//! recall 100%; hãy đo trên dữ liệu của chính bạn trước khi tin vào nó.
//!
//! Trạng thái đối chiếu từng quy tắc với văn bản gốc nằm ở `docs/verification.md`.

#![doc(
    html_logo_url = "https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg",
    html_favicon_url = "https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg"
)]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![doc(test(attr(deny(warnings))))]

mod context;
mod cooccurrence;
mod delimited;
mod disguise;
mod engine;
mod finding;
mod listed_births;
mod named_codes;
mod recognizers;
mod siblings;
mod topics;

pub mod data;
pub mod entity;
pub mod error;
pub mod normalize;
pub mod operators;
#[cfg(test)]
mod profile;
pub mod validate;

#[cfg(feature = "ner")]
pub mod ner;

pub use engine::{DEFAULT_THRESHOLD, Engine, EngineBuilder, NerEngine};
pub use entity::{Entity, Sensitivity};
pub use error::{Error, Result};
pub use finding::Finding;
pub use operators::{Mapping, Operator, Redaction};

/// Phiên bản crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
