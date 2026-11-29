# Kiểm chứng

Chạy từ thư mục gốc repository với revision Git được ghim và lockfile
đang được theo dõi. Project Manager 0.1.0 chọn Format Core `=0.2.0` tại
`fc3c22251601afb53a562e3da0055e389ca89676` và tắt các feature mặc định của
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

## Kiểm chứng ứng viên Format cục bộ

Giữ revision Git đã công bố và lockfile đang theo dõi trong lúc thay đổi
Format chờ công bố. Để kiểm chứng hai Core, dùng bản sao tạm của kho mã
này và chỉ thay nguồn dependency Format bằng đúng checkout cục bộ.
Trong lockfile tạm, giữ các phiên bản gói và bỏ dòng nguồn Git của Format.
Xác minh Cargo metadata trỏ tới manifest cục bộ rồi chạy native, portable,
MSRV, kiểm tra WASM và consumer đại diện với cấu hình đó. Để đường dẫn cục
bộ ngoài cấu hình qua Git. Ghi hash nguồn, revision và định danh dependency
đã kiểm tra vào báo cáo kiểm chứng.

Khi chọn ứng viên Format kỹ thuật cục bộ, chạy riêng bài kiểm thử snapshot
liên định dạng. Khóa codec dùng trong bài kiểm thử chưa có ở Git pin
lịch sử.

```sh
cargo test --locked --test snapshot candidate_format_schematic_round_trips_through_manager_snapshot -- --ignored
```

Sau khi đúng mã Format được phê duyệt và có trên Git, cập nhật revision
được ghim và làm mới lockfile Manager bằng `cargo update -p cirnet-format-project`.
Rà soát diff của lockfile rồi lặp lại kiểm tra hai Core với revision Git đó.

<!-- source: docs/en/verification.md -->
<!-- source-sha256: 4e47d3d377e82634d033d371ee9cc29530bf6ddedae105677b102f8af87240f6 -->
