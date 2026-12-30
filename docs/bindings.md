# Binding: ngôn ngữ nào đi đường nào

`vietpii` là một thư viện Rust. Mỗi ngôn ngữ khác gọi tới nó qua **một** trong
ba con đường, và lựa chọn ấy không tuỳ tiện: nó quyết định ai phải dựng gì, lỗi
offset nào có thể xảy ra, và thư viện có chạy được ở đâu.

| Ngôn ngữ | Đường | Crate / module | Người dùng cần |
|---|---|---|---|
| Rust | trực tiếp | `vietpii` | `cargo add vietpii` |
| Python | **PyO3** | `crates/vietpii-py` | `pip install vietpii` |
| JavaScript / TypeScript | **WASM** | `crates/vietpii-wasm` | `npm install vietpii-wasm` |
| Go | **C ABI** + cgo | `crates/vietpii-ffi` → `bindings/go` | Rust toolchain, tự dựng |
| Java | **C ABI** + Panama | `crates/vietpii-ffi` → `bindings/java` | JDK 22+, thư viện nhúng trong jar |
| Ruby | **C ABI** + gem `ffi` | `crates/vietpii-ffi` → `bindings/ruby` | RubyGems, gem riêng cho từng nền tảng |
| .NET / C# | **C ABI** + P/Invoke | `crates/vietpii-ffi` → `bindings/dotnet` | chưa lên NuGet; `.nupkg` ở Releases |
| C / C++ | **C ABI** trực tiếp | `crates/vietpii-ffi` | header + thư viện |

## Vì sao Python đi PyO3

PyO3 nói trực tiếp với CPython ABI: nó dựng được `list` và `dict` thật, ném
được `ValueError` thật, và `maturin` đóng gói thành wheel có sẵn nhị phân cho
mọi nền tảng phổ biến. Người dùng chỉ `pip install`, không cần Rust.

Đi qua C ABI thay vào đó sẽ phải tự dựng lại tất cả những thứ đó bằng `ctypes`
hoặc `cffi`, chậm hơn và không cho được object Python tự nhiên. Không có lý do
nào để chọn.

## Vì sao JS/TS đi WASM

Ở chế độ chỉ-luật, `vietpii` không cần model và không đọc file nào. Nên toàn bộ
việc phát hiện PII **chạy được ngay trong trình duyệt**: văn bản của người dùng
không phải rời khỏi máy họ. Đó là tính chất mà một API phía server không thể
có, và nó là lý do thật sự để chọn WASM chứ không chỉ là "WASM tiện".

Một native addon cho Node (qua C ABI) sẽ nhanh hơn một chút nhưng chỉ chạy
trong Node, phải nhúng nhị phân cho từng nền tảng, và không dùng được trong
trình duyệt — mất đúng cái tính chất đáng giá nhất.

## Vì sao Go và Java đi chung một tầng C ABI

Cả hai không có đường nào tốt hơn C:

- **Go** chỉ gọi thư viện native qua cgo, và cgo chỉ hiểu C.
- **Java** có Panama (`java.lang.foreign`), cũng chỉ gọi được C ABI. JNI thì
  cần một lớp C trung gian — tức là vẫn C, cộng thêm việc phải tự viết và tự
  dựng lớp đó.

Viết hai tầng FFI riêng sẽ nhân đôi đúng loại lỗi khó tìm nhất: vòng đời bộ
nhớ, chuyển đổi offset, panic băng qua biên. Nên có **một** tầng duy nhất —
[`crates/vietpii-ffi`](../crates/vietpii-ffi) — và nó được test bằng
`cargo test` và kiểm dưới Miri, chứ không chỉ được test gián tiếp qua hai
binding.

Đó cũng là crate duy nhất trong kho được dùng `unsafe`; lõi `vietpii` giữ nguyên
`#![forbid(unsafe_code)]`.

### Hợp đồng của tầng C ABI

- **Không panic nào băng qua biên.** Mọi hàm bọc thân trong `catch_unwind` và
  trả về mã lỗi số; `PANIC` nghĩa là đã bắt được.
