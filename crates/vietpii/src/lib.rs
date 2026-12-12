//! Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.
//!
//! `vietpii` nhận diện 19 loại thực thể, trong đó 17 loại được che sẵn: số định
//! danh cá nhân, mã số thuế, CMND 9 số, hộ chiếu, số điện thoại, email, IP, số
//! thẻ và số tài khoản ngân hàng, biển số xe, tên người và địa chỉ.
//!
//! Hai con số trên có test giữ cho khớp code (`doc_counts_match_the_crate_docs`
//! trong `entity.rs`): thêm một `Entity` mà quên sửa dòng này thì test đỏ.
//!
//! # Chế độ chỉ-luật
//!
//! Mặc định engine **không cần model và không đọc file**: nó chạy được trong
//! WASM, trong hàm serverless, trên máy yếu. Bật feature `ner` để thêm model
//! ONNX cho tên người và địa chỉ.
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
//! # Dùng với LLM
//!
//! [`Operator::Pseudonymize`] cho bí danh nhất quán, nên model vẫn phân biệt được
//! hai người khác nhau; sau khi model trả lời, [`Redaction::restore_in`] đưa giá
//! trị thật trở lại ở phía bạn.
//!
//! # Cảnh báo
//!
//! Đây là **công cụ kỹ thuật, không phải tư vấn pháp lý**. Dùng thư viện này
//! không tự làm hệ thống của bạn tuân thủ Luật Bảo vệ dữ liệu cá nhân
//! 91/2025/QH15 hay Nghị định 356/2025/NĐ-CP. Không recognizer nào đạt recall
//! 100%; hãy đo trên dữ liệu của chính bạn trước khi tin vào nó.
//!
//! Trạng thái đối chiếu từng quy tắc với văn bản gốc nằm ở `docs/verification.md`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![doc(test(attr(deny(warnings))))]

mod context;
mod engine;
mod finding;
mod recognizers;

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
