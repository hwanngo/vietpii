package vietpii_test

import (
	"errors"
	"fmt"
	"runtime"
	"strings"
	"sync"
	"testing"

	vietpii "github.com/hwanngo/vietpii/bindings/go"
)

// Văn bản mẫu có dấu. Mọi test offset dùng nó: với chuỗi ASHCII thuần thì một
// tầng chuyển đổi sai vẫn cho test xanh.
const text = "Anh Nguyễn Văn An, CCCD 001199012345, gọi 0912345678 hoặc an@vidu.vn"

func engine(t *testing.T) *vietpii.Engine {
	t.Helper()
	e, err := vietpii.New()
	if err != nil {
		t.Fatalf("New: %v", err)
	}
	t.Cleanup(func() { _ = e.Close() })
	return e
}

func TestAnalyzeFindsVietnamesePII(t *testing.T) {
	found, err := engine(t).Analyze(text)
	if err != nil {
		t.Fatalf("Analyze: %v", err)
	}
	if len(found) < 4 {
		t.Fatalf("muốn ít nhất 4 kết quả, có %d: %+v", len(found), found)
	}
	seen := map[string]bool{}
	for _, f := range found {
		seen[f.Entity] = true
	}
	for _, want := range []string{"PERSON", "NATIONAL_ID", "PHONE", "EMAIL"} {
		if !seen[want] {
			t.Errorf("thiếu %s; thấy %v", want, seen)
		}
	}
}

// Đây là lý do chính để Go đi qua C ABI thay vì một đường riêng: offset byte
// của Rust dùng được nguyên vẹn trong Go.
func TestOffsetsAreByteOffsetsUsableDirectly(t *testing.T) {
	found, err := engine(t).Analyze(text)
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range found {
		if f.Start < 0 || f.End > len(text) || f.Start >= f.End {
			t.Fatalf("offset vô lý: %+v (len=%d)", f, len(text))
		}
		if got := text[f.Start:f.End]; got != f.Text {
			t.Errorf("text[%d:%d] = %q, muốn %q", f.Start, f.End, got, f.Text)
		}
	}
}

func TestPhoneOffsetIsTheByteOffsetNotTheRuneOffset(t *testing.T) {
	// Con số viết tay: byte 42 là nơi "0912" bắt đầu, còn chỉ số theo rune là
	// 38. Nếu tầng FFI trả về chỉ số rune hay UTF-16 thì test này đổ.
	wantByte := strings.Index(text, "0912")
	if wantByte != 47 {
		t.Fatalf("văn bản mẫu đã đổi: byte của \"0912\" là %d", wantByte)
	}
	if runeIdx := len([]rune(text[:wantByte])); runeIdx == wantByte {
		t.Fatal("văn bản mẫu phải có dấu để byte và rune lệch nhau")
	}

	found, err := engine(t).Analyze(text)
	if err != nil {
		t.Fatal(err)
	}
	var phone *vietpii.Finding
	for i := range found {
		if found[i].Entity == "PHONE" {
			phone = &found[i]
		}
	}
	if phone == nil {
		t.Fatal("không thấy PHONE")
	}
	if phone.Start != wantByte {
		t.Errorf("Start = %d, muốn %d", phone.Start, wantByte)
	}
	if phone.Normalized != "+84912345678" {
		t.Errorf("Normalized = %q, muốn %q", phone.Normalized, "+84912345678")
	}
	if len(phone.Explanation) == 0 {
		t.Error("muốn có dòng giải thích")
	}
	if phone.Score <= 0 || phone.Score > 1 {
		t.Errorf("Score = %v, phải trong (0, 1]", phone.Score)
	}
}

func TestRedactAndRestoreRoundTrip(t *testing.T) {
	e := engine(t)
	r, err := e.Redact(text, vietpii.Pseudonymize(nil))
	if err != nil {
		t.Fatalf("Redact: %v", err)
	}
	defer func() { _ = r.Close() }()

	if strings.Contains(r.Text, "0912345678") {
		t.Errorf("số điện thoại còn trong văn bản đã che: %q", r.Text)
	}
	if !strings.Contains(r.Text, "<PHONE_1>") {
		t.Errorf("muốn nhãn <PHONE_1> trong %q", r.Text)
	}
	if !r.FullyReversible {
		t.Error("Pseudonymize phải khôi phục được")
	}
	// Vị trí trong Mapping phải nằm trên văn bản GỐC.
	for _, m := range r.Mapping {
		if got := text[m.Start:m.End]; got != m.Original {
			t.Errorf("text[%d:%d] = %q, muốn %q", m.Start, m.End, got, m.Original)
		}
	}
	got, err := r.Restore()
	if err != nil {
		t.Fatalf("Restore: %v", err)
	}
	if got != text {
		t.Errorf("Restore() = %q, muốn %q", got, text)
	}
}

