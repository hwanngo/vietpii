//! Kết quả của `analyze`, trả về theo mảng.
//!
//! Một lần `analyze` trên văn bản dài có thể ra hàng nghìn kết quả. Nếu bên gọi
//! phải gọi qua biên FFI vài lần cho mỗi kết quả thì chi phí biên lấn át cả
//! việc phát hiện. Nên handle giữ toàn bộ kết quả, và
//! `vietpii_findings_data()` trả về **một** con trỏ tới mảng liên tục: bên gọi
//! đọc hết trong một lượt.

use crate::error::{VietpiiStatus, guard_value};
use crate::offsets;
use crate::strings::VietpiiStr;
use vietpii::Finding;

/// Một thực thể PII đã phát hiện.
///
/// Mọi `VietpiiStr` trong struct này trỏ vào bộ nhớ của handle
/// `VietpiiFindings` đã sinh ra nó, và **mất hiệu lực khi handle được giải
/// phóng**. Hãy copy sang chuỗi của ngôn ngữ bạn trước khi gọi
/// `vietpii_findings_free()`.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VietpiiFinding {
    /// Nhãn ổn định, ví dụ `NATIONAL_ID`.
    pub entity: VietpiiStr,
    /// Recognizer nào tìm ra.
    pub recognizer: VietpiiStr,
    /// Đoạn văn bản gốc đã khớp.
    pub text: VietpiiStr,
    /// Dạng chuẩn hóa, hoặc `ptr == NULL` nếu không có.
    pub normalized: VietpiiStr,
    /// Byte UTF-8 bắt đầu, trên văn bản gốc.
    pub start: usize,
    /// Byte UTF-8 kết thúc (exclusive).
    pub end: usize,
    /// Đơn vị mã UTF-16 bắt đầu — dùng cái này với `String` của Java.
    pub utf16_start: usize,
    /// Đơn vị mã UTF-16 kết thúc (exclusive).
    pub utf16_end: usize,
    /// Số dòng giải thích; đọc bằng `vietpii_findings_note()`.
    pub note_count: usize,
    /// Độ tin cậy trong [0.0, 1.0].
    pub score: f32,
}

/// Chuỗi do handle sở hữu, để `VietpiiFinding` trỏ vào.
struct Owned {
    text: String,
    normalized: Option<String>,
    notes: Vec<String>,
}

/// Handle giữ kết quả của một lần `analyze`. Giải phóng bằng
/// `vietpii_findings_free()`.
pub struct VietpiiFindings {
    /// Giữ chuỗi sống. Không được sửa sau khi `items` đã trỏ vào: con trỏ trong
    /// `items` nhắm tới vùng đệm heap của từng `String` ở đây.
    owned: Vec<Owned>,
    items: Vec<VietpiiFinding>,
}

impl VietpiiFindings {
    pub(crate) fn new(text: &str, findings: Vec<Finding>) -> Self {
        let mut positions = Vec::with_capacity(findings.len() * 2);
        for f in &findings {
            positions.push(f.start);
            positions.push(f.end);
        }
        let u16s = offsets::to_utf16(text, &positions);

        // Hai pha, và thứ tự quan trọng: dựng xong toàn bộ `owned` trước, rồi
        // mới lấy con trỏ. Khi `Vec` nở ra nó di chuyển các `String`, nhưng
        // không di chuyển vùng đệm heap mà chúng trỏ tới — nên con trỏ lấy ở
        // pha hai vẫn đúng về sau.
        let meta: Vec<(&'static str, &'static str, usize, usize, f32)> = findings
            .iter()
            .map(|f| (f.entity.label(), f.recognizer, f.start, f.end, f.score))
            .collect();
        let owned: Vec<Owned> = findings
            .into_iter()
            .map(|f| Owned {
                text: f.text,
                normalized: f.normalized,
                notes: f.explanation,
            })
            .collect();

        let items = owned
            .iter()
            .zip(&meta)
            .enumerate()
            .map(
                |(i, (o, &(entity, recognizer, start, end, score)))| VietpiiFinding {
                    entity: VietpiiStr::from_str(entity),
                    recognizer: VietpiiStr::from_str(recognizer),
                    text: VietpiiStr::from_str(&o.text),
                    normalized: VietpiiStr::from_opt(o.normalized.as_deref()),
                    start,
                    end,
                    utf16_start: u16s[i * 2],
                    utf16_end: u16s[i * 2 + 1],
                    note_count: o.notes.len(),
                    score,
                },
            )
            .collect();

        Self { owned, items }
    }

    pub(crate) fn into_raw(self) -> *mut Self {
        Box::into_raw(Box::new(self))
    }
}

/// Số kết quả. `NULL` trả về 0.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_findings_len(h: *const VietpiiFindings) -> usize {
    if h.is_null() {
        return 0;
    }
    // SAFETY: `h` khác NULL và theo hợp đồng là handle còn hiệu lực.
    unsafe { &*h }.items.len()
}

/// Con trỏ tới mảng kết quả, dài `vietpii_findings_len()` phần tử.
///
/// Mảng và mọi chuỗi bên trong có hiệu lực cho tới khi gọi
/// `vietpii_findings_free()`. Trả về NULL nếu `h` là NULL hoặc không có kết quả.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_findings_data(h: *const VietpiiFindings) -> *const VietpiiFinding {
    if h.is_null() {
        return std::ptr::null();
    }
    // SAFETY: như trên.
    let f = unsafe { &*h };
    if f.items.is_empty() {
        std::ptr::null()
    } else {
        f.items.as_ptr()
    }
}

/// Dòng giải thích thứ `note` của kết quả thứ `index`.
///
/// Trả về `ptr == NULL` nếu chỉ số ngoài phạm vi.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_findings_note(
    h: *const VietpiiFindings,
    index: usize,
    note: usize,
) -> VietpiiStr {
    if h.is_null() {
        return VietpiiStr::NONE;
    }
    // SAFETY: như trên.
    let f = unsafe { &*h };
    match f.owned.get(index).and_then(|o| o.notes.get(note)) {
        Some(s) => VietpiiStr::from_str(s),
        None => VietpiiStr::NONE,
    }
}

/// Giải phóng handle. Gọi đúng một lần; `NULL` thì không làm gì.
///
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_findings_free(h: *mut VietpiiFindings) {
    if h.is_null() {
        return;
    }
    // SAFETY: hợp đồng ở trên — `h` là `Box::into_raw` của chính struct này.
    let _ = guard_value(VietpiiStatus::Panic, || {
        // SAFETY: hợp đồng ở trên — `h` là `Box::into_raw` của chính struct này.
        drop(unsafe { Box::from_raw(h) });
        VietpiiStatus::Ok
    });
}
