# vietpii cho .NET

Binding .NET của [vietpii](https://github.com/hwanngo/vietpii) — thư viện Rust
phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.

## Cài

Gói **chưa lên NuGet**. Bản dựng sẵn đính kèm ở
[Releases](https://github.com/hwanngo/vietpii/releases) — `.nupkg` ở đó mang
thư viện native cho cả năm RID, nên cài thẳng được:

```bash
dotnet add package Vietpii --source /duong/dan/toi/thu-muc-chua-nupkg
```

Hoặc dựng từ kho:

```bash
cargo build --release -p vietpii-ffi
export VIETPII_LIBRARY="$PWD/target/release/libvietpii_ffi.dylib"   # .so trên Linux
dotnet test bindings/dotnet/tests/Vietpii.Tests/Vietpii.Tests.csproj
```

Khi gói lên NuGet, `VIETPII_LIBRARY` không còn cần: thư viện native đi kèm gói
ở `runtimes/<rid>/native/` và .NET tự nạp đúng bản cho nền tảng đang chạy.

## Dùng

```csharp
using Vietpii;

using var engine = Engine.CreateDefault();

var text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678";
foreach (var f in engine.Analyze(text))
{
    Console.WriteLine($"{f.Entity} {f.Score:0.00} {f.Text}");
    Console.WriteLine(text.Substring(f.Start, f.End - f.Start));  // đúng bằng f.Text
}
```

In ra:

```
PERSON 0.82 Nguyễn Thị Hồng Nhung
Nguyễn Thị Hồng Nhung
PHONE 1.00 0912345678
0912345678
```

`Engine` dùng được **song song từ nhiều luồng**; không phương thức nào sửa nó.
`Dispose` đúng một lần khi xong.

## Che và khôi phục

```csharp
using var r = engine.Redact("Gọi 0912345678 hoặc 0987654321");

Console.WriteLine(r.Text);              // Gọi <PHONE_1> hoặc <PHONE_2>
Console.WriteLine(r.RestoresExactly);   // True
Console.WriteLine(r.Restore());         // Gọi 0912345678 hoặc 0987654321
```

Năm toán tử, mặc định là `Pseudonymize`:

| | kết quả | khôi phục |
|---|---|---|
| `Operator.Label()` | `<PHONE>` | từng mục được, cả câu thì không — xem dưới |
| `Operator.Remove()` | *(bỏ hẳn)* | không |
| `Operator.Mask()` | `******5678` | không |
| `Operator.Hash(key)` | `<PHONE:7353d0>` | không; nhưng đối chiếu được giữa các văn bản |
| `Operator.Pseudonymize()` | `<PHONE_1>` | được |

Nửa sau của luồng dùng với mô hình ngôn ngữ: che trước khi gửi, rồi
`RestoreIn` trên câu trả lời, nơi nhãn còn nguyên nhưng chữ quanh nó đã khác.

```csharp
var reply = "Tôi đã gọi <PHONE_2> trước.";
r.RestoreIn(reply);   // Tôi đã gọi 0987654321 trước.
```

### Đọc `ByteExact` một mình là sai

Lõi phơi ra hai vị từ, và **không cái nào một mình** trả lời được câu hỏi bạn
thật sự hỏi.

`FullyReversible` nói mọi **giá trị** đều khôi phục được, không phải mọi cách
viết: `0912345678` và `+84912345678` dùng chung một nhãn, nên cả hai chỗ nhận lại
cách viết đầu. Với `Label`, hai số điện thoại khác nhau cùng thành `<PHONE>`, khôi
phục không biết chỗ nào là chỗ nào, nên nó là `false`:

```
Gọi <PHONE> hoặc <PHONE>
  restore -> Gọi 0912345678 hoặc 0912345678    ← số thứ hai mất hẳn
```

`ByteExact` thì tệ hơn: lõi lọc ra những mục khôi phục được **rồi mới** kiểm.
Với `Remove`, `Mask` và `Hash` không mục nào khôi phục được, nên tập cần kiểm
rỗng và `ByteExact` trả về `true` một cách **rỗng nghĩa** — đúng ba trên năm
toán tử.

Nên dùng `RestoresExactly`, là cả hai cùng đúng. Đó là vị từ duy nhất đọc một
mình được.

### `RestoreIn("")` trả về chuỗi rỗng

Tầng C ABI coi độ dài 0 là sentinel nghĩa là "khôi phục chính văn bản đã che".
Binding này **không** chuyển cái sentinel ấy lên: để nguyên thì
`RestoreIn(câu trả lời của mô hình)` gặp câu trả lời rỗng sẽ nhả ra toàn bộ
văn bản gốc kèm dữ liệu cá nhân thật, ngay chỗ người viết đang chờ chuỗi rỗng.
Muốn hành vi đó thì gọi `Restore()`, nơi nó là điều duy nhất phương thức ấy
làm.

## Offset: đọc kỹ chỗ này

`Finding` mang hai hệ toạ độ, và lấy nhầm hệ **không làm chương trình nổ** —
nó chỉ cắt ra sai chỗ.

| | đếm theo | dùng với |
|---|---|---|
| `Start` / `End` | đơn vị mã UTF-16 | `string.Substring` |
| `ByteStart` / `ByteEnd` | byte UTF-8 | mảng byte UTF-8 |

Tên ngắn thuộc về cặp đúng là có chủ ý: `text.Substring(f.Start, f.End - f.Start)`
là thứ người ta viết theo phản xạ, và nó đúng.

Vì sao dễ sai: trên văn bản **không dấu** hai hệ trùng nhau, nên code sai vẫn
chạy đúng cho tới khi gặp chữ có dấu. Với câu ở trên, tên người nằm ở
`utf16[4, 25)` nhưng `byte[6, 33)`. Cắt bằng offset byte cho ra:

```
uyễn Thị Hồng Nhung, SĐT 09
```

Vẫn là tiếng Việt, vẫn trông như một kết quả. Test `OffsetTests` khẳng định cả
hai chiều — cặp đúng ra đúng tên, cặp sai ra đúng cái sai ghi sẵn — nên không
ai "sửa" nhầm chiều mà CI vẫn xanh.

## Hàng rào ABI

Các `[StructLayout]` trong `Native.cs` là bản **chép tay** của
`crates/vietpii-ffi/include/vietpii.h`. Không có gì tự động giữ cho hai bên
khớp: thêm một trường vào `VietpiiFinding` ở lõi mà quên sửa ở đây thì chương
trình vẫn chạy, chỉ đọc sai trường và cho ra offset rác.

Lõi tự khai kích thước và offset qua `vietpii_abi_info()`, nên binding so chéo
trước lời gọi đầu tiên. Lệch thì ném `AbiMismatchException` nêu đúng trường
nào:

```
struct layout mismatch between the Vietpii .NET binding and the native library —
size_finding: .NET nghĩ 120, thư viện nói 112;
offset_finding_score: .NET nghĩ 112, thư viện nói 104.
```

Thông điệp trên là **output thật**, lấy từ một lần cố tình chèn thêm trường để
kiểm rằng hàng rào có tác dụng.

Phép so chỉ chạm tới những struct binding này thật sự khai — hiện là
`VietpiiStr`, `VietpiiFinding`, `VietpiiEntityInfo`, `VietpiiMapping`,
`VietpiiOperator` và `VietpiiOwnedStr`. `VietpiiEngineOptions` chưa dùng tới
nên chưa kiểm; kiểm một struct không ai đọc là diễn trò.

## Chưa có gì

- **`vietpii_engine_new` với tuỳ chọn.** Mới có `CreateDefault()`, chưa chọn
  được tập thực thể, ngưỡng hay allow-list.
- **`netstandard2.0`.** Thư viện nhắm `net8.0`, vì resolver tôn trọng
  `VIETPII_LIBRARY` cần `NativeLibrary`, thứ `netstandard2.0` không có.
- **Gói trên NuGet.** Chưa đẩy.

## Giấy phép

MIT HOẶC Apache-2.0, như phần còn lại của kho.
