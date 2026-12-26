<img src="https://hwanngo.github.io/vietpii/assets/logo/vietpii-icon.svg" alt="" width="72">

# vietpii cho Go

Binding cgo trên [C ABI](../../crates/vietpii-ffi) của `vietpii`: phát hiện và
che dữ liệu cá nhân trong văn bản tiếng Việt.

```go
engine, err := vietpii.New()
if err != nil { log.Fatal(err) }
defer engine.Close()

found, _ := engine.Analyze("Chị Lê Thị Hoà, gọi 0912345678")
for _, f := range found {
    fmt.Println(f.Entity, f.Start, f.End, f.Text)
}

r, _ := engine.Redact("Chị Lê Thị Hoà, gọi 0912345678", vietpii.Pseudonymize(nil))
defer r.Close()
fmt.Println(r.Text)        // Chị <PERSON_1>, gọi <PHONE_1>
reply, _ := r.RestoreIn("Đã gọi <PHONE_1>.")
fmt.Println(reply)         // Đã gọi 0912345678.
```

Ví dụ đầy đủ, chạy được: [`examples/basic`](examples/basic/main.go).

## Phải dựng thư viện native trước khi `go build`

**`go get` một mình không đủ.** cgo cần một thư viện native để link, và thư
viện đó được viết bằng Rust nên `go build` không thể tự dựng nó. Thứ tự đúng:

```bash
cd bindings/go
./build.sh        # cargo build -p vietpii-ffi --release, rồi chép vào ./lib
go build ./...
go test ./...
```

`build.sh` cần Rust toolchain (`rustup`, >= 1.85). Nó đặt
`lib/libvietpii_ffi.a` — một thư viện **tĩnh**, nên binary đi ra không phụ
thuộc vào `.so`/`.dylib` nào ở máy đích. Đổi lại binary to thêm khoảng 2 MB.
Đó là đánh đổi đúng cho một thư viện: người dùng package này không phải đi
dựng `LD_LIBRARY_PATH` trong container của họ.

### Nếu bạn `go get` chứ không clone kho

`build.sh` chép thư viện vào `bindings/go/lib`, nhưng khi module đến từ
`go get` thì nó nằm trong module cache — **chỉ đọc**, nên không chép vào đó
được. Dựng thư viện ở bất kỳ bản sao nào của kho rồi trỏ `CGO_LDFLAGS` vào:

```bash
git clone https://github.com/hwanngo/vietpii && cd vietpii
cargo build --release -p vietpii-ffi

cd /duong/dan/toi/du-an-cua-ban
CGO_LDFLAGS="-L/duong/dan/toi/vietpii/target/release" go build ./...
```

Linker sẽ cảnh báo rằng thư mục `lib` trong module cache không tồn tại. Cảnh
báo đó vô hại: đường dẫn `-L` của bạn đứng trước và tìm thấy thư viện.

Nếu muốn link động, sửa `LDFLAGS` trong [`vietpii.go`](vietpii.go) thành
`-lvietpii_ffi` trỏ tới `libvietpii_ffi.dylib`/`.so` và tự lo đường dẫn tìm
thư viện lúc chạy (`install_name_tool` trên macOS, `-rpath` trên Linux).

### Vì sao `include/vietpii.h` có hai bản

Bản gốc là [`crates/vietpii-ffi/include/vietpii.h`](../../crates/vietpii-ffi/include/vietpii.h),
sinh bằng `cbindgen`. Bản trong `bindings/go/include/` là **bản copy**, và nó
phải có ở đây vì `go get github.com/hwanngo/vietpii/bindings/go` chỉ tải về cây
thư mục của module này — không có header thì cgo không biên dịch được.

`build.sh` đồng bộ hai bản, và CI kiểm lại rằng chúng khớp nhau. Đừng sửa tay
bản nào.

## Cross-compile

cgo làm cross-compile khó hơn Go thuần đáng kể, và đây là chỗ hay mất thời
gian nhất. `GOOS`/`GOARCH` một mình **không** đủ: còn phải có một thư viện
native cho đúng nền tảng đích, và một C cross-compiler để cgo gọi.

Cách làm, cho mỗi nền tảng đích:

```bash
# 1. thư viện native cho đích
rustup target add aarch64-unknown-linux-gnu
cargo build -p vietpii-ffi --release --target aarch64-unknown-linux-gnu
cp ../../target/aarch64-unknown-linux-gnu/release/libvietpii_ffi.a lib/

# 2. trình biên dịch C cho đích, rồi build
CGO_ENABLED=1 CC=aarch64-linux-gnu-gcc GOOS=linux GOARCH=arm64 go build ./...
```

Dễ hơn nhiều là build **trong** môi trường đích: một container Linux cho bản
Linux, một runner macOS cho bản macOS. Workflow
[`bindings.yml`](../../.github/workflows/bindings.yml) làm đúng vậy — mỗi nền
tảng một runner, không cross-compile gì.

`CGO_ENABLED=0` thì package này không biên dịch được. Nếu bạn cần một binary
hoàn toàn tĩnh không cgo thì vietpii không dùng được qua Go; hãy gọi nó như một
tiến trình riêng (`vietpii-cli`) hoặc một service.

## Offset là byte, không phải rune

`Finding.Start` và `Finding.End` là **byte offset** trên chuỗi bạn truyền vào,
hệt như trong Rust. Nên:

```go
text[f.Start:f.End] == f.Text     // luôn đúng
```

Đây là chỗ Go thuận hơn Java và JavaScript: cả Go và Rust đều đánh chỉ số chuỗi
theo byte UTF-8, nên không có phép chuyển đổi nào để làm sai. Nếu bạn cần chỉ
số theo rune (ví dụ để đếm ký tự cho người đọc), tự tính:
`len([]rune(text[:f.Start]))`.

Cùng một thực thể, trong Java sẽ có offset khác — xem
[`docs/bindings.md`](../../docs/bindings.md).

## Vòng đời và đồng thời

`Engine` và `Redaction` giữ bộ nhớ do Rust cấp. Luôn `defer Close()`.
`runtime.AddCleanup` là lưới an toàn khi bạn quên, nhưng thời điểm nó chạy là
không xác định — với một tiến trình xử lý nhiều văn bản, quên `Close` nghĩa là
bộ nhớ tăng dần.

Một `Engine` dùng được từ nhiều goroutine cùng lúc: nó chỉ đọc. Dựng engine một
lần và chia sẻ; `vietpii.New()` phải biên dịch regex nên không rẻ.

`Redaction.Text` và `.Mapping` đã được copy sang bộ nhớ Go, đọc được cả sau khi
`Close`. `Restore` và `RestoreIn` thì cần handle native, nên phải gọi trước.

Kết quả của `Analyze` và `Redact` **không** phụ thuộc vào `Engine`: đóng engine
trước khi dùng chúng vẫn an toàn.

## Lỗi

Mọi lỗi từ tầng native là `*vietpii.Error`, mang mã và thông điệp của thư viện:

```go
var e *vietpii.Error
if errors.As(err, &e) && e.Name == "INVALID_OPERATOR" { /* ... */ }
```

Panic trong Rust không băng qua biên FFI: tầng C bắt lại và trả về mã
`PANIC`.

## Giấy phép

MIT HOẶC Apache-2.0, như phần còn lại của kho.
