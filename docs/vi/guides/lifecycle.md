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

## Ngữ cảnh phiên và nhân bản

`ReadContext` bao bọc token Format gốc và thuộc phiên đã thu thập nó.
Chuẩn bị lệnh, xác thực lại lượt đọc và áp dụng lô thao tác Format tường
minh trong chính phiên đó. Khi mở hoặc tạo bản Save As, ứng dụng có phiên
khác ngay cả khi manifest và byte giống nhau.

`DuplicateDocument` sao chép envelope JSON được hỗ trợ dưới ID đăng ký
mới. Validator đích của bên sở hữu có thể từ chối định danh bên trong.
Dùng `DuplicateDocumentWith` cùng phép biến đổi tường minh do bên sở hữu
cung cấp cho ID chuyên ngành và tham chiếu nội bộ. Bên sở hữu nhận đăng ký
cũ và mới. Manager giữ phần mở rộng được bảo vệ cùng biểu diễn đã chọn,
rồi Format xác thực byte kết quả. Có thể di chuyển tài liệu opaque nguyên byte.

Dùng trực tiếp `CommandOutcome` trả về với `ProjectTree::refresh_outcome`.
Cây giới hạn quan sát theo phiên, snapshot manifest, thế hệ thao tác, revision
tài nguyên đã lấy và ngữ cảnh codec. Mở lại, phục hồi hoặc bỏ lỡ kết quả
có thể cần dựng lại cây. Cập nhật quan sát khi tiến trình khác có thể đã
thay byte. Kiểm tra và đầu ra provider mô tả điều đã quan sát, không cấp
quyền chuyên ngành hoặc quyền thực thi. Dùng `domain_children_with_codec`
để yêu cầu đối tượng từ provider native.

Khi tạo và xuất, API có báo cáo phân biệt công bố thông thường với cảnh báo
độ bền sau khi đặt tệp. Kiểm tra hoặc mở lại đích đã hiển thị sau cảnh báo.
Giao dịch bị từ chối có thể để lại vùng chuẩn bị. Gọi `inspect_recovery`
trước khi lặp lại thao tác thất bại khi cần. Manager giữ đường báo lỗi
này để tương thích revision Format đã công bố. Format Core cũng cung
cấp báo cáo từ chối giao dịch có kiểu riêng.

<!-- source: docs/en/guides/lifecycle.md -->
<!-- source-sha256: 2259727a0ed39a8ab69d6987d194e5257fd52944382ba99951b1d62cd023b5f5 -->
