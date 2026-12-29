# Lệnh chạy tay, cho máy của bạn.
#
# ĐỌC TRƯỚC KHI SỬA: file này **chép lại** lệnh của CI chứ không phải nguồn của
# chúng. CI không gọi justfile. Nghĩa là mỗi recipe ở đây có thể lệch khỏi
# workflow mà không ai biết, rồi `just test` xanh trong khi PR đỏ — nên mỗi
# recipe có một dòng `# CI:` chỉ đúng workflow và job nó soi theo. Sửa lệnh ở
# một nơi thì sửa cả nơi kia.
#
# `just` không có sẵn ở mọi máy: brew install just

java_home := `brew --prefix openjdk 2>/dev/null` / "libexec/openjdk.jdk/Contents/Home"

# Liệt kê mọi lệnh.
default:
    @just --list --unsorted

# ---------------------------------------------------------------- Rust, lõi

# Định dạng lại toàn bộ.
fmt:
    cargo fmt --all

# CI: ci.yml → job `fmt + clippy`
# fmt + clippy, đúng bộ cờ CI dùng.
# `RUSTFLAGS` phải khớp `env` của ci.yml. Thiếu nó thì recipe này CHẠY ĐÚNG LỆNH
# của CI mà vẫn xanh trong khi CI đỏ: clippy hạ `items_after_test_module` xuống
# warning, recipe thoát 0, còn CI có `-D warnings` nên thoát 1. Đã mất một lượt
# CI vì đúng chuyện này (92683a6).
#
# Dòng `ner` lặp lại job `build feature ner`: feature ấy không nằm trong lệnh
# trên, nên mã chỉ biên dịch khi bật `ner` không được gác ở đây.
lint:
    cargo fmt --all --check
    RUSTFLAGS="-D warnings" cargo clippy --workspace --all-targets --features vietpii/serde,vietpii/parallel
    RUSTFLAGS="-D warnings" cargo clippy -p vietpii --features ner --all-targets

# CI: ci.yml → job `test` (3 hệ điều hành)
# Test toàn workspace (CI dùng nextest, cùng tập test).
test:
    cargo test --workspace --features vietpii/serde,vietpii/parallel

# CI: ci.yml → job `test`
# Doc test — tách riêng vì nextest KHÔNG chạy doc test.
test-doc:
    cargo test --doc --workspace --features vietpii/serde,vietpii/parallel

# CI: ci.yml → job `cargo-deny`
# Giấy phép và advisory của phụ thuộc.
deny:
    cargo deny check

# ------------------------------------------------------------------ binding

# Dựng lại `.so` rồi chạy pytest.
#
# Hai bước, và BỎ BƯỚC ĐẦU LÀ XANH GIẢ: pytest nạp `.so` đã chép sẵn chứ không
# dựng lại theo nguồn. Đã mắc thật — sửa version rồi chạy pytest thấy 29 test
# xanh, vì nó đang chạy nhị phân cũ; CI đỏ ngay.
# CI: ci.yml → job `python wheel + pytest` (ở đó maturin dựng lại nên không dính)
# Dựng lại `.so` RỒI chạy pytest — bỏ bước đầu là xanh giả.
py:
    cargo build --release -p vietpii-py --features pyo3/extension-module
    cp target/release/lib_vietpii.dylib crates/vietpii-py/python/vietpii/_vietpii.abi3.so
    .venv/bin/python -m pytest crates/vietpii-py/tests -q

# CI: release.yml → job `gói npm`
# Cả ba chỗ (recipe này, CI, tay) gọi CHUNG build.sh. Trước đây recipe và CI
# mỗi bên tự gõ `wasm-pack build ...`, nên khi build.sh học thêm việc — sinh
# `node.mjs` và bản đồ `exports` cho Node — hai bên kia lặng lẽ dựng ra gói
# thiếu, và CI sẽ phát hành đúng cái gói thiếu đó.
# Dựng gói npm (web + entry point Node) bằng đúng script CI dùng.
wasm:
    rm -rf crates/vietpii-wasm/pkg
    bash crates/vietpii-wasm/build.sh
    python3 crates/vietpii-wasm/ci/check_package.py
    node crates/vietpii-wasm/ci/node_smoke.mjs

# CI: ci.yml → job `wasm-pack test`
# Test wasm trên Node.
wasm-test:
    wasm-pack test --node crates/vietpii-wasm

# CI: bindings.yml → job `java`
# Dựng và test binding Java (tự đặt JAVA_HOME của brew).
java:
    cd bindings/java && JAVA_HOME="{{java_home}}" PATH="{{java_home}}/bin:$PATH" ci/mvn_retry.sh package

# CI: bindings.yml → job `go`
# Dựng thư viện tĩnh rồi test binding Go (`-count=1`: go cache kết quả).
go:
    cd bindings/go && ./build.sh
    cd bindings/go && go test -count=1 ./...

