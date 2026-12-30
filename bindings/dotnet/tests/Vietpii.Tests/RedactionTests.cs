// Che và khôi phục.
//
// Phần lớn test ở đây xoay quanh một chuyện: hai vị từ lõi phơi ra,
// `FullyReversible` và `ByteExact`, đều có cách trả lời "có" mà vẫn không
// khôi phục nổi. Đọc một trong hai rồi kết luận là sai, và cái sai ấy im
// lặng — bạn tưởng dữ liệu lấy lại được, tới lúc cần mới biết là không.

using System;
using System.Linq;
using System.Text;
using Xunit;

namespace Vietpii.Tests;

public class RedactionTests
{
    [Fact]
    public void Default_operator_is_pseudonymize_and_really_round_trips()
    {
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(Sample.TwoPhones);

        Assert.Equal(Sample.TwoPhonesPseudonymized, r.Text);
        Assert.True(r.RestoresExactly);
        Assert.Equal(Sample.TwoPhones, r.Restore());
    }

    [Fact]
    public void Label_collapses_two_different_values_and_loses_one()
    {
        // Hai số khác nhau cùng thành `<PHONE>`, nên khôi phục không biết chỗ
        // nào là chỗ nào và lấy giá trị đầu cho cả hai. Số thứ hai mất hẳn, và
        // `FullyReversible` phải nói ra điều đó.
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(Sample.TwoPhones, Operator.Label());

        Assert.Equal(Sample.TwoPhonesLabelled, r.Text);
        Assert.False(r.FullyReversible);
        Assert.False(r.ByteExact);
        Assert.False(r.RestoresExactly);

        Assert.Equal(Sample.TwoPhonesLabelRestored, r.Restore());
        Assert.NotEqual(Sample.TwoPhones, r.Restore());
    }

    [Fact]
    public void One_value_in_two_spellings_is_reversible_but_not_byte_exact()
    {
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact("Gọi 0912345678 hoặc +84912345678");

        Assert.True(r.FullyReversible);
        Assert.False(r.ByteExact);
        Assert.False(r.RestoresExactly);
    }

    [Fact]
    public void Remove_reports_byte_exact_true_but_restores_nothing()
    {
        // ĐÂY là cái bẫy. Lõi lọc những mục khôi phục được RỒI MỚI kiểm, nên
        // với `Remove` tập cần kiểm rỗng và `ByteExact` thành true một cách
        // rỗng nghĩa — trong khi không một giá trị nào lấy lại được.
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(Sample.TwoPhones, Operator.Remove());

        Assert.True(r.ByteExact);
        Assert.False(r.FullyReversible);
        Assert.False(r.RestoresExactly);

        Assert.Equal("Gọi  hoặc ", r.Text);
        Assert.Equal(r.Text, r.Restore()); // khôi phục không trả lại được gì
        Assert.All(r.Mapping, m => Assert.False(m.Restorable));
    }

    [Fact]
    public void Mask_also_reports_byte_exact_true_for_the_same_empty_reason()
    {
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(Sample.TwoPhones, Operator.Mask(keepLast: 4));

        Assert.True(r.ByteExact);
        Assert.False(r.RestoresExactly);
        Assert.Equal("Gọi ******5678 hoặc ******4321", r.Text);
    }

    [Fact]
    public void Restores_exactly_is_the_only_predicate_worth_reading_alone()
    {
        // Gộp lại một chỗ: với mỗi toán tử, `ByteExact` một mình trả lời sai
        // ba lần trên năm, còn `RestoresExactly` đúng cả năm.
        using var engine = Engine.CreateDefault();
        var key = Encoding.UTF8.GetBytes(Sample.HashKey);

        var cases = new (Operator Op, bool Restores)[]
        {
            (Operator.Label(), false),          // ByteExact false — tình cờ đúng
            (Operator.Remove(), false),         // ByteExact TRUE  — sai
            (Operator.Mask(), false),           // ByteExact TRUE  — sai
            (Operator.Hash(key), false),        // ByteExact TRUE  — sai
            (Operator.Pseudonymize(), true),    // ByteExact true  — đúng
        };

        foreach (var (op, restores) in cases)
        {
            using var r = engine.Redact(Sample.TwoPhones, op);
            Assert.Equal(restores, r.RestoresExactly);
            Assert.Equal(restores, r.Restore() == Sample.TwoPhones);
        }
    }

    [Fact]
    public void Hash_is_stable_for_the_same_key_across_documents()
    {
        // Đây là cả điểm của `Hash`: đối chiếu được giữa các bản ghi đã ẩn
        // danh. Nếu con trỏ khóa không sống qua lời gọi thì mã băm sẽ đổi mỗi
        // lần chạy, và dòng này bắt được.
        using var engine = Engine.CreateDefault();
        var key = Encoding.UTF8.GetBytes(Sample.HashKey);

        using var a = engine.Redact(Sample.TwoPhones, Operator.Hash(key, length: 6));
        using var b = engine.Redact("SĐT liên hệ 0912345678", Operator.Hash(key, length: 6));

        Assert.Contains(Sample.PhoneHashed, a.Text);
        Assert.Contains(Sample.PhoneHashed, b.Text);
    }

