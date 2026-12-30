package vietpii

/*
#include "vietpii.h"
*/
import "C"

import (
	"fmt"
	"runtime"
	"unsafe"
)

// Operator nói cách thay thế giá trị khi che. Dùng các hàm dựng bên dưới.
type Operator struct {
	c C.VietpiiOperator
	// key nằm ở phía Go và chỉ được trỏ tới lúc gọi: nhúng con trỏ Go vào
	// struct C rồi giữ lại sẽ vi phạm quy tắc truyền con trỏ của cgo.
	key []byte
}

// String không in khóa: Operator hay nằm trong log cấu hình qua %v hoặc %+v.
func (o Operator) String() string {
	return fmt.Sprintf("Operator{kind: %d, key: [hidden, %d bytes]}", int32(o.c.kind), len(o.key))
}

// GoString là String cho %#v.
func (o Operator) GoString() string { return o.String() }

// Label thay mỗi giá trị bằng nhãn loại, ví dụ "<PHONE>". Khôi phục được khi
// mỗi loại chỉ xuất hiện một lần.
func Label() Operator {
	var o Operator
	o.c = C.vietpii_operator_default()
	o.c.kind = C.VIETPII_OPERATOR_KIND_LABEL
	return o
}

// Remove bỏ hẳn đoạn văn bản. Không khôi phục được.
func Remove() Operator {
	var o Operator
	o.c = C.vietpii_operator_default()
	o.c.kind = C.VIETPII_OPERATOR_KIND_REMOVE
	return o
}

// Mask che bằng ch và giữ lại keepLast ký tự cuối. Không khôi phục được.
//
// ch là một rune; truyền 0 để dùng '*'. keepLast âm thì Redact trả về lỗi.
func Mask(keepLast int, ch rune) Operator {
	var o Operator
	o.c = C.vietpii_operator_default()
	o.c.kind = C.VIETPII_OPERATOR_KIND_MASK
	o.c.keep_last = C.size_t(keepLast)
	o.c.mask_char = C.uint32_t(ch)
	return o
}

// Pseudonymize thay bằng bí danh nhất quán, ví dụ "<PHONE_1>": cùng một giá trị
// luôn nhận cùng một nhãn, nên một LLM vẫn phân biệt được hai người khác nhau.
// Khôi phục được.
//
// key nil nghĩa là bí danh chỉ đánh số theo thứ tự gặp trong văn bản này.
func Pseudonymize(key []byte) Operator {
	var o Operator
	o.c = C.vietpii_operator_default()
	o.c.kind = C.VIETPII_OPERATOR_KIND_PSEUDONYMIZE
	o.key = key
	return o
}

// Hash thay bằng HMAC rút gọn của giá trị, dài hexLen ký tự hex (0 nghĩa là 8).
// Không khôi phục được. key là bắt buộc.
func Hash(key []byte, hexLen int) Operator {
	var o Operator
	o.c = C.vietpii_operator_default()
	o.c.kind = C.VIETPII_OPERATOR_KIND_HASH
	o.c.hash_len = C.size_t(hexLen)
	o.key = key
	return o
}

// Redaction là kết quả của Redact.
//
// Text và Mapping đã được copy sang bộ nhớ của Go, nên đọc được cả sau khi
// Close. Restore và RestoreIn thì cần handle native, nên phải gọi trước Close.
type Redaction struct {
	// Text là văn bản đã che.
	Text string
	// Mapping là bảng ánh xạ, theo thứ tự xuất hiện trong văn bản gốc.
	Mapping []Mapping
	// FullyReversible là true khi mọi giá trị đều khôi phục lại được.
	FullyReversible bool
	// ByteExact là true khi khôi phục sẽ ra đúng văn bản gốc từng byte.
	//
	// Khác FullyReversible khi một giá trị xuất hiện dưới nhiều cách viết
	// ("0912345678" và "+84 912 345 678"): bí danh gộp chúng lại, nên khôi phục
	// đúng về giá trị nhưng không đúng từng byte.
	ByteExact bool

	h *handle
}

