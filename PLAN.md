# ADB Desktop — Kế hoạch phát triển và tiến độ

Cập nhật ngày 16/12/2026 theo lịch sử Git đến `427615d`. Các tính năng ở mục 3 đã có trong mã nguồn. Mục 5 ghi các việc cần hoàn thiện hoặc kiểm chứng trước khi phát hành.

## 1. Mục tiêu

Xây dựng ứng dụng desktop để quản lý thiết bị Android, truyền tệp và gỡ lỗi qua ADB. Người dùng có thể thực hiện các thao tác thường ngày bằng giao diện và mở shell khi cần chạy lệnh riêng.

### Các mốc triển khai

| Commit | Thay đổi chính |
| --- | --- |
| `e379e6b` | Tạo workspace Rust, giao diện GPUI, các chức năng ADB, cấu hình RustRover và script tạo ứng dụng macOS để chạy thử. |
| `720610a` | Chuyển sang chọn thư mục platform-tools bất đồng bộ. Thêm chọn nhiều dòng và các thao tác sao chép trong Logcat. |
| `427615d` | Mở rộng cài đặt sang AAB, APKS và XAPK. Thêm cấu hình ký, tiến độ từng tệp, hộp thoại lỗi và nhật ký cài đặt. |

## 2. Phạm vi phiên bản đầu tiên

| Hạng mục | Lựa chọn |
| --- | --- |
| Nền tảng | macOS, Windows và Linux ngay từ bản đầu |
| Công nghệ | Rust thuần, giao diện GPUI |
| ADB | Hiện chọn thư mục `platform-tools` trong Settings. Mục tiêu phát hành vẫn là ưu tiên ADB đi kèm và cho phép chọn thủ công |
| Kết nối | USB và Wireless debugging qua Wi-Fi |
| Quản lý tệp | Trình duyệt thư mục Android, kéo thả, push và pull |
| Ứng dụng cài sẵn | Hỗ trợ gỡ cho người dùng hiện tại và gỡ toàn thiết bị khi hệ thống cho phép |

## 3. Chức năng đã triển khai

### Thiết bị và kết nối

- Liệt kê thiết bị bằng `adb devices -l`. Hiển thị model, serial và trạng thái kết nối.
- Cho phép chọn thiết bị đích, kiểm tra bằng `adb get-state`.
- Tách hai bước Wi-Fi để người dùng nhập đúng cổng.
  1. Ghép đôi bằng IP, cổng ghép đôi và mã trên điện thoại với `adb pair`.
  2. Kết nối bằng IP và cổng kết nối với `adb connect`. Cho phép ngắt bằng `adb disconnect`.
- Lưu tối đa 8 địa chỉ kết nối gần nhất. Xóa mã ghép đôi khỏi ô nhập khi gửi và không lưu mã vào lịch sử.

### Quản lý ứng dụng

- Đọc danh sách bằng `adb shell pm list packages`, tìm theo tên package và lọc ứng dụng hệ thống hoặc bên thứ ba.
- Chọn nhiều ứng dụng để thao tác. Xem chi tiết, trích xuất APK, buộc dừng, xóa dữ liệu, bật, tắt hoặc khôi phục package còn trên thiết bị.
- Hiển thị rõ thiết bị, package và phạm vi gỡ trước khi xác nhận.
- Gỡ cho người dùng hiện tại bằng `pm uninstall --user <id>` với ID lấy từ thiết bị. Gỡ toàn thiết bị bằng `adb uninstall` khi được phép.
- Làm mới danh sách sau thao tác. Nếu Android từ chối, hiển thị nguyên nhân và giữ nguyên phạm vi đã chọn.

### Cài đặt và ký ứng dụng

Chọn tệp bằng hộp thoại bất đồng bộ. Ứng dụng mặc định cho phép cài đè, hiển thị tùy chọn theo định dạng và báo tiến độ, kết quả từng tệp. Có thể mở nhật ký cài đặt từ thanh bên hoặc thanh trạng thái.

| Định dạng | Cách xử lý |
| --- | --- |
| APK | Cài trực tiếp bằng ADB. |
| AAB | Dùng bundletool tạo bộ APK cho thiết bị đang chọn rồi cài đặt. Có tùy chọn kiểm thử cục bộ. |
| APKS | Cài bộ APK đã tạo sẵn bằng `bundletool install-apks`. |
| XAPK | Đọc `manifest.json`, kiểm tra và giải nén các APK, xử lý tệp OBB nếu có. |

Với AAB và APKS, chọn `bundletool-all.jar` trong Settings và cấu hình thư mục JDK nếu Java chưa có trong PATH. Khi tạo APK từ AAB, có thể dùng chữ ký debug hoặc chọn keystore và alias. Ứng dụng kiểm tra thông tin ký, chỉ giữ mật khẩu trong phiên và dọn tệp mật khẩu tạm.

### Trình duyệt tệp

- Duyệt thư mục Android, hiển thị đường dẫn hiện tại và cho phép quay lại thư mục cha.
- Kéo thả tệp hoặc thư mục từ máy tính vào thư mục đang mở để chạy `adb push`.
- Chọn tệp hoặc thư mục trên Android và nơi lưu trên máy tính để chạy `adb pull`.
- Hiển thị tiến độ, hỗ trợ hủy, báo lỗi khi thiếu quyền và xử lý trùng tên bằng cách bỏ qua, ghi đè có xác nhận hoặc đổi tên bản sao.

