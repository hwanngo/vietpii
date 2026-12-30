//! Engine: con trỏ mờ, tạo và hủy tường minh.

use crate::error::{VietpiiStatus, fail, from_core, guard, guard_value};
use crate::findings::VietpiiFindings;
use crate::redaction::VietpiiRedaction;
use crate::strings::{VietpiiStr, input, input_cstr_array};
use std::ffi::c_char;
use std::str::FromStr;
use vietpii::{Engine, Entity, Operator};

/// Engine phát hiện PII. Con trỏ mờ: bên gọi không bao giờ đọc vào bên trong.
///
/// Dựng bằng `vietpii_engine_new_default()` hoặc `vietpii_engine_new()`, hủy
/// bằng `vietpii_engine_free()`. Một handle dùng được **song song từ nhiều
/// luồng** (chỉ gọi hàm `analyze`/`redact`, không có hàm nào sửa engine).
pub struct VietpiiEngine {
    inner: Engine,
    /// Nhãn các thực thể đang bật, đã sắp xếp — để trả ra ổn định.
    entity_labels: Vec<&'static str>,
}

// Hợp đồng "dùng được từ nhiều luồng" ở trên chỉ đúng khi lõi còn `Sync`. Nếu
// một ngày `Engine` mất `Sync` thì dòng này không biên dịch được, thay vì tài
// liệu âm thầm trở thành lời hứa sai.
const _: fn() = || {
    fn assert_sync<T: Sync + Send>() {}
    assert_sync::<Engine>();
};

/// Tùy chọn khi dựng engine. Mọi trường đều có thể bỏ trống.
#[repr(C)]
#[derive(Debug)]
pub struct VietpiiEngineOptions {
    /// Mảng nhãn thực thể (chuỗi C kết thúc NUL), ví dụ `{"PHONE", "EMAIL"}`.
    /// NULL hoặc `entities_len == 0` nghĩa là dùng bộ mặc định.
    pub entities: *const *const c_char,
    /// Số phần tử của `entities`.
    pub entities_len: usize,
    /// Mảng giá trị không bao giờ che (hotline, email hỗ trợ).
    pub allow_list: *const *const c_char,
    /// Số phần tử của `allow_list`.
    pub allow_list_len: usize,
    /// Ngưỡng điểm trong [0.0, 1.0]. Giá trị **âm** nghĩa là dùng mặc định.
    pub threshold: f32,
}

/// Tùy chọn mặc định: bộ thực thể mặc định, ngưỡng mặc định, không allow-list.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_engine_options_default() -> VietpiiEngineOptions {
    VietpiiEngineOptions {
        entities: std::ptr::null(),
        entities_len: 0,
        allow_list: std::ptr::null(),
        allow_list_len: 0,
        threshold: -1.0,
    }
}

/// Cách thay thế giá trị khi che.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VietpiiOperatorKind {
    /// Thay bằng nhãn loại, ví dụ `<PHONE>`.
    Label = 0,
    /// Bỏ hẳn đoạn văn bản.
    Remove = 1,
    /// Che bằng ký tự, giữ lại `keep_last` ký tự cuối.
    Mask = 2,
    /// Thay bằng HMAC rút gọn — cần `key`.
    Hash = 3,
    /// Thay bằng bí danh nhất quán, ví dụ `<PHONE_1>`.
    Pseudonymize = 4,
}

/// Cấu hình operator. Trường nào không thuộc `kind` thì bị bỏ qua.
#[repr(C)]
#[derive(Debug)]
pub struct VietpiiOperator {
    /// Loại operator.
    pub kind: VietpiiOperatorKind,
    /// `Mask`: giữ lại bao nhiêu ký tự cuối.
    pub keep_last: usize,
    /// `Mask`: ký tự che, dạng Unicode scalar value. `0` nghĩa là `*`.
    pub mask_char: u32,
    /// `Hash`, `Pseudonymize`: khóa. NULL = không có khóa (`Hash` sẽ lỗi).
    pub key: *const u8,
    /// Số byte của `key`.
    pub key_len: usize,
    /// `Hash`: độ dài chuỗi hex trong nhãn. `0` nghĩa là 8.
    pub hash_len: usize,
}

