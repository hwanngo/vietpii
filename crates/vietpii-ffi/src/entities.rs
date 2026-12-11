//! Danh mục loại thực thể, để binding tự sinh tài liệu và kiểm tra tên.

use crate::error::{VietpiiStatus, fail, guard};
use crate::strings::VietpiiStr;
use vietpii::{Entity, Sensitivity};

/// Mô tả một loại thực thể. Mọi chuỗi là tĩnh, hiệu lực suốt đời tiến trình.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VietpiiEntityInfo {
    /// Nhãn ổn định, ví dụ `NATIONAL_ID`.
    pub label: VietpiiStr,
    /// Mô tả tiếng Việt.
    pub description: VietpiiStr,
    /// `sensitive`, `basic` hoặc `not_personal`.
    pub sensitivity: VietpiiStr,
    /// 1 nếu nằm trong bộ bật sẵn.
    pub in_default_set: u8,
}

/// Số loại thực thể thư viện biết.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_entity_len() -> usize {
    Entity::ALL.len()
}

/// Mô tả loại thực thể thứ `index`.
///
/// # Safety
///
/// `out` phải trỏ tới một `VietpiiEntityInfo` ghi được.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vietpii_entity_at(
    index: usize,
    out: *mut VietpiiEntityInfo,
) -> VietpiiStatus {
    guard(|| {
        if out.is_null() {
            return fail(VietpiiStatus::NullPointer, "out là NULL");
        }
        let Some(&e) = Entity::ALL.get(index) else {
            return fail(
                VietpiiStatus::OutOfRange,
                format!("index {index} vượt {}", Entity::ALL.len()),
            );
        };
        let info = VietpiiEntityInfo {
            label: VietpiiStr::from_str(e.label()),
            description: VietpiiStr::from_str(e.description()),
            sensitivity: VietpiiStr::from_str(match e.sensitivity() {
                Sensitivity::Sensitive => "sensitive",
                Sensitivity::Basic => "basic",
                Sensitivity::NotPersonal => "not_personal",
            }),
            in_default_set: u8::from(e.in_default_set()),
        };
        // SAFETY: `out` khác NULL và ghi được theo hợp đồng.
        unsafe { out.write(info) };
        VietpiiStatus::Ok
    })
}
