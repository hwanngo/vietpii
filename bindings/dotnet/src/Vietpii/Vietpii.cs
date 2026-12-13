// API công khai của binding .NET.
//
// Quy ước đặt tên có chủ đích: `Start`/`End` là offset UTF-16, tức là cặp
// dùng được thẳng với `string.Substring`. Offset byte nằm ở `ByteStart`/
// `ByteEnd` và phải gọi tên ra mới lấy được. Xem ghi chú ở `Finding`.

using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace Vietpii;

/// <summary>An error reported by the vietpii native library.</summary>
///
/// <remarks>Lỗi do lõi vietpii báo về qua tầng C ABI.</remarks>
public sealed class VietpiiException : Exception
{
    internal VietpiiException(string statusName, string message) : base(message)
    {
        StatusName = statusName;
    }

    /// <summary>The native status constant, for example <c>VIETPII_STATUS_INVALID_UTF8</c>.</summary>
    ///
    /// <remarks>Tên hằng của mã lỗi, để ghi log.</remarks>
    public string StatusName { get; }
}

/// <summary>One entity type that the library can recognise.</summary>
///
/// <remarks>Một loại thực thể mà thư viện biết nhận ra.</remarks>
public sealed class EntityInfo
{
    internal EntityInfo(string label, string description, string sensitivity, bool inDefaultSet)
    {
        Label = label;
        Description = description;
        Sensitivity = sensitivity;
        InDefaultSet = inDefaultSet;
    }

    /// <summary>Stable label, for example <c>NATIONAL_ID</c>.</summary>
    public string Label { get; }

    /// <summary>Vietnamese description of the entity.</summary>
    public string Description { get; }

    /// <summary><c>sensitive</c>, <c>basic</c> or <c>not_personal</c>.</summary>
    public string Sensitivity { get; }

    /// <summary>Whether a default engine looks for this entity.</summary>
    public bool InDefaultSet { get; }

    /// <inheritdoc/>
    public override string ToString() => $"{Label} ({Sensitivity})";
}

/// <summary>One piece of personal data found in the text.</summary>
///
/// <remarks>
/// <para>Một mẩu dữ liệu cá nhân đã tìm thấy.</para>
/// <para>
/// <b>Offset.</b> <see cref="Start"/> và <see cref="End"/> đếm theo đơn vị mã
/// UTF-16, tức là đúng đơn vị của <see cref="string"/> trong .NET, nên dùng
/// được thẳng với <c>text.Substring(f.Start, f.End - f.Start)</c>.
/// <see cref="ByteStart"/> và <see cref="ByteEnd"/> đếm theo byte UTF-8, là
/// thứ lõi Rust dùng; chúng chỉ hữu ích khi bạn cũng đang làm việc trên byte.
/// Lẫn hai cặp này là lỗi im lặng trên văn bản tiếng Việt: chữ có dấu chiếm
/// nhiều byte hơn một đơn vị UTF-16, nên <c>Substring</c> với offset byte vẫn
/// trả về một chuỗi trông bình thường, chỉ là sai chỗ.
/// </para>
/// </remarks>
public sealed class Finding
{
    internal Finding(
        string entity,
        string recognizer,
        string text,
        string? normalized,
        int start,
        int end,
        int byteStart,
        int byteEnd,
        float score,
        IReadOnlyList<string> notes)
    {
        Entity = entity;
        Recognizer = recognizer;
        Text = text;
        Normalized = normalized;
        Start = start;
        End = end;
        ByteStart = byteStart;
        ByteEnd = byteEnd;
        Score = score;
        Notes = notes;
    }

    /// <summary>Stable entity label, for example <c>PHONE</c>.</summary>
    public string Entity { get; }

    /// <summary>Which recognizer produced this result.</summary>
    public string Recognizer { get; }

    /// <summary>The matched text, exactly as it appears in the input.</summary>
    public string Text { get; }

    /// <summary>Normalised form, or <c>null</c> when there is none.</summary>
    public string? Normalized { get; }

