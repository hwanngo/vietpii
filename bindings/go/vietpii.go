package vietpii

/*
#cgo CFLAGS: -I${SRCDIR}/include
#cgo LDFLAGS: -L${SRCDIR}/lib -lvietpii_ffi
#cgo linux LDFLAGS: -lm -ldl -lpthread
#include <stdlib.h>
#include "vietpii.h"
*/
import "C"

import (
	"errors"
	"fmt"
	"runtime"
	"sync"
	"unsafe"
)

// Status là mã lỗi thô từ tầng C. Thường không cần tới: mọi hàm trả về error.
type Status int32

// Error là lỗi từ tầng native, mang theo mã và thông điệp của thư viện.
type Error struct {
	// Status là mã lỗi của C ABI.
	Status Status
	// Name là tên hằng của mã, ví dụ "UNKNOWN_ENTITY".
	Name string
	// Message là thông điệp chi tiết, có thể rỗng.
	Message string
}

func (e *Error) Error() string {
	if e.Message == "" {
		return fmt.Sprintf("vietpii: %s", e.Name)
	}
	return fmt.Sprintf("vietpii: %s: %s", e.Name, e.Message)
}

// ErrClosed trả về khi dùng một Engine hoặc Redaction đã Close.
var ErrClosed = errors.New("vietpii: đã Close")

// goStr copy một VietpiiStr sang chuỗi Go.
//
// Luôn copy, không bao giờ giữ con trỏ: chuỗi bên kia thuộc về một handle của
// Rust và mất hiệu lực khi handle được giải phóng. Trả về ("", false) khi
// VietpiiStr là "không có giá trị" (ptr NULL).
func goStr(v C.VietpiiStr) (string, bool) {
	if v.ptr == nil {
		return "", false
	}
	return C.GoStringN((*C.char)(unsafe.Pointer(v.ptr)), C.int(v.len)), true
}

// lastError dựng error từ mã trạng thái và thông điệp của luồng hiện tại.
//
// Phải gọi ngay sau lệnh gọi FFI đã thất bại, trên cùng goroutine và trước khi
// gọi bất kỳ hàm vietpii_* nào khác: thông điệp nằm trong thread-local và lần
// gọi sau sẽ ghi đè. Vì vậy mọi lệnh gọi FFI trong package này được kẹp giữa
// runtime.LockOSThread/UnlockOSThread ở hàm call bên dưới.
func lastError(st C.VietpiiStatus) error {
	name, _ := goStr(C.vietpii_status_name(st))
	msg, _ := goStr(C.vietpii_last_error())
	return &Error{Status: Status(st), Name: name, Message: msg}
}

// call chạy một lệnh gọi FFI gắn với một OS thread.
//
// Vì sao cần: thông điệp lỗi của tầng C là thread-local, còn goroutine thì có
// thể bị chuyển sang OS thread khác giữa hai lệnh gọi cgo. Không ghim luồng
// thì vietpii_last_error có thể đọc thread-local của luồng khác và trả về
// chuỗi rỗng, hoặc tệ hơn, thông điệp của một lỗi không liên quan.
func call(fn func() C.VietpiiStatus) error {
	runtime.LockOSThread()
	defer runtime.UnlockOSThread()
	if st := fn(); st != C.VIETPII_STATUS_OK {
		return lastError(st)
	}
	return nil
}

// bytePtr trả về con trỏ tới byte của s, hoặc nil nếu s rỗng.
//
// Con trỏ chỉ sống trong lúc gọi; tầng C đã cam kết không giữ lại nó, nên quy
// tắc truyền con trỏ của cgo được tôn trọng.
func bytePtr(s string) *C.uint8_t {
	if len(s) == 0 {
		return nil
	}
	return (*C.uint8_t)(unsafe.Pointer(unsafe.StringData(s)))
}

// cStrings cấp một mảng chuỗi C cho tầng native; free dọn lại.
//
// Cả mảng lẫn từng chuỗi nằm trong bộ nhớ C, không phải Go. Lý do: con trỏ tới
// mảng sẽ được nhúng vào VietpiiEngineOptions, và cgo cấm truyền một struct
// chứa con trỏ Go chưa ghim. Cấp bằng C.malloc thì không có con trỏ Go nào
// trong cuộc, nên không phải ghim gì cả.
func cStrings(ss []string) (arr **C.char, free func()) {
	if len(ss) == 0 {
		return nil, func() {}
	}
	var elem *C.char
	block := C.malloc(C.size_t(len(ss)) * C.size_t(unsafe.Sizeof(elem)))
	arr = (**C.char)(block)
	view := unsafe.Slice(arr, len(ss))
	for i, s := range ss {
		view[i] = C.CString(s)
	}
	return arr, func() {
		for _, p := range view {
			C.free(unsafe.Pointer(p))
		}
		C.free(block)
	}
}

