using System;
using System.Collections.Concurrent;
using System.Reflection;
using System.Linq;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using Xunit;

namespace Vietpii.Tests;

public class EngineTests
{
    [Fact]
    public void Version_looks_like_a_version()
    {
        Assert.Matches(new Regex(@"^\d+\.\d+\.\d+"), Library.Version);
    }

    [Fact]
    public void Package_version_matches_the_native_library()
    {
        // Phiên bản gói NuGet được gõ tay vào .csproj, còn `Library.Version`
        // đến từ thư viện native. Không có gì buộc hai cái khớp nhau, nên một
        // lần bump quên nửa kia sẽ phát hành gói 0.1.0 chứa lõi 0.2.0 mà
        // không ai thấy. Dòng này là chỗ duy nhất phát hiện ra.
        var declared = typeof(Engine).Assembly
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()!
            .InformationalVersion;

        // SDK có thể gắn thêm "+<sha>" khi có SourceLink.
        var plus = declared.IndexOf('+');
        if (plus >= 0)
        {
            declared = declared[..plus];
        }

        Assert.Equal(Library.Version, declared);
    }

    [Fact]
    public void Catalog_lists_20_entities_of_which_18_are_on_by_default()
    {
        var all = Library.Entities;

        Assert.Equal(20, all.Count);
        Assert.Equal(18, all.Count(e => e.InDefaultSet));
    }

    [Fact]
    public void Every_entity_describes_itself()
    {
        foreach (var e in Library.Entities)
        {
            Assert.NotEmpty(e.Label);
            Assert.NotEmpty(e.Description);
            Assert.Contains(e.Sensitivity, new[] { "sensitive", "basic", "not_personal" });
        }
    }

    [Fact]
    public void Default_engine_enables_the_default_set()
    {
        using var engine = Engine.CreateDefault();

        var enabled = engine.Entities;

        Assert.Equal(18, enabled.Count);
        Assert.Equal(enabled.OrderBy(x => x, StringComparer.Ordinal), enabled);
        Assert.Contains("PHONE", enabled);
    }

    [Fact]
    public void Finds_the_person_the_phone_and_the_national_id()
    {
        using var engine = Engine.CreateDefault();

        var labels = engine.Analyze(Sample.Text).Select(f => f.Entity).ToList();

        Assert.Contains("PERSON", labels);
        Assert.Contains("PHONE", labels);
        Assert.Contains("NATIONAL_ID", labels);
    }

    [Fact]
    public void Phone_is_normalised_to_international_form()
    {
        using var engine = Engine.CreateDefault();

        var phone = engine.Analyze(Sample.Text).Single(f => f.Entity == "PHONE");

        Assert.Equal("0912345678", phone.Text);
        Assert.Equal("+84912345678", phone.Normalized);
        Assert.InRange(phone.Score, 0.0f, 1.0f);
    }

    [Fact]
    public void Findings_name_the_recognizer_that_produced_them()
    {
        using var engine = Engine.CreateDefault();

        var person = engine.Analyze(Sample.Text).Single(f => f.Entity == "PERSON");

        Assert.NotEmpty(person.Recognizer);
        Assert.NotNull(person.Notes);
    }

    [Fact]
    public void Empty_text_finds_nothing_and_does_not_crash()
    {
        // Mảng byte rỗng có thể marshal thành con trỏ NULL, mà lõi trả
        // NULL_POINTER cho con trỏ NULL kể cả khi độ dài là 0. Engine.Analyze
        // cấp một byte thừa để tránh; test này giữ cho chỗ đó không bị gỡ.
        using var engine = Engine.CreateDefault();

        Assert.Empty(engine.Analyze(string.Empty));
    }

    [Fact]
    public void Text_with_no_personal_data_finds_nothing()
    {
        using var engine = Engine.CreateDefault();

        Assert.Empty(engine.Analyze("Hôm nay trời đẹp."));
    }

    [Fact]
    public void Analyze_rejects_null()
    {
        using var engine = Engine.CreateDefault();

        Assert.Throws<ArgumentNullException>(() => engine.Analyze(null!));
    }

    [Fact]
    public void Disposing_twice_is_harmless()
    {
        var engine = Engine.CreateDefault();

        engine.Dispose();
        engine.Dispose();
    }

    [Fact]
    public void One_engine_serves_many_threads()
    {
        // Header nói một handle dùng được song song: không hàm nào sửa engine.
        // Nếu điều đó sai thì nó sai theo kiểu hỏng bộ nhớ, nên test này chạy
        // đủ nhiều vòng để một cuộc đua có cơ hội lộ ra.
        using var engine = Engine.CreateDefault();
        var counts = new ConcurrentBag<int>();

        Parallel.For(0, 8, _ =>
        {
            for (var i = 0; i < 100; i++)
            {
                counts.Add(engine.Analyze(Sample.Text).Count);
            }
        });

        Assert.Equal(800, counts.Count);
        Assert.All(counts, c => Assert.Equal(3, c));
    }

    [Fact]
    public void Findings_outlive_the_engine_that_produced_them()
    {
        // Header: handle của analyze KHÔNG phụ thuộc engine. Binding chép mọi
        // chuỗi sang .NET trước khi giải phóng, nên kết quả vẫn đọc được sau
        // khi engine đã đi.
        var engine = Engine.CreateDefault();
        var findings = engine.Analyze(Sample.Text);
        engine.Dispose();
        GC.Collect();
        GC.WaitForPendingFinalizers();

        Assert.Equal(Sample.PersonText, findings.Single(f => f.Entity == "PERSON").Text);
    }
}