    /// <summary>Start offset in UTF-16 code units — the one to use with <c>Substring</c>.</summary>
    public int Start { get; }

    /// <summary>End offset (exclusive) in UTF-16 code units.</summary>
    public int End { get; }

    /// <summary>Start offset in UTF-8 bytes. Not for <c>Substring</c>.</summary>
    public int ByteStart { get; }

    /// <summary>End offset (exclusive) in UTF-8 bytes. Not for <c>Substring</c>.</summary>
    public int ByteEnd { get; }

    /// <summary>Confidence in <c>[0.0, 1.0]</c>.</summary>
    public float Score { get; }

    /// <summary>Lines explaining why this was flagged.</summary>
    public IReadOnlyList<string> Notes { get; }

    /// <inheritdoc/>
    public override string ToString() => $"{Entity} [{Start}..{End}) {Score:0.00} {Text}";
}

/// <summary>Static facts about the loaded native library.</summary>
///
/// <remarks>Thông tin chung về thư viện native đang nạp.</remarks>
public static class Library
{
    /// <summary>Version of the native library, for example <c>0.1.0</c>.</summary>
    public static string Version
    {
        get
        {
            AbiGuard.EnsureChecked();
            return Native.ReadOrEmpty(Native.vietpii_version());
        }
    }

    /// <summary>Every entity type the library knows, whether or not it is on by default.</summary>
    ///
    /// <remarks>Toàn bộ danh mục thực thể, kể cả loại không bật sẵn.</remarks>
    public static IReadOnlyList<EntityInfo> Entities
    {
        get
        {
            AbiGuard.EnsureChecked();
            var count = checked((int)Native.vietpii_entity_len());
            var list = new List<EntityInfo>(count);
            for (var i = 0; i < count; i++)
            {
                Native.Check(Native.vietpii_entity_at((nuint)i, out var info));
                list.Add(new EntityInfo(
                    Native.ReadOrEmpty(info.Label),
                    Native.ReadOrEmpty(info.Description),
                    Native.ReadOrEmpty(info.Sensitivity),
                    info.InDefaultSet != 0));
            }

            return list;
        }
    }
}

/// <summary>Detects personal data in Vietnamese text.</summary>
///
/// <remarks>
/// <para>Bộ phát hiện PII.</para>
/// <para>
/// Một thể hiện dùng được <b>song song từ nhiều luồng</b>: không có phương
/// thức nào sửa engine. <see cref="Dispose"/> đúng một lần khi xong.
/// </para>
/// </remarks>
public sealed class Engine : IDisposable
{
    private readonly EngineHandle _handle;

    private Engine(EngineHandle handle) => _handle = handle;

    /// <summary>Builds the default engine: rules only, default entity set, reads no files.</summary>
    ///
    /// <remarks>Dựng engine mặc định: chỉ-luật, bộ thực thể mặc định, không đọc file nào.</remarks>
    public static Engine CreateDefault()
    {
        AbiGuard.EnsureChecked();
        Native.Check(Native.vietpii_engine_new_default(out var raw));
        return new Engine(new EngineHandle(raw));
    }

    /// <summary>The entity labels this engine looks for, in alphabetical order.</summary>
    ///
    /// <remarks>Các nhãn thực thể engine này đang bật.</remarks>
    public IReadOnlyList<string> Entities
    {
        get
        {
            var count = checked((int)Native.vietpii_engine_entity_len(_handle));
            var list = new List<string>(count);
            for (var i = 0; i < count; i++)
            {
                list.Add(Native.ReadOrEmpty(Native.vietpii_engine_entity_at(_handle, (nuint)i)));
            }

            return list;
        }
    }