/// Operator mặc định: bí danh nhất quán, không khóa.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_operator_default() -> VietpiiOperator {
    VietpiiOperator {
        kind: VietpiiOperatorKind::Pseudonymize,
        keep_last: 4,
        mask_char: 0,
        key: std::ptr::null(),
        key_len: 0,
        hash_len: 0,
    }
}

/// Đọc cấu hình operator. Tách riêng để `cargo test` kiểm được phần logic.
///
/// # Safety
///
/// `op.key[0..op.key_len]` phải đọc được nếu `key_len > 0`.
unsafe fn read_operator(op: &VietpiiOperator) -> Result<Operator, String> {
    let key = if op.key_len == 0 {
        // Có con trỏ mà dài 0 là một khóa rỗng, không phải "không có khóa".
        if !op.key.is_null() {
            return Err("the HMAC key must not be empty".into());
        }
        None
    } else if op.key.is_null() {
        return Err("key là NULL nhưng key_len > 0".into());
    } else {
        // SAFETY: hợp đồng của hàm.
        Some(unsafe { std::slice::from_raw_parts(op.key, op.key_len) }.to_vec())
    };
    Ok(match op.kind {
        VietpiiOperatorKind::Label => Operator::Label,
        VietpiiOperatorKind::Remove => Operator::Remove,
        // Số âm của Go hay Java thành một `size_t` khổng lồ, tức "giữ lại tất cả".
        VietpiiOperatorKind::Mask if op.keep_last > i32::MAX as usize => {
            return Err(format!(
                "keep_last is out of range: {}",
                op.keep_last as isize
            ));
        }
        VietpiiOperatorKind::Mask => Operator::Mask {
            keep_last: op.keep_last,
            ch: match op.mask_char {
                0 => '*',
                c => char::from_u32(c)
                    .ok_or_else(|| format!("mask_char {c} không phải Unicode scalar value"))?,
            },
        },
        VietpiiOperatorKind::Hash => Operator::Hash {
            key: key.ok_or_else(|| "operator Hash cần key".to_string())?,
            len: match op.hash_len {
                0 => 8,
                n => n,
            },
        },
        VietpiiOperatorKind::Pseudonymize => Operator::Pseudonymize { key },
    })
}

fn sorted_labels(e: &Engine) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = e.entities().iter().map(|x| x.label()).collect();
    v.sort_unstable();
    v
}

/// Dựng engine mặc định: chỉ-luật, bộ thực thể mặc định, không đọc file nào.
///
/// # Safety
///
/// `out` phải trỏ tới một con trỏ ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_new_default(out: *mut *mut VietpiiEngine) -> VietpiiStatus {
    guard(|| {
        if out.is_null() {
            return fail(VietpiiStatus::NullPointer, "out là NULL");
        }
        let inner = Engine::rules_only();
        let e = VietpiiEngine {
            entity_labels: sorted_labels(&inner),
            inner,
        };
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(Box::into_raw(Box::new(e))) };
        VietpiiStatus::Ok
    })
}

