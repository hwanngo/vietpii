// Che (redact) và khôi phục.
//
// Phần khó ở đây không phải interop mà là **ngữ nghĩa**: hai vị từ mà lõi phơi
// ra, `is_fully_reversible` và `is_byte_exact`, nghe như nhau nhưng không cái
// nào một mình trả lời được câu hỏi người ta thật sự hỏi — "khôi phục có cho
// lại đúng bản gốc không?". Xem ghi chú ở `Redaction.ByteExact`.

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace Vietpii;

/// <summary>How a value is replaced when redacting.</summary>
///
/// <remarks>Cách thay thế giá trị khi che.</remarks>
public enum OperatorKind
{
    /// <summary>Replace with the entity label, for example <c>&lt;PHONE&gt;</c>.</summary>
    Label = 0,

    /// <summary>Drop the text entirely.</summary>
    Remove = 1,

    /// <summary>Mask with a character, keeping the last few.</summary>
    Mask = 2,

    /// <summary>Replace with a keyed HMAC digest.</summary>
    Hash = 3,

    /// <summary>Replace with a consistent alias, for example <c>&lt;PHONE_1&gt;</c>.</summary>
    Pseudonymize = 4,
}

/// <summary>Chooses how redaction replaces each value.</summary>
///
/// <remarks>Cấu hình cách che.</remarks>
public sealed class Operator
{
    private readonly byte[]? _key;

    private Operator(OperatorKind kind, int keepLast, char maskChar, byte[]? key, int hashLength)
    {
        Kind = kind;
        KeepLast = keepLast;
        MaskChar = maskChar;
        _key = key;
        HashLength = hashLength;
    }

    /// <summary>Which replacement this operator performs.</summary>
    public OperatorKind Kind { get; }

    /// <summary><see cref="OperatorKind.Mask"/>: how many trailing characters to keep.</summary>
    public int KeepLast { get; }

    /// <summary><see cref="OperatorKind.Mask"/>: the masking character.</summary>
    public char MaskChar { get; }

    /// <summary><see cref="OperatorKind.Hash"/>: hex digits in the label.</summary>
    public int HashLength { get; }

    /// <summary>Whether the original value can be read back out of the placeholder.</summary>
    ///
    /// <remarks>
    /// Đúng với <see cref="OperatorKind.Label"/> và
    /// <see cref="OperatorKind.Pseudonymize"/>. Nó <b>không</b> hứa rằng
    /// <see cref="Redaction.Restore"/> cho lại nguyên bản — xem
    /// <see cref="Redaction.RestoresExactly"/>.
    /// </remarks>
    public bool Reversible => Kind is OperatorKind.Label or OperatorKind.Pseudonymize;

    /// <summary>Replace each value with its entity label, for example <c>&lt;PHONE&gt;</c>.</summary>
    public static Operator Label() => new(OperatorKind.Label, 0, '*', null, 8);

    /// <summary>Drop each value entirely. Not reversible.</summary>
    public static Operator Remove() => new(OperatorKind.Remove, 0, '*', null, 8);

    /// <summary>Mask each value, keeping the last <paramref name="keepLast"/> characters.</summary>
    ///
    /// <remarks>
    /// <paramref name="maskChar"/> là <see cref="char"/>, nên chỉ nhận ký tự
    /// trong BMP; tầng C ABI nhận một Unicode scalar nên về lý thuyết rộng
    /// hơn, nhưng chưa có ký tự che nào nằm ngoài BMP đáng để mở rộng.
    /// </remarks>
    public static Operator Mask(int keepLast = 4, char maskChar = '*')
    {
        ArgumentOutOfRangeException.ThrowIfNegative(keepLast);
        return new Operator(OperatorKind.Mask, keepLast, maskChar, null, 8);
    }

    /// <summary>Replace each value with a keyed digest, for example <c>&lt;PHONE:3f9a1c&gt;</c>.</summary>
    ///
    /// <remarks>
    /// Cùng một giá trị cho cùng một mã băm ở mọi văn bản dùng cùng khóa, nên
    /// đối chiếu được giữa các bản ghi đã ẩn danh. Không khôi phục được.
    /// Lõi kẹp <paramref name="length"/> vào khoảng 1..64.
    /// </remarks>
    public static Operator Hash(byte[] key, int length = 8)
    {
        ArgumentNullException.ThrowIfNull(key);
        return new Operator(OperatorKind.Hash, 0, '*', key, length);
    }

