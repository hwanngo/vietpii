//! Errors returned by the library.
//!
//! Lỗi của thư viện.
//!
//! Thông điệp trong `#[error(...)]` viết bằng tiếng Anh, có chủ ý: chúng vượt
//! qua mọi binding — thành exception trong Python, error trong Go, throw trong
//! JavaScript, `vietpii_last_error` trong C — rồi rơi vào log và báo cáo lỗi
//! của người không hề chọn đọc tiếng Việt. Phần giải thích tiếng Việt nằm ở
//! rustdoc ngay dưới đây, nơi lập trình viên đọc mã sẽ thấy.
//!
//! Không viết song ngữ ngay trong chuỗi lỗi: một dòng dài gấp đôi làm **cả
//! hai** nhóm đọc chậm hơn, phình log, và làm giòn mọi phép so khớp chuỗi trong
//! test của người dùng.

/// An error raised while building or running an engine.
///
/// Lỗi khi dựng engine hoặc khi chạy.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No entity is enabled, so the engine would match nothing.
    ///
    /// Không bật thực thể nào — engine sẽ không tìm được gì cả. Thường là do
    /// truyền một danh sách rỗng vào `entities` thay vì bỏ trống để lấy bộ
    /// mặc định.
    #[error("no entity is enabled: the engine would match nothing")]
    NoEntities,

    /// The score threshold is outside `[0.0, 1.0]`.
    ///
    /// Ngưỡng điểm không hợp lệ. Ngưỡng là một xác suất, nên phải nằm trong
    /// `[0.0, 1.0]`; mặc định của thư viện là `0.40`.
    #[error("score threshold must be in [0.0, 1.0], got {0}")]
    BadThreshold(f32),

    /// A regular expression in user configuration failed to compile.
    ///
    /// Biểu thức chính quy trong cấu hình người dùng sai cú pháp.
    #[error("invalid regular expression")]
    Regex(#[from] regex::Error),

    /// Text could not be restored because the mapping does not fit it.
    ///
    /// Không khôi phục được văn bản vì bảng ánh xạ không khớp — thường là do
    /// bảng ánh xạ đến từ một lần che khác, hoặc văn bản đã bị sửa sau khi che.
    #[error("cannot restore: {0}")]
    Restore(String),

    /// The NER model failed to load or to run.
    ///
    /// Lỗi khi nạp hoặc chạy model NER. Chỉ có khi bật feature `ner`.
    #[cfg(feature = "ner")]
    #[error("NER model error: {0}")]
    Ner(String),
}

/// The library's result type.
///
/// Kết quả của thư viện.
pub type Result<T> = std::result::Result<T, Error>;
