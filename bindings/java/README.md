# vietpii cho Java

Binding Java trên [C ABI](../../crates/vietpii-ffi) của `vietpii`: phát hiện và
che dữ liệu cá nhân trong văn bản tiếng Việt. Dùng **Panama** (Foreign Function
& Memory API, JEP 454) thay cho JNI, nên trong kho này không có một dòng C
trung gian nào.

```java
try (Engine engine = Engine.create()) {
    for (Finding f : engine.analyze("Chị Lê Thị Hoà, gọi 0912345678")) {
        System.out.println(f.entity() + " " + f.start() + ".." + f.end());
    }

    try (Redaction r = engine.redact("Chị Lê Thị Hoà, gọi 0912345678")) {
        System.out.println(r.text());                  // Chị <PERSON_1>, gọi <PHONE_1>
        System.out.println(r.restoreIn("Đã gọi <PHONE_1>."));  // Đã gọi 0912345678.
    }
}
```

Ví dụ đầy đủ, chạy được: [`BasicExample`](src/test/java/io/github/hwanngo/vietpii/BasicExample.java),
chạy bằng `./example.sh`.

## Yêu cầu

- **Java 22 trở lên.** Panama chỉ final từ JDK 22. Không hạ xuống 17 được, và
  nếu buộc phải hỗ trợ 17 thì phải viết lại bằng JNI — xem
  [`docs/bindings.md`](../../docs/bindings.md).
- JVM phải chạy với **`--enable-native-access=ALL-UNNAMED`**. Thiếu cờ này thì
  JDK 24+ in cảnh báo, và các bản sau sẽ báo lỗi. Trong một ứng dụng dạng module
  thì thay `ALL-UNNAMED` bằng tên module của bạn.
- Thư viện native `libvietpii_ffi` cho nền tảng đang chạy (xem bên dưới).

## Dựng và chạy test

```bash
cd bindings/java
./build.sh        # cargo build -p vietpii-ffi --release, rồi chép vào resources
mvn test
```

`build.sh` cần Rust toolchain (>= 1.85). Nó đặt thư viện vào
`src/main/resources/vietpii/native/<os>-<arch>/`, nơi `NativeLibrary` tìm thấy
nó trong classpath.

## Thư viện native được tìm như thế nào

[`NativeLibrary`](src/main/java/io/github/hwanngo/vietpii/internal/NativeLibrary.java)
thử ba cách, theo thứ tự:

1. `-Dvietpii.library.path=/duong/dan/libvietpii_ffi.dylib` — đường dẫn tới
   chính file thư viện. Dùng khi bạn tự dựng và muốn kiểm soát.
2. Tài nguyên trong classpath: `/vietpii/native/<os>-<arch>/<tên file>`. Đây là
   cách artifact phát hành hoạt động — thư viện cho các nền tảng phổ biến được
   nhúng sẵn trong jar, giải nén ra file tạm rồi nạp.
3. `java.library.path`, qua `System.loadLibrary`.

Nếu cả ba đều không ra, ngoại lệ nêu đúng ba cách trên. Tên nền tảng là
`darwin-arm64`, `darwin-x64`, `linux-arm64`, `linux-x64`, `windows-x64`.

Xem [`docs/bindings.md`](../../docs/bindings.md) về việc nền tảng nào được
nhúng sẵn và vì sao.

## Offset là UTF-16, không phải byte

Đây là chỗ dễ sai nhất của binding này, nên nó được nói thẳng:

| | `Finding.start()` / `end()` | `Finding.utf8Start()` / `utf8End()` |
|---|---|---|
| đếm theo | đơn vị mã UTF-16 | byte UTF-8 |
| dùng với | `String.substring` | `text.getBytes(UTF_8)` |
| giống | JavaScript | Rust, Go |

```java
text.substring(f.start(), f.end()).equals(f.text())   // luôn đúng
```

Với tiếng Việt hai con số **luôn** khác nhau: "Nguyễn" là 6 đơn vị UTF-16 nhưng
8 byte UTF-8. Dùng lẫn chúng thì `substring` cắt sai chỗ, và chuỗi cắt sai vẫn
trông như một chuỗi hợp lệ — nên lỗi đi rất xa trước khi có ai nhận ra. Việc
chuyển đổi được làm ở tầng C (một lượt quét cho cả mảng kết quả), không ở Java,
và [`OffsetTest`](src/test/java/io/github/hwanngo/vietpii/OffsetTest.java) kiểm nó
bằng văn bản tiếng Việt có dấu, emoji ngoài BMP, và cả hai hệ offset cạnh nhau.

Chỉ dùng `utf8Start`/`utf8End` khi bạn thật sự làm việc trên mảng byte — ví dụ
gửi offset sang một service viết bằng Rust.

## Vòng đời

`Engine` và `Redaction` giữ bộ nhớ do Rust cấp, nên cả hai là `AutoCloseable`.
Dùng try-with-resources.

Dựng `Engine` không rẻ (phải biên dịch regex), nên dựng một lần và dùng lại.

`Redaction.text()` và `.mapping()` đã được copy sang bộ nhớ Java, đọc được cả
sau `close()`. `restore()` và `restoreIn()` thì cần handle native nên phải gọi
trước.

Kết quả của `analyze` và `redact` **không** phụ thuộc vào `Engine`: đóng engine
trước khi dùng chúng vẫn an toàn.

## Đồng thời

Một `Engine` dùng được từ nhiều thread cùng lúc: nó chỉ đọc. Kể cả virtual
thread — thông điệp lỗi của tầng C nằm trong thread-local, nhưng giữa hai
downcall liên tiếp không có điểm chặn nào nên virtual thread không bị tháo khỏi
carrier thread ở giữa. `EngineTest.errorsOnVirtualThreads` kiểm chính điều đó.

`close()` thì không an toàn khi gọi song song với lần dùng cuối.

## Layout struct được kiểm, không được tin

Panama buộc phải khai `MemoryLayout` cho từng struct C **bằng tay**
([`Layouts`](src/main/java/io/github/hwanngo/vietpii/internal/Layouts.java)). Một
`paddingLayout` thiếu sẽ làm mọi trường sau nó đọc lệch, và giá trị lệch vẫn
trông như dữ liệu thật.

Nên tầng C tự báo kích thước và vị trí trường của chính nó qua
`vietpii_abi_info()`, và
[`AbiLayoutTest`](src/test/java/io/github/hwanngo/vietpii/AbiLayoutTest.java) so
từng con số với layout viết tay. Test đó cũng là cái sẽ bắt được trường hợp chạy
trên nền tảng 32-bit, nơi `size_t` không còn là 8 byte.

## Lỗi

Mọi lỗi từ tầng native là `VietpiiException`, mang mã và tên hằng:

```java
catch (VietpiiException e) {
    if ("INVALID_OPERATOR".equals(e.statusName())) { ... }
}
```

Panic trong Rust không băng qua biên FFI: tầng C bắt lại và trả về mã `PANIC`.

## Giấy phép

MIT HOẶC Apache-2.0, như phần còn lại của kho.