    /// <summary>Replace each value with a consistent alias, for example <c>&lt;PHONE_1&gt;</c>.</summary>
    ///
    /// <remarks>Mặc định, và khôi phục được.</remarks>
    public static Operator Pseudonymize(byte[]? key = null) =>
        new(OperatorKind.Pseudonymize, 0, '*', key, 8);

    /// <summary>
    /// Dựng struct C, và trả kèm cái ghim giữ khóa đứng yên.
    /// </summary>
    /// <remarks>
    /// Khóa phải sống — và không được di chuyển — suốt lời gọi, vì lõi đọc nó
    /// qua con trỏ. GC của .NET dồn đống được bất cứ lúc nào, nên một
    /// <c>byte[]</c> thường không đủ: địa chỉ ta vừa lấy có thể đã cũ trước khi
    /// lõi đọc tới. Bên gọi phải <c>Free()</c> cái ghim này trong <c>finally</c>.
    /// </remarks>
    internal (VietpiiOperator Native, GCHandle Pin) ToNative()
    {
        var native = new VietpiiOperator
        {
            Kind = (VietpiiOperatorKind)Kind,
            KeepLast = (nuint)KeepLast,
            MaskChar = MaskChar,
            Key = IntPtr.Zero,
            KeyLen = 0,
            HashLen = (nuint)HashLength,
        };

        if (_key is null || _key.Length == 0)
        {
            return (native, default);
        }

        var pin = GCHandle.Alloc(_key, GCHandleType.Pinned);
        native.Key = pin.AddrOfPinnedObject();
        native.KeyLen = (nuint)_key.Length;
        return (native, pin);
    }
}

/// <summary>One replaced value, and where it sat in the original text.</summary>
///
/// <remarks>
/// Một mục trong bảng ánh xạ. <see cref="Start"/>/<see cref="End"/> đếm theo
/// đơn vị mã UTF-16 trên văn bản <b>gốc</b>, như ở <see cref="Finding"/>.
/// </remarks>
public sealed class Mapping
{
    internal Mapping(
        string placeholder,
        string original,
        string entity,
        int start,
        int end,
        int byteStart,
        int byteEnd,
        bool restorable)
    {
        Placeholder = placeholder;
        Original = original;
        Entity = entity;
        Start = start;
        End = end;
        ByteStart = byteStart;
        ByteEnd = byteEnd;
        Restorable = restorable;
    }

    /// <summary>What was written into the redacted text, for example <c>&lt;PHONE_1&gt;</c>.</summary>
    public string Placeholder { get; }

    /// <summary>The original value.</summary>
    public string Original { get; }

    /// <summary>Entity label.</summary>
    public string Entity { get; }

    /// <summary>Start offset in UTF-16 code units, in the original text.</summary>
    public int Start { get; }

    /// <summary>End offset (exclusive) in UTF-16 code units, in the original text.</summary>
    public int End { get; }

    /// <summary>Start offset in UTF-8 bytes, in the original text.</summary>
    public int ByteStart { get; }

    /// <summary>End offset (exclusive) in UTF-8 bytes, in the original text.</summary>
    public int ByteEnd { get; }

    /// <summary>Whether this value can be restored from its placeholder.</summary>
    public bool Restorable { get; }

    /// <inheritdoc/>
    public override string ToString() => $"{Placeholder} ← {Entity}";
}

/// <summary>The result of redacting: the masked text, plus how to undo it.</summary>
///
/// <remarks>
/// Giữ handle native, nên <see cref="RestoreIn"/> còn dùng được chừng nào đối
/// tượng này chưa bị <see cref="Dispose"/>.
/// </remarks>
public sealed class Redaction : IDisposable
{
    private readonly RedactionHandle _handle;

    internal Redaction(RedactionHandle handle)
    {
        _handle = handle;
        Text = Native.ReadOrEmpty(Native.vietpii_redaction_text(handle));
        FullyReversible = Native.vietpii_redaction_is_fully_reversible(handle) != 0;
        ByteExact = Native.vietpii_redaction_is_byte_exact(handle) != 0;
        Mapping = ReadMapping(handle);
    }

    /// <summary>The redacted text.</summary>
    public string Text { get; }

    /// <summary>Every replacement that was made.</summary>
    public IReadOnlyList<Mapping> Mapping { get; }

    /// <summary>Whether every replaced value could be read back from its placeholder.</summary>
    ///
    /// <remarks>
    /// Đúng với <c>Label</c> và <c>Pseudonymize</c>. Nó <b>không</b> có nghĩa
    /// là <see cref="Restore"/> trả về nguyên bản: với <c>Label</c>, hai số
    /// điện thoại khác nhau cùng thành <c>&lt;PHONE&gt;</c>, nên khôi phục lấy
    /// giá trị đầu cho cả hai chỗ.
    /// </remarks>
    public bool FullyReversible { get; }