// Finding là một thực thể PII đã phát hiện.
//
// Start và End là **byte offset** trên chuỗi gốc truyền vào Analyze, nên
// text[f.Start:f.End] luôn hợp lệ và bằng f.Text.
type Finding struct {
	// Entity là nhãn ổn định, ví dụ "NATIONAL_ID".
	Entity string
	// Start là byte bắt đầu trong văn bản gốc.
	Start int
	// End là byte kết thúc (exclusive) trong văn bản gốc.
	End int
	// Score là độ tin cậy trong [0, 1].
	Score float32
	// Text là đoạn văn bản gốc đã khớp.
	Text string
	// Normalized là dạng chuẩn hóa, ví dụ số điện thoại về E.164. Rỗng nếu
	// recognizer không chuẩn hóa được giá trị.
	Normalized string
	// Recognizer là tên recognizer đã tìm ra.
	Recognizer string
	// Explanation nói vì sao điểm như vậy: kết quả kiểm tra, từ khóa ngữ cảnh.
	Explanation []string
}

// Mapping là một giá trị đã bị thay thế trong một lần Redact.
type Mapping struct {
	// Placeholder là chuỗi đã chèn vào văn bản đã che, ví dụ "<PHONE_1>".
	Placeholder string
	// Original là giá trị gốc.
	Original string
	// Entity là nhãn thực thể.
	Entity string
	// Start là byte bắt đầu trên văn bản **gốc**, không phải văn bản đã che.
	Start int
	// End là byte kết thúc (exclusive) trên văn bản gốc.
	End int
	// Restorable cho biết có khôi phục lại được từ nhãn này không.
	Restorable bool
}

// Options cấu hình một Engine. Trường nào bỏ trống thì dùng mặc định.
type Options struct {
	// Entities giới hạn những loại thực thể được bật, theo nhãn
	// ("PHONE", "EMAIL", ...). Nil nghĩa là bộ mặc định.
	Entities []string
	// AllowList là những giá trị không bao giờ che (hotline, email hỗ trợ).
	AllowList []string
	// Threshold là ngưỡng điểm trong [0, 1]. Nil nghĩa là mặc định; dùng
	// [Threshold] để đặt giá trị.
	//
	// Con trỏ chứ không phải float32, vì 0.0 là một ngưỡng hợp lệ (nhận mọi
	// kết quả) và sẽ không phân biệt được với "chưa đặt".
	Threshold *float32
}

// Threshold trả về con trỏ tới t, để viết gọn Options.Threshold.
func Threshold(t float32) *float32 { return &t }

// Engine là bộ phát hiện và che PII. Dùng được từ nhiều goroutine cùng lúc.
type Engine struct {
	h *handle
}

// handle giữ một con trỏ native và đảm bảo chỉ giải phóng một lần.
//
// Con trỏ nằm trong một giá trị heap riêng, không nằm trong Engine: hàm dọn
// của runtime.AddCleanup không được phép bắt giữ chính đối tượng nó theo dõi,
// nếu không đối tượng sẽ sống mãi và cleanup không bao giờ chạy.
//
// Kiểu là unsafe.Pointer chứ không phải *C.VietpiiEngine, vì kiểu mờ của C là
// kiểu chưa hoàn chỉnh và Go không cho dùng nó làm tham số kiểu.
//
// mu giữ con trỏ sống trong lúc tầng C đang dùng nó: mỗi lệnh gọi giữ khóa đọc,
// còn close chờ khóa ghi. Không có nó thì Close song song với Analyze là đọc
// vùng nhớ đã giải phóng.
type handle struct {
	mu      sync.RWMutex
	ptr     unsafe.Pointer
	free    func(unsafe.Pointer)
	cleanup runtime.Cleanup
}

func newHandle(ptr unsafe.Pointer, free func(unsafe.Pointer)) *handle {
	h := &handle{ptr: ptr, free: free}
	// Chỉ bắt giữ con trỏ thô và hàm free, không bắt giữ h.
	h.cleanup = runtime.AddCleanup(h, func(c cleanup) {
		if c.ptr != nil {
			c.free(c.ptr)
		}
	}, cleanup{ptr: ptr, free: free})
	return h
}

type cleanup struct {
	ptr  unsafe.Pointer
	free func(unsafe.Pointer)
}

// acquire giữ con trỏ sống tới khi gọi release. Trả về false nếu đã close.
func (h *handle) acquire() bool {
	h.mu.RLock()
	if h.ptr == nil {
		h.mu.RUnlock()
		return false
	}
	return true
}

// release đi đôi với acquire. Nó cũng giữ h sống tới đây, nên cleanup không chạy
// được trong lúc tầng C còn dùng con trỏ.
func (h *handle) release() { h.mu.RUnlock() }

// close giải phóng con trỏ, sau khi các lệnh gọi đang chạy xong. An toàn khi gọi
// nhiều lần, kể cả song song.
func (h *handle) close() {
	h.mu.Lock()
	defer h.mu.Unlock()
	if h.ptr == nil {
		return
	}
	// Cleanup mang bản sao riêng của con trỏ: không hủy nó thì GC sẽ giải phóng
	// lần thứ hai.
	h.cleanup.Stop()
	h.free(h.ptr)
	h.ptr = nil
}

