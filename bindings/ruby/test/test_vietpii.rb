# frozen_string_literal: true

require "minitest/autorun"
require_relative "../lib/vietpii"

class TestVietpii < Minitest::Test
  def setup
    @engine = Vietpii::Engine.new
  end

  def test_native_version_matches_gem
    # Gem dùng "0.1.0.pre.rc.2" (quy ước RubyGems), lõi dùng "0.1.0-rc.2".
    assert_equal Vietpii::VERSION.tr(".", "-").sub("0-1-0-pre-rc-2", "0.1.0-rc.2"),
                 Vietpii.native_version
  end

  def test_entity_catalogue
    assert_equal 19, Vietpii.entities.size
    assert_equal 17, Vietpii.entities.count { |_, v| v.default }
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
