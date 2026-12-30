// Package vietpii phát hiện và che dữ liệu cá nhân (PII) trong văn bản tiếng
// Việt. Đây là binding cgo mỏng trên C ABI của thư viện Rust `vietpii`.
//
// # Phải dựng thư viện native trước
//
// Package này **không** `go build` được ngay sau `go get`: cgo cần một thư
// viện native để link. Dựng nó trước:
//
//	./build.sh            # trong bindings/go
//
// Script chạy `cargo build -p vietpii-ffi --release` rồi chép thư viện tĩnh
// vào ./lib. Xem README.md để biết vì sao mặc định là link tĩnh và làm gì khi
// cross-compile.
//
// # Offset
//
// Go và Rust đều đánh chỉ số chuỗi theo byte UTF-8, nên [Finding].Start và
// [Finding].End dùng trực tiếp được: `text[f.Start:f.End]` luôn đúng, kể cả
// với tiếng Việt có dấu. Không cần chuyển đổi gì — khác với Java và
// JavaScript, nơi `String` đếm đơn vị mã UTF-16.
//
// # Vòng đời
//
// [Engine] và [Redaction] giữ bộ nhớ do Rust cấp. Luôn gọi Close khi xong:
//
//	e, err := vietpii.New()
//	if err != nil { return err }
//	defer e.Close()
//
// Quên Close thì runtime.AddCleanup sẽ dọn khi giá trị không còn ai dùng,
// nhưng thời điểm không xác định — đừng dựa vào nó.
//
// # Đồng thời
//
// Một [Engine] dùng được từ nhiều goroutine cùng lúc: nó chỉ đọc. [Redaction]
// cũng vậy. Close chờ các lệnh gọi đang chạy xong; gọi sau đó thì nhận [ErrClosed].
package vietpii
