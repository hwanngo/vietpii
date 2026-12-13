// Offset: chỗ dễ sai nhất của binding này.
//
// `VietpiiFinding` mang CẢ HAI hệ — byte UTF-8 (lõi Rust dùng) và đơn vị mã
// UTF-16 (`System.String` dùng). Lấy nhầm hệ không làm chương trình nổ: nó cho
// ra một chuỗi con trông vẫn như tiếng Việt, chỉ lệch chỗ. Trên văn bản không
// dấu hai hệ TRÙNG NHAU, nên một test viết bằng "Nguyen Thi Hong Nhung" sẽ
// xanh với cả hai lựa chọn và chẳng chứng minh gì.
//
// Nên mọi test ở đây dùng câu có dấu, và khẳng định cả hai chiều: cặp đúng cắt
// ra đúng tên, cặp sai cắt ra đúng cái sai đã ghi sẵn.

using System.Linq;
using System.Text;
using Xunit;

namespace Vietpii.Tests;

public class OffsetTests
{
    private static Finding Person()
    {
        using var engine = Engine.CreateDefault();
        return engine.Analyze(Sample.Text).Single(f => f.Entity == "PERSON");
    }

    [Fact]
    public void The_two_offset_systems_really_do_disagree_here()
    {
        // Tiền đề của mọi test còn lại trong file. Nếu câu mẫu đổi thành không
        // dấu, dòng này đỏ trước — thay vì để các test kia xanh một cách rỗng.
        Assert.NotEqual(Sample.PersonUtf16Start, Sample.PersonByteStart);
        Assert.NotEqual(Sample.Text.Length, Encoding.UTF8.GetByteCount(Sample.Text));
    }

    [Fact]
    public void Utf16_offsets_slice_the_name_out_of_the_string()
    {
        var person = Person();

        Assert.Equal(Sample.PersonUtf16Start, person.Start);
        Assert.Equal(Sample.PersonUtf16End, person.End);
        Assert.Equal(Sample.PersonText, Sample.Text.Substring(person.Start, person.End - person.Start));
        Assert.Equal(Sample.PersonText, person.Text);
    }

    [Fact]
    public void Byte_offsets_slice_the_wrong_thing()
    {
        var person = Person();

        Assert.Equal(Sample.PersonByteStart, person.ByteStart);
        Assert.Equal(Sample.PersonByteEnd, person.ByteEnd);

        var wrong = Sample.Text.Substring(person.ByteStart, person.ByteEnd - person.ByteStart);

        Assert.NotEqual(Sample.PersonText, wrong);
        Assert.Equal(Sample.PersonSlicedByByteOffsets, wrong);
    }

    [Fact]
    public void Byte_offsets_still_slice_the_utf8_bytes_correctly()
    {
        // Offset byte không sai — nó chỉ không dành cho `string`. Trên chính
        // mảng byte UTF-8 thì nó đúng, và đây là chỗ duy nhất nên dùng nó.
        var person = Person();
        var utf8 = Encoding.UTF8.GetBytes(Sample.Text);

        var slice = Encoding.UTF8.GetString(utf8, person.ByteStart, person.ByteEnd - person.ByteStart);

        Assert.Equal(Sample.PersonText, slice);
    }

    [Fact]
    public void Every_finding_slices_back_to_its_own_text()
    {
        // Phép kiểm tổng quát, không phụ thuộc vào một câu mẫu: với mọi kết
        // quả, cắt bằng offset UTF-16 phải ra đúng `Text` mà lõi trả về.
        using var engine = Engine.CreateDefault();

        foreach (var f in engine.Analyze(Sample.Text))
        {
            Assert.Equal(f.Text, Sample.Text.Substring(f.Start, f.End - f.Start));
        }
    }
}
