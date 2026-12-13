// Câu mẫu dùng chung, và con số đi kèm.
//
// Mọi con số trong file này lấy từ một lần chạy THẬT của lõi, không phải từ
// suy luận. Nếu lõi đổi cách chấm điểm hay cách cắt đoạn, test sẽ đỏ — đó là
// ý đồ: binding này không có quyền âm thầm đi theo.

namespace Vietpii.Tests;

internal static class Sample
{
    /// <summary>Câu có dấu, có tên người, số điện thoại và số CCCD.</summary>
    internal const string Text = "Chị Nguyễn Thị Hồng Nhung, SĐT 0912345678, CCCD 012345678901";

    internal const string PersonText = "Nguyễn Thị Hồng Nhung";

    /// <summary>Offset UTF-16 của tên người — cặp dùng được với <c>Substring</c>.</summary>
    internal const int PersonUtf16Start = 4;

    internal const int PersonUtf16End = 25;

    /// <summary>Offset byte UTF-8 của cùng tên ấy — KHÔNG dùng được với <c>Substring</c>.</summary>
    internal const int PersonByteStart = 6;

    internal const int PersonByteEnd = 33;

    /// <summary>
    /// Thứ bạn nhận được khi cắt bằng offset byte. Ghi hẳn ra đây để lần sau
    /// có ai "sửa" <c>Start</c> thành offset byte thì test đỏ kèm bằng chứng,
    /// chứ không chỉ đỏ kèm một con số lệch.
    /// </summary>
    internal const string PersonSlicedByByteOffsets = "uyễn Thị Hồng Nhung, SĐT 09";
}