- **Rust cấp thì Rust giải phóng.** Mỗi handle có hàm `*_free` riêng. Bên gọi
  không bao giờ gọi `free()` của C lên con trỏ của vietpii — bộ cấp phát của
  Rust có thể không phải `malloc`.
- **Chuỗi là con trỏ + độ dài**, không kết thúc NUL. Văn bản thật (nhất là log)
  có thể chứa byte `0`, và một API dựa trên NUL sẽ thất bại đúng vào dữ liệu
  hay gặp nhất.
- **Kết quả trả theo mảng.** Một lệnh gọi lấy cả mảng kết quả, không phải mỗi
  phần tử một lần qua biên: với một văn bản dài, chi phí biên sẽ lấn át cả việc
  phát hiện.
- **Con trỏ mờ**, tạo và hủy tường minh. Bên gọi không bao giờ đọc vào bên
  trong engine.

## Vì sao Ruby đi C ABI qua gem `ffi`

Ruby không có đường nào tương đương PyO3: không có API mở rộng nào vừa ổn định
vừa cho phép viết bằng Rust mà không phải dựng extension C cho từng bản Ruby.
Viết extension gốc sẽ buộc người dùng có toolchain lúc `gem install`, đúng cái
phiền mà Python tránh được nhờ wheel.

Gem `ffi` dùng libffi để gọi thẳng C ABI lúc chạy, nên gem là **Ruby thuần**:
không biên dịch gì khi cài, chỉ cần thư viện gốc nằm cạnh nó. Đổi lại, layout
struct phải khai bằng tay — xem mục dưới.

Một điểm Ruby may hơn JavaScript: `String#byteslice` cắt theo byte, nên offset
byte của lõi dùng được thẳng, không phải quy đổi sang UTF-16.

## Vì sao .NET đi C ABI qua P/Invoke

.NET có sẵn cách gọi C ABI dựng trong runtime, nên không cần thư viện thứ ba
nào cả: `[DllImport]` là một phần của nền tảng, khác với Ruby phải kéo gem
`ffi` và libffi về.

Điều đó đổi lấy một bất lợi. `[StructLayout(LayoutKind.Sequential)]` chỉ nói
"đừng sắp xếp lại trường"; nó **không** nói gì về việc layout ấy có khớp với
Rust hay không. Cùng loại nợ với Panama và với `FFI::Struct`, và chữa bằng
cùng một cách: so chéo với `vietpii_abi_info()` — xem `## Layout struct`.

Gói NuGet mang thư viện native theo đúng cách nền tảng quy định,
`runtimes/<rid>/native/`, nên người dùng C# chỉ cần `dotnet add package`, không
cần Rust toolchain — giống Java, khác Go.

## Offset: chỗ dễ sai nhất

Rust đếm **byte UTF-8**. Python đếm **ký tự** (code point). JavaScript và Java
đếm **đơn vị mã UTF-16**. Go đếm byte, giống Rust.

Với tiếng Việt ba con số này khác nhau gần như ở mọi câu. Cùng một văn bản, cùng
một số điện thoại:

```
"Anh Nguyễn Văn An, CCCD 001199012345, gọi 0912345678"
                                           ^
         byte UTF-8 (Rust, Go):  47
   đơn vị UTF-16 (Java, JS):     42
        code point (Python):     42
```

Dùng lẫn chúng thì phép cắt chuỗi lệch đi — và **chuỗi cắt sai vẫn là một chuỗi
hợp lệ**, nên lỗi không nổ ra ở chỗ gây ra nó. Với một thư viện che PII thì
đoạn cắt lệch nghĩa là dữ liệu cá nhân bị lộ một phần, nên đây không phải lỗi
thẩm mỹ.

Cách xử lý, giống nhau ở mọi binding: **phơi cả hai hệ, đặt tên để không lẫn
được, và kiểm bằng văn bản có dấu.**