### Logcat

- Một nút Start log / Stop log điều khiển luồng log của thiết bị đang chọn.
- Bảng log cho phép kéo chỉnh độ rộng cột, tự xuống dòng và tô màu nội dung theo mức log.
- Tìm theo nội dung hoặc biểu thức chính quy. Danh sách Package và Tag lấy từ log đã nhận, hỗ trợ tìm kiếm và lọc chéo giữa một package và nhiều tag.
- Chọn nhiều dòng, sao chép toàn dòng hoặc chỉ nội dung. Thao tác chọn giữ nguyên trạng thái tự cuộn.
- Cuộn lên để tạm dừng tự cuộn. Nút Jump to latest đếm dòng mới khớp bộ lọc. Cuộn xuống cuối hoặc nhấn nút để tiếp tục và đặt lại bộ đếm.
- Giới hạn bộ đệm, xuất log và tách riêng thao tác xóa bảng trên máy tính với xóa log trên thiết bị.

### Shell và điều khiển thiết bị

- Mở nhiều tab `adb shell` tương tác, sao chép đầu ra, chỉnh cỡ chữ và đóng từng tab.
- Chụp màn hình bằng `screencap` và lưu ảnh PNG trên máy tính.
- Bắt đầu và dừng `screenrecord`, tải video MP4 về máy tính và chỉ dọn tệp tạm sau khi tải thành công.
- Xác nhận thiết bị và chế độ trước khi khởi động lại bằng `adb reboot`, `adb reboot recovery` hoặc `adb reboot bootloader`.

## 4. Kiến trúc hiện tại

- **crates/adb_core** quản lý đường dẫn ADB, dựng lệnh, đọc kết quả và chuẩn hóa lỗi. Các lệnh dành cho một thiết bị phải gắn với serial đã chọn.
- **crates/app** quản lý giao diện GPUI, trạng thái thiết bị, bộ lọc, tác vụ nền và cài đặt.
- [packaging/macos-dev.sh](packaging/macos-dev.sh) tạo `target/debug/ADB Desktop.app` để chạy thử trên macOS. Kho mã chưa có quy trình đóng gói phát hành cho cả ba hệ điều hành.
- Chạy tác vụ ADB ngoài luồng giao diện. Khi đổi thiết bị, ngừng hiển thị kết quả của phiên cũ và giữ đúng thiết bị đích cho các tác vụ đang chạy.

## 5. Việc còn lại và tiêu chí nghiệm thu

### Hoàn thiện bản phân phối

- [ ] Kiểm tra quyền phân phối Android Platform Tools và tài liệu đi kèm. Nếu được phép, tích hợp ADB theo nền tảng, ưu tiên bản đi kèm khi chưa cấu hình đường dẫn riêng.
- [ ] Tạo gói phát hành cho macOS, Windows và Linux. Trên máy sạch, mở từng gói, kiểm tra phiên bản ADB và chuyển sang thư mục thủ công. Thử cả thư mục thiếu ADB hoặc thiếu quyền thực thi.

### Kiểm chứng trên thiết bị thử nghiệm

| Nhóm | Điều kiện đạt |
| --- | --- |
| Kết nối | Nhận USB, xử lý offline và unauthorized, thử mã ghép đôi sai rồi kết nối lại đúng cổng. Khi đổi giữa hai máy, lệnh và kết quả thuộc đúng serial. |
| Ứng dụng | Cài mới và cài đè cả bốn định dạng. Thử sai mật khẩu và hủy giữa chừng. Đối chiếu kết quả từng tệp với nhật ký, kiểm tra dọn tệp tạm và bảo mật mật khẩu. |
| Gỡ ứng dụng | Xác nhận đúng thiết bị, package và phạm vi. Thử gỡ cho người dùng hiện tại, khôi phục và gỡ toàn thiết bị. Kiểm tra trường hợp Android từ chối. |
| Tệp | Truyền thư mục hai chiều với tên Unicode và khoảng trắng, đối chiếu nội dung. Thử cả ba cách xử lý trùng tên, hủy và mất kết nối. |
| Logcat và shell | Chạy đồng thời nhiều tab và luồng log lớn. Kiểm tra tên package dài, lọc chéo, sao chép nhiều dòng, bộ đếm khi cuộn lên và đóng phiên khi rút cáp. |
| Điều khiển | Mở được PNG và MP4 đã tải, kiểm tra tệp tạm khi tải thất bại và xác nhận đúng chế độ trước khi khởi động lại. |

## 6. Kiểm thử trong quá trình phát triển

- Chạy `cargo run -p adb-desktop` hoặc cấu hình **ADB Desktop** trong RustRover.
- Chạy `cargo fmt --all --check` và `cargo test --workspace` trước khi đóng gói.
- Chạy riêng `cargo test --workspace reads_real_keystores_and_rejects_wrong_password -- --ignored` trên máy có JDK và `keytool` để kiểm tra keystore JKS và PKCS12.

**Kết quả tại `427615d` trên macOS** — Kiểm tra định dạng đạt. Bộ kiểm thử mặc định có 41 bài đạt và 1 bài bỏ qua. Bài kiểm tra keystore chạy riêng cũng đạt. Chưa có kết quả nghiệm thu đầy đủ trên thiết bị cho cả ba hệ điều hành.