// Redact che mọi PII trong text theo op.
//
// Truyền Operator rỗng (giá trị zero) là lỗi lập trình; dùng [Label],
// [Pseudonymize], [Mask], [Hash] hoặc [Remove].
func (e *Engine) Redact(text string, op Operator) (*Redaction, error) {
	if !e.h.acquire() {
		return nil, ErrClosed
	}
	defer e.h.release()
	// Khóa nằm trong bộ nhớ Go, và cgo cấm truyền một struct chứa con trỏ Go
	// chưa được ghim ("Go pointer to unpinned Go pointer"). runtime.Pinner ghim
	// nó trong đúng phạm vi lệnh gọi; tầng C chỉ đọc khóa trong lúc gọi nên
	// không cần copy sang bộ nhớ C.
	copt := op.c
	var pinner runtime.Pinner
	defer pinner.Unpin()
	if len(op.key) > 0 {
		pinner.Pin(&op.key[0])
		copt.key = (*C.uint8_t)(unsafe.Pointer(&op.key[0]))
		copt.key_len = C.size_t(len(op.key))
	}

	var rh *C.VietpiiRedaction
	err := call(func() C.VietpiiStatus {
		return C.vietpii_engine_redact(e.ptr(), bytePtr(text), C.size_t(len(text)), &copt, &rh)
	})
	if err != nil {
		return nil, err
	}

	r := &Redaction{
		FullyReversible: C.vietpii_redaction_is_fully_reversible(rh) == 1,
		ByteExact:       C.vietpii_redaction_is_byte_exact(rh) == 1,
		h: newHandle(unsafe.Pointer(rh), func(p unsafe.Pointer) {
			C.vietpii_redaction_free((*C.VietpiiRedaction)(p))
		}),
	}
	r.Text, _ = goStr(C.vietpii_redaction_text(rh))

	if n := int(C.vietpii_redaction_mapping_len(rh)); n > 0 {
		items := unsafe.Slice(C.vietpii_redaction_mapping_data(rh), n)
		r.Mapping = make([]Mapping, n)
		for i, it := range items {
			placeholder, _ := goStr(it.placeholder)
			original, _ := goStr(it.original)
			entity, _ := goStr(it.entity)
			r.Mapping[i] = Mapping{
				Placeholder: placeholder,
				Original:    original,
				Entity:      entity,
				Start:       int(it.start),
				End:         int(it.end),
				Restorable:  it.restorable == 1,
			}
		}
	}
	return r, nil
}

// Restore đưa văn bản đã che về giá trị gốc.
func (r *Redaction) Restore() (string, error) {
	return r.restore("")
}

// RestoreIn đưa giá trị gốc trở lại trong một văn bản khác.
//
// Đây là nửa sau của luồng dùng với LLM: che trước khi gửi, rồi gọi RestoreIn
// trên câu trả lời của model, nơi các nhãn như "<PHONE_1>" còn nguyên.
func (r *Redaction) RestoreIn(text string) (string, error) {
	if text == "" {
		// "" sẽ bị tầng C hiểu là "khôi phục chính văn bản đã che"; ở Go thì
		// khôi phục trong chuỗi rỗng phải ra chuỗi rỗng.
		return "", nil
	}
	return r.restore(text)
}

// ptr trả về con trỏ kết quả, hoặc nil nếu đã Close.
func (r *Redaction) ptr() *C.VietpiiRedaction {
	return (*C.VietpiiRedaction)(r.h.ptr)
}

func (r *Redaction) restore(text string) (string, error) {
	if !r.h.acquire() {
		return "", ErrClosed
	}
	defer r.h.release()
	var out C.VietpiiOwnedStr
	err := call(func() C.VietpiiStatus {
		return C.vietpii_redaction_restore_in(r.ptr(), bytePtr(text), C.size_t(len(text)), &out)
	})
	if err != nil {
		return "", err
	}
	defer C.vietpii_owned_str_free(&out)
	if out.ptr == nil {
		return "", nil
	}
	return C.GoStringN((*C.char)(unsafe.Pointer(out.ptr)), C.int(out.len)), nil
}

// Close giải phóng kết quả. An toàn khi gọi nhiều lần. Text và Mapping vẫn đọc
// được sau đó; Restore và RestoreIn thì không.
func (r *Redaction) Close() error {
	r.h.close()
	return nil
}
