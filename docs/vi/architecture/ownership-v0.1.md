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
gồm định danh thể hiện, phép biến đổi, phân cấp, ràng buộc và revision mô
hình cụ thể khi cần. Tài liệu `.circad` đã đăng ký lưu thiết kế CAD có thẩm
quyền, gồm tham số, hình học và khớp nội bộ CAD. Bên sở hữu chuyên ngành
cung cấp khả năng ghi và xác thực ngữ nghĩa. Project Manager xếp cả tài
liệu CAD đã đăng ký và tài nguyên `.circad` cũ dạng opaque vào CAD Models.
Format Core quản lý định danh đăng ký và xác minh ở cấp byte.

Xem [bảng định tuyến quyền sở hữu của CIRNET Rules](https://github.com/cirnetlab/cirnet-rules/blob/master/vi/references/architecture-routing.md),
[kiến trúc container CAD](https://github.com/cirnetlab/cirnet-format-project/blob/master/docs/vi/architecture/cad-container-v1.0.md)
và [vòng đời tài liệu CAD](../guides/lifecycle.md#vòng-đời-tài-liệu-cad).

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

Snapshot dự án lưu giữ dùng gói Format đã xác minh và digest riêng của gói
theo chính sách lưu giữ do bên gọi kiểm soát. Khôi phục snapshot mở phiên
mới với nội dung dự án lịch sử. Xem
[vòng đời snapshot lưu giữ](../guides/lifecycle.md#bản-sao-dự-án-và-snapshot-lưu-giữ).

<!-- source: docs/en/architecture/ownership-v0.1.md -->
<!-- source-sha256: fb46cc4c02f3c3dc4bc2c23a9dfa314baeee2f5aba319711f3227ae0ca825e1b -->
