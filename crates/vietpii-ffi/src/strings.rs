//! Chuỗi qua biên FFI.
//!
//! Mọi chuỗi đi qua biên này là **con trỏ + độ dài byte**, không phải chuỗi kết
//! thúc bằng NUL. Lý do: văn bản người dùng có thể chứa byte `0`, và
//! `CString::new` sẽ thất bại đúng vào những dữ liệu thật hay gặp nhất trong
//! log. Byte trong `ptr[0..len]` luôn là UTF-8 hợp lệ.

use std::slice;
use std::str;

/// Chuỗi UTF-8 **do vietpii sở hữu**, chỉ cho đọc.
///
/// Hiệu lực gắn với handle đã sinh ra nó (xem từng hàm). Không bao giờ
/// `free()` con trỏ này. `ptr == NULL` nghĩa là "không có giá trị" (ví dụ
/// `normalized` của một kết quả không chuẩn hóa được), khác với chuỗi rỗng.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VietpiiStr {
    /// Byte đầu tiên, hoặc NULL nếu không có giá trị.
    pub ptr: *const u8,
    /// Số byte UTF-8. Không tính ký tự kết thúc — không có ký tự kết thúc.
    pub len: usize,
}

impl VietpiiStr {
    pub(crate) const NONE: Self = Self {
        ptr: std::ptr::null(),
        len: 0,
    };

    pub(crate) fn from_str(s: &str) -> Self {
        Self {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    pub(crate) fn from_opt(s: Option<&str>) -> Self {
        match s {
            Some(s) => Self::from_str(s),
            None => Self::NONE,
        }
    }
}

/// Chuỗi UTF-8 **do bên gọi sở hữu**, phải trả lại bằng
/// `vietpii_owned_str_free()`.
///
/// Dùng cho những chuỗi sinh ra tại chỗ và không gắn với handle nào. Giữ cả
/// `cap` để Rust giải phóng đúng khối đã cấp; đừng sửa ba trường này, và đừng
/// gọi `free()` của C lên `ptr` — bộ cấp phát của Rust có thể không phải malloc.
#[repr(C)]
#[derive(Debug)]
pub struct VietpiiOwnedStr {
    /// Byte đầu tiên, hoặc NULL nếu rỗng/thất bại.
    pub ptr: *mut u8,
    /// Số byte UTF-8.
    pub len: usize,
    /// Dung lượng khối đã cấp. Chỉ `vietpii_owned_str_free` dùng tới.
    pub cap: usize,
}

impl VietpiiOwnedStr {
    pub(crate) const EMPTY: Self = Self {
        ptr: std::ptr::null_mut(),
        len: 0,
        cap: 0,
    };

    pub(crate) fn new(s: String) -> Self {
        let mut bytes = s.into_bytes();
        let out = Self {
            ptr: bytes.as_mut_ptr(),
            len: bytes.len(),
            cap: bytes.capacity(),
        };
        std::mem::forget(bytes);
        out
    }
}

/// Trả lại một `VietpiiOwnedStr`. Gọi đúng một lần; `NULL` thì không làm gì.
///
/// # Safety
///
/// `s` phải là NULL hoặc trỏ tới một `VietpiiOwnedStr` do vietpii trả về và
/// chưa được giải phóng, với ba trường còn nguyên như lúc nhận.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_owned_str_free(s: *mut VietpiiOwnedStr) {
    if s.is_null() {
        return;
    }
    // SAFETY: hợp đồng ở trên — `s` trỏ tới struct do ta trả về, và `ptr/len/cap`
    // là của một `Vec<u8>` ta đã `forget`.
    let owned = unsafe { std::ptr::replace(s, VietpiiOwnedStr::EMPTY) };
    if owned.ptr.is_null() {
        return;
    }
    // SAFETY: dựng lại đúng `Vec` đã cấp, rồi để Rust drop nó.
    drop(unsafe { Vec::from_raw_parts(owned.ptr, owned.len, owned.cap) });
}

/// Đọc một chuỗi vào (con trỏ + độ dài) thành `&str`.
///
/// `len == 0` được coi là chuỗi rỗng, kể cả khi `ptr` là NULL — bên gọi hay
/// truyền con trỏ của một slice rỗng, và trong Go đó đúng là `nil`.
///
/// # Safety
///
/// Nếu `len > 0` thì `ptr[0..len]` phải đọc được và không bị thay đổi trong lúc
/// gọi.
pub(crate) unsafe fn input<'a>(ptr: *const u8, len: usize) -> Result<&'a str, ()> {
    if len == 0 {
        return Ok("");
    }
    if ptr.is_null() {
        return Err(());
    }
    // SAFETY: hợp đồng của hàm.
    let bytes = unsafe { slice::from_raw_parts(ptr, len) };
    str::from_utf8(bytes).map_err(|_| ())
}

/// Đọc một mảng chuỗi kết thúc bằng NUL (dùng cho cấu hình: nhãn thực thể,
/// allow-list). Những giá trị này ngắn và do lập trình viên viết ra, nên NUL
/// không phải vấn đề và `const char *` tiện hơn cho bên gọi.
///
/// # Safety
///
/// `ptr[0..len]` phải là mảng con trỏ đọc được, mỗi con trỏ khác NULL và trỏ
/// tới một chuỗi C kết thúc bằng NUL.
pub(crate) unsafe fn input_cstr_array<'a>(
    ptr: *const *const std::ffi::c_char,
    len: usize,
) -> Result<Vec<&'a str>, ()> {
    if len == 0 {
        return Ok(Vec::new());
    }
    if ptr.is_null() {
        return Err(());
    }
    // SAFETY: hợp đồng của hàm.
    let items = unsafe { slice::from_raw_parts(ptr, len) };
    let mut out = Vec::with_capacity(len);
    for &p in items {
        if p.is_null() {
            return Err(());
        }
        // SAFETY: hợp đồng của hàm — mỗi phần tử là chuỗi C hợp lệ.
        let c = unsafe { std::ffi::CStr::from_ptr(p) };
        out.push(c.to_str().map_err(|_| ())?);
    }
    Ok(out)
}
