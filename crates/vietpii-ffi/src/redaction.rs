//! Kết quả của `redact`.

use crate::error::{VietpiiStatus, fail, guard, guard_value};
use crate::offsets;
use crate::strings::{VietpiiOwnedStr, VietpiiStr, input};
use vietpii::Redaction;

/// Một giá trị đã bị thay thế, cùng vị trí của nó trong văn bản **gốc**.
///
/// Mọi `VietpiiStr` trỏ vào bộ nhớ của handle `VietpiiRedaction` và mất
/// hiệu lực khi handle được giải phóng.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VietpiiMapping {
    /// Chuỗi đã chèn vào văn bản đã che, ví dụ `<PHONE_1>`.
    pub placeholder: VietpiiStr,
    /// Giá trị gốc.
    pub original: VietpiiStr,
    /// Nhãn thực thể.
    pub entity: VietpiiStr,
    /// Byte UTF-8 bắt đầu, trên văn bản **gốc**.
    pub start: usize,
    /// Byte UTF-8 kết thúc (exclusive), trên văn bản gốc.
    pub end: usize,
    /// Đơn vị mã UTF-16 bắt đầu, trên văn bản gốc.
    pub utf16_start: usize,
    /// Đơn vị mã UTF-16 kết thúc (exclusive), trên văn bản gốc.
    pub utf16_end: usize,
    /// 1 nếu khôi phục lại được từ nhãn này.
    pub restorable: u8,
}

struct Owned {
    placeholder: String,
    original: String,
}

/// Handle giữ kết quả một lần `redact`. Giải phóng bằng
/// `vietpii_redaction_free()`.
pub struct VietpiiRedaction {
    text: String,
    /// Chỉ để giữ chuỗi sống cho `items` trỏ vào; không ai đọc trực tiếp.
    #[allow(
        dead_code,
        reason = "con trỏ trong `items` trỏ vào vùng đệm của các String ở đây"
    )]
    owned: Vec<Owned>,
    items: Vec<VietpiiMapping>,
    fully_reversible: u8,
    byte_exact: u8,
    /// Giữ lại để `restore_in` gọi được logic của lõi.
    core: Redaction,
}

impl VietpiiRedaction {
    pub(crate) fn new(original_text: &str, r: Redaction) -> Self {
        let mut positions = Vec::with_capacity(r.mapping.len() * 2);
        for m in &r.mapping {
            positions.push(m.start);
            positions.push(m.end);
        }
        let u16s = offsets::to_utf16(original_text, &positions);

        let fully_reversible = u8::from(r.is_fully_reversible());
        let byte_exact = u8::from(r.is_byte_exact());

        let meta: Vec<(&'static str, usize, usize, u8)> = r
            .mapping
            .iter()
            .map(|m| (m.entity.label(), m.start, m.end, u8::from(m.restorable)))
            .collect();
        // Cùng lý do hai pha như ở `findings.rs`: dựng xong chuỗi, rồi mới lấy
        // con trỏ.
        let owned: Vec<Owned> = r
            .mapping
            .iter()
            .map(|m| Owned {
                placeholder: m.placeholder.clone(),
                original: m.original.clone(),
            })
            .collect();

        let items = owned
            .iter()
            .zip(&meta)
            .enumerate()
            .map(
                |(i, (o, &(entity, start, end, restorable)))| VietpiiMapping {
                    placeholder: VietpiiStr::from_str(&o.placeholder),
                    original: VietpiiStr::from_str(&o.original),
                    entity: VietpiiStr::from_str(entity),
                    start,
                    end,
                    utf16_start: u16s[i * 2],
                    utf16_end: u16s[i * 2 + 1],
                    restorable,
                },
            )
            .collect();

        Self {
            text: r.text.clone(),
            owned,
            items,
            fully_reversible,
            byte_exact,
            core: r,
        }
    }

    pub(crate) fn into_raw(self) -> *mut Self {
        Box::into_raw(Box::new(self))
    }
}

/// Văn bản đã che. Hiệu lực tới khi gọi `vietpii_redaction_free()`.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_text(h: *const VietpiiRedaction) -> VietpiiStr {
    if h.is_null() {
        return VietpiiStr::NONE;
    }
    // SAFETY: `h` khác NULL và theo hợp đồng là handle còn hiệu lực.
    VietpiiStr::from_str(&unsafe { &*h }.text)
}

