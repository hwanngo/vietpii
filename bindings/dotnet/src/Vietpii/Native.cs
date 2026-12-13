// Khai báo P/Invoke cho tầng C ABI của vietpii.
//
// Hợp đồng duy nhất là `crates/vietpii-ffi/include/vietpii.h`. Mọi struct ở
// đây là bản chép tay của header, nên không có gì tự động giữ cho hai bên
// khớp nhau — đó là việc của `AbiGuard`, chạy trước lời gọi đầu tiên.

using System;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Text;

[assembly: InternalsVisibleTo("Vietpii.Tests")]

namespace Vietpii;

/// <summary>Return code shared by every fallible entry point.</summary>
internal enum VietpiiStatus
{
    Ok = 0,
    NullPointer = 1,
    InvalidUtf8 = 2,
    UnknownEntity = 3,
    BadThreshold = 4,
    NoEntities = 5,
    InvalidOperator = 6,
    OutOfRange = 7,
    Panic = 8,
    Internal = 9,
}

/// <summary>
/// Chuỗi UTF-8 do vietpii sở hữu: con trỏ + độ dài, <b>không kết thúc bằng
/// NUL</b>.
/// </summary>
/// <remarks>
/// Đừng bao giờ đọc nó bằng <c>Marshal.PtrToStringUTF8</c> hay
/// <c>PtrToStringAnsi</c>: cả hai quét tới byte 0 đầu tiên, mà ở đây không có
/// byte 0 nào — chúng sẽ đọc tràn sang vùng nhớ kế tiếp. Luôn đọc theo
/// <see cref="Len"/>.
/// </remarks>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiStr
{
    public IntPtr Ptr;
    public nuint Len;
}

/// <summary>Kích thước và vị trí trường mà <b>bản dựng native</b> tự khai.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiAbiInfo
{
    public nuint SizeStr;
    public nuint SizeOwnedStr;
    public nuint SizeFinding;
    public nuint SizeMapping;
    public nuint SizeEngineOptions;
    public nuint SizeOperator;
    public nuint SizeEntityInfo;
    public nuint OffsetFindingUtf16Start;
    public nuint OffsetFindingScore;
    public nuint OffsetMappingRestorable;
    public nuint OffsetEngineOptionsThreshold;
    public nuint OffsetOperatorKey;
    public nuint OffsetEntityInfoInDefaultSet;
}

/// <summary>Một thực thể PII đã phát hiện, đúng layout của header.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiFinding
{
    public VietpiiStr Entity;
    public VietpiiStr Recognizer;
    public VietpiiStr Text;
    public VietpiiStr Normalized;
    public nuint Start;
    public nuint End;
    public nuint Utf16Start;
    public nuint Utf16End;
    public nuint NoteCount;
    public float Score;
}

/// <summary>Cách thay thế giá trị khi che.</summary>
internal enum VietpiiOperatorKind
{
    Label = 0,
    Remove = 1,
    Mask = 2,
    Hash = 3,
    Pseudonymize = 4,
}

/// <summary>Cấu hình operator. Trường nào không thuộc <c>Kind</c> thì bị bỏ qua.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiOperator
{
    public VietpiiOperatorKind Kind;
    public nuint KeepLast;
    public uint MaskChar;
    public IntPtr Key;
    public nuint KeyLen;
    public nuint HashLen;
}

/// <summary>Một giá trị đã bị thay, cùng vị trí của nó trong văn bản gốc.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiMapping
{
    public VietpiiStr Placeholder;
    public VietpiiStr Original;
    public VietpiiStr Entity;
    public nuint Start;
    public nuint End;
    public nuint Utf16Start;
    public nuint Utf16End;
    public byte Restorable;
}

/// <summary>
/// Chuỗi UTF-8 <b>do bên gọi sở hữu</b>, phải trả lại bằng
/// <c>vietpii_owned_str_free</c>.
/// </summary>
/// <remarks>
/// Khác <see cref="VietpiiStr"/>, vốn chỉ mượn bộ nhớ của một handle. Giữ cả
/// <see cref="Cap"/> để Rust giải phóng đúng khối đã cấp — đừng sửa ba trường
/// này, và đừng gọi <c>free()</c> của C lên <see cref="Ptr"/>: bộ cấp phát của
/// Rust có thể không phải malloc.
/// </remarks>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiOwnedStr
{
    public IntPtr Ptr;
    public nuint Len;
    public nuint Cap;
}

/// <summary>Mô tả một loại thực thể.</summary>
[StructLayout(LayoutKind.Sequential)]
internal struct VietpiiEntityInfo
{
    public VietpiiStr Label;
    public VietpiiStr Description;
    public VietpiiStr Sensitivity;
    public byte InDefaultSet;
}

