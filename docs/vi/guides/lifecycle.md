# Vòng đời dự án làm việc

Mở manifest trước khi yêu cầu nội dung tài liệu. Xem dữ liệu đăng ký, dùng
đồ thị tài nguyên để truy vấn liên kết đến và đi, rồi dựng cây logic từ
metadata. Provider chuyên ngành có thể cung cấp đối tượng con theo yêu cầu.
Trạng thái chọn của trình chỉnh sửa và nhánh đang bung thuộc ứng dụng.

Thu thập tập đọc đã xác thực cho mỗi tài nguyên có byte được dùng để quyết
định lần ghi. Gọi `ProjectSession::prepare` với `Command` có kiểu và tập đọc.
Thực thi lệnh đã chuẩn bị bằng `CodecRegistry` của bên sở hữu.
`CommandOutcome` trả về kết quả giao dịch Format và revision phiên.
Công bố thành công làm tăng revision phiên. Mở lại hoặc đọc lại sau
khi có xung đột. Kết quả đã công bố có thể kèm cảnh báo độ bền hoặc dọn dẹp,
vì vậy hãy kiểm tra trạng thái phục hồi trước khi thử lại.

| Thao tác | Ý nghĩa |
| --- | --- |
| Lưu | Dùng lệnh ghi metadata hoặc tài liệu có kiểu khi có thay đổi nội dung. Lệnh `Save` riêng xác thực revision đã lấy mà không ghi lại tệp. |
| Lưu thành bản mới | Tạo bản làm việc riêng tại đích mới với tên chuẩn `project.cirproj`. Giữ định danh dự án và tài nguyên. Bản làm việc mới có phiên riêng. |
| Đổi tên | Đổi metadata hiển thị trong khi giữ định danh và đường dẫn vật lý. |
| Di chuyển | Công bố nguyên byte ở đường dẫn mới với cùng ID tài nguyên. |
| Nhân bản | Đăng ký ID và đường dẫn mới cho envelope JSON tích hợp sẵn, giữ payload, phần mở rộng và liên kết. Bên sở hữu xác thực byte mới. Với biểu diễn được hỗ trợ khác, dùng nội dung đăng ký do bên sở hữu chuẩn bị. |
| Bỏ liên kết | Gỡ quan hệ đã chọn trong khi giữ cả hai tài nguyên. |
| Bỏ đăng ký | Gỡ một tài nguyên sau khi kiểm tra tham chiếu đến nó. Tệp cũ vẫn còn để bên gọi rà soát trước khi dọn. |
| Đóng | Kết thúc phiên cục bộ. Project Manager theo dõi lệnh đã áp dụng vào lưu trữ. Ứng dụng giữ bản nháp trình chỉnh sửa. |

Tạo và nhập cần metadata đăng ký hợp lệ. Tài liệu do tác giả tạo cần codec của
bên sở hữu. Có thể truyền theo luồng các tài nguyên native mà không cần diễn
giải. Kiểm tra khả năng của tài liệu lạ trước khi mở trình chỉnh sửa. Giữ
nguyên byte của tài liệu chưa hỗ trợ trong quy trình di chuyển hoặc trao đổi.
Dùng thư mục mới để công bố gói. `PreparedImport` giữ bản chuẩn bị đã xác minh trước khi công bố đích. Theo dõi các trạng thái phục hồi của Format Core khi giao dịch
hoặc lần nhập chưa hoàn tất.

Undo thuộc các lệnh dự án hoặc lệnh chuyên ngành mô tả ý nghĩa của thao tác.
Tệp còn lại do bỏ đăng ký hoặc do công bố gián đoạn cần được rà soát quyền sở
hữu và tham chiếu hiện có trước khi dọn.

<!-- source: docs/en/guides/lifecycle.md -->
<!-- source-sha256: 4ab15cfeace2828f669e6c6c56b514692fd823f8b883cb629b556560ef899fd9 -->
