# frozen_string_literal: true

require "ffi"

module Vietpii
  # Lỗi khi không tìm thấy thư viện native đi kèm gem.
  class LibraryNotFound < StandardError; end

  # Lỗi khi layout struct của thư viện khác với khai báo ở đây.
  class AbiMismatch < StandardError; end

  # Khai báo C ABI. Không phải API công khai — dùng `Vietpii::Engine`.
  module Native
    extend FFI::Library

    # Ba chỗ tìm thư viện, theo thứ tự: biến môi trường (để phát triển và để
    # người dùng tự trỏ), thư mục `vendor/` trong gem (nơi bản phát hành nhúng
    # sẵn thư viện cho từng nền tảng), rồi mới tới đường dẫn hệ thống.
    def self.candidates
      ext = case RbConfig::CONFIG["host_os"]
            when /darwin/ then "dylib"
            when /mswin|mingw/ then "dll"
            else "so"
            end
      base = RbConfig::CONFIG["host_os"] =~ /mswin|mingw/ ? "vietpii_ffi" : "libvietpii_ffi"
      [
        ENV["VIETPII_LIBRARY"],
        File.expand_path("../../vendor/#{base}.#{ext}", __dir__),
        "#{base}.#{ext}",
      ].compact
    end

    begin
      ffi_lib candidates
    rescue LoadError => e
      raise LibraryNotFound,
            "không nạp được thư viện vietpii. Đã thử: #{candidates.join(', ')}. " \
            "Đặt VIETPII_LIBRARY trỏ tới libvietpii_ffi để chỉ đường thủ công. (#{e.message})"
    end

    # Chuỗi mượn từ Rust: con trỏ + độ dài, KHÔNG kết thúc bằng NUL. Đọc theo
    # `len` chứ đừng dùng `read_string`, vì văn bản tiếng Việt có thể chứa byte
    # 0 ở giữa trong trường hợp bệnh hoạn và `read_string` sẽ cắt sớm.
    class Str < FFI::Struct
      layout :ptr, :pointer, :len, :size_t

      def to_s
        p = self[:ptr]
        return "" if p.null? || self[:len].zero?

        p.read_bytes(self[:len]).force_encoding(Encoding::UTF_8)
      end
    end

    class Finding < FFI::Struct
      layout :entity,      Str,
             :recognizer,  Str,
             :text,        Str,
             :normalized,  Str,
             :start,       :size_t,
             :end,         :size_t,
             :utf16_start, :size_t,
             :utf16_end,   :size_t,
             :note_count,  :size_t,
             :score,       :float
    end

    class Mapping < FFI::Struct
      layout :placeholder, Str,
             :original,    Str,
             :entity,      Str,
             :start,       :size_t,
             :end,         :size_t,
             :utf16_start, :size_t,
             :utf16_end,   :size_t,
             :restorable,  :uint8
    end

    # Chuỗi Rust CẤP cho ta: phải trả lại bằng vietpii_owned_str_free, khác với
    # Str vốn chỉ mượn và không được giải phóng.
    class OwnedStr < FFI::Struct
      layout :ptr, :pointer, :len, :size_t, :cap, :size_t

      def to_s
        p = self[:ptr]
        return "" if p.null? || self[:len].zero?

        p.read_bytes(self[:len]).force_encoding(Encoding::UTF_8)
      end
    end

    class Operator < FFI::Struct
      layout :kind,      :int32,
             :keep_last, :size_t,
             :mask_char, :uint32,
             :key,       :pointer,
             :key_len,   :size_t,
             :hash_len,  :size_t
    end

    class EntityInfo < FFI::Struct
      layout :label, Str, :description, Str, :sensitivity, Str, :in_default_set, :uint8
    end

    class AbiInfo < FFI::Struct
      layout :size_str, :size_t,
             :size_owned_str, :size_t,
             :size_finding, :size_t,
             :size_mapping, :size_t,
             :size_engine_options, :size_t,
             :size_operator, :size_t,
             :size_entity_info, :size_t,
             :offset_finding_utf16_start, :size_t,
             :offset_finding_score, :size_t,
             :offset_mapping_restorable, :size_t,
             :offset_engine_options_threshold, :size_t,
             :offset_operator_key, :size_t,
             :offset_entity_info_in_default_set, :size_t
    end

    attach_function :vietpii_abi_info, [], AbiInfo.by_value
    attach_function :vietpii_version, [], Str.by_value
    attach_function :vietpii_last_error, [], Str.by_value
    attach_function :vietpii_status_name, [:int32], Str.by_value
    attach_function :vietpii_engine_new_default, [:pointer], :int32
    attach_function :vietpii_engine_analyze, %i[pointer pointer size_t pointer], :int32
    attach_function :vietpii_engine_free, [:pointer], :void
    attach_function :vietpii_findings_len, [:pointer], :size_t
    attach_function :vietpii_findings_data, [:pointer], :pointer
    attach_function :vietpii_findings_note, %i[pointer size_t size_t], Str.by_value
    attach_function :vietpii_findings_free, [:pointer], :void
    attach_function :vietpii_engine_redact, %i[pointer pointer size_t pointer pointer], :int32
    attach_function :vietpii_redaction_text, [:pointer], Str.by_value
    attach_function :vietpii_redaction_mapping_len, [:pointer], :size_t
    attach_function :vietpii_redaction_mapping_data, [:pointer], :pointer
    attach_function :vietpii_redaction_is_fully_reversible, [:pointer], :uint8
    attach_function :vietpii_redaction_is_byte_exact, [:pointer], :uint8
    attach_function :vietpii_redaction_restore_in, %i[pointer pointer size_t pointer], :int32
    attach_function :vietpii_redaction_free, [:pointer], :void
    attach_function :vietpii_owned_str_free, [:pointer], :void
    attach_function :vietpii_entity_len, [], :size_t
    attach_function :vietpii_entity_at, [:size_t, :pointer], :int32

    # Thư viện tự khai kích thước và offset của từng struct, nên kiểm chéo được
    # ngay lúc nạp thay vì đọc rác về sau. Một gem cũ gặp một thư viện mới có
    # layout khác sẽ hỏng ở ĐÂY, với thông điệp nói rõ chỗ lệch — thay vì trả ra
    # những con số vô nghĩa mà không ai truy ra nguồn.
    def self.check_abi!
      info = vietpii_abi_info
      expected = {
        "size_str" => Str.size,
        "size_finding" => Finding.size,
        "size_entity_info" => EntityInfo.size,
        "size_mapping" => Mapping.size,
        "size_operator" => Operator.size,
        "size_owned_str" => OwnedStr.size,
        "offset_mapping_restorable" => Mapping.offset_of(:restorable),
        "offset_operator_key" => Operator.offset_of(:key),
        "offset_finding_utf16_start" => Finding.offset_of(:utf16_start),
        "offset_finding_score" => Finding.offset_of(:score),
        "offset_entity_info_in_default_set" => EntityInfo.offset_of(:in_default_set),
      }
      bad = expected.reject { |k, v| info[k.to_sym] == v }
      return if bad.empty?

      detail = bad.map { |k, v| "#{k}: gem nghĩ #{v}, thư viện nói #{info[k.to_sym]}" }
      raise AbiMismatch,
            "layout struct lệch giữa gem và thư viện native — #{detail.join('; ')}"
    end

    check_abi!
  end
  private_constant :Native
end