/// Số mục trong bảng ánh xạ.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_mapping_len(h: *const VietpiiRedaction) -> usize {
    if h.is_null() {
        return 0;
    }
    // SAFETY: như trên.
    unsafe { &*h }.items.len()
}

/// Con trỏ tới mảng ánh xạ, dài `vietpii_redaction_mapping_len()` phần tử.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_mapping_data(
    h: *const VietpiiRedaction,
) -> *const VietpiiMapping {
    if h.is_null() {
        return std::ptr::null();
    }
    // SAFETY: như trên.
    let r = unsafe { &*h };
    if r.items.is_empty() {
        std::ptr::null()
    } else {
        r.items.as_ptr()
    }
}

/// 1 nếu mọi giá trị đều khôi phục lại được.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_is_fully_reversible(h: *const VietpiiRedaction) -> u8 {
    if h.is_null() {
        return 0;
    }
    // SAFETY: như trên.
    unsafe { &*h }.fully_reversible
}

/// 1 nếu khôi phục sẽ ra đúng văn bản gốc từng byte.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_is_byte_exact(h: *const VietpiiRedaction) -> u8 {
    if h.is_null() {
        return 0;
    }
    // SAFETY: như trên.
    unsafe { &*h }.byte_exact
}

/// Khôi phục nhãn trong `text` về giá trị gốc, dùng bảng ánh xạ của `h`.
///
/// Truyền `text_len == 0` để khôi phục chính văn bản đã che. Kết quả ghi vào
/// `out` và phải trả lại bằng
/// `vietpii_owned_str_free()`.
///
/// # Safety
///
/// `h` là handle còn hiệu lực; `text[0..text_len]` đọc được; `out` trỏ tới một
/// `VietpiiOwnedStr` ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_restore_in(
    h: *const VietpiiRedaction,
    text: *const u8,
    text_len: usize,
    out: *mut VietpiiOwnedStr,
) -> VietpiiStatus {
    guard(|| {
        if h.is_null() || out.is_null() {
            return fail(VietpiiStatus::NullPointer, "handle hoặc out là NULL");
        }
        // SAFETY: đã loại NULL; hợp đồng của hàm lo phần còn lại.
        let r = unsafe { &*h };
        // SAFETY: hợp đồng của hàm.
        let input_text = match unsafe { input(text, text_len) } {
            Ok(s) => s,
            Err(()) => return fail(VietpiiStatus::InvalidUtf8, "text không phải UTF-8 hợp lệ"),
        };
        let restored = if text_len == 0 {
            r.core.restore()
        } else {
            r.core.restore_in(input_text)
        };
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(VietpiiOwnedStr::new(restored)) };
        VietpiiStatus::Ok
    })
}

/// Giải phóng handle. Gọi đúng một lần; `NULL` thì không làm gì.
///
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_redaction_free(h: *mut VietpiiRedaction) {
    if h.is_null() {
        return;
    }
    let _ = guard_value(VietpiiStatus::Panic, || {
        // SAFETY: hợp đồng ở trên.
        drop(unsafe { Box::from_raw(h) });
        VietpiiStatus::Ok
    });
}

#[cfg(test)]
// Hợp đồng an toàn của từng hàm nằm ngay trên khai báo của nó; nhắc lại
// trên mỗi dòng test là tiếng ồn.
#[allow(clippy::undocumented_unsafe_blocks)]
mod tests {
    use super::*;
    use vietpii::{Engine, Operator};

    /// Vị trí trong ánh xạ phải là vị trí trên văn bản **gốc**, không phải trên
    /// văn bản đã che — đây là chỗ dễ lẫn nhất của cả tầng này.
    #[test]
    fn mapping_offsets_are_on_the_original_text() {
        let text = "Anh Nguyễn Văn An gọi 0912345678";
        let r = Engine::rules_only().redact(text, &Operator::Label);
        let h = VietpiiRedaction::new(text, r);
        let phone = h
            .items
            .iter()
            .enumerate()
            .find(|(i, _)| h.owned[*i].original == "0912345678")
            .map(|(_, m)| m)
            .expect("phải tìm được số điện thoại");
        assert_eq!(phone.start, text.find("0912").unwrap());
        assert_eq!(phone.utf16_start, 22);
    }
}