    [Fact]
    public void A_different_key_gives_a_different_digest()
    {
        // Nếu khóa KHÔNG thật sự sang được tới lõi thì hai lần che này sẽ cho
        // cùng kết quả, và test trên vẫn xanh. Dòng này đóng lỗ đó.
        using var engine = Engine.CreateDefault();

        using var a = engine.Redact(
            Sample.TwoPhones, Operator.Hash(Encoding.UTF8.GetBytes("khoa-mot"), length: 6));
        using var b = engine.Redact(
            Sample.TwoPhones, Operator.Hash(Encoding.UTF8.GetBytes("khoa-hai"), length: 6));

        Assert.NotEqual(a.Text, b.Text);
    }

    [Fact]
    public void Hash_without_a_key_is_rejected_before_it_reaches_the_core()
    {
        Assert.Throws<ArgumentNullException>(() => Operator.Hash(null!));
    }

    [Fact]
    public void Mapping_offsets_are_utf16_and_slice_the_original_text()
    {
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(Sample.Text);

        foreach (var m in r.Mapping)
        {
            Assert.Equal(m.Original, Sample.Text.Substring(m.Start, m.End - m.Start));
        }

        var person = r.Mapping.Single(m => m.Entity == "PERSON");
        Assert.Equal(Sample.PersonUtf16Start, person.Start);
        Assert.Equal(Sample.PersonByteStart, person.ByteStart);
        Assert.NotEqual(person.Start, person.ByteStart);
    }

    [Fact]
    public void Restore_in_puts_values_back_into_different_surrounding_text()
    {
        // Trường hợp dùng thật: gửi văn bản đã che cho một mô hình, nhận về
        // câu trả lời giữ nguyên nhãn nhưng chữ quanh nó đã khác.
        using var engine = Engine.CreateDefault();
        using var r = engine.Redact(Sample.TwoPhones);

        var reply = $"Tôi đã gọi {r.Mapping[1].Placeholder} trước.";

        Assert.Equal("Tôi đã gọi 0987654321 trước.", r.RestoreIn(reply));
    }

    [Fact]
    public void Restore_in_leaves_text_with_no_placeholders_alone()
    {
        using var engine = Engine.CreateDefault();
        using var r = engine.Redact(Sample.TwoPhones);

        Assert.Equal("không có nhãn nào ở đây", r.RestoreIn("không có nhãn nào ở đây"));
    }

    [Fact]
    public void Restore_in_empty_string_does_not_leak_the_whole_original()
    {
        // Tầng C ABI coi độ dài 0 là sentinel "khôi phục văn bản đã che", nên
        // nếu binding chuyển thẳng xuống thì dòng này trả về cả câu kèm hai số
        // điện thoại thật. Đúng chỗ người gọi đang chờ một chuỗi rỗng — ví dụ
        // khi mô hình trả lời rỗng. Test này giữ cho cái chặn ở RestoreIn
        // không bị ai gỡ đi vì tưởng là thừa.
        using var engine = Engine.CreateDefault();
        using var r = engine.Redact(Sample.TwoPhones);

        Assert.Equal(string.Empty, r.RestoreIn(string.Empty));
        Assert.DoesNotContain("0912345678", r.RestoreIn(string.Empty));

        // Còn muốn hành vi sentinel thì gọi Restore(), nơi nó là điều duy nhất
        // phương thức ấy làm.
        Assert.Equal(Sample.TwoPhones, r.Restore());
    }

    [Fact]
    public void Redaction_outlives_the_engine_that_produced_it()
    {
        var engine = Engine.CreateDefault();
        var r = engine.Redact(Sample.TwoPhones);
        engine.Dispose();
        GC.Collect();
        GC.WaitForPendingFinalizers();

        // Header: handle của redact KHÔNG phụ thuộc engine — kể cả RestoreIn,
        // vốn còn phải gọi vào handle chứ không chỉ đọc chuỗi đã chép.
        Assert.Equal(Sample.TwoPhones, r.Restore());
        r.Dispose();
    }

    [Fact]
    public void Reversible_matches_what_the_operators_actually_do()
    {
        Assert.True(Operator.Label().Reversible);
        Assert.True(Operator.Pseudonymize().Reversible);
        Assert.False(Operator.Remove().Reversible);
        Assert.False(Operator.Mask().Reversible);
        Assert.False(Operator.Hash(Encoding.UTF8.GetBytes("k")).Reversible);
    }

    [Fact]
    public void Redaction_can_be_disposed_twice()
    {
        using var engine = Engine.CreateDefault();
        var r = engine.Redact(Sample.TwoPhones);

        r.Dispose();
        r.Dispose();
    }

    [Fact]
    public void Redact_rejects_null_text()
    {
        using var engine = Engine.CreateDefault();

        Assert.Throws<ArgumentNullException>(() => engine.Redact(null!));
    }

    [Fact]
    public void Empty_text_redacts_to_empty()
    {
        using var engine = Engine.CreateDefault();

        using var r = engine.Redact(string.Empty);

        Assert.Equal(string.Empty, r.Text);
        Assert.Empty(r.Mapping);
    }
}