| Binding | Hệ "tự nhiên" của ngôn ngữ | Hệ byte UTF-8 |
|---|---|---|
| `vietpii-py` | `char_start`, `char_end` (code point) | `start`, `end` |
| `vietpii-wasm` | `charStart`, `charEnd` (UTF-16) | `start`, `end` |
| `bindings/go` | `Start`, `End` (byte) | cùng một cái |
| `bindings/java` | `start()`, `end()` (UTF-16) | `utf8Start()`, `utf8End()` |
| `bindings/ruby` | `start`, `finish` (byte) | cùng một cái |
| `bindings/dotnet` | `Start`, `End` (UTF-16) | `ByteStart`, `ByteEnd` |

`bindings/dotnet` theo đúng quy ước của Java, vì cùng một lý do: `string`
của .NET là UTF-16, nên cái tên trần `Start` phải là thứ dùng được với
`Substring`. Go và Ruby không cần hai cột: cả hai làm việc trên byte
(`String#byteslice` của Ruby ăn thẳng offset byte), nên hệ "tự nhiên" của
chúng **chính là** hệ byte.

Java đi ngược quy ước của hai binding kia, và đó là có chủ ý: ở `vietpii-py` và
`vietpii-wasm`, `start` là byte còn hệ tự nhiên mang tiền tố `char`. Trong Java
thì cái tên trần `start()` phải là hệ dùng được với `String.substring`, vì đó
là phép cắt mà gần như mọi người gọi, và dùng sai mặc định ở đây nghĩa là lộ
một phần dữ liệu cá nhân. Hệ byte vì vậy mang tên dài hơn và rõ hơn:
`utf8Start()`. Nếu một ngày ba binding được thống nhất lại thì nên thống nhất
theo hướng này, không phải ngược lại.

Việc chuyển đổi được làm **trong tầng C ABI**, không trong từng binding: đó là
nơi duy nhất còn giữ cả văn bản gốc lẫn danh sách offset, nên làm một lượt quét
cho cả mảng là đủ. Tính riêng từng kết quả sẽ là `O(n²)`, và với một file vài MB
thì có hàng chục nghìn kết quả.

Mọi test offset dùng văn bản tiếng Việt **có dấu**. Với chuỗi ASCII thì byte và
UTF-16 trùng nhau, nên một tầng chuyển đổi hỏng hoàn toàn vẫn cho test xanh.

## Layout struct: Go an toàn, Java, Ruby và .NET phải tự kiểm

cgo đọc layout từ chính header, nên Go không thể lệch. Panama buộc phải khai
`MemoryLayout` cho từng struct **bằng tay**, và một `paddingLayout` thiếu sẽ làm
mọi trường sau nó đọc lệch — thành những con số vẫn trông hợp lý.

Gem `ffi` cũng vậy: `FFI::Struct` là một khai báo bằng tay, và nó không đọc
header nên không có gì giữ cho nó khớp. `[StructLayout]` của .NET cũng thế —
nó sắp xếp các trường **bạn đã khai** theo đúng thứ tự, chứ không biết gì về
những trường bạn quên khai.

Nên tầng C tự báo kích thước và vị trí trường của chính nó qua
`vietpii_abi_info()`. `AbiLayoutTest` (Java), `check_abi!` (Ruby) và
`AbiGuard` (.NET) so từng con số với layout viết tay; bên Ruby phép so chạy
ngay khi `require` nạp thư viện và bên .NET ngay trước lời gọi native đầu
tiên, nên một cặp binding/thư viện lệch nhau hỏng ở đó chứ không đọc nhầm byte
về sau.

Bên .NET có thêm một chi tiết: phép so **chỉ chạm tới những struct binding ấy
thật sự khai** — kiểm một struct không ai đọc thì phép kiểm chỉ còn là nghi
thức. Khi binding mới chỉ phát hiện, danh sách có ba struct; lúc thêm `redact`
thì `VietpiiMapping`, `VietpiiOperator` và `VietpiiOwnedStr` vào cùng một lúc
với lúc được khai, không sớm hơn và không muộn hơn. `VietpiiEngineOptions` vẫn
nằm ngoài, vì binding chưa dựng engine theo tuỳ chọn.
Test đó cũng là cái sẽ bắt được trường hợp chạy trên nền tảng 32-bit, nơi
`size_t` không còn là 8 byte.

