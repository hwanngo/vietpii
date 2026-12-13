// Hàng rào layout: so bản chép tay trong Native.cs với con số mà chính thư
// viện native khai lúc chạy.
//
// Vì sao cần. `[StructLayout(LayoutKind.Sequential)]` chỉ bảo .NET đừng sắp
// xếp lại trường; nó KHÔNG nói gì về việc layout ấy có khớp với Rust hay
// không. Thêm một trường vào `VietpiiFinding` ở lõi, quên cập nhật ở đây, và
// chương trình vẫn chạy: nó chỉ đọc sai trường, cho ra offset rác và điểm số
// rác. Trên văn bản tiếng Việt thì kết quả rác ấy vẫn trông hợp lý.
//
// Lõi tự khai kích thước và offset qua `vietpii_abi_info()`, nên phép so là
// khả thi. Nó chạy một lần, trước lời gọi đầu tiên.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;

namespace Vietpii;

/// <summary>Raised when the managed struct layout disagrees with the native library.</summary>
public sealed class AbiMismatchException : Exception
{
    internal AbiMismatchException(string message) : base(message)
    {
    }
}

/// <summary>Một con số layout, theo hai nguồn.</summary>
internal readonly struct LayoutEntry
{
    internal LayoutEntry(string name, nuint managed, nuint native)
    {
        Name = name;
        Managed = managed;
        Native = native;
    }

    internal string Name { get; }

    internal nuint Managed { get; }

    internal nuint Native { get; }

    internal bool Agrees => Managed == Native;
}

/// <summary>
/// Layout mà phía .NET tin là đúng. Tách khỏi phép đo thật để test dựng được
/// một bản SAI và kiểm rằng hàng rào bắt được — nếu không, phép so sẽ mục dần
/// thành phép so chẳng-gì mà không ai nhận ra.
/// </summary>
internal struct ManagedLayout
{
    internal nuint SizeStr;
    internal nuint SizeFinding;
    internal nuint SizeEntityInfo;
    internal nuint SizeMapping;
    internal nuint SizeOperator;
    internal nuint SizeOwnedStr;
    internal nuint OffsetFindingUtf16Start;
    internal nuint OffsetFindingScore;
    internal nuint OffsetEntityInfoInDefaultSet;
    internal nuint OffsetMappingRestorable;
    internal nuint OffsetOperatorKey;

    /// <summary>Đo layout thật của các struct khai trong <c>Native.cs</c>.</summary>
    internal static ManagedLayout Probe() => new()
    {
        SizeStr = (nuint)Marshal.SizeOf<VietpiiStr>(),
        SizeFinding = (nuint)Marshal.SizeOf<VietpiiFinding>(),
        SizeEntityInfo = (nuint)Marshal.SizeOf<VietpiiEntityInfo>(),
        SizeMapping = (nuint)Marshal.SizeOf<VietpiiMapping>(),
        SizeOperator = (nuint)Marshal.SizeOf<VietpiiOperator>(),
        SizeOwnedStr = (nuint)Marshal.SizeOf<VietpiiOwnedStr>(),
        OffsetFindingUtf16Start = (nuint)(long)Marshal.OffsetOf<VietpiiFinding>(nameof(VietpiiFinding.Utf16Start)),
        OffsetFindingScore = (nuint)(long)Marshal.OffsetOf<VietpiiFinding>(nameof(VietpiiFinding.Score)),
        OffsetEntityInfoInDefaultSet =
            (nuint)(long)Marshal.OffsetOf<VietpiiEntityInfo>(nameof(VietpiiEntityInfo.InDefaultSet)),
        OffsetMappingRestorable =
            (nuint)(long)Marshal.OffsetOf<VietpiiMapping>(nameof(VietpiiMapping.Restorable)),
        OffsetOperatorKey = (nuint)(long)Marshal.OffsetOf<VietpiiOperator>(nameof(VietpiiOperator.Key)),
    };
}

internal static class AbiGuard
{
    private static bool _checked;
    private static readonly object Lock = new();

    /// <summary>Chạy phép so đúng một lần cho cả tiến trình.</summary>
    internal static void EnsureChecked()
    {
        if (_checked)
        {
            return;
        }

        lock (Lock)
        {
            if (_checked)
            {
                return;
            }

            ThrowIfMismatched(Compare(Native.vietpii_abi_info(), ManagedLayout.Probe()));
            _checked = true;
        }
    }

    /// <summary>
    /// So từng con số. Cố ý CHỈ so những struct mà <c>Native.cs</c> thật sự
    /// khai — kiểm một struct không ai đọc là diễn trò. Hiện còn thiếu
    /// `VietpiiEngineOptions`, vì binding mới chỉ dựng engine mặc định; thêm
    /// nó vào đây cùng lúc với lúc khai nó, không sớm hơn.
    /// </summary>
    internal static IReadOnlyList<LayoutEntry> Compare(VietpiiAbiInfo native, ManagedLayout managed) =>
    [
        new("size_str", managed.SizeStr, native.SizeStr),
        new("size_finding", managed.SizeFinding, native.SizeFinding),
        new("size_entity_info", managed.SizeEntityInfo, native.SizeEntityInfo),
        new("offset_finding_utf16_start", managed.OffsetFindingUtf16Start, native.OffsetFindingUtf16Start),
        new("offset_finding_score", managed.OffsetFindingScore, native.OffsetFindingScore),
        new("offset_entity_info_in_default_set",
            managed.OffsetEntityInfoInDefaultSet, native.OffsetEntityInfoInDefaultSet),
        new("size_mapping", managed.SizeMapping, native.SizeMapping),
        new("size_operator", managed.SizeOperator, native.SizeOperator),
        new("size_owned_str", managed.SizeOwnedStr, native.SizeOwnedStr),
        new("offset_mapping_restorable", managed.OffsetMappingRestorable, native.OffsetMappingRestorable),
        new("offset_operator_key", managed.OffsetOperatorKey, native.OffsetOperatorKey),
    ];

    internal static void ThrowIfMismatched(IReadOnlyList<LayoutEntry> entries)
    {
        var bad = entries.Where(e => !e.Agrees).ToList();
        if (bad.Count == 0)
        {
            return;
        }

        // Nêu đúng trường nào lệch và lệch bao nhiêu. Một thông điệp chung
        // chung kiểu "ABI mismatch" buộc người đọc phải tự đi dò từng struct.
        var detail = string.Join("; ", bad.Select(e => $"{e.Name}: .NET nghĩ {e.Managed}, thư viện nói {e.Native}"));
        throw new AbiMismatchException(
            "struct layout mismatch between the Vietpii .NET binding and the native library — " +
            $"{detail}. Bản .NET và thư viện native được dựng từ hai phiên bản vietpii khác nhau.");
    }
}
