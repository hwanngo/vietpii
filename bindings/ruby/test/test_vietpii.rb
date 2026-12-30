# frozen_string_literal: true

require "minitest/autorun"
require_relative "../lib/vietpii"

class TestVietpii < Minitest::Test
  def setup
    @engine = Vietpii::Engine.new
  end

  def test_native_version_matches_gem
    # Bản ổn định viết giống nhau ở gem và lõi; prerelease thì gem viết `0.1.0.pre.rc.5`.
    assert_equal Vietpii::VERSION, Vietpii.native_version
  end

  def test_entity_catalogue
    assert_equal 20, Vietpii.entities.size
    assert_equal 18, Vietpii.entities.count { |_, v| v.default }
    assert Vietpii.entities.key?("PHONE")
  end

  def test_finds_phone_and_national_id
    found = @engine.analyze("Anh Nguyễn Văn An, CCCD 001199012345, SĐT 0912345678")
    kinds = found.map(&:entity)

    assert_includes kinds, "NATIONAL_ID"
    assert_includes kinds, "PHONE"
    assert_includes kinds, "PERSON"
  end

  def test_byte_offsets_slice_correctly_with_byteslice
    text = "Nguyễn Thị Hà, SĐT 0912345678"
    person = @engine.analyze(text).find { |f| f.entity == "PERSON" }
    refute_nil person

    # Đây là điểm dễ sai nhất ở mọi binding: chuỗi có dấu tiếng Việt thì một ký
    # tự chiếm nhiều byte. byteslice với offset byte phải ra đúng tên.
    assert_equal "Nguyễn Thị Hà", text.byteslice(person.start, person.finish - person.start)

    # Và cắt theo ký tự bằng [] phải ra cùng kết quả, qua char_start.
    assert_equal "Nguyễn Thị Hà", text[person.char_start...person.char_finish]

    # Dùng nhầm offset byte với [] thì SAI — ghi lại để không ai "sửa" nhầm.
    refute_equal "Nguyễn Thị Hà", text[person.start...person.finish]
  end

  def test_empty_text
    assert_empty @engine.analyze("")
  end

  def test_no_pii
    assert_empty @engine.analyze("Hôm nay trời đẹp.")
  end

  def test_rejects_invalid_encoding
    assert_raises(ArgumentError) do
      @engine.analyze("abc\xFF".dup.force_encoding(Encoding::UTF_8))
    end
  end

  def test_findings_are_sorted_and_non_overlapping
    found = @engine.analyze("SĐT 0912345678, email a@b.vn, CCCD 001199012345")
    found.each_cons(2) do |a, b|
      assert_operator a.finish, :<=, b.start, "kết quả chồng lấn hoặc sai thứ tự"
    end
  end

  def test_engine_is_usable_from_threads
    text = "CCCD 001199012345 và SĐT 0912345678"
    results = 8.times.map { Thread.new { @engine.analyze(text).size } }.map(&:value)
    assert_equal [results.first] * 8, results
    assert_operator results.first, :>, 0
  end

  def test_score_in_range
    @engine.analyze("SĐT 0912345678").each do |f|
      assert_includes 0.0..1.0, f.score
    end
  end

  def test_abi_layout_agrees_with_the_library
    # Hàng rào này chạy lúc nạp và im lặng khi mọi thứ khớp, nên nếu không có
    # test thì không ai biết nó còn so đúng thứ gì. Ở đây so lại tường minh.
    native = Vietpii.const_get(:Native)
    info = native.vietpii_abi_info

    assert_operator info[:size_finding], :>, 0, "thư viện báo size_finding = 0"
    assert_equal native::Finding.size, info[:size_finding]
    assert_equal native::Finding.offset_of(:score), info[:offset_finding_score]
    assert_equal native::Finding.offset_of(:utf16_start), info[:offset_finding_utf16_start]
    assert_equal native::EntityInfo.size, info[:size_entity_info]
  end
end

