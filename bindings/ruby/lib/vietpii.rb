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

  # Cách thay thế giá trị tìm được.
  #
  # How a found value is replaced. `pseudonymize` is the default and the only
  # other reversible one besides `label`.
  class Operator
    KINDS = { label: 0, remove: 1, mask: 2, hash: 3, pseudonymize: 4 }.freeze

    attr_reader :kind, :keep_last, :mask_char, :key, :hash_length

    def initialize(kind, keep_last: 0, mask_char: "*", key: nil, hash_length: 8)
      raise ArgumentError, "operator không rõ: #{kind}" unless KINDS.key?(kind)
      raise ArgumentError, "operator 'hash' requires a key" if kind == :hash && key.nil?
      raise ArgumentError, "the HMAC key must not be empty" if key && key.to_s.empty?
      raise ArgumentError, "keep_last must not be negative" if keep_last.negative?

      @kind = kind
      @keep_last = keep_last
      @mask_char = mask_char
      @key = key
      @hash_length = hash_length
      freeze
    end

    class << self
      # Thay bằng nhãn loại: `<PHONE>`. Khôi phục được.
      def label = new(:label)

      # Bỏ hẳn giá trị. Không khôi phục được.
      def remove = new(:remove)

      # Che một phần, giữ `keep_last` ký tự cuối. Không khôi phục được.
      def mask(keep_last: 4, char: "*") = new(:mask, keep_last:, mask_char: char)

      # Băm có khóa: `<PHONE:3f9a1c>`. Cùng giá trị cho cùng mã băm ở mọi văn
      # bản dùng cùng khóa, nên đối chiếu được giữa các bản ghi đã ẩn danh.
      # Không khôi phục được. `length` bị lõi kẹp vào 1..64.
      def hash(key:, length: 8) = new(:hash, key:, hash_length: length)

      # Bí danh nhất quán: `<PHONE_1>`. Mặc định, và khôi phục được.
      def pseudonymize(key: nil) = new(:pseudonymize, key:)
    end

    # Giá trị gốc có lấy lại được từ nhãn hay không.
    def reversible?
      kind == :label || kind == :pseudonymize
    end

    # Không in khóa HMAC: `inspect` hay nằm trong log và thông báo lỗi.
    def inspect
      shown = key.nil? ? "nil" : "[hidden]"
      "#<#{self.class} kind=#{kind.inspect} keep_last=#{keep_last} " \
        "mask_char=#{mask_char.inspect} key=#{shown} hash_length=#{hash_length}>"
    end

    # Dựng struct C. Trả cả con trỏ khóa để bên gọi giữ cho nó sống qua lời gọi:
    # Ruby có thể thu hồi MemoryPointer ngay khi không còn ai tham chiếu, và lõi
    # đọc khóa SAU khi hàm này trả về.
    def to_native
      st = Native::Operator.new
      st[:kind] = KINDS.fetch(kind)
      st[:keep_last] = keep_last
      st[:mask_char] = mask_char.to_s.empty? ? 42 : mask_char.to_s.ord
      st[:hash_len] = hash_length
      keep = nil
      if key.nil?
        st[:key] = FFI::Pointer::NULL
        st[:key_len] = 0
      else
        bytes = key.to_s.dup.force_encoding(Encoding::BINARY)
        keep = FFI::MemoryPointer.new(:uint8, bytes.bytesize)
        keep.put_bytes(0, bytes)
        st[:key] = keep
        st[:key_len] = bytes.bytesize
      end
      [st, keep]
    end
  end

  # Một mục trong bảng ánh xạ: nhãn nào thay cho giá trị nào.
  Mapping = Struct.new(:placeholder, :original, :entity, :start, :finish,
                       :restorable, keyword_init: true)

  # Kết quả che: văn bản đã che, cộng bảng ánh xạ để khôi phục.
  #
  # The result of redacting. Holds the native handle, so `restore_in` keeps
  # working for as long as this object is alive.
  class Redaction
    # Văn bản đã che.
    attr_reader :text
    # Bảng ánh xạ, mảng {Mapping}.
    attr_reader :mapping

    def initialize(handle, _engine)
      @text = Native.vietpii_redaction_text(handle).to_s
      @fully_reversible = !Native.vietpii_redaction_is_fully_reversible(handle).zero?
      @byte_exact = !Native.vietpii_redaction_is_byte_exact(handle).zero?
      @mapping = collect(handle).freeze
      # Giữ handle lại: restore_in cần nó. AutoPointer trả về cho Rust khi GC
      # thu hồi object này.
      @handle = FFI::AutoPointer.new(handle, Native.method(:vietpii_redaction_free))
    end

    # Mọi **giá trị** đều khôi phục được.
    #
    # Đúng với `pseudonymize`, và với `label` khi mỗi loại chỉ có một giá trị.
    # **Không** có nghĩa là {#restore} trả về đúng bản gốc: một số viết hai cách
    # dùng chung một nhãn, nên cả hai chỗ nhận lại cách viết đầu. Phải xét cùng
    # {#byte_exact?}.
    def fully_reversible? = @fully_reversible

    # Mỗi nhãn chỉ ứng với đúng một cách viết.
    #
    # Cảnh báo: lõi chỉ xét những mục khôi phục được, nên với `remove` và
    # `mask` — nơi không mục nào khôi phục được — giá trị này là `true` một
    # cách RỖNG NGHĨA, không phải vì khôi phục được.
    #
    # Chỉ khi cả hai cùng đúng thì {#restore} mới cho lại nguyên bản:
    #
    #   r.fully_reversible? && r.byte_exact?
    def byte_exact? = @byte_exact

    # Khôi phục có cho lại đúng nguyên bản hay không — phép thử bạn thật sự cần.
    #
    # Whether restore actually round-trips.
    def restores_exactly? = @fully_reversible && @byte_exact

    # Đưa giá trị thật trở lại trong chính văn bản đã che.
    def restore
      # Độ dài 0 là cách tầng C nói "khôi phục chính văn bản đã che". Đây là chỗ
      # DUY NHẤT được phép dùng sentinel ấy, như Go và Java.
      restore_native("")
    end

    # Đưa giá trị thật trở lại trong `other` — dùng cho câu trả lời của LLM, nơi
    # nhãn còn nguyên nhưng phần chữ quanh nó đã khác.
    def restore_in(other)
      str = other.to_s
      # Chuỗi rỗng KHÔNG được xuống tới tầng C. Ở đó độ dài 0 nghĩa là "khôi
      # phục chính văn bản đã che", nên `restore_in(câu trả lời rỗng của mô
      # hình)` sẽ nhả ra toàn bộ văn bản gốc kèm dữ liệu cá nhân thật — đúng chỗ
      # người gọi đang chờ một chuỗi rỗng. Khôi phục trong chuỗi rỗng phải ra
      # chuỗi rỗng; ai cần hành vi sentinel thì gọi `restore`.
      return "" if str.empty?

      restore_native(str)
    end

    private

    def restore_native(str)
      bytes = Vietpii.utf8(str)

      buf = FFI::MemoryPointer.new(:uint8, bytes.bytesize + 1)
      buf.put_bytes(0, bytes) unless bytes.empty?
      out = Native::OwnedStr.new
      Vietpii.check!(Native.vietpii_redaction_restore_in(@handle, buf, bytes.bytesize, out))
      begin
        out.to_s
      ensure
        # OwnedStr là bộ nhớ Rust cấp cho ta, khác Str vốn chỉ mượn.
        Native.vietpii_owned_str_free(out)
      end
    end

    def collect(handle)
      count = Native.vietpii_redaction_mapping_len(handle)
      return [] if count.zero?

      data = Native.vietpii_redaction_mapping_data(handle)
      Array.new(count) do |i|
        m = Native::Mapping.new(data + (i * Native::Mapping.size))
        Mapping.new(
          placeholder: m[:placeholder].to_s,
          original: m[:original].to_s,
          entity: m[:entity].to_s,
          start: m[:start],
          finish: m[:end],
          restorable: !m[:restorable].zero?
        ).freeze
      end
    end
  end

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

    # Chuỗi `text` dưới dạng UTF-8.
    #
    # Chuỗi mang mã khác (UTF-16, Windows-1258) phải được **chuyển mã**. Chỉ dán lại nhãn
    # UTF-8 thì "0912" của UTF-16LE thành "0\09\01\02\0": vẫn hợp lệ, nhưng không
    # còn số nào để tìm, và văn bản đi ra nguyên vẹn. BINARY thì không có mã để chuyển.
    def utf8(text)
      str = text.to_s
      out = if str.encoding == Encoding::BINARY
              str.dup.force_encoding(Encoding::UTF_8)
            else
              str.encode(Encoding::UTF_8)
            end
      raise ArgumentError, "text không phải UTF-8 hợp lệ" unless out.valid_encoding?

      out
    rescue EncodingError => e
      raise ArgumentError, "text không chuyển được sang UTF-8: #{e.message}"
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
      bytes = Vietpii.utf8(text)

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

    # Che PII trong `text` bằng `op`. Mặc định là bí danh nhất quán, khôi phục được.
    #
    # Redacts PII in `text`.
    def redact(text, op = Operator.pseudonymize)
      bytes = Vietpii.utf8(text)

      buf = FFI::MemoryPointer.new(:uint8, bytes.bytesize + 1)
      buf.put_bytes(0, bytes) unless bytes.empty?
      native_op, keep_key = op.to_native
      out = FFI::MemoryPointer.new(:pointer)
      Vietpii.check!(Native.vietpii_engine_redact(@handle, buf, bytes.bytesize, native_op, out))
      # keep_key phải còn sống tới đây, nếu không lõi đọc phải vùng đã thu hồi.
      keep_key.freeze if keep_key

      handle = out.read_pointer
      raise Error.new("lõi trả về con trỏ NULL", :null_pointer) if handle.null?

      Redaction.new(handle, self)
    end

    private

    def collect(handle, bytes)
      count = Native.vietpii_findings_len(handle)
      return [] if count.zero?

      data = Native.vietpii_findings_data(handle)
      # Kết quả đã sắp theo vị trí: đếm tiếp từ kết quả trước, đừng đếm lại từ đầu.
      chars = counted = 0
      Array.new(count) do |i|
        f = Native::Finding.new(data + (i * Native::Finding.size))
        chars += bytes.byteslice(counted, f[:start] - counted).length
        counted = f[:start]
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
          char_start: chars,
          char_finish: chars + slice.length,
          score: f[:score]
        ).freeze
      end
    end
  end
end
