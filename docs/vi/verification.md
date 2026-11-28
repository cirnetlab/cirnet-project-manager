# Kiểm chứng

Chạy từ thư mục gốc repository với revision Git được ghim và lockfile trong
quản lý mã nguồn.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo build --locked --release --all-features
cargo build --locked --release --no-default-features
cargo doc --locked --all-features --no-deps
cargo tree --locked -e normal
```

Format Core 0.2.0 được ghim tại `ce25902acb6b68f046e3c23248648cce3e26a076`.
So sánh nguồn đã giải quyết trong Cargo.lock và đồ thị phụ thuộc với revision
này. Tích hợp ứng dụng, thẩm quyền máy chủ và hành vi CAD khi chạy cần bằng
chứng riêng.

Rà soát định danh working tree, toolchain và nền tảng của mỗi kết quả. Dùng
trình kiểm tra tài liệu sản phẩm của CIRNET Rules cho các trang EN/VI, liên
kết đã đổi và changelog dùng chung. Gắn nhãn `PASS`, `FAIL`, `NOT_RUN` hoặc
`BLOCKED` cho mỗi phép kiểm tra đã quan sát.

[Báo cáo kiểm chứng nền tảng 0.1.0](../history/v0.1.0-foundation-qualification.md)
ghi kết quả Windows và portable ban đầu, phân bố benchmark và digest artifact.

<!-- source: docs/en/verification.md -->
<!-- source-sha256: 6219bae1d68cb13c841e4396d3f760182f85b88b4ea63e66d2a425b1c41daa9f -->
