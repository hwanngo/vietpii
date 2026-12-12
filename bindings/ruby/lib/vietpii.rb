# frozen_string_literal: true

require_relative "vietpii/version"
require_relative "vietpii/native"

# Phát hiện và che dữ liệu cá nhân trong văn bản tiếng Việt.
#
# Detect and redact personal data in Vietnamese text.
module Vietpii
  # Lỗi từ lõi Rust, kèm mã trạng thái của C ABI.
  class Error < StandardError
    # Mã trạng thái, ví dụ `:invalid_utf8`.
    attr_reader :status

    def initialize(message, status)
      super(message)
      @status = status
    end
  end

  # Một kết quả phát hiện.
  #
  # `start` và `finish` là **offset byte** trên chuỗi gốc. Ruby cắt theo byte
  # bằng `String#byteslice`, nên dùng thẳng được — không phải quy đổi như
  # JavaScript (UTF-16). `char_start`/`char_finish` có sẵn cho ai cần `[]`.
  Finding = Struct.new(
    :entity, :recognizer, :text, :normalized,
    :start, :finish, :char_start, :char_finish, :score,
    keyword_init: true
  ) do
    # Thực thể này có nằm trong bộ che mặc định không.
    def default?
      Vietpii.entities.fetch(entity, nil)&.fetch(:default, false) || false
    end

    def to_s
      format("%s[%d..%d] %p (%.2f)", entity, start, finish, text, score)
    end
  end

  # Thông tin một loại thực thể.
  EntityInfo = Struct.new(:label, :description, :sensitivity, :default, keyword_init: true)

  class << self
    # The library version reported by the native core.
    #
    # Phiên bản do lõi native báo về. Có thể khác `Vietpii::VERSION` nếu ai đó
    # trỏ `VIETPII_LIBRARY` sang một bản dựng khác — so hai giá trị này là cách
    # rẻ nhất để phát hiện gem và thư viện lệch nhau.
    def native_version
      Native.vietpii_version.to_s
    end

    # Every entity kind the library knows, keyed by label.
    #
    # Toàn bộ thực thể, khóa theo nhãn.
    def entities
      @entities ||= begin
        out = {}
        Native.vietpii_entity_len.times do |i|
          info = Native::EntityInfo.new
          check!(Native.vietpii_entity_at(i, info))
          out[info[:label].to_s] = EntityInfo.new(
            label: info[:label].to_s,
            description: info[:description].to_s,
            sensitivity: info[:sensitivity].to_s,
            default: !info[:in_default_set].zero?
          ).freeze
        end
        out.freeze
      end
    end

    # Chuyển mã trạng thái khác 0 thành ngoại lệ, kèm thông điệp từ lõi.
    def check!(status)
      return if status.zero?

      name = Native.vietpii_status_name(status).to_s
      detail = Native.vietpii_last_error.to_s
      message = detail.empty? ? name : "#{name}: #{detail}"
      raise Error.new(message, name.downcase.to_sym)
    end
  end

  # Bộ phát hiện PII. An toàn để dùng song song từ nhiều luồng.
  #
  # The detector. Safe to share across threads.
  class Engine
    # Tạo engine chỉ dùng luật với bộ thực thể mặc định.
    def initialize
      out = FFI::MemoryPointer.new(:pointer)
      Vietpii.check!(Native.vietpii_engine_new_default(out))
      ptr = out.read_pointer
      raise Error.new("lõi trả về con trỏ NULL", :null_pointer) if ptr.null?

      # AutoPointer gọi vietpii_engine_free khi GC thu hồi, nên người dùng không
      # phải nhớ giải phóng. Ruby không có destructor tường minh.
      @handle = FFI::AutoPointer.new(ptr, Native.method(:vietpii_engine_free))
    end

    # Tìm PII trong `text`. Trả mảng {Finding} đã sắp theo vị trí, không chồng lấn.
    #
    # Finds PII in `text`.
    def analyze(text)
      bytes = text.to_s.dup.force_encoding(Encoding::UTF_8)
      raise ArgumentError, "text không phải UTF-8 hợp lệ" unless bytes.valid_encoding?

      buf = FFI::MemoryPointer.new(:uint8, bytes.bytesize + 1)
      buf.put_bytes(0, bytes) unless bytes.empty?
      out = FFI::MemoryPointer.new(:pointer)
      Vietpii.check!(Native.vietpii_engine_analyze(@handle, buf, bytes.bytesize, out))

      handle = out.read_pointer
      return [] if handle.null?

      begin
        collect(handle, bytes)
      ensure
        # Chép xong thì trả ngay, không chờ GC: findings là bộ nhớ Rust và
        # người dùng không cầm handle nào để mà quên.
        Native.vietpii_findings_free(handle)
      end
    end

    private

    def collect(handle, bytes)
      count = Native.vietpii_findings_len(handle)
      return [] if count.zero?

      data = Native.vietpii_findings_data(handle)
      Array.new(count) do |i|
        f = Native::Finding.new(data + (i * Native::Finding.size))
        slice = bytes.byteslice(f[:start], f[:end] - f[:start])
        Finding.new(
          entity: f[:entity].to_s,
          recognizer: f[:recognizer].to_s,
          text: f[:text].to_s,
          normalized: f[:normalized].to_s,
          start: f[:start],
          finish: f[:end],
          # Offset ký tự tính từ chính chuỗi gốc, không hỏi lõi: lõi chỉ khai
          # byte và UTF-16, mà Ruby thì đếm theo ký tự.
          char_start: bytes.byteslice(0, f[:start]).length,
          char_finish: bytes.byteslice(0, f[:start]).length + (slice ? slice.length : 0),
          score: f[:score]
        ).freeze
      end
    end
  end
end