## Đóng gói thư viện gốc

Go và Java cần cùng một thư viện native nhưng ở hai thời điểm khác nhau, nên
cách đóng gói khác nhau. Đây là quyết định, cùng lý do:

### Java: nhúng sẵn trong jar

Thư viện cho năm nền tảng — `linux-x64`, `linux-arm64`, `darwin-arm64`,
`darwin-x64`, `windows-x64` — được dựng trên runner GitHub (`darwin-x64` dựng chéo
trên máy arm64) rồi nhúng vào jar dưới `/vietpii/native/<os>-<arch>/`. Lúc chạy,
`NativeLibrary` giải nén ra file tạm rồi nạp.

Làm được vì **Java nạp thư viện lúc chạy**: một jar mang được nhị phân cho mọi
nền tảng, và JVM chỉ lấy đúng cái nó cần. Người dùng thêm jar vào
classpath là xong (chưa có trên Maven Central, tải ở Releases) — không cần Rust, không cần biết vietpii viết bằng gì.

Nền tảng ngoài danh sách thì tự dựng và chỉ đường bằng
`-Dvietpii.library.path=...`. Danh sách năm nền tảng trên là những gì
GitHub-hosted runner cung cấp; thêm nền tảng nghĩa là thêm runner.

### Go: người dùng tự dựng

cgo link **lúc build**, không lúc chạy, nên không có cách nào nhúng nhị phân vào
một module Go cho người dùng. Một module Go cũng không có cơ chế "chạy script
sau khi tải về" — và nếu có thì nó sẽ là một cơ chế đáng ngại.

Nên `bindings/go` yêu cầu chạy `./build.sh` trước `go build`, và README nói
thẳng điều đó ở ngay đầu. Mặc định là **link tĩnh**
(`libvietpii_ffi.a`): binary đi ra không phụ thuộc vào `.so`/`.dylib` nào ở máy
đích, nên người dùng không phải dựng `LD_LIBRARY_PATH` trong container của họ.
Đổi lại binary to thêm khoảng 2 MB — đánh đổi đúng cho một thư viện.

