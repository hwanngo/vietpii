//! Mã lỗi và thông điệp lỗi gần nhất.
//!
//! Qua biên FFI không có `Result`, và một panic băng qua biên là hành vi không
//! xác định. Nên mọi hàm công khai của crate này trả về `VietpiiStatus` (hoặc
//! một giá trị dự phòng rõ ràng) và bọc thân hàm trong `catch_unwind`.

use crate::strings::VietpiiStr;
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Mã lỗi trả về từ mọi hàm có thể thất bại.
///
/// `0` là thành công; mọi giá trị khác là lỗi. Gọi
/// `vietpii_last_error()` để lấy thông điệp chi tiết.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VietpiiStatus {
    /// Thành công.
    Ok = 0,
    /// Một con trỏ bắt buộc là NULL.
    NullPointer = 1,
    /// Chuỗi vào không phải UTF-8 hợp lệ.
    InvalidUtf8 = 2,
    /// Tên thực thể không có trong thư viện.
    UnknownEntity = 3,
    /// Ngưỡng điểm ngoài khoảng [0.0, 1.0].
    BadThreshold = 4,
    /// Danh sách thực thể rỗng.
    NoEntities = 5,
    /// Cấu hình operator không hợp lệ.
    InvalidOperator = 6,
    /// Chỉ số ngoài phạm vi.
    OutOfRange = 7,
    /// Rust panic — đã bắt lại ở biên, không lan sang bên gọi.
    Panic = 8,
    /// Lỗi khác từ lõi.
    Internal = 9,
}

thread_local! {
    /// Thông điệp lỗi gần nhất **của luồng này**.
    ///
    /// Theo luồng, không toàn cục: hai luồng gọi song song thì mỗi luồng vẫn
    /// đọc được lỗi của chính nó.
    static LAST_ERROR: RefCell<String> = const { RefCell::new(String::new()) };
}

pub(crate) fn set_last_error(msg: impl Into<String>) {
    let msg = msg.into();
    LAST_ERROR.with(|e| *e.borrow_mut() = msg);
}

pub(crate) fn clear_last_error() {
    LAST_ERROR.with(|e| e.borrow_mut().clear());
}

/// Ghi lỗi rồi trả mã về.
pub(crate) fn fail(status: VietpiiStatus, msg: impl Into<String>) -> VietpiiStatus {
    set_last_error(msg);
    status
}

/// Chuyển lỗi của lõi thành mã FFI.
pub(crate) fn from_core(e: &vietpii::Error) -> VietpiiStatus {
    use vietpii::Error;
    match e {
        Error::NoEntities => VietpiiStatus::NoEntities,
        Error::BadThreshold(_) => VietpiiStatus::BadThreshold,
        _ => VietpiiStatus::Internal,
    }
}

/// Bọc thân hàm trả về `VietpiiStatus`.
pub(crate) fn guard(f: impl FnOnce() -> VietpiiStatus) -> VietpiiStatus {
    clear_last_error();
    // `AssertUnwindSafe`: sau một panic ta không đọc lại trạng thái nào có thể
    // đã bị hỏng — hàm trả về ngay, và bên gọi chỉ thấy mã lỗi.
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(s) => s,
        Err(_) => fail(VietpiiStatus::Panic, "vietpii panic; đã bắt lại ở biên FFI"),
    }
}

/// Bọc thân hàm trả về giá trị khác, với giá trị dự phòng khi panic.
pub(crate) fn guard_value<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(_) => {
            set_last_error("vietpii panic; đã bắt lại ở biên FFI");
            fallback
        }
    }
}

/// Thông điệp lỗi gần nhất trên luồng đang gọi.
///
/// Chuỗi có hiệu lực cho tới lần gọi hàm `vietpii_*` tiếp theo **trên cùng
/// luồng**; hãy copy nếu cần giữ lại. Trả về chuỗi rỗng khi chưa có lỗi.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_last_error() -> VietpiiStr {
    LAST_ERROR.with(|e| {
        let s = e.borrow();
        // SAFETY: chuỗi nằm trong thread-local của luồng này và chỉ bị ghi lại
        // bởi lần gọi `vietpii_*` kế tiếp cũng trên luồng này — chính là hợp
        // đồng đã ghi ở trên.
        VietpiiStr::from_str(&s)
    })
}

/// Tên hằng của một mã lỗi, để ghi log. Luôn trả về chuỗi tĩnh khác rỗng.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_status_name(status: VietpiiStatus) -> VietpiiStr {
    VietpiiStr::from_str(match status {
        VietpiiStatus::Ok => "OK",
        VietpiiStatus::NullPointer => "NULL_POINTER",
        VietpiiStatus::InvalidUtf8 => "INVALID_UTF8",
        VietpiiStatus::UnknownEntity => "UNKNOWN_ENTITY",
        VietpiiStatus::BadThreshold => "BAD_THRESHOLD",
        VietpiiStatus::NoEntities => "NO_ENTITIES",
        VietpiiStatus::InvalidOperator => "INVALID_OPERATOR",
        VietpiiStatus::OutOfRange => "OUT_OF_RANGE",
        VietpiiStatus::Panic => "PANIC",
        VietpiiStatus::Internal => "INTERNAL",
    })
}