func TestRestoreInAnLLMReply(t *testing.T) {
	e := engine(t)
	r, err := e.Redact(text, vietpii.Pseudonymize(nil))
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = r.Close() }()

	reply := "Tôi đã gọi <PHONE_1> và gửi mail tới <EMAIL_1>."
	got, err := r.RestoreIn(reply)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(got, "0912345678") || !strings.Contains(got, "an@vidu.vn") {
		t.Errorf("RestoreIn = %q", got)
	}
	if empty, err := r.RestoreIn(""); err != nil || empty != "" {
		t.Errorf("RestoreIn(\"\") = %q, %v; muốn \"\", nil", empty, err)
	}
}

func TestOperators(t *testing.T) {
	e := engine(t)
	cases := []struct {
		name       string
		op         vietpii.Operator
		reversible bool
		check      func(*testing.T, string)
	}{
		{"label", vietpii.Label(), true, func(t *testing.T, s string) {
			if !strings.Contains(s, "<PHONE>") {
				t.Errorf("muốn <PHONE> trong %q", s)
			}
		}},
		{"remove", vietpii.Remove(), false, func(t *testing.T, s string) {
			if strings.Contains(s, "0912") {
				t.Errorf("Remove phải bỏ hẳn: %q", s)
			}
		}},
		{"mask", vietpii.Mask(3, '#'), false, func(t *testing.T, s string) {
			if !strings.Contains(s, "###") || !strings.Contains(s, "678") {
				t.Errorf("Mask(3, '#') = %q", s)
			}
		}},
		{"hash", vietpii.Hash([]byte("khoa-bi-mat"), 8), false, func(t *testing.T, s string) {
			if strings.Contains(s, "0912345678") {
				t.Errorf("Hash phải thay giá trị: %q", s)
			}
		}},
		{"pseudonymize-with-key", vietpii.Pseudonymize([]byte("khoa")), true, func(t *testing.T, s string) {
			if !strings.Contains(s, "<PHONE_") {
				t.Errorf("muốn bí danh trong %q", s)
			}
		}},
	}
	for _, c := range cases {
		t.Run(c.name, func(t *testing.T) {
			r, err := e.Redact(text, c.op)
			if err != nil {
				t.Fatalf("Redact: %v", err)
			}
			defer func() { _ = r.Close() }()
			if r.FullyReversible != c.reversible {
				t.Errorf("FullyReversible = %v, muốn %v", r.FullyReversible, c.reversible)
			}
			c.check(t, r.Text)
		})
	}
}

func TestHashWithoutKeyIsAnError(t *testing.T) {
	_, err := engine(t).Redact(text, vietpii.Hash(nil, 8))
	if err == nil {
		t.Fatal("muốn lỗi khi Hash không có khóa")
	}
	var e *vietpii.Error
	if !errors.As(err, &e) {
		t.Fatalf("muốn *vietpii.Error, có %T", err)
	}
	if e.Name != "INVALID_OPERATOR" {
		t.Errorf("Name = %q, muốn INVALID_OPERATOR", e.Name)
	}
	// Thông điệp phải tới được tận Go: nếu không thì tầng thread-local hỏng.
	if e.Message == "" {
		t.Error("muốn có thông điệp chi tiết")
	}
}

func TestOptions(t *testing.T) {
	e, err := vietpii.NewWithOptions(vietpii.Options{
		Entities:  []string{"PHONE", "EMAIL"},
		AllowList: []string{"0912345678"},
		Threshold: vietpii.Threshold(0.3),
	})
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = e.Close() }()

	if got := e.Entities(); len(got) != 2 || got[0] != "EMAIL" || got[1] != "PHONE" {
		t.Errorf("Entities() = %v", got)
	}
	found, err := e.Analyze(text)
	if err != nil {
		t.Fatal(err)
	}
	// PERSON và NATIONAL_ID bị tắt, số điện thoại nằm trong allow-list.
	if len(found) != 1 || found[0].Entity != "EMAIL" {
		t.Errorf("muốn chỉ EMAIL, có %+v", found)
	}
}

func TestUnknownEntityIsAnError(t *testing.T) {
	_, err := vietpii.NewWithOptions(vietpii.Options{Entities: []string{"KHONG_CO"}})
	if err == nil {
		t.Fatal("muốn lỗi")
	}
	if !strings.Contains(err.Error(), "KHONG_CO") {
		t.Errorf("thông điệp phải nêu tên sai: %v", err)
	}
}

func TestEmptyAndCleanText(t *testing.T) {
	e := engine(t)
	for _, s := range []string{"", "không có gì ở đây", "chỉ chữ thuần tiếng Việt"} {
		found, err := e.Analyze(s)
		if err != nil {
			t.Fatalf("Analyze(%q): %v", s, err)
		}
		for _, f := range found {
			if f.Entity == "PHONE" || f.Entity == "EMAIL" || f.Entity == "NATIONAL_ID" {
				t.Errorf("Analyze(%q) nhận nhầm %+v", s, f)
			}
		}
	}
}

func TestClosedEngineReturnsErrClosed(t *testing.T) {
	e, err := vietpii.New()
	if err != nil {
		t.Fatal(err)
	}
	if err := e.Close(); err != nil {
		t.Fatal(err)
	}
	// Close hai lần phải vô hại.
	if err := e.Close(); err != nil {
		t.Fatal(err)
	}
	if _, err := e.Analyze(text); err == nil {
		t.Error("muốn lỗi sau Close")
	}
	if _, err := e.Redact(text, vietpii.Label()); err == nil {
		t.Error("muốn lỗi sau Close")
	}
}

