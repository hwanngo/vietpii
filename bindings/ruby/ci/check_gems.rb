# Kiểm từng gem vừa dựng mang đúng thứ nó phải mang.
#
# Dựng xong không có nghĩa là dựng đúng: một gem platform thiếu `vendor/` vẫn
# cài được, rồi chết lúc `require` ở máy người dùng. Bài này bắt chuyện đó ở CI.
require "rubygems/package"

dir = File.expand_path("..", __dir__)
gems = Dir[File.join(dir, "*.gem")].sort
abort("::error::không có .gem nào trong #{dir}") if gems.empty?

expected_platforms = %w[x86_64-linux aarch64-linux x86_64-darwin arm64-darwin x64-mingw-ucrt]
seen = []
errors = []

gems.each do |path|
  spec = Gem::Package.new(path).spec
  files = spec.files
  vendored = files.grep(%r{\Avendor/})
  plat = spec.platform.to_s

  if plat == "ruby"
    # Gem chung là bản dự phòng: nó PHẢI rỗng vendor, nếu không nó sẽ mang thư
    # viện của đúng một nền tảng rồi đứng ra nhận mọi nền tảng.
    errors << "gem chung mang #{vendored.inspect}, lẽ ra không có vendor/" unless vendored.empty?
  else
    seen << plat
    errors << "gem #{plat} không có vendor/" if vendored.empty?
    errors << "gem #{plat} có #{vendored.size} file trong vendor/, chờ đúng 1" if vendored.size > 1
  end

  errors << "gem #{plat} thiếu lib/vietpii.rb" unless files.include?("lib/vietpii.rb")
  unless spec.version.to_s.start_with?("0.")
    errors << "gem #{plat} có version lạ: #{spec.version}"
  end
  puts format("  %-16s %-14s vendor=%s", plat, spec.version, vendored.first || "—")
end

missing = expected_platforms - seen
errors << "thiếu gem cho: #{missing.join(', ')}" unless missing.empty?

errors.each { |e| puts "::error::#{e}" }
abort("\n#{errors.size} vấn đề") unless errors.empty?
puts "\n#{gems.size} gem hợp lệ: #{seen.size} platform + 1 bản chung"