Hệ quả phải nói rõ: **cross-compile khó hơn Go thuần đáng kể.** `GOOS`/`GOARCH`
một mình không đủ, còn cần thư viện native cho đúng đích và một C
cross-compiler. Cách dễ hơn là build trong môi trường đích. Chi tiết trong
[`bindings/go/README.md`](https://github.com/hwanngo/vietpii/blob/main/bindings/go/README.md).

### Header được commit, không chỉ được sinh

`crates/vietpii-ffi/include/vietpii.h` sinh bằng `cbindgen` nhưng **được
commit**, và CI kiểm lại rằng sinh ra đúng bản đã commit. Lý do: header là API
công khai — Go đọc nó qua cgo, người dùng C đọc nó trực tiếp. Nếu chỉ sinh lúc
build thì một thay đổi ABI sẽ lặng lẽ đi qua review; commit nó thì thay đổi ABI
hiện ra trong diff.

`bindings/go/include/vietpii.h` là bản copy, vì `go get` chỉ tải cây thư mục của
module đó. CI kiểm hai bản khớp nhau.

## `restore_in` với chuỗi rỗng: một sentinel của tầng C

`vietpii_redaction_restore_in` coi `text_len == 0` là "khôi phục chính văn bản
đã che". Hợp lý cho một API C — nó tiết kiệm một hàm — nhưng đưa thẳng lên
ngôn ngữ chủ thì thành một cái bẫy **rò rỉ dữ liệu**: `restore_in(câu trả lời
của mô hình)` gặp câu trả lời rỗng sẽ nhả ra toàn bộ văn bản gốc, kèm dữ liệu
cá nhân thật, đúng chỗ người viết đang chờ một chuỗi rỗng.

Cả bốn binding đi qua C ABI — `bindings/go`, `bindings/java`,
`bindings/ruby`, `bindings/dotnet` — chặn chuỗi rỗng ngay trong binding và trả
về chuỗi rỗng; ai muốn hành vi sentinel thì gọi `restore`/`Restore`, nơi nó là
điều duy nhất phương thức ấy làm. Ruby là cái chặn sau cùng, ở `0.1.0-rc.4`:
`0.1.0-rc.3` phát hành lên RubyGems khi `restore_in("")` ở đó còn trả về cả văn
bản đã khôi phục.

Python và WASM/JS không dính: Python đi thẳng PyO3 vào lõi, còn WASM không lộ
`restore_in` ra ngoài. Sentinel chỉ tồn tại ở `crates/vietpii-ffi`, không ở lõi
— `Redaction::restore()` của lõi chính là `restore_in(&self.text)`.

## Tùy chọn chưa có ở mọi binding

`Engine::builder().decode_percent_encoding(true)` — giải `%20` và `%E1%BA%A7`
trước khi quét — hiện **chỉ có ở lõi Rust và CLI** (`--decode-percent`). Tầng C
ABI chưa mang nó qua, nên Python, WASM/JS, Go, Ruby, Java và .NET **không có**.

Đó là nợ, không phải thiết kế: tùy chọn này cần một trường mới trong struct
options của tầng C ABI, và thêm trường vào struct đó là thay đổi phá vỡ ABI với
các binary đã dựng (xem `## Layout struct`). Nên nó nên đi cùng một đợt thay đổi
ABI khác, chứ không tự nó một lần.

## Phiên bản tối thiểu

| | Yêu cầu | Vì sao |
|---|---|---|
| Rust | 1.85 | MSRV của lõi; edition 2024 |
| Go | 1.24 | `runtime.AddCleanup` làm lưới an toàn khi quên `Close` |
| Java | **22** | Panama final từ JEP 454 |
| .NET | **8.0** | `NativeLibrary` để tôn trọng `VIETPII_LIBRARY`; netstandard2.0 không có |

Java 17 thì **không** chạy được binding này. Nếu buộc phải hỗ trợ 17 thì phải
viết lại bằng JNI: thêm một thư viện C trung gian, thêm một bước dựng, và
`GetStringUTFChars` trả về **CESU-8** chứ không phải UTF-8 — một bẫy nữa đúng
ngay chỗ đã khó nhất. Panama tránh được cả ba. Vì vậy mức tối thiểu là 22, và
đó là một lựa chọn có chủ ý, không phải sự thiếu sót.

## Chạy test của từng binding

```bash
# tầng C ABI
cargo test -p vietpii-ffi
# vòng đời bộ nhớ thô; cần nightly có miri, và -Zmiri-disable-isolation vì
# test đọc biến môi trường
MIRIFLAGS=-Zmiri-disable-isolation \
  cargo +nightly-2026-12-10 miri test -p vietpii-ffi --test abi

# Go
cd bindings/go && ./build.sh && go vet ./... && go test -race ./...

# Java
cd bindings/java && ./build.sh && mvn test

# Ruby (hoặc `just ruby` từ gốc kho)
cargo build --release -p vietpii-ffi
cd bindings/ruby && VIETPII_LIBRARY=../../target/release/libvietpii_ffi.dylib \
  ruby test/test_vietpii.rb

# .NET (hoặc `just dotnet` từ gốc kho)
cargo build --release -p vietpii-ffi
cd bindings/dotnet && VIETPII_LIBRARY=../../target/release/libvietpii_ffi.dylib \
  dotnet test tests/Vietpii.Tests/Vietpii.Tests.csproj
```

Go và Java mỗi bên có một ví dụ chạy được, và cả hai đều tự khẳng định offset
cắt đúng chỗ trên văn bản tiếng Việt có dấu (bên Ruby, `test_vietpii.rb` kiểm
đúng điều đó, kể cả khẳng định rằng dùng `[]` với offset byte thì SAI; bên
.NET, `OffsetTests` ghi hẳn ra chuỗi sai mà offset byte cắt được):

```bash
cd bindings/go   && go run ./examples/basic
cd bindings/java && ./example.sh
```