internal static class Native
{
    /// <summary>
    /// Tên thư viện. .NET tự thêm tiền tố/hậu tố theo nền tảng
    /// (<c>libvietpii_ffi.so</c>, <c>libvietpii_ffi.dylib</c>,
    /// <c>vietpii_ffi.dll</c>).
    /// </summary>
    internal const string Lib = "vietpii_ffi";

    /// <summary>
    /// Biến môi trường trỏ thẳng tới file thư viện, dùng khi chạy từ cây mã
    /// nguồn. Gói NuGet không cần nó: thư viện nằm sẵn ở
    /// <c>runtimes/&lt;rid&gt;/native/</c>.
    /// </summary>
    internal const string LibraryEnvVar = "VIETPII_LIBRARY";

    // Resolver phải được cài TRƯỚC lời gọi P/Invoke đầu tiên của assembly.
    //
    // Đây là static ctor **viết tường minh**, và sự tường minh ấy là cả điểm
    // mấu chốt: có nó thì CLR bỏ cờ `beforefieldinit` của lớp, nên bộ khởi tạo
    // kiểu được bảo đảm chạy trước lần chạm đầu tiên vào bất kỳ thành viên
    // static nào — kể cả một phương thức `extern` khai bằng DllImport. Bỏ nó
    // đi và chỉ gán trường static thì CLR được phép khởi tạo *bất cứ lúc nào
    // trước* lần đọc trường, và thứ tự so với lời gọi P/Invoke không còn chắc.
    //
    // Mọi lời gọi native của binding đều đi qua lớp này, nên chặn ở đây là đủ.
    // `[ModuleInitializer]` cũng làm được, nhưng CA2255 cấm dùng nó trong code
    // thư viện (nó chạy khi module nạp, bất ngờ với người dùng gói).
    static Native()
    {
        NativeLibrary.SetDllImportResolver(typeof(Native).Assembly, Resolve);
    }

    private static IntPtr Resolve(string name, System.Reflection.Assembly asm, DllImportSearchPath? path)
    {
        if (name != Lib)
        {
            return IntPtr.Zero;
        }

        var explicitPath = Environment.GetEnvironmentVariable(LibraryEnvVar);
        if (!string.IsNullOrEmpty(explicitPath))
        {
            // Cố ý KHÔNG nuốt lỗi ở đây. Nếu người dùng đã chỉ rõ một đường dẫn
            // mà nó không nạp được thì rơi về cơ chế dò mặc định sẽ nạp một
            // thư viện KHÁC với cái họ yêu cầu — đúng kiểu hỏng âm thầm mà
            // binding này tồn tại để chặn.
            return NativeLibrary.Load(explicitPath);
        }

        // Dò theo cách thường, nhưng tự gọi chứ không trả IntPtr.Zero để .NET
        // tự dò. Lý do là thông điệp lỗi: khi .NET tự dò và thất bại, nó ném
        // một DllNotFoundException liệt kê hàng chục đường dẫn dlopen đã thử
        // và **không nhắc gì tới VIETPII_LIBRARY**, nên người đọc không biết
        // là có lối thoát ấy. Tự dò thì ta nói được điều đó.
        if (NativeLibrary.TryLoad(Lib, asm, path, out var handle))
        {
            return handle;
        }

        throw new DllNotFoundException(MissingLibraryMessage());
    }

    /// <summary>Thông điệp khi không tìm thấy thư viện native.</summary>
    internal static string MissingLibraryMessage() =>
        $"could not load the vietpii native library '{Lib}'. Either install the Vietpii NuGet " +
        $"package, which carries it for every supported platform, or set {LibraryEnvVar} to a " +
        "library you built yourself with `cargo build --release -p vietpii-ffi` (it lands in " +
        "target/release/).";

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_version();

    [DllImport(Lib)]
    internal static extern VietpiiAbiInfo vietpii_abi_info();

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_last_error();

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_status_name(VietpiiStatus status);

    [DllImport(Lib)]
    internal static extern nuint vietpii_entity_len();

    [DllImport(Lib)]
    internal static extern VietpiiStatus vietpii_entity_at(nuint index, out VietpiiEntityInfo @out);

    [DllImport(Lib)]
    internal static extern VietpiiStatus vietpii_engine_new_default(out IntPtr @out);

    [DllImport(Lib)]
    internal static extern void vietpii_engine_free(IntPtr h);

    [DllImport(Lib)]
    internal static extern nuint vietpii_engine_entity_len(EngineHandle h);

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_engine_entity_at(EngineHandle h, nuint index);

    [DllImport(Lib)]
    internal static extern VietpiiStatus vietpii_engine_analyze(
        EngineHandle h, byte[] text, nuint textLen, out IntPtr @out);