    /// <summary>Whether each placeholder stands for exactly one spelling.</summary>
    ///
    /// <remarks>
    /// <b>Cạm bẫy.</b> Lõi lọc ra những mục khôi phục được <i>rồi mới</i> kiểm,
    /// nên với <c>Remove</c> và <c>Mask</c> — nơi không mục nào khôi phục được
    /// — tập cần kiểm là rỗng và giá trị này là <c>true</c> một cách
    /// <b>rỗng nghĩa</b>, chứ không phải vì khôi phục được.
    /// <para>
    /// Đừng đọc nó một mình. Thứ bạn thật sự muốn hỏi là
    /// <see cref="RestoresExactly"/>.
    /// </para>
    /// </remarks>
    public bool ByteExact { get; }

    /// <summary>Whether <see cref="Restore"/> really does round-trip to the original.</summary>
    ///
    /// <remarks>
    /// Phép thử bạn thật sự cần: cả <see cref="FullyReversible"/> lẫn
    /// <see cref="ByteExact"/> cùng đúng.
    /// </remarks>
    public bool RestoresExactly => FullyReversible && ByteExact;

    /// <summary>Puts the real values back into the redacted text.</summary>
    public string Restore() => RestoreIn(Text);

    /// <summary>Puts the real values back into <paramref name="other"/>.</summary>
    ///
    /// <remarks>
    /// <para>
    /// Dùng cho câu trả lời của một mô hình, nơi nhãn còn nguyên nhưng phần
    /// chữ quanh nó đã khác.
    /// </para>
    /// <para>
    /// Chuỗi rỗng cho ra chuỗi rỗng. Tầng C ABI bên dưới coi độ dài 0 là
    /// "khôi phục văn bản đã che", nhưng binding này không chuyển cái sentinel
    /// ấy lên: xem <see cref="Restore"/> nếu bạn muốn điều đó.
    /// </para>
    /// </remarks>
    public string RestoreIn(string other)
    {
        ArgumentNullException.ThrowIfNull(other);

        // Chuỗi rỗng được chặn ở đây, KHÔNG chuyển xuống lõi.
        //
        // Tầng C ABI coi `text_len == 0` là một sentinel nghĩa là "khôi phục
        // chính văn bản đã che". Hợp lý cho một API C, nhưng đưa thẳng lên
        // .NET thì thành một cái bẫy rò rỉ: code gọi `RestoreIn(câu trả lời
        // của mô hình)` mà mô hình trả về chuỗi rỗng sẽ bất ngờ nhả ra TOÀN
        // BỘ văn bản gốc, kèm dữ liệu cá nhân thật, ở chỗ người viết đang chờ
        // một chuỗi rỗng. Ai muốn hành vi sentinel thì gọi `Restore()`, nơi
        // nó là điều duy nhất phương thức ấy làm.
        if (other.Length == 0)
        {
            return string.Empty;
        }

        var utf8 = Encoding.UTF8.GetBytes(other);

        Native.Check(Native.vietpii_redaction_restore_in(
            _handle, utf8, (nuint)utf8.Length, out var owned));

        return Native.TakeOwned(ref owned);
    }

    /// <inheritdoc/>
    public void Dispose() => _handle.Dispose();

    private static IReadOnlyList<Mapping> ReadMapping(RedactionHandle handle)
    {
        var count = checked((int)Native.vietpii_redaction_mapping_len(handle));
        if (count == 0)
        {
            return Array.Empty<Mapping>();
        }

        var data = Native.vietpii_redaction_mapping_data(handle);
        if (data == IntPtr.Zero)
        {
            return Array.Empty<Mapping>();
        }

        var stride = Marshal.SizeOf<VietpiiMapping>();
        var list = new List<Mapping>(count);
        for (var i = 0; i < count; i++)
        {
            var raw = Marshal.PtrToStructure<VietpiiMapping>(data + (i * stride));
            list.Add(new Mapping(
                Native.ReadOrEmpty(raw.Placeholder),
                Native.ReadOrEmpty(raw.Original),
                Native.ReadOrEmpty(raw.Entity),
                checked((int)raw.Utf16Start),
                checked((int)raw.Utf16End),
                checked((int)raw.Start),
                checked((int)raw.End),
                raw.Restorable != 0));
        }

        return list;
    }
}