# CI: ci.yml → job `python LLM wheel + pytest`
# Test chạy bằng một server HTTP giả trên loopback, không cần model nào.
# Dựng extension của gói LLM rồi chạy pytest.
llm-py:
    cargo build --release -p vietpii-llm-py --features pyo3/extension-module
    cp target/release/lib_vietpii_llm.dylib crates/vietpii-llm-py/python/vietpii_llm/_vietpii_llm.abi3.so
    cd crates/vietpii-llm-py && PYTHONPATH=python {{justfile_directory()}}/.venv/bin/python -m pytest tests -q

# CI: bindings.yml → job `ruby`
# Gem kiểm layout ABI ngay lúc nạp, nên thiếu dylib là hỏng ở `require` chứ
# không phải ở lời gọi đầu tiên.
# Dựng thư viện động rồi test binding Ruby.
ruby:
    cargo build --release -p vietpii-ffi
    cd bindings/ruby && VIETPII_LIBRARY="{{justfile_directory()}}/target/release/libvietpii_ffi.dylib" ruby test/test_vietpii.rb

# CI: bindings.yml → job `dotnet`
# Hàng rào ABI chạy trước lời gọi đầu tiên, nên thiếu dylib là hỏng ngay lúc
# nạp chứ không phải ở giữa chừng. CI test trên .NET 8; ở máy, `RollForward`
# trong csproj cho phép chạy trên runtime mới hơn.
# Dựng thư viện động rồi test binding .NET.
dotnet:
    cargo build --release -p vietpii-ffi
    cd bindings/dotnet && VIETPII_LIBRARY="{{justfile_directory()}}/target/release/libvietpii_ffi.dylib" dotnet test tests/Vietpii.Tests/Vietpii.Tests.csproj

# --------------------------------------------------------------------- chợ

# CI: KHÔNG có job nào, và đó là chủ ý. Bài này kiểm các gói đã phát hành trên
# crates.io/PyPI/npm, nên chạy nó ở mỗi PR sẽ đo bản RC cũ chứ không đo mã
# nguồn trong PR — một cổng luôn xanh, hoặc luôn đỏ ngay sau khi bump version.
# Chỗ của nó là SAU mỗi lần phát hành. Xem smoke/README.md.
# Kiểm gói đã phát hành bằng đúng lệnh cài trong README (`--with-cli`: thêm CLI).
smoke *args:
    ./smoke/run-all.sh {{args}}

# ---------------------------------------------------------------- an toàn

# Miri trên crate unsafe duy nhất.
#
# Ba thứ đều bắt buộc. `+nightly-...`: miri chỉ có trên nightly, mà
# `rust-toolchain.toml` ghim stable và rustup ưu tiên file đó.
# `-Zmiri-disable-isolation`: `validate::current_year` gọi `SystemTime::now()`,
# bị hộp cát của miri chặn. `--test abi`: dựng các bảng `LazyLock` tốn ~160s
# dưới thông dịch và trả một lần MỖI test binary — một binary thì trả một lần.
# CI: bindings.yml → job `miri`
# Tìm UB trong crate unsafe duy nhất. Vài phút.
miri:
    MIRIFLAGS=-Zmiri-disable-isolation cargo +nightly-2026-12-10 miri test -p vietpii-ffi --test abi

# CI: bindings.yml → job `header sinh ra khớp bản đã commit` (chỉ *kiểm*, không sinh)
# Sinh lại header C và đồng bộ bản Go. Chạy sau mỗi lần đổi API vietpii-ffi.
header:
    cbindgen --config crates/vietpii-ffi/cbindgen.toml --crate vietpii-ffi --output crates/vietpii-ffi/include/vietpii.h
    cp crates/vietpii-ffi/include/vietpii.h bindings/go/include/vietpii.h

# CI: fuzz.yml (chỉ chạy khi bấm tay)
# Fuzz một target. Ví dụ: just fuzz normalize 600
fuzz target="analyze" secs="60":
    cargo +nightly fuzz run {{target}} -- -max_total_time={{secs}}

# ------------------------------------------------------------- chất lượng

# CI: quality.yml → job `đo chất lượng`
# Dòng `set` trong thân là bắt buộc: thiếu pipefail thì `| tee` nuốt mã thoát.
# Cổng chất lượng: đỏ nếu recall tụt quá 0,010 so với baseline đã commit.
eval:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo run --release -p vietpii-eval -- \
      -n 20000 --seed 42 \
      --json eval/current.json --md eval/current.md \
      --baseline eval/baseline.json --baseline-out eval/baseline.json \
      --max-recall-drop 0.01 --show-mistakes 15 | tee eval/current.txt

# CI: bench.yml
# Đo thông lượng.
bench:
    cargo bench -p vietpii --bench throughput

# ------------------------------------------------------------------- gộp

# Chạy trước khi đẩy. Không bao gồm miri (vài phút) và bench.
preflight: lint test test-doc deny
    @echo "preflight xong — miri và eval chạy riêng nếu có đụng vào ffi hoặc nhận dạng"