    [DllImport(Lib)]
    internal static extern nuint vietpii_findings_len(IntPtr h);

    [DllImport(Lib)]
    internal static extern IntPtr vietpii_findings_data(IntPtr h);

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_findings_note(IntPtr h, nuint index, nuint note);

    [DllImport(Lib)]
    internal static extern void vietpii_findings_free(IntPtr h);

    [DllImport(Lib)]
    internal static extern VietpiiOperator vietpii_operator_default();

    [DllImport(Lib)]
    internal static extern VietpiiStatus vietpii_engine_redact(
        EngineHandle h, byte[] text, nuint textLen, ref VietpiiOperator op, out IntPtr @out);

    [DllImport(Lib)]
    internal static extern VietpiiStr vietpii_redaction_text(RedactionHandle h);

    [DllImport(Lib)]
    internal static extern nuint vietpii_redaction_mapping_len(RedactionHandle h);

    [DllImport(Lib)]
    internal static extern IntPtr vietpii_redaction_mapping_data(RedactionHandle h);

    [DllImport(Lib)]
    internal static extern byte vietpii_redaction_is_fully_reversible(RedactionHandle h);

    [DllImport(Lib)]
    internal static extern byte vietpii_redaction_is_byte_exact(RedactionHandle h);

    [DllImport(Lib)]
    internal static extern VietpiiStatus vietpii_redaction_restore_in(
        RedactionHandle h, byte[] text, nuint textLen, out VietpiiOwnedStr @out);

    [DllImport(Lib)]
    internal static extern void vietpii_redaction_free(IntPtr h);

    [DllImport(Lib)]
    internal static extern void vietpii_owned_str_free(ref VietpiiOwnedStr s);

    /// <summary>Đọc một <see cref="VietpiiOwnedStr"/> rồi trả bộ nhớ lại cho Rust.</summary>
    internal static string TakeOwned(ref VietpiiOwnedStr owned)
    {
        try
        {
            if (owned.Ptr == IntPtr.Zero)
            {
                return string.Empty;
            }

            var len = checked((int)owned.Len);
            if (len == 0)
            {
                return string.Empty;
            }

            var buf = new byte[len];
            Marshal.Copy(owned.Ptr, buf, 0, len);
            return Encoding.UTF8.GetString(buf);
        }
        finally
        {
            vietpii_owned_str_free(ref owned);
        }
    }

    /// <summary>Đọc một <see cref="VietpiiStr"/> theo độ dài; NULL thành <c>null</c>.</summary>
    internal static string? Read(VietpiiStr s)
    {
        if (s.Ptr == IntPtr.Zero)
        {
            return null;
        }

        var len = checked((int)s.Len);
        if (len == 0)
        {
            return string.Empty;
        }

        var buf = new byte[len];
        Marshal.Copy(s.Ptr, buf, 0, len);
        return Encoding.UTF8.GetString(buf);
    }

    /// <summary>Như <see cref="Read"/>, nhưng NULL thành chuỗi rỗng.</summary>
    internal static string ReadOrEmpty(VietpiiStr s) => Read(s) ?? string.Empty;

    /// <summary>Ném <see cref="VietpiiException"/> nếu <paramref name="status"/> khác Ok.</summary>
    internal static void Check(VietpiiStatus status)
    {
        if (status == VietpiiStatus.Ok)
        {
            return;
        }

        // Phải đọc thông điệp NGAY: nó chỉ có hiệu lực tới lời gọi `vietpii_*`
        // tiếp theo trên cùng luồng.
        var message = ReadOrEmpty(vietpii_last_error());
        var name = ReadOrEmpty(vietpii_status_name(status));
        throw new VietpiiException(name, message.Length == 0 ? name : message);
    }
}

/// <summary>Handle của engine; giải phóng đúng một lần, kể cả khi bị bỏ quên.</summary>
/// <summary>Handle của một lần che; <c>RestoreIn</c> cần nó còn sống.</summary>
internal sealed class RedactionHandle : SafeHandle
{
    public RedactionHandle() : base(IntPtr.Zero, ownsHandle: true)
    {
    }

    public RedactionHandle(IntPtr raw) : base(IntPtr.Zero, ownsHandle: true)
    {
        SetHandle(raw);
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Native.vietpii_redaction_free(handle);
        return true;
    }
}

internal sealed class EngineHandle : SafeHandle
{
    public EngineHandle() : base(IntPtr.Zero, ownsHandle: true)
    {
    }

    public EngineHandle(IntPtr raw) : base(IntPtr.Zero, ownsHandle: true)
    {
        SetHandle(raw);
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Native.vietpii_engine_free(handle);
        return true;
    }
}
