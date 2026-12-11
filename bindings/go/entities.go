package vietpii

/*
#include "vietpii.h"
*/
import "C"

// EntityInfo mô tả một loại thực thể thư viện biết.
type EntityInfo struct {
	// Label là nhãn ổn định, ví dụ "NATIONAL_ID".
	Label string
	// Description là mô tả tiếng Việt.
	Description string
	// Sensitivity là "sensitive", "basic" hoặc "not_personal".
	Sensitivity string
	// InDefaultSet cho biết loại này có nằm trong bộ bật sẵn hay không.
	InDefaultSet bool
}

// Entities trả về danh mục mọi loại thực thể thư viện biết.
//
// Dùng để kiểm tra tên trước khi đưa vào [Options].Entities, và để sinh tài
// liệu mà không phải chép tay danh sách.
func Entities() ([]EntityInfo, error) {
	n := int(C.vietpii_entity_len())
	out := make([]EntityInfo, 0, n)
	for i := range n {
		var info C.VietpiiEntityInfo
		idx := C.size_t(i)
		if err := call(func() C.VietpiiStatus {
			return C.vietpii_entity_at(idx, &info)
		}); err != nil {
			return nil, err
		}
		label, _ := goStr(info.label)
		desc, _ := goStr(info.description)
		sens, _ := goStr(info.sensitivity)
		out = append(out, EntityInfo{
			Label:        label,
			Description:  desc,
			Sensitivity:  sens,
			InDefaultSet: info.in_default_set == 1,
		})
	}
	return out, nil
}

// Version trả về phiên bản thư viện native, ví dụ "0.1.0".
func Version() string {
	s, _ := goStr(C.vietpii_version())
	return s
}
