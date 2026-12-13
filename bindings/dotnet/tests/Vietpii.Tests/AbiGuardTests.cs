// Hàng rào layout phải bắt được lệch — và phép kiểm ấy phải không mục được.
//
// Cách làm hiển nhiên là sửa một struct cho lệch rồi xem có nổ không. Nó bắt
// được thật (đã thử tay), nhưng không để lại gì: sửa xong trả về như cũ thì
// lần sau không còn gì bảo đảm phép so vẫn còn so. Nên `ManagedLayout` được
// tách khỏi phép đo, và test dựng thẳng một bản SAI.

using System.Linq;
using Xunit;

namespace Vietpii.Tests;

public class AbiGuardTests
{
    [Fact]
    public void Managed_layout_agrees_with_the_native_library()
    {
        var entries = AbiGuard.Compare(Native.vietpii_abi_info(), ManagedLayout.Probe());

        Assert.NotEmpty(entries);
        Assert.All(entries, e => Assert.True(
            e.Agrees,
            $"{e.Name}: .NET nghĩ {e.Managed}, thư viện nói {e.Native}"));
    }

    [Fact]
    public void Guard_catches_a_struct_that_grew()
    {
        var managed = ManagedLayout.Probe();
        managed.SizeFinding += 8; // như thể ai đó thêm một trường vào VietpiiFinding

        var entries = AbiGuard.Compare(Native.vietpii_abi_info(), managed);
        var error = Assert.Throws<AbiMismatchException>(() => AbiGuard.ThrowIfMismatched(entries));

        Assert.Contains("size_finding", error.Message);
    }

    [Fact]
    public void Guard_catches_a_field_that_moved()
    {
        var managed = ManagedLayout.Probe();
        managed.OffsetFindingUtf16Start = 72; // thật ra là 80

        var error = Assert.Throws<AbiMismatchException>(
            () => AbiGuard.ThrowIfMismatched(AbiGuard.Compare(Native.vietpii_abi_info(), managed)));

        Assert.Contains("offset_finding_utf16_start", error.Message);
    }

    [Fact]
    public void Guard_message_names_both_numbers()
    {
        var managed = ManagedLayout.Probe();
        var native = Native.vietpii_abi_info();
        managed.SizeEntityInfo = 999;

        var error = Assert.Throws<AbiMismatchException>(
            () => AbiGuard.ThrowIfMismatched(AbiGuard.Compare(native, managed)));

        // Một thông điệp chỉ nói "mismatch" bắt người đọc tự đi dò. Nêu cả hai
        // con số thì họ biết ngay bên nào cũ.
        Assert.Contains("999", error.Message);
        Assert.Contains(native.SizeEntityInfo.ToString(), error.Message);
    }

    [Fact]
    public void Guard_stays_quiet_when_everything_agrees()
    {
        AbiGuard.ThrowIfMismatched(AbiGuard.Compare(Native.vietpii_abi_info(), ManagedLayout.Probe()));
    }

    [Fact]
    public void Guard_covers_every_struct_the_binding_declares()
    {
        // Phép so chỉ có giá trị bằng số trường nó chạm tới. Nếu sau này có ai
        // khai thêm struct trong Native.cs mà quên thêm vào Compare, dòng này
        // không bắt được — nhưng ít nhất nó giữ cho ba struct hiện có không bị
        // lặng lẽ bỏ ra khỏi danh sách.
        var names = AbiGuard.Compare(Native.vietpii_abi_info(), ManagedLayout.Probe())
            .Select(e => e.Name)
            .ToList();

        Assert.Contains("size_str", names);
        Assert.Contains("size_finding", names);
        Assert.Contains("size_entity_info", names);
        Assert.Contains("size_mapping", names);
        Assert.Contains("size_operator", names);
        Assert.Contains("size_owned_str", names);
        Assert.Contains("offset_mapping_restorable", names);
        Assert.Contains("offset_operator_key", names);
    }

    [Fact]
    public void Operator_layout_is_the_one_padding_actually_bites()
    {
        // `VietpiiOperator` mở đầu bằng một enum 4 byte rồi tới `size_t`, nên
        // trình biên dịch chèn 4 byte đệm mà không ai viết ra. Khai sai chỗ ấy
        // thì `key` lệch và lõi đọc con trỏ khóa từ giữa hai trường khác —
        // tức là một con trỏ rác, không phải một giá trị sai.
        var native = Native.vietpii_abi_info();
        var managed = ManagedLayout.Probe();

        Assert.Equal(native.OffsetOperatorKey, managed.OffsetOperatorKey);
        Assert.Equal(native.SizeOperator, managed.SizeOperator);
    }
}