// New dựng engine mặc định: chỉ dùng luật, không đọc file nào, không cần model.
func New() (*Engine, error) {
	var p *C.VietpiiEngine
	if err := call(func() C.VietpiiStatus {
		return C.vietpii_engine_new_default(&p)
	}); err != nil {
		return nil, err
	}
	return newEngine(p), nil
}

// NewWithOptions dựng engine theo opts.
func NewWithOptions(opts Options) (*Engine, error) {
	ents, freeEnts := cStrings(opts.Entities)
	defer freeEnts()
	allow, freeAllow := cStrings(opts.AllowList)
	defer freeAllow()

	// cStrings cấp bộ nhớ bằng C.CString, tức bộ nhớ C: không có con trỏ Go
	// nào nằm trong copts, nên không cần ghim gì ở đây.
	if opts.Threshold != nil && *opts.Threshold < 0 {
		// Tầng C hiểu số âm là "dùng mặc định".
		return nil, &Error{
			Status:  Status(C.VIETPII_STATUS_BAD_THRESHOLD),
			Name:    "BAD_THRESHOLD",
			Message: fmt.Sprintf("threshold must be in [0, 1]: %v", *opts.Threshold),
		}
	}
	copts := C.vietpii_engine_options_default()
	copts.entities = ents
	copts.entities_len = C.size_t(len(opts.Entities))
	copts.allow_list = allow
	copts.allow_list_len = C.size_t(len(opts.AllowList))
	if opts.Threshold != nil {
		copts.threshold = C.float(*opts.Threshold)
	}

	var p *C.VietpiiEngine
	if err := call(func() C.VietpiiStatus {
		return C.vietpii_engine_new(&copts, &p)
	}); err != nil {
		return nil, err
	}
	return newEngine(p), nil
}

func newEngine(p *C.VietpiiEngine) *Engine {
	return &Engine{h: newHandle(unsafe.Pointer(p), func(p unsafe.Pointer) {
		C.vietpii_engine_free((*C.VietpiiEngine)(p))
	})}
}

// ptr trả về con trỏ engine, hoặc nil nếu đã Close.
func (e *Engine) ptr() *C.VietpiiEngine {
	return (*C.VietpiiEngine)(e.h.ptr)
}

// Close giải phóng engine, sau khi các lệnh gọi đang chạy xong. An toàn khi gọi
// nhiều lần.
//
// Kết quả của Analyze và Redact **không** phụ thuộc vào engine: chúng vẫn dùng
// được sau khi engine đã Close.
func (e *Engine) Close() error {
	e.h.close()
	return nil
}

// Entities trả về nhãn các thực thể engine này đang bật, đã sắp xếp.
func (e *Engine) Entities() []string {
	if !e.h.acquire() {
		return nil
	}
	defer e.h.release()
	n := int(C.vietpii_engine_entity_len(e.ptr()))
	out := make([]string, 0, n)
	for i := range n {
		if s, ok := goStr(C.vietpii_engine_entity_at(e.ptr(), C.size_t(i))); ok {
			out = append(out, s)
		}
	}
	return out
}

// Analyze tìm mọi thực thể PII trong text.
//
// Offset trong kết quả là byte trên text, dùng trực tiếp được để cắt chuỗi.
func (e *Engine) Analyze(text string) ([]Finding, error) {
	if !e.h.acquire() {
		return nil, ErrClosed
	}
	defer e.h.release()
	var fh *C.VietpiiFindings
	if err := call(func() C.VietpiiStatus {
		return C.vietpii_engine_analyze(e.ptr(), bytePtr(text), C.size_t(len(text)), &fh)
	}); err != nil {
		return nil, err
	}
	defer C.vietpii_findings_free(fh)

	n := int(C.vietpii_findings_len(fh))
	if n == 0 {
		return nil, nil
	}
	// Một lệnh gọi lấy cả mảng: đi qua biên cgo cho từng kết quả sẽ tốn hơn cả
	// việc phát hiện.
	items := unsafe.Slice(C.vietpii_findings_data(fh), n)
	out := make([]Finding, n)
	for i, it := range items {
		entity, _ := goStr(it.entity)
		recognizer, _ := goStr(it.recognizer)
		matched, _ := goStr(it.text)
		normalized, _ := goStr(it.normalized)
		f := Finding{
			Entity:     entity,
			Start:      int(it.start),
			End:        int(it.end),
			Score:      float32(it.score),
			Text:       matched,
			Normalized: normalized,
			Recognizer: recognizer,
		}
		if nc := int(it.note_count); nc > 0 {
			f.Explanation = make([]string, 0, nc)
			for j := range nc {
				if s, ok := goStr(C.vietpii_findings_note(fh, C.size_t(i), C.size_t(j))); ok {
					f.Explanation = append(f.Explanation, s)
				}
			}
		}
		out[i] = f
	}
	return out, nil
}
