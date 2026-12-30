# Góp sức

## Chạy thử

Có `justfile` ở gốc kho gói sẵn mọi lệnh dưới đây, kèm vài lệnh mà gõ tay rất dễ
sai — `just py` chẳng hạn, vì pytest nạp `.so` đã chép sẵn nên quên dựng lại là
được một màn xanh giả. `just --list` xem hết; `brew install just` nếu chưa có.

```bash
just preflight   # lint + test + test-doc + deny
```

Hoặc gõ thẳng, nếu không muốn cài thêm công cụ:

```bash
cargo test --workspace --features vietpii/serde,vietpii/parallel
cargo clippy --workspace --all-targets --features vietpii/serde,vietpii/parallel
cargo fmt --all --check
```

`justfile` **chép lại** lệnh của CI chứ không phải nguồn của chúng — CI không gọi
nó. Mỗi recipe có một dòng `# CI:` chỉ đúng workflow và job nó soi theo, nên khi
hai bên lệch thì còn tìm ra được. Sửa lệnh ở một nơi thì nhớ sửa cả nơi kia.

Trước khi gửi PR, chạy thêm bộ đo chất lượng:

```bash
cargo run --release -p vietpii-eval -- -n 20000 --seed 42 --baseline eval/baseline.json
```

Và bộ viết tay, vì nó là con số đáng tin:

```bash
cargo run --release -p vietpii-eval -- --external eval/external
```

CI sẽ **chặn** PR nếu recall của bất kỳ thực thể nào tụt quá 0,01. Precision thì
được phép dao động — bỏ sót PII nguy hiểm hơn che nhầm.

### Nếu bạn sửa một recognizer, chạy thêm test tỷ lệ

```bash
cargo test --release -p vietpii --test scaling -- --ignored --nocapture
```

Bộ đo chất lượng đưa vào **nhiều mẫu nhỏ**, nên nó **không thấy** một chi phí bậc
hai theo từng tài liệu. Lỗi đó đã xảy ra thật: recognizer địa chỉ quét lại toàn
bộ token cho từng cụm, và một tài liệu 2 MB tụt xuống 0,35 MB/s trong khi mọi số
đo chất lượng vẫn y nguyên. Cột `×` trong test đó phải ở khoảng 1,0; tiến tới 2,0
là bậc hai.

### Nếu bạn sửa đường đi của mỗi token hay mỗi byte, chạy thêm bộ đo bộ nhớ

```bash
cargo test --release -p vietpii --test memory -- --ignored --nocapture
```

`docs/performance.md` công bố "đỉnh khoảng 40 lần kích thước đầu vào" và dựa vào
đó để khuyên người dùng cắt nhỏ tài liệu lớn. Một trường thêm vào `Word` hay một
`Vec` sống hết lần gọi là đủ để con số ấy trôi, và không test nào khác thấy.
Không có ngưỡng đỏ: đọc cột `đỉnh / vào` và so với bảng trong tài liệu.

## Dữ liệu

**Không bao giờ thêm dữ liệu cá nhân thật vào kho này**, kể cả dữ liệu đang công
khai trên mạng. Ngoại lệ duy nhất đã được chủ dự án cho phép là từ điển tên: âm tiết và số
lần gặp rút từ một danh sách tên công khai, không giữ họ tên đầy đủ của ai (xem đầu
`crates/vietpii/data/given_names.txt`). Dữ liệu test do `vietpii-gen` sinh ra hoặc viết tay
với thông tin bịa. Cần một ca mới thì thêm
mẫu câu vào `crates/vietpii-gen/src/templates.rs`, đừng dán một văn bản thật vào.

Số thẻ trong test chỉ dùng số thử nghiệm do chính tổ chức thẻ công bố.

## Sửa một recognizer

1. Mỗi recognizer **ghi nguồn pháp lý ngay trong code**. Sửa luật thì sửa cả
   trích dẫn.
2. Nếu đụng tới bảng tra cứu trong `crates/vietpii/data/`, cập nhật dòng tương ứng
   ở [`docs/verification.md`](docs/verification.md).
3. Thêm test hồi quy vào `crates/vietpii/tests/documents.rs` cho ca cụ thể bạn sửa.
4. Chạy lại bộ đo. Nếu một thực thể khác tụt điểm, nói rõ trong PR vì sao đó là
   đánh đổi đúng.

## Hai nguyên tắc

**Bỏ sót nguy hiểm hơn che nhầm.** Khi phải chọn giữa precision và recall, chọn
recall.

**Bảng tra cứu sai chỉ được làm giảm precision.** Đừng bao giờ *loại* một ứng
viên vì mã của nó không có trong bảng — chỉ *cộng* điểm khi tra thấy. Bảng ở đây
chưa đối chiếu hết văn bản gốc, và một mã tỉnh mới ban hành vẫn phải được báo.

## Fuzz

```bash
cargo +nightly fuzz run analyze -- -max_total_time=600
```

Ba target canh những bất biến về span mà unit test không phủ hết — xem
[`docs/fuzzing.md`](docs/fuzzing.md). Trên CI, fuzz chỉ chạy khi bấm tay. Khi fuzz tìm ra một ca,
thêm nó thành unit test **trước khi** sửa.

## Hiệu năng

Thay đổi nào đụng tới đường nóng thì chạy:

```bash
cargo bench -p vietpii --bench throughput
cargo test -p vietpii --release profile_stages -- --ignored --nocapture
```

Bài học từ lần tối ưu trước ([`docs/performance.md`](docs/performance.md)): bỏ
bớt lần cấp phát đem lại 10%, bỏ bớt một lượt quét toàn văn bản đem lại 50 lần.
Hãy đo trước khi sửa.