func TestFindingsSurviveEngineClose(t *testing.T) {
	e, err := vietpii.New()
	if err != nil {
		t.Fatal(err)
	}
	found, err := e.Analyze(text)
	if err != nil {
		t.Fatal(err)
	}
	r, err := e.Redact(text, vietpii.Pseudonymize(nil))
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = r.Close() }()
	_ = e.Close()

	// Kết quả đã copy sang bộ nhớ Go, và handle redaction không phụ thuộc
	// engine: cả hai vẫn dùng được.
	if found[0].Entity == "" {
		t.Error("kết quả bị hỏng sau khi engine Close")
	}
	if got, err := r.Restore(); err != nil || got != text {
		t.Errorf("Restore sau khi engine Close: %q, %v", got, err)
	}
}

func TestConcurrentUse(t *testing.T) {
	// Một engine, nhiều goroutine: nếu tầng C không chịu được thì package này
	// sẽ phải thêm mutex, nên kiểm thật.
	e := engine(t)
	var wg sync.WaitGroup
	for range 16 {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for range 25 {
				found, err := e.Analyze(text)
				if err != nil {
					t.Error(err)
					return
				}
				if len(found) < 4 {
					t.Errorf("muốn >= 4 kết quả, có %d", len(found))
					return
				}
			}
		}()
	}
	wg.Wait()
}

func TestEntitiesCatalogue(t *testing.T) {
	all, err := vietpii.Entities()
	if err != nil {
		t.Fatal(err)
	}
	if len(all) < 14 {
		t.Fatalf("muốn >= 14 loại, có %d", len(all))
	}
	for _, e := range all {
		if e.Label == "" || e.Description == "" {
			t.Errorf("mục thiếu dữ liệu: %+v", e)
		}
		switch e.Sensitivity {
		case "sensitive", "basic", "not_personal":
		default:
			t.Errorf("Sensitivity lạ: %+v", e)
		}
	}
}

func TestVersion(t *testing.T) {
	if vietpii.Version() == "" {
		t.Error("Version() rỗng")
	}
}

func BenchmarkAnalyze(b *testing.B) {
	e, err := vietpii.New()
	if err != nil {
		b.Fatal(err)
	}
	defer func() { _ = e.Close() }()
	b.SetBytes(int64(len(text)))
	for b.Loop() {
		if _, err := e.Analyze(text); err != nil {
			b.Fatal(err)
		}
	}
}

// Cleanup từng giữ bản sao con trỏ và giải phóng nó lần nữa sau Close: chỉ lộ ra
// khi GC chạy, nên test phải ép GC.
func TestCloseThenGCFreesOnce(t *testing.T) {
	e := engine(t)
	for i := range 2000 {
		r, err := e.Redact(text, vietpii.Pseudonymize(nil))
		if err != nil {
			t.Fatal(err)
		}
		_ = r.Close()
		if i%20 == 0 {
			runtime.GC()
		}
	}
}

func TestCloseWaitsForRunningCalls(t *testing.T) {
	for range 200 {
		e, err := vietpii.New()
		if err != nil {
			t.Fatal(err)
		}
		r, err := e.Redact(text, vietpii.Pseudonymize(nil))
		if err != nil {
			t.Fatal(err)
		}
		var wg sync.WaitGroup
		run := func(f func() error) {
			wg.Add(1)
			go func() {
				defer wg.Done()
				if err := f(); err != nil && !errors.Is(err, vietpii.ErrClosed) {
					t.Error(err)
				}
			}()
		}
		for range 4 {
			run(func() error { _, err := e.Analyze(text); return err })
			run(func() error { _, err := e.Redact(text, vietpii.Label()); return err })
			run(func() error { _, err := r.Restore(); return err })
			run(e.Close)
			run(r.Close)
		}
		wg.Wait()
	}
}

func TestOutOfRangeArgumentsAreRejected(t *testing.T) {
	if r, err := engine(t).Redact(text, vietpii.Mask(-1, '*')); err == nil {
		t.Errorf("Mask(-1) phải là lỗi, ra %q", r.Text)
	}
	if _, err := vietpii.NewWithOptions(vietpii.Options{Threshold: vietpii.Threshold(-0.5)}); err == nil {
		t.Error("ngưỡng âm phải là lỗi, không phải mặc định")
	}
}

func TestPrintingAnOperatorHidesTheKey(t *testing.T) {
	op := vietpii.Hash([]byte("bi-mat"), 8)
	plain := fmt.Sprintf("%+v", []byte("bi-mat"))
	for _, format := range []string{"%v", "%+v", "%#v", "%s"} {
		if s := fmt.Sprintf(format, op); strings.Contains(s, "bi-mat") || strings.Contains(s, plain) {
			t.Errorf("%s in ra khóa: %s", format, s)
		}
	}
}
