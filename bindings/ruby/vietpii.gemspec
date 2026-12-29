# frozen_string_literal: true

require_relative "lib/vietpii/version"

Gem::Specification.new do |spec|
  spec.name = "vietpii"
  spec.version = Vietpii::VERSION
  spec.authors = ["hwanngo"]
  spec.summary = "Detect and redact personal data (PII) in Vietnamese text"
  spec.description = <<~TEXT
    Ruby bindings for vietpii, a Vietnamese PII detection library written in Rust.
    Recognises 20 entity kinds — national ID, tax ID, passport, phone, email, bank
    card and account numbers, licence plate, person names and addresses — with no
    model and no file access in the default configuration.
  TEXT
  spec.homepage = "https://github.com/hwanngo/vietpii"
  spec.licenses = ["MIT", "Apache-2.0"]
  spec.required_ruby_version = ">= 3.1.0"

  spec.metadata = {
    "homepage_uri" => spec.homepage,
    "source_code_uri" => "#{spec.homepage}/tree/main/bindings/ruby",
    "bug_tracker_uri" => "#{spec.homepage}/issues",
    "changelog_uri" => "#{spec.homepage}/blob/main/CHANGELOG.md",
    "rubygems_mfa_required" => "true",
  }

  # Bản phát hành dựng MỘT gem cho mỗi nền tảng, mỗi gem nhúng đúng một
  # `vendor/libvietpii_ffi.<ext>`. Lý do nằm ở `Vietpii::Native.candidates`: nó
  # tìm một đường dẫn CỐ ĐỊNH, không có hậu tố kiến trúc, nên một gem chung
  # không mang nổi năm thư viện ở cùng chỗ đó.
  #
  # Gem không đặt platform vẫn được phát hành, và nó KHÔNG có `vendor/`: đó là
  # bản dự phòng cho nền tảng ngoài danh sách, nơi người dùng tự trỏ
  # `VIETPII_LIBRARY`. RubyGems ưu tiên gem khớp platform, nên bản chung chỉ
  # tới tay ai không có bản dựng sẵn — và thông điệp trong `LibraryNotFound` đã
  # viết sẵn cho đúng tình huống ấy.
  if (gem_platform = ENV["VIETPII_GEM_PLATFORM"])
    spec.platform = Gem::Platform.new(gem_platform)
  end

  spec.files = Dir["lib/**/*.rb", "vendor/*", "README.md", "LICENSE-*", "NOTICE-THIRD-PARTY.txt"]
  spec.require_paths = ["lib"]

  spec.add_dependency "ffi", "~> 1.15"
end
