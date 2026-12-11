//! C ABI ổn định cho `vietpii`, dùng chung cho binding Go và Java.
//!
//! # Vì sao có crate này
//!
//! Python đi qua PyO3 và JS/TS đi qua WASM, vì mỗi hệ đó có một con đường
//! riêng tốt hơn C. Go và Java thì không: cả hai nói chuyện với thư viện native
//! qua C ABI. Viết hai tầng FFI riêng sẽ nhân đôi đúng loại lỗi khó tìm nhất
//! (vòng đời bộ nhớ, offset, panic băng qua biên), nên hai binding dùng chung
//! một tầng duy nhất, và tầng đó được test bằng `cargo test`.
//!
//! Đây là crate **duy nhất** trong kho được phép dùng `unsafe`; lõi `vietpii`
//! giữ nguyên `#![forbid(unsafe_code)]`.
//!
//! # Hợp đồng
//!
//! - **Không panic nào băng qua biên.** Mọi hàm bọc thân trong `catch_unwind`
//!   và trả về `VietpiiStatus`; `VietpiiStatus::Panic` nghĩa là đã bắt được.
//! - **Rust cấp thì Rust giải phóng.** Mỗi handle có hàm `*_free` riêng; không
//!   bao giờ gọi `free()` của C lên con trỏ của vietpii.
//! - **Chuỗi là con trỏ + độ dài**, không kết thúc NUL — xem
//!   `VietpiiStr`. Chuỗi mượn từ handle mất hiệu lực khi handle bị giải phóng.
//! - **Kết quả trả theo mảng**: một lần gọi lấy cả mảng, không phải mỗi phần
//!   tử một lần qua biên.
//! - **Offset có hai hệ**: `start`/`end` là byte UTF-8 (dùng cho Go),
//!   `utf16_start`/`utf16_end` là đơn vị mã UTF-16 (dùng cho Java).
//!
//! # Một lần dùng điển hình
//!
//! ```c
//! VietpiiEngine *e = NULL;
//! if (vietpii_engine_new_default(&e) != VIETPII_STATUS_OK) { /* ... */ }
//!
//! const char *t = "Anh Nguyễn Văn An gọi 0912345678";
//! VietpiiFindings *f = NULL;
//! vietpii_engine_analyze(e, (const uint8_t *)t, strlen(t), &f);
//!
//! const VietpiiFinding *items = vietpii_findings_data(f);
//! for (size_t i = 0; i < vietpii_findings_len(f); i++) {
//!     printf("%.*s\n", (int)items[i].entity.len, items[i].entity.ptr);
//! }
//!
//! vietpii_findings_free(f);
//! vietpii_engine_free(e);
//! ```

#![warn(missing_docs)]

mod abi;
mod engine;
mod entities;
mod error;
mod findings;
mod offsets;
mod redaction;
mod strings;

pub use abi::{VietpiiAbiInfo, vietpii_abi_info};
pub use engine::{
    VietpiiEngine, VietpiiEngineOptions, VietpiiOperator, VietpiiOperatorKind,
    vietpii_engine_analyze, vietpii_engine_entity_at, vietpii_engine_entity_len,
    vietpii_engine_free, vietpii_engine_new, vietpii_engine_new_default,
    vietpii_engine_options_default, vietpii_engine_redact, vietpii_operator_default,
};
pub use entities::{VietpiiEntityInfo, vietpii_entity_at, vietpii_entity_len};
pub use error::{VietpiiStatus, vietpii_last_error, vietpii_status_name};
pub use findings::{
    VietpiiFinding, VietpiiFindings, vietpii_findings_data, vietpii_findings_free,
    vietpii_findings_len, vietpii_findings_note,
};
pub use redaction::{
    VietpiiMapping, VietpiiRedaction, vietpii_redaction_free, vietpii_redaction_is_byte_exact,
    vietpii_redaction_is_fully_reversible, vietpii_redaction_mapping_data,
    vietpii_redaction_mapping_len, vietpii_redaction_restore_in, vietpii_redaction_text,
};
pub use strings::{VietpiiOwnedStr, VietpiiStr, vietpii_owned_str_free};

/// Phiên bản thư viện, ví dụ `0.1.0`. Chuỗi tĩnh.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_version() -> VietpiiStr {
    VietpiiStr::from_str(vietpii::VERSION)
}
