//! Các bộ nhận diện.
//!
//! Mọi recognizer chạy trên cùng một [`Doc`], nên văn bản chỉ được chuẩn hóa,
//! quét từ khóa và tách token **một lần** cho cả bộ. Đó là lý do engine xử lý
//! được hàng chục MB mỗi giây ở chế độ chỉ-luật.
//!
//! Việc tách token không còn là một lượt riêng: nó đi **chung lượt** với chuẩn
//! hóa, vì cả hai duyệt đúng một dãy ký tự (xem
//! [`crate::normalize::TokenSpan`]). [`scan::words`] chỉ còn cắt lát theo biên
//! đã ghi lại.

mod address;
mod address_edges;
mod address_hamlets;
mod anchored_names;
mod numeric;
pub(crate) use numeric::{header_names, plain_date};
mod full_names;
pub(crate) mod pattern;
mod person;
mod placed_names;
pub(crate) use placed_names::opens_with_a_common_pair;
pub(crate) mod scan;

use crate::context::Context;
use crate::entity::Entity;
use crate::finding::Finding;
use crate::normalize::Normalized;

pub(crate) use scan::{DigitRun, Word, digit_runs, floor_boundary, words};

/// Một văn bản đã được tiền xử lý, dùng chung cho mọi recognizer.
pub(crate) struct Doc<'a> {
    /// Văn bản gốc. Mọi span trong kết quả đều tính trên chuỗi này.
    pub text: &'a str,
    /// Bản đã bỏ dấu, chữ thường, kèm ánh xạ về gốc.
    pub norm: &'a Normalized,
    /// Từ khóa ngữ cảnh đã tìm thấy, vị trí theo văn bản gốc.
    pub ctx: &'a Context,
    /// Các dãy chữ số đã tách.
    pub runs: &'a [DigitRun<'a>],
    /// Các token chữ/số đã tách.
    pub words: &'a [Word<'a>],
}

impl Doc<'_> {
    /// Dạng đã bỏ dấu + chữ thường của một đoạn, tính theo byte của văn bản **gốc**.
    ///
    /// Trả về slice của chuỗi đã chuẩn hóa sẵn: không chuẩn hóa lại và không cấp
    /// phát. Mọi recognizer soi ngữ cảnh đều đi qua đây, nên một `fold()` cấp
    /// phát ở chỗ này nhân lên theo số ứng viên.
    pub(crate) fn folded(&self, orig: std::ops::Range<usize>) -> &str {
        let hay = self.norm.text();
        let a = self.norm.from_original(orig.start).min(hay.len());
        let b = self.norm.from_original(orig.end).min(hay.len()).max(a);
        &hay[a..b]
    }
}

/// Một bộ nhận diện một hoặc nhiều loại thực thể.
pub(crate) trait Recognizer: Send + Sync {
    /// Tên, xuất hiện trong [`Finding::recognizer`].
    fn name(&self) -> &'static str;

    /// Những thực thể bộ này có thể sinh ra.
    fn entities(&self) -> &'static [Entity];

    /// Tìm và đẩy kết quả vào `out`.
    fn recognize(&self, doc: &Doc<'_>, out: &mut Vec<Finding>);
}

/// Toàn bộ recognizer có sẵn.
pub(crate) fn all() -> Vec<Box<dyn Recognizer>> {
    vec![
        Box::new(numeric::NumericRecognizer),
        Box::new(pattern::PatternRecognizer::new()),
        Box::new(person::PersonRecognizer),
        Box::new(address::AddressRecognizer),
    ]
}
