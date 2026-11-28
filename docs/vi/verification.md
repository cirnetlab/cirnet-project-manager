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

## Kiểm chứng ứng viên Format cục bộ

Giữ revision Git đã công bố và lockfile đang theo dõi trong lúc thay đổi
Format chờ công bố. Để kiểm chứng hai Core, dùng bản sao tạm của kho mã
này và chỉ thay nguồn dependency Format bằng đúng checkout cục bộ.
Trong lockfile tạm, giữ các phiên bản gói và bỏ dòng nguồn Git của Format.
Xác minh Cargo metadata trỏ tới manifest cục bộ rồi chạy native, portable,
MSRV, kiểm tra WASM và consumer đại diện với cấu hình đó. Để đường dẫn cục
bộ ngoài cấu hình qua Git. Ghi hash nguồn, revision và định danh dependency
đã kiểm tra vào báo cáo kiểm chứng.

Sau khi đúng mã Format được phê duyệt và có trên Git, cập nhật revision
được ghim và tạo lại lockfile Manager. Lặp lại kiểm tra hai Core với
revision đã công bố.

<!-- source: docs/en/verification.md -->
<!-- source-sha256: 4ec85a17eb288fc4da802be663481b0162adb5329bcc756a7cb084281726218e -->