/// Dựng engine theo `options`.
///
/// Khi trả về lỗi, `*out` không bị ghi. Dùng
/// `vietpii_last_error()` để biết chi tiết.
///
/// # Safety
///
/// `options` phải trỏ tới một `VietpiiEngineOptions` hợp lệ, với các mảng con
/// trỏ bên trong đọc được đúng độ dài đã khai; `out` ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_new(
    options: *const VietpiiEngineOptions,
    out: *mut *mut VietpiiEngine,
) -> VietpiiStatus {
    guard(|| {
        if out.is_null() {
            return fail(VietpiiStatus::NullPointer, "out là NULL");
        }
        if options.is_null() {
            // SAFETY: `out` đã kiểm tra khác NULL.
            return unsafe { vietpii_engine_new_default(out) };
        }
        // SAFETY: hợp đồng của hàm.
        let opts = unsafe { &*options };

        let mut b = Engine::builder();
        if opts.entities_len > 0 {
            // SAFETY: hợp đồng của hàm.
            let labels = match unsafe { input_cstr_array(opts.entities, opts.entities_len) } {
                Ok(v) => v,
                Err(()) => {
                    return fail(
                        VietpiiStatus::InvalidUtf8,
                        "entities chứa con trỏ NULL hoặc chuỗi không phải UTF-8",
                    );
                }
            };
            let mut parsed = Vec::with_capacity(labels.len());
            for l in labels {
                match Entity::from_str(l) {
                    Ok(e) => parsed.push(e),
                    Err(_) => {
                        return fail(
                            VietpiiStatus::UnknownEntity,
                            format!("không có thực thể nào tên `{l}`"),
                        );
                    }
                }
            }
            b = b.entities(parsed);
        }
        if opts.allow_list_len > 0 {
            // SAFETY: hợp đồng của hàm.
            let v = match unsafe { input_cstr_array(opts.allow_list, opts.allow_list_len) } {
                Ok(v) => v,
                Err(()) => {
                    return fail(
                        VietpiiStatus::InvalidUtf8,
                        "allow_list chứa con trỏ NULL hoặc chuỗi không phải UTF-8",
                    );
                }
            };
            b = b.allow_list(v);
        }
        // NaN không phải số âm, nên phải tới tay lõi để bị từ chối.
        if opts.threshold >= 0.0 || opts.threshold.is_nan() {
            b = b.threshold(opts.threshold);
        }

        let inner = match b.build() {
            Ok(e) => e,
            Err(e) => return fail(from_core(&e), e.to_string()),
        };
        let e = VietpiiEngine {
            entity_labels: sorted_labels(&inner),
            inner,
        };
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(Box::into_raw(Box::new(e))) };
        VietpiiStatus::Ok
    })
}

/// Số thực thể engine này đang bật.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_entity_len(h: *const VietpiiEngine) -> usize {
    if h.is_null() {
        return 0;
    }
    // SAFETY: `h` khác NULL và theo hợp đồng là handle còn hiệu lực.
    unsafe { &*h }.entity_labels.len()
}

/// Nhãn thực thể thứ `index` (đã sắp theo thứ tự chữ cái).
///
/// Chuỗi là tĩnh: hiệu lực suốt đời tiến trình, kể cả sau khi engine bị hủy.
/// `ptr == NULL` nếu chỉ số ngoài phạm vi.
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa giải phóng.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_entity_at(
    h: *const VietpiiEngine,
    index: usize,
) -> VietpiiStr {
    if h.is_null() {
        return VietpiiStr::NONE;
    }
    // SAFETY: như trên.
    match unsafe { &*h }.entity_labels.get(index) {
        Some(s) => VietpiiStr::from_str(s),
        None => VietpiiStr::NONE,
    }
}

/// Phát hiện PII trong `text[0..text_len]`.
///
/// Kết quả ghi vào `*out` dưới dạng handle; đọc bằng
/// `vietpii_findings_data()` và giải phóng bằng
/// `vietpii_findings_free()`.
///
/// # Safety
///
/// `h` là handle còn hiệu lực; `text[0..text_len]` đọc được và là UTF-8;
/// `out` ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_analyze(
    h: *const VietpiiEngine,
    text: *const u8,
    text_len: usize,
    out: *mut *mut VietpiiFindings,
) -> VietpiiStatus {
    guard(|| {
        if h.is_null() || out.is_null() {
            return fail(VietpiiStatus::NullPointer, "engine hoặc out là NULL");
        }
        // SAFETY: đã loại NULL; hợp đồng của hàm lo phần còn lại.
        let e = unsafe { &*h };
        // SAFETY: hợp đồng của hàm.
        let s = match unsafe { input(text, text_len) } {
            Ok(s) => s,
            Err(()) => return fail(VietpiiStatus::InvalidUtf8, "text không phải UTF-8 hợp lệ"),
        };
        let findings = VietpiiFindings::new(s, e.inner.analyze(s));
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(findings.into_raw()) };
        VietpiiStatus::Ok
    })
}