    /// <summary>Finds personal data in <paramref name="text"/>.</summary>
    ///
    /// <remarks>Phát hiện PII trong <paramref name="text"/>.</remarks>
    public IReadOnlyList<Finding> Analyze(string text)
    {
        ArgumentNullException.ThrowIfNull(text);

        var utf8 = Encoding.UTF8.GetBytes(text);

        // Một mảng rỗng có thể marshal thành con trỏ NULL, và lõi trả
        // VIETPII_STATUS_NULL_POINTER cho con trỏ NULL kể cả khi độ dài là 0.
        // Cấp một byte thừa và vẫn khai độ dài 0 thì tránh được, mà không đổi
        // ý nghĩa của lời gọi.
        var buffer = utf8.Length == 0 ? new byte[1] : utf8;

        Native.Check(Native.vietpii_engine_analyze(_handle, buffer, (nuint)utf8.Length, out var findings));
        try
        {
            return ReadFindings(findings, text);
        }
        finally
        {
            // Mọi chuỗi trong kết quả trỏ vào bộ nhớ của handle này, nên phải
            // chép xong hết rồi mới giải phóng — ReadFindings đã làm vậy.
            Native.vietpii_findings_free(findings);
        }
    }

    /// <summary>Redacts personal data in <paramref name="text"/>.</summary>
    ///
    /// <remarks>
    /// <paramref name="op"/> bỏ trống nghĩa là
    /// <see cref="Operator.Pseudonymize"/> — bí danh nhất quán, khôi phục
    /// được. Kết quả giữ handle native, nên hãy
    /// <see cref="Redaction.Dispose"/> khi xong.
    /// </remarks>
    public Redaction Redact(string text, Operator? op = null)
    {
        ArgumentNullException.ThrowIfNull(text);

        var utf8 = Encoding.UTF8.GetBytes(text);
        var buffer = utf8.Length == 0 ? new byte[1] : utf8;

        var (native, pin) = (op ?? Operator.Pseudonymize()).ToNative();
        try
        {
            Native.Check(Native.vietpii_engine_redact(
                _handle, buffer, (nuint)utf8.Length, ref native, out var raw));
            return new Redaction(new RedactionHandle(raw));
        }
        finally
        {
            // Ghim khóa chỉ được thả SAU lời gọi: lõi đọc khóa qua con trỏ
            // trong lúc chạy, nên thả sớm là để GC dồn mảng đi ngay dưới chân
            // nó — một lỗi chỉ lộ ra khi GC tình cờ chạy đúng lúc.
            if (pin.IsAllocated)
            {
                pin.Free();
            }
        }
    }

    private static IReadOnlyList<Finding> ReadFindings(IntPtr handle, string text)
    {
        var count = checked((int)Native.vietpii_findings_len(handle));
        if (count == 0)
        {
            return Array.Empty<Finding>();
        }

        var data = Native.vietpii_findings_data(handle);
        if (data == IntPtr.Zero)
        {
            return Array.Empty<Finding>();
        }

        var stride = Marshal.SizeOf<VietpiiFinding>();
        var list = new List<Finding>(count);
        for (var i = 0; i < count; i++)
        {
            var raw = Marshal.PtrToStructure<VietpiiFinding>(data + (i * stride));

            var noteCount = checked((int)raw.NoteCount);
            var notes = noteCount == 0 ? (IReadOnlyList<string>)Array.Empty<string>() : new List<string>(noteCount);
            for (var n = 0; n < noteCount; n++)
            {
                ((List<string>)notes).Add(
                    Native.ReadOrEmpty(Native.vietpii_findings_note(handle, (nuint)i, (nuint)n)));
            }

            list.Add(new Finding(
                Native.ReadOrEmpty(raw.Entity),
                Native.ReadOrEmpty(raw.Recognizer),
                Native.ReadOrEmpty(raw.Text),
                Native.Read(raw.Normalized),
                checked((int)raw.Utf16Start),
                checked((int)raw.Utf16End),
                checked((int)raw.Start),
                checked((int)raw.End),
                raw.Score,
                notes));
        }

        return list;
    }

    /// <inheritdoc/>
    public void Dispose() => _handle.Dispose();
}
