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

    /// <summary>Hai số điện thoại KHÁC NHAU trong một câu — bẫy của `Label`.</summary>
    internal const string TwoPhones = "Gọi 0912345678 hoặc 0987654321";

    /// <summary>
    /// `Label` biến cả hai số thành cùng một nhãn, nên khôi phục lấy giá trị
    /// đầu cho cả hai chỗ: số thứ hai MẤT HẲN. Ghi ra đây vì đây chính là lý do
    /// `FullyReversible` một mình không đủ.
    /// </summary>
    internal const string TwoPhonesLabelled = "Gọi <PHONE> hoặc <PHONE>";

    internal const string TwoPhonesLabelRestored = "Gọi 0912345678 hoặc 0912345678";

    internal const string TwoPhonesPseudonymized = "Gọi <PHONE_1> hoặc <PHONE_2>";

    /// <summary>Khóa dùng trong test băm. Không phải bí mật của ai.</summary>
    internal const string HashKey = "khoa-test";

    /// <summary>
    /// Mã băm của "0912345678" với <see cref="HashKey"/>, độ dài 6. HMAC nên
    /// tất định: cùng khóa, cùng giá trị, cùng kết quả trên mọi nền tảng.
    /// Ghim nó xuống thì nếu con trỏ khóa không thật sự sang được tới lõi,
    /// test đỏ — chứ không phải xanh với một mã băm khác mỗi lần chạy.
    /// </summary>
    internal const string PhoneHashed = "<PHONE:7353d0>";
}
