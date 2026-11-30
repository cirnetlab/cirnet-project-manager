# Kiểm chứng

Chạy từ thư mục gốc repository với revision Git được ghim và lockfile
đang được theo dõi. Project Manager 0.1.0 chọn Format Core `=0.2.0` tại
`9da9a3fdf37ba757b34146d81cc7c1666ec8bf87` và tắt các feature mặc định của
dependency. Feature `native` mặc định của Manager bật feature `native`
của Format Core. `--no-default-features` chọn cấu hình portable của Manager.

```sh
cargo metadata --locked --format-version 1 --all-features
cargo metadata --locked --format-version 1 --no-default-features
cargo tree --locked --all-features -e features --invert cirnet-format-project
cargo tree --locked --no-default-features -e features --invert cirnet-format-project
```

Đối chiếu nguồn của gói Format trong Cargo metadata với `Cargo.lock`.
URL Git phải là `https://github.com/cirnetlab/cirnet-format-project.git`,
và cả tham số `rev` lẫn phần commit đã giải quyết sau dấu thăng đều phải
khớp revision được ghim. Kiểm tra mỗi đồ thị chỉ giải quyết một Format
Core, không dùng đường dẫn ghi đè và chỉ bật `native` ở cấu hình native.
Quan hệ phụ thuộc đi từ Project Manager đến Format Core.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo build --locked --release --all-features
cargo build --locked --release --no-default-features
cargo doc --locked --all-features --no-deps
cargo +1.89.0 test --locked --all-features
cargo +1.89.0 check --locked --no-default-features --target wasm32-unknown-unknown
cargo run --locked --all-features --example qualified_consumer -- NEW_OUTPUT_DIRECTORY
```

Cấp một thư mục đầu ra mới cho consumer đại diện. Phép kiểm tra WASM
portable biên dịch thư viện cho đích đó. Tích hợp ứng dụng, thẩm quyền máy
chủ và hành vi CAD khi chạy cần bằng chứng riêng.

Dùng [quy trình CI hiện có](../../.github/workflows/verify.yml) để kiểm chứng
trên Windows, Linux và macOS. Ghi định danh working tree, dependency đã
giải quyết chính xác, toolchain và nền tảng của mỗi kết quả. Ghi kết quả
cục bộ riêng với các lượt chạy CI trên nguồn tương ứng. Dùng trình kiểm tra
tài liệu sản phẩm của CIRNET Rules cho các trang EN/VI, liên kết đã đổi
và changelog dùng chung. Gắn nhãn `PASS`, `FAIL`, `NOT_RUN` hoặc `BLOCKED`
cho mỗi phép kiểm tra.

[Báo cáo kiểm chứng nền tảng 0.1.0](../history/v0.1.0-foundation-qualification.md)
ghi kết quả Windows và portable ban đầu, phân bố benchmark và digest artifact.
[Báo cáo kiểm chứng trước CAD](../history/v0.1.0-precad-qualification.md)
ghi nhận ứng viên hai Core cục bộ trước đó. Với mỗi cặp được ghim qua Git
sau này, ghi định danh và kết quả quan sát vào một hồ sơ kiểm chứng riêng.

[Báo cáo kiểm chứng tích hợp cuối](../history/v0.1.0-final-integration-qualification.md)
ghi các phép kiểm tra cục bộ với Git pin Format đã sửa. Báo cáo ghi riêng
trạng thái CI và nghiệm thu của người phụ trách.

[Báo cáo kiểm chứng nền tảng kỹ thuật](../history/v0.1.0-engineering-foundation-qualification.md)
ghi ứng viên Format có kiểu, kiểm tra snapshot của Manager và benchmark so
sánh cho cặp mã cục bộ.

[Báo cáo kiểm chứng nền tảng hợp nhất](../history/v0.1.0-unified-foundation-qualification.md)
ghi các phép kiểm tra ứng viên Manager và Contracts với revision Format trước đó.

## Kiểm chứng checkout Format cục bộ

Nếu cache Cargo thiếu revision Git đã chọn, dùng checkout sạch đúng commit
trong bản sao tạm của Manager. Chỉ thay nguồn dependency Format trong
manifest tạm và bỏ dòng nguồn Git tương ứng trong lockfile tạm. Xác minh
Cargo metadata và đồ thị feature trước khi chạy cùng các bài kiểm tra.
Báo cáo riêng kết quả phân giải revision Git chính xác.

Bộ kiểm thử native thông thường gồm bài hồi quy snapshot sơ đồ và dự án
tác giả dùng đủ năm định dạng. Bài thứ hai kiểm tra xung đột phụ thuộc,
ghi phối hợp, cập nhật cây, xác minh gói và khôi phục.

<!-- source: docs/en/verification.md -->
<!-- source-sha256: e7bb3c395860732c0113dfd97af8176f7149f1a9973a27f22d50c2e8c7ebcdc8 -->
