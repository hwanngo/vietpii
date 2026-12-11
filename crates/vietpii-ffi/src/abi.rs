//! Kích thước và vị trí trường của các struct trong ABI.
//!
//! Vì sao cần: binding Go lấy layout từ header qua cgo, nên không thể lệch.
//! Binding Java dùng Panama và phải **viết tay** `MemoryLayout` cho từng
//! struct — một trường thiếu padding ở đó sẽ đọc rác, và rác đôi khi vẫn trông
//! như dữ liệu hợp lệ. Hàm này cho bên gọi tự kiểm lại layout của mình bằng
//! một assert, thay vì phát hiện ra lúc đọc sai một offset trong môi trường
//! chạy thật.

use crate::engine::{VietpiiEngineOptions, VietpiiOperator};
use crate::entities::VietpiiEntityInfo;
use crate::findings::VietpiiFinding;
use crate::redaction::VietpiiMapping;
use crate::strings::{VietpiiOwnedStr, VietpiiStr};
use std::mem::{offset_of, size_of};

/// Kích thước (byte) và vị trí trường của các struct trong ABI.
///
/// Bản thân struct này chỉ gồm các `size_t` liên tiếp, nên bên gọi đọc được nó
/// mà không cần biết layout nào trước.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct VietpiiAbiInfo {
    /// `sizeof(VietpiiStr)`.
    pub size_str: usize,
    /// `sizeof(VietpiiOwnedStr)`.
    pub size_owned_str: usize,
    /// `sizeof(VietpiiFinding)`.
    pub size_finding: usize,
    /// `sizeof(VietpiiMapping)`.
    pub size_mapping: usize,
    /// `sizeof(VietpiiEngineOptions)`.
    pub size_engine_options: usize,
    /// `sizeof(VietpiiOperator)`.
    pub size_operator: usize,
    /// `sizeof(VietpiiEntityInfo)`.
    pub size_entity_info: usize,
    /// `offsetof(VietpiiFinding, utf16_start)`.
    pub offset_finding_utf16_start: usize,
    /// `offsetof(VietpiiFinding, score)` — trường cuối, sau phần padding.
    pub offset_finding_score: usize,
    /// `offsetof(VietpiiMapping, restorable)`.
    pub offset_mapping_restorable: usize,
    /// `offsetof(VietpiiEngineOptions, threshold)`.
    pub offset_engine_options_threshold: usize,
    /// `offsetof(VietpiiOperator, key)`.
    pub offset_operator_key: usize,
    /// `offsetof(VietpiiEntityInfo, in_default_set)`.
    pub offset_entity_info_in_default_set: usize,
}

/// Kích thước và vị trí trường của các struct trong ABI, theo đúng bản dựng
/// này.
#[unsafe(no_mangle)]
pub extern "C" fn vietpii_abi_info() -> VietpiiAbiInfo {
    VietpiiAbiInfo {
        size_str: size_of::<VietpiiStr>(),
        size_owned_str: size_of::<VietpiiOwnedStr>(),
        size_finding: size_of::<VietpiiFinding>(),
        size_mapping: size_of::<VietpiiMapping>(),
        size_engine_options: size_of::<VietpiiEngineOptions>(),
        size_operator: size_of::<VietpiiOperator>(),
        size_entity_info: size_of::<VietpiiEntityInfo>(),
        offset_finding_utf16_start: offset_of!(VietpiiFinding, utf16_start),
        offset_finding_score: offset_of!(VietpiiFinding, score),
        offset_mapping_restorable: offset_of!(VietpiiMapping, restorable),
        offset_engine_options_threshold: offset_of!(VietpiiEngineOptions, threshold),
        offset_operator_key: offset_of!(VietpiiOperator, key),
        offset_entity_info_in_default_set: offset_of!(VietpiiEntityInfo, in_default_set),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trên nền tảng 64-bit mà cả hai binding nhắm tới, những con số này là cố
    /// định. Nếu một `#[repr(C)]` bị sắp xếp lại thì test này đổ, và đó là một
    /// thay đổi ABI phá vỡ tương thích — phải thấy trong review, không phải
    /// thấy ở người dùng.
    #[test]
    #[cfg(target_pointer_width = "64")]
    fn layout_is_stable_on_64_bit() {
        let a = vietpii_abi_info();
        assert_eq!(a.size_str, 16);
        assert_eq!(a.size_owned_str, 24);
        assert_eq!(a.size_finding, 112);
        assert_eq!(a.size_mapping, 88);
        assert_eq!(a.size_engine_options, 40);
        assert_eq!(a.size_operator, 48);
        assert_eq!(a.size_entity_info, 56);
        assert_eq!(a.offset_finding_utf16_start, 80);
        assert_eq!(a.offset_finding_score, 104);
        assert_eq!(a.offset_mapping_restorable, 80);
        assert_eq!(a.offset_engine_options_threshold, 32);
        assert_eq!(a.offset_operator_key, 24);
        assert_eq!(a.offset_entity_info_in_default_set, 48);
    }
}
