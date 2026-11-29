# Vòng đời dự án làm việc

Mở manifest trước khi yêu cầu nội dung tài liệu. Xem dữ liệu đăng ký, dùng
đồ thị tài nguyên để truy vấn liên kết đến và đi, rồi dựng cây logic từ
metadata. Provider chuyên ngành có thể cung cấp đối tượng con theo yêu cầu.
Trạng thái chọn của trình chỉnh sửa và nhánh đang bung thuộc ứng dụng.

Thu thập tập đọc đã xác thực cho mỗi tài nguyên có byte được dùng để quyết
định lần ghi. Khi thêm hoặc gỡ liên kết phụ thuộc cứng cấp dự án, đưa các
đích cục bộ hiện có và các phụ thuộc cứng của chúng vào tập đọc. Gọi
`ProjectSession::prepare` với `Command` có kiểu và `ReadContext` tương ứng,
rồi gọi `execute_report` với lệnh đã chuẩn bị và `CodecRegistry` của bên
sở hữu. Với lô thao tác Format tường minh, gọi `apply_changes_report`
cùng ngữ cảnh của chính phiên đó. Mở lại hoặc thu thập lại sau khi có xung đột.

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
Dùng thư mục mới khi công bố kết quả nhập gói. `PreparedImport` giữ bản
chuẩn bị đã xác minh trước khi công bố đích. Theo dõi các trạng thái phục
hồi của Format Core khi giao dịch hoặc lần nhập chưa hoàn tất.

Undo thuộc các lệnh dự án hoặc lệnh chuyên ngành mô tả ý nghĩa của thao tác.
Tệp còn lại do bỏ đăng ký hoặc do công bố gián đoạn cần được rà soát quyền sở
hữu và tham chiếu hiện có trước khi dọn.

## Thu thập revision và snapshot tài liệu

`ReadContext` bao bọc token Format gốc và thuộc phiên đã thu thập nó.
Chuẩn bị lệnh, xác thực lại lượt đọc và áp dụng lô thao tác Format tường
minh trong chính phiên đó. Khi mở hoặc tạo bản Save As, ứng dụng có phiên
khác ngay cả khi manifest và byte giống nhau.

Dùng `ProjectSession::read_revisions` cho các quan sát chỉ cần digest,
chẳng hạn kiểm tra revision và tạo tham chiếu artifact. Phương thức này
thu thập revision chính xác của byte mà không giải mã tài liệu hay giữ
payload. Dùng `ProjectSession::read_set_with_buffer_limit` khi thao tác cần
byte tài liệu, chẳng hạn kiểm tra, nhân bản hoặc di chuyển tài liệu.
`max_buffered_bytes` là ngân sách tổng cho snapshot tài liệu trong các giới
hạn hiện có của dự án. Tài nguyên native được tính vào giới hạn tổng của
tập đọc và được băm mà không dùng ngân sách bộ đệm này.
`ProjectSession::read_set` dùng giới hạn tổng số byte của dự án làm ngân
sách bộ đệm. Khi quan sát hoặc di chuyển CAD theo luồng có giới hạn, dùng
ngữ cảnh chỉ gồm revision.

Dùng `ProjectSession::read_projection_context` để thu thập tài liệu kỹ
thuật được chọn, các phụ thuộc cứng và sơ đồ được cụm lắp ráp tham chiếu.
Ngữ cảnh mượn manifest của phiên và sở hữu tập đọc có giới hạn. API cung
cấp SHA-256 chính xác và byte tài liệu kỹ thuật. Tài sản liên quan được
băm theo luồng. Định dạng chưa hiểu vẫn dùng API đọc và vận chuyển hiện có.
Cùng một lần giải mã của Format Core kiểm tra envelope và thu thập dữ kiện
kỹ thuật. Chỉ mục đối chiếu digest tài liệu với tập đọc có giới hạn và
kiểm chứng tham chiếu theo manifest và revision đã chọn.

Để cập nhật thư viện cùng các tài liệu phụ thuộc, thu thập chúng trong một
tập đọc. Cập nhật digest phụ thuộc, chọn đường dẫn mới cho từng tài liệu
được sửa và cung cấp manifest mới trong cùng `ChangeSet`. Gọi
`apply_changes_report` với ngữ cảnh đó rồi cập nhật cây logic từ kết quả.