class TestRedact < Minitest::Test
  def setup
    @engine = Vietpii::Engine.new
    @text = "Nguyễn Thị Hà, SĐT 0912345678, CCCD 001199012345"
  end

  def test_pseudonymize_is_the_default_and_round_trips
    r = @engine.redact(@text)
    assert_equal "<PERSON_1>, SĐT <PHONE_1>, CCCD <NATIONAL_ID_1>", r.text
    assert_equal @text, r.restore
    assert r.restores_exactly?
  end

  def test_every_operator_produces_the_documented_shape
    assert_equal "<PERSON>, SĐT <PHONE>, CCCD <NATIONAL_ID>",
                 @engine.redact(@text, Vietpii::Operator.label).text
    assert_equal ", SĐT , CCCD ",
                 @engine.redact(@text, Vietpii::Operator.remove).text
    assert_match(/\A<PERSON:[0-9a-f]{8}>/,
                 @engine.redact(@text, Vietpii::Operator.hash(key: "bi-mat")).text)
    masked = @engine.redact(@text, Vietpii::Operator.mask(keep_last: 4)).text
    assert_includes masked, "*****5678"
  end

  # Cái bẫy chính của API này, ghi xuống để không ai tin nhầm một cờ đơn lẻ.
  def test_fully_reversible_alone_does_not_mean_restore_is_correct
    spellings = @engine.redact("Gọi 0912345678 hoặc +84912345678")
    assert spellings.fully_reversible?, "cùng một số, nên giá trị vẫn lấy lại được"
    refute spellings.byte_exact?, "nhưng cách viết thứ hai thì không"
    refute spellings.restores_exactly?

    two = "Gọi 0912345678 hoặc 0987654321"
    r = @engine.redact(two, Vietpii::Operator.label)
    refute r.fully_reversible?, "hai số khác nhau cùng thành <PHONE>"
    refute r.byte_exact?
    refute r.restores_exactly?
    # Và đây là hậu quả cụ thể: số thứ hai biến mất.
    assert_equal "Gọi 0912345678 hoặc 0912345678", r.restore
    refute_equal two, r.restore
  end

  # Mặt còn lại của cùng cái bẫy: byte_exact đúng một cách rỗng nghĩa.
  def test_byte_exact_is_vacuously_true_when_nothing_is_restorable
    r = @engine.redact(@text, Vietpii::Operator.remove)

    assert r.byte_exact?, "không mục nào khôi phục được nên phép kiểm rỗng"
    refute r.fully_reversible?
    refute r.restores_exactly?
  end

  def test_pseudonymize_keeps_two_people_apart
    two = "Gọi 0912345678 hoặc 0987654321"
    r = @engine.redact(two)
    assert_equal "Gọi <PHONE_1> hoặc <PHONE_2>", r.text
    assert_equal two, r.restore
    assert r.restores_exactly?
  end

  def test_restore_in_other_text
    r = @engine.redact(@text)
    assert_equal "Đã ghi nhận Nguyễn Thị Hà với số 0912345678.",
                 r.restore_in("Đã ghi nhận <PERSON_1> với số <PHONE_1>.")
  end

  # Tầng C coi độ dài 0 là "khôi phục chính văn bản đã che". Đưa thẳng lên Ruby
  # thì `restore_in(câu trả lời rỗng của mô hình)` nhả ra cả văn bản gốc kèm dữ
  # liệu cá nhân thật, đúng chỗ người gọi đang chờ một chuỗi rỗng. Phép thử là
  # nó KHÔNG chứa PII, không chỉ là nó khác @text.
  def test_restore_in_empty_does_not_leak_the_original
    r = @engine.redact(@text)

    assert_equal "", r.restore_in("")
    assert_equal "", r.restore_in(nil)

    [r.restore_in(""), r.restore_in(nil)].each do |out|
      refute_includes out, "Nguyễn Thị Hà"
      refute_includes out, "0912345678"
    end

    # `restore` thì vẫn phải dùng sentinel: đó là việc duy nhất nó làm.
    assert_equal @text, r.restore
  end

  def test_mapping_records_each_replacement
    r = @engine.redact(@text)
    assert_equal 3, r.mapping.size
    phone = r.mapping.find { |m| m.entity == "PHONE" }
    assert_equal "<PHONE_1>", phone.placeholder
    assert_equal "0912345678", phone.original
    assert phone.restorable
  end

  def test_hash_requires_a_key
    assert_raises(ArgumentError) { Vietpii::Operator.hash(key: nil) }
  end

  def test_hash_is_stable_across_texts_with_the_same_key
    a = @engine.redact("SĐT 0912345678", Vietpii::Operator.hash(key: "k"))
    b = @engine.redact("Liên hệ 0912345678 nhé", Vietpii::Operator.hash(key: "k"))
    tag = ->(s) { s[/<PHONE:([0-9a-f]+)>/, 1] }
    assert_equal tag.call(a.text), tag.call(b.text),
                 "cùng khóa thì cùng mã băm, nên đối chiếu được giữa bản ghi"
  end

  def test_other_encodings_are_converted_not_relabelled
    text = "SDT 0912345678, email an@vd.vn"
    ["UTF-16LE", "UTF-16", "Windows-1258"].each do |enc|
      assert_equal "SDT <PHONE_1>, email <EMAIL_1>", @engine.redact(text.encode(enc)).text, enc
      assert_equal 2, @engine.analyze(text.encode(enc)).size, enc
    end
    # BINARY không có mã để chuyển: coi byte là UTF-8, như khi đọc từ socket.
    assert_equal @engine.redact(@text).text, @engine.redact(@text.b).text
    assert_raises(ArgumentError) { @engine.redact("\xff".b) }
    assert_raises(ArgumentError) { @engine.redact("\xff") }
  end

  def test_bad_operator_arguments_are_rejected
    assert_raises(ArgumentError) { Vietpii::Operator.mask(keep_last: -1) }
    assert_raises(ArgumentError) { Vietpii::Operator.hash(key: "") }
    assert_raises(ArgumentError) { Vietpii::Operator.pseudonymize(key: "") }
  end

  def test_inspect_hides_the_key
    refute_includes Vietpii::Operator.hash(key: "khoa-bi-mat").inspect, "khoa-bi-mat"
  end

  def test_analyze_is_linear
    # Đếm lại từ đầu cho mỗi kết quả thì cỡ này mất hơn nửa phút.
    text = "Chị Nguyễn Thị Hòa gọi 0912345678 nhé\n" * 16_000
    started = Process.clock_gettime(Process::CLOCK_MONOTONIC)
    last = @engine.analyze(text).last
    assert_operator Process.clock_gettime(Process::CLOCK_MONOTONIC) - started, :<, 10
    assert_equal last.text, text[last.char_start...last.char_finish]
  end

  def test_reversible_flag_on_operators
    assert Vietpii::Operator.label.reversible?
    assert Vietpii::Operator.pseudonymize.reversible?
    refute Vietpii::Operator.remove.reversible?
    refute Vietpii::Operator.mask.reversible?
    refute Vietpii::Operator.hash(key: "k").reversible?
  end
end
