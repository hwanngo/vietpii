//! Lỗi của thư viện.

/// Lỗi khi dựng engine hoặc khi chạy.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Không bật thực thể nào.
    #[error("danh sách thực thể rỗng: engine sẽ không tìm gì cả")]
    NoEntities,

    /// Ngưỡng điểm không hợp lệ.
    #[error("ngưỡng điểm phải nằm trong [0.0, 1.0], nhận được {0}")]
    BadThreshold(f32),

    /// Biểu thức chính quy trong cấu hình người dùng sai.
    #[error("biểu thức chính quy không hợp lệ")]
    Regex(#[from] regex::Error),

    /// Không khôi phục được văn bản vì bảng ánh xạ không khớp.
    #[error("không khôi phục được: {0}")]
    Restore(String),

    /// Lỗi khi nạp hoặc chạy model NER.
    #[cfg(feature = "ner")]
    #[error("lỗi model NER: {0}")]
    Ner(String),
}

/// Kết quả của thư viện.
pub type Result<T> = std::result::Result<T, Error>;