`DuplicateDocument` sao chép envelope JSON được hỗ trợ dưới ID đăng ký
mới. Validator đích của bên sở hữu có thể từ chối định danh bên trong.
Dùng `DuplicateDocumentWith` cùng phép biến đổi tường minh do bên sở hữu
cung cấp cho ID chuyên ngành và tham chiếu nội bộ. Bên sở hữu nhận đăng ký
cũ và mới. Manager giữ phần mở rộng được bảo vệ cùng biểu diễn đã chọn,
rồi Format xác thực byte kết quả. Có thể di chuyển tài liệu opaque nguyên byte.

## Vòng đời tài liệu CAD

Chọn Manifest 1.1 tường minh bằng `format::CAD_MANIFEST_FORMAT_VERSION` trên
manifest trước khi tạo dự án hoặc qua lô thay đổi Format tường minh. Đăng
ký `.circad` do bên sở hữu tạo bằng `Command::RegisterDocument` và
`DocumentEntry` loại `cad` có khai báo `DocumentEntry::declare_cad_container`.
Cung cấp codec phù hợp có quyền ghi của bên sở hữu khi đăng ký và dùng
`SaveDocument`. Phiên bản schema CAD trong mục đăng ký phải khớp header
container. Tham chiếu mô hình từ lắp ráp `.cir3d` bằng ID tài nguyên dự án.

Tài nguyên cũ giữ nguyên byte và khả năng opaque trong CAD Models. Để
chuyển container tương thích hiện có thành tài liệu, thu thập ngữ cảnh đọc
chỉ gồm revision và gọi `Command::PromoteCadAsset { entry }` với cùng ID và
đường dẫn. Giao dịch chọn Manifest 1.1 và giữ dữ liệu mở rộng trong sổ
đăng ký. Format Core xác minh nội dung bắt buộc trước khi đổi mục đăng ký.
Bên sở hữu vẫn chịu trách nhiệm xác thực chuyên ngành.

Gọi `ProjectSession::open_cad_document` rồi dùng bộ đọc CAD của Format để
tải trước metadata. `ProjectSession::inspect_document` xác minh nội dung
bắt buộc trước khi báo khả năng cấu trúc và codec.
`ProjectSession::validate_cad_document` gọi tường minh trình xác thực của
bên sở hữu. Trong cây logic, `ProjectTree::observe_cad_document` dùng ngữ
cảnh đọc chỉ gồm revision và gắn với phiên. Cây có thể báo kết quả quan
sát mà không cần giữ toàn bộ tài liệu CAD trong bộ đệm.

Dùng các lệnh vòng đời và đóng gói hiện có để đổi tên, di chuyển, bỏ đăng
ký và chuyển tài liệu CAD đã đăng ký. Di chuyển CAD dùng cơ sở chỉ gồm
revision và xác minh bản sao nguyên byte. Chỉnh sửa CAD, nhân bản định danh
chuyên ngành, cây feature và ngữ nghĩa khớp thuộc bên sở hữu CAD.

Khi migration schema CAD, Format Core được chọn quyết định quy tắc xác minh.
Dùng revision Format đã kiểm chứng khả năng xác minh nguồn, bước chuyển
đã đăng ký và đích trước khi công bố. Dùng các API báo cáo để chuyển
lỗi từ chối gốc và trạng thái phục hồi cho bên gọi.

## Công bố giao dịch và quan sát cây

`CommandOutcome` mang revision phiên và kết quả giao dịch Format, gồm
trạng thái công bố, độ bền, cờ yêu cầu phục hồi và lỗi hoàn tất nếu có.
Giao dịch đã công bố làm tăng revision vòng đời và thế hệ quan sát cây,
kể cả khi bước hoàn tất báo cảnh báo. Thao tác không đổi hoặc giao dịch
bị từ chối giữ nguyên các bộ đếm công bố này. Nếu kết quả đã công bố
yêu cầu phục hồi, gọi `inspect_recovery` trước lần ghi tiếp theo.

