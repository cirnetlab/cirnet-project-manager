# Hợp đồng quyền sở hữu dự án 0.1

Hợp đồng này mô tả bản nền tảng phát triển. Ứng dụng dùng
`cirnet-project-manager`, thư viện này phụ thuộc vào API Rust công khai của
`cirnet-format-project`. Bên sở hữu chuyên ngành cung cấp codec và provider
cây đối tượng. Chiều phụ thuộc hướng về Format Core.

| Bên sở hữu | Trách nhiệm |
| --- | --- |
| `cirnet-project-manager` | Khung nhìn EngineeringProject, vòng đời dự án và tài liệu, lệnh dự án, phân cấp logic, tham chiếu revision vòng đời và artifact |
| `cirnet-format-project` | Định dạng trao đổi, manifest và sổ đăng ký, đồ thị tài nguyên, biểu diễn tài liệu, codec, chuyển đổi, giao dịch tệp, tính toàn vẹn, phục hồi và đóng gói |
| `cirnet-contracts` | Schema, DTO dùng chung có phiên bản và hợp đồng xuyên ranh giới |
| `cirnet-interface` | Hiển thị Project Explorer, trạng thái chọn, tương tác trình chỉnh sửa và trạng thái workspace |
| `cirnet-remote` | Lưu trữ và thẩm quyền máy chủ hiện hành, cấp quyền Lab, lease và điều phối |
| `cirnet-cad` | Mô hình miền CAD trong tương lai, hình học, thao tác tham số, codec CAD và adapter SolidCraft |
| Engine chuyên ngành | Mô hình và thao tác kỹ thuật có thẩm quyền, cùng khung nhìn cây đối tượng của từng miền |

Khung nhìn EngineeringProject mượn manifest đã xác thực của Format. Manifest
và sổ đăng ký tài nguyên vẫn là nguồn có thẩm quyền của dữ liệu trao đổi. Cấu
hình, kết quả và thư viện xuất hiện theo nội dung và quan hệ đã đăng ký. Bên
tiêu thụ cung cấp đầu vào phân nhóm và sắp xếp logic cho cây mà không cần mở
rộng manifest 1.0. Trạng thái chọn, bung nhóm, trình chỉnh sửa đang mở, vùng
nhìn và tệp cache thuộc ứng dụng hoặc bên sở hữu chuyên ngành. Đối tượng kỹ
thuật trong tài liệu có thể mang ID của provider mà không trở thành tài
nguyên dự án.

Revision nội dung cục bộ là token SHA-256 của Format, dùng tại ranh giới lưu
trữ. Revision vòng đời mô tả sự kiện ngữ nghĩa của Project Manager. Revision
máy chủ do dịch vụ có thẩm quyền hiện hành cấp. Trong bản nền tảng này, tham
chiếu vòng đời là giá trị bất biến trong phạm vi phiên cục bộ. Tham chiếu
artifact kết nối revision dự án và định danh tài nguyên đã đăng ký với token
nội dung quan sát được khi có. Độ bền dữ liệu và quyền công bố vẫn tuân theo
bên sở hữu lưu trữ và dịch vụ tương ứng.

Tài liệu `.cir3d` sở hữu việc bố trí và lắp ráp các mô hình được tham chiếu,
gồm định danh instance, phép biến đổi, phân cấp, ràng buộc và revision mô
hình cụ thể khi cần. Miền `.circad` tương lai sở hữu hình học và tham số có
thể chỉnh sửa. Trong bản nền tảng, tệp `.circad` có thể được chuyển dưới
dạng tài nguyên native giữ nguyên byte và được đánh dấu chưa hỗ trợ khả
năng CAD.

Xem [bảng định tuyến quyền sở hữu của CIRNET Rules](https://github.com/cirnetlab/cirnet-rules/blob/master/vi/references/architecture-routing.md)
và [đề xuất kiến trúc container CAD](https://github.com/cirnetlab/cirnet-format-project/blob/master/docs/vi/architecture/cad-container-proposal-v0.1.md).

## Công bố vòng đời và quan sát hiện thời

Lịch sử phiên ghi tối đa 256 điểm công bố cục bộ. Mỗi bản ghi giữ tối đa
32 revision tài nguyên kết quả và cờ báo rút gọn. Kết quả giao dịch chứa
toàn bộ danh sách tài nguyên đã thay đổi. Thao tác không làm thay đổi dữ
liệu thì không tăng lịch sử.

Tham chiếu artifact ghi byte tài nguyên quan sát hiện thời và digest
manifest đã xác thực tại một điểm của phiên. Tiến trình ghi khác có thể
sửa byte tài liệu trong khi digest manifest và lịch sử công bố của phiên
quan sát giữ nguyên. Quan sát không cấp quyền truy cập và không bảo đảm
lưu giữ byte lịch sử.

<!-- source: docs/en/architecture/ownership-v0.1.md -->
<!-- source-sha256: ddaa34d804b3b24dbca80fdaa8a7363780745c4db4186436ff6ad14d6f5b6b0a -->