/// Che PII trong `text[0..text_len]` theo `op`.
///
/// `op == NULL` nghĩa là `vietpii_operator_default()`.
///
/// # Safety
///
/// `h` là handle còn hiệu lực; `text[0..text_len]` đọc được và là UTF-8; `op`
/// là NULL hoặc trỏ tới một `VietpiiOperator` hợp lệ; `out` ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_redact(
    h: *const VietpiiEngine,
    text: *const u8,
    text_len: usize,
    op: *const VietpiiOperator,
    out: *mut *mut VietpiiRedaction,
) -> VietpiiStatus {
    guard(|| {
        if h.is_null() || out.is_null() {
            return fail(VietpiiStatus::NullPointer, "engine hoặc out là NULL");
        }
        // SAFETY: đã loại NULL; hợp đồng của hàm lo phần còn lại.
        let e = unsafe { &*h };
        // SAFETY: hợp đồng của hàm.
        let s = match unsafe { input(text, text_len) } {
            Ok(s) => s,
            Err(()) => return fail(VietpiiStatus::InvalidUtf8, "text không phải UTF-8 hợp lệ"),
        };
        let fallback = vietpii_operator_default();
        // SAFETY: hợp đồng của hàm — `op` là NULL hoặc struct hợp lệ.
        let op_ref = if op.is_null() {
            &fallback
        } else {
            // SAFETY: đã loại NULL ở nhánh trên; hợp đồng của hàm bảo đảm `op`
            // trỏ tới một `VietpiiOperator` hợp lệ.
            unsafe { &*op }
        };
        // SAFETY: `key` đọc được theo hợp đồng của `VietpiiOperator`.
        let operator = match unsafe { read_operator(op_ref) } {
            Ok(o) => o,
            Err(msg) => return fail(VietpiiStatus::InvalidOperator, msg),
        };
        let r = VietpiiRedaction::new(s, e.inner.redact(s, &operator));
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(r.into_raw()) };
        VietpiiStatus::Ok
    })
}

/// Hủy engine. Gọi đúng một lần; `NULL` thì không làm gì.
///
/// Handle của `analyze`/`redact` **không** phụ thuộc vào engine: hủy engine
/// trước khi đọc chúng vẫn an toàn.
///
/// # Safety
///
/// `h` phải là NULL hoặc một handle do vietpii trả về và chưa hủy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_engine_free(h: *mut VietpiiEngine) {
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

    fn op(kind: VietpiiOperatorKind) -> VietpiiOperator {
        VietpiiOperator {
            kind,
            keep_last: 4,
            mask_char: 0,
            key: std::ptr::null(),
            key_len: 0,
            hash_len: 0,
        }
    }

    #[test]
    fn hash_without_key_is_rejected() {
        // Không panic, không nhận khóa rỗng: phải là lỗi rõ ràng.
        let e = unsafe { read_operator(&op(VietpiiOperatorKind::Hash)) };
        assert!(e.is_err());
    }

    #[test]
    fn mask_char_zero_means_star() {
        let got = unsafe { read_operator(&op(VietpiiOperatorKind::Mask)) }.unwrap();
        assert!(matches!(got, Operator::Mask { ch: '*', .. }));
    }

    #[test]
    fn invalid_mask_char_is_rejected() {
        let mut o = op(VietpiiOperatorKind::Mask);
        o.mask_char = 0xD800; // nửa surrogate: không phải scalar value
        assert!(unsafe { read_operator(&o) }.is_err());
    }

    #[test]
    fn key_len_without_key_is_rejected() {
        let mut o = op(VietpiiOperatorKind::Pseudonymize);
        o.key_len = 4;
        assert!(unsafe { read_operator(&o) }.is_err());
    }

    #[test]
    fn an_empty_key_is_rejected() {
        for kind in [VietpiiOperatorKind::Hash, VietpiiOperatorKind::Pseudonymize] {
            let mut o = op(kind);
            o.key = b"".as_ptr();
            assert!(unsafe { read_operator(&o) }.is_err());
        }
    }

    #[test]
    fn a_negative_keep_last_is_rejected() {
        let mut o = op(VietpiiOperatorKind::Mask);
        for n in [usize::MAX, -5_i32 as u32 as usize] {
            o.keep_last = n;
            assert!(unsafe { read_operator(&o) }.is_err(), "{n}");
        }
    }

    #[test]
    fn default_operator_is_pseudonymize() {
        let got = unsafe { read_operator(&vietpii_operator_default()) }.unwrap();
        assert!(matches!(got, Operator::Pseudonymize { key: None }));
    }
}