Khi Format từ chối giao dịch trước điểm commit, các API báo cáo trả về
`Error::Transaction` với `TransactionRejection` gốc, gồm nguyên nhân và
`RecoveryRequirement`. Với `Inspect` hoặc `Unknown`, kiểm tra trạng thái
phục hồi trước khi thử lại. Hai phương thức `execute` và `apply_changes`
hiện có trả nguyên nhân của Format dưới dạng `Error::Format` để giữ tính
tương thích.

Dùng trực tiếp `CommandOutcome` trả về với `ProjectTree::refresh_outcome`.
Cây giới hạn quan sát theo phiên, snapshot manifest, thế hệ thao tác, revision
tài nguyên đã lấy và ngữ cảnh codec. Mở lại, phục hồi hoặc bỏ lỡ kết quả
có thể cần dựng lại cây. Cập nhật quan sát khi tiến trình khác có thể đã
thay byte. Kiểm tra và đầu ra provider mô tả điều đã quan sát, không cấp
quyền chuyên ngành hoặc quyền thực thi. Dùng `domain_children_with_codec`
để yêu cầu đối tượng từ provider native.

## Công bố tệp

`ProjectSession::create_with_outcome` trả về `CreatedProject` gồm phiên
mới và `FilePublicationOutcome` của Format Core. Khi có cảnh báo, manifest
đã được đặt ở đích và phiên vẫn dùng được. `export_package_with_outcome`
và `export_package_with_progress_and_outcome` trả về cùng kiểu kết quả của
Format, gồm trạng thái độ bền và cảnh báo sau khi đặt tệp nếu có. Callback
tiến độ có thể hủy trước khi đặt tệp và phải tránh bắt đầu lần ghi hoặc xuất
khác trên cùng dự án.

Khi có cảnh báo, kiểm tra đích đã hiển thị trước khi thử lại.
`create_reported` và `export_package_reported` hiện có vẫn trả về kết quả
tương thích `FilePublication`.

## Bản sao dự án và snapshot lưu giữ

`save_as` công bố bản làm việc với định danh dự án gốc.
`duplicate_project` yêu cầu ID dự án mới. Phương thức giữ ID tài nguyên
và byte chính xác của tài liệu và tài sản trong dự án mới. Cả hai thao tác
dùng luồng công bố gói đã xác minh với đích mới. Sau khi di chuyển thư mục
làm việc, `reopen_relocated` kiểm tra revision manifest chính xác và mở
phiên mới tại đường dẫn được cung cấp. Nội dung kỹ thuật được tải khi cần.

`capture_snapshot` chuẩn bị gói Format Core Stored, băm gói trong vùng
staging rồi đặt gói vào đường dẫn `.cirpkg` mới. Giữ tệp và digest trong vùng lưu trữ
do bên gọi quản lý trong suốt thời gian cần khôi phục revision. Chọn chính
sách lưu giữ và xóa gói hết hạn qua vùng lưu trữ đó. Mỗi thành phần gói có
số byte và digest nội dung chính xác riêng. Digest của gói khác với
revision của phiên và revision của manifest. Thao tác ghi snapshot trả riêng
revision manifest nguồn chính xác. Thao tác khôi phục dựng manifest chuẩn hóa
của gói, nên định dạng trình bày không chuẩn của manifest làm việc có thể đổi.
Kết quả công bố báo độ bền của thư mục riêng với trạng thái đã đặt gói ở đích.

Mở lại gói đã lưu qua `ProjectSnapshot::open` với digest đã ghi. `restore`
băm dữ liệu trong lúc tạo bản sao riêng có giới hạn dung lượng, rồi dùng
luồng nhập đã xác minh để công bố vào thư mục làm việc mới.
`capture_snapshot_with_progress` và `restore_with_progress` hỗ trợ hủy
hợp tác trước khi công bố. Phiên mới giữ định danh
dự án lịch sử. Dùng `duplicate_project` khi cần một bản khôi phục mang
định danh dự án mới.

<!-- source: docs/en/guides/lifecycle.md -->
<!-- source-sha256: bd5c84b913c6ac4cbd56eff6e075e04dfdf250f3cf256f9c5d0ad9e933a1c2bf -->
