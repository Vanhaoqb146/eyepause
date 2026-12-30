# Yêu cầu sản phẩm

EyePause phục vụ người thường xuyên làm việc, học tập hoặc đọc trên máy tính. Hành vi mặc định theo quy tắc 20–20–20 trong brief. Người dùng có thể trì hoãn vào lúc bận, nhận lời nhắc mà vẫn giữ ứng dụng đang thao tác, và xem thói quen nghỉ mắt của mình trên thiết bị.

Đích phát hành đề xuất là Windows 10 22H2 và Windows 11 x64, cài theo người dùng, sử dụng với tài khoản chuẩn. Mục tiêu hiệu năng và ma trận hỗ trợ nằm trong [PERFORMANCE_BUDGET.md](PERFORMANCE_BUDGET.md) và [RELEASE_STRATEGY.md](RELEASE_STRATEGY.md).

## Nghiệm thu MVP

| ID | Yêu cầu | Cách chấp nhận |
| --- | --- | --- |
| F01 | Chu kỳ | Mặc định 20 phút làm việc và 20 giây nghỉ. Bắt đầu, tạm dừng, tiếp tục và nghỉ ngay đều có phản hồi. Lưu được chu kỳ tùy chỉnh, có hiệu lực từ chu kỳ kế tiếp. Hiển thị thời gian còn lại và thời điểm nghỉ dự kiến khi đang đếm. |
| F02 | Hoạt động Windows | Tính thời gian khi người dùng hoạt động, kể cả khoảng dung sai đọc tài liệu. Có ngưỡng idle có thể tắt. Idle, lock và sleep bảo toàn phần đếm theo đặc tả. Resume kiểm tra session trước khi nhắc tiếp. |
| F03 | Cửa sổ nhắc | Một cửa sổ nhỏ với hướng dẫn nhìn xa và vòng 20 giây, bắt đầu bằng thao tác rõ ràng. Có Bắt đầu nghỉ, Để sau 5 phút và Bỏ qua. Lời nhắc tự động giữ nguyên foreground, kể cả chế độ nghiêm ngặt. Âm báo tùy chọn, mặc định tắt. |
| F04 | Tray và single instance | Menu có thời gian còn lại hoặc trạng thái, Mở EyePause, Nghỉ mắt ngay, Tạm dừng/Tiếp tục, Tạm dừng 30 phút, Tạm dừng 60 phút, Cài đặt và Thoát. Đóng cửa sổ chính vẫn chạy. Mở thêm từ shortcut chỉ còn một phiên ghi dữ liệu và đưa cửa sổ hiện có ra trước. |
| F05 | Tập trung | Tạm dừng thủ công cho họp hoặc làm việc cần tập trung. Khi bật tùy chọn, tự hoãn hiển thị và âm thanh trong fullscreen nhận diện được. Bộ đếm và quyết định chờ tuân theo [máy trạng thái](STATE_MACHINE.md). |
| F06 | Thống kê cục bộ | Đọc được thời gian làm việc ghi nhận, lượt nhắc, hoàn thành, trì hoãn, bỏ qua và tỷ lệ theo ngày/tuần. Mẫu số và cách ghi nhận ở [ARCHITECTURE.md](ARCHITECTURE.md). Nhóm ngày trống hiển thị trạng thái phù hợp. |
| F07 | Cài đặt | Sửa chu kỳ làm việc/nghỉ, idle, chính sách nhắc/fullscreen, âm báo, chạy lúc đăng nhập Windows, theme Light/Dark/System và ngôn ngữ Việt/Anh. Xóa thống kê có xác nhận và vẫn giữ cài đặt. |
| F08 | Trải nghiệm desktop | Có onboarding, trang chính, cửa sổ nhắc, thống kê và cài đặt. Có logo, app icon, tray icon. Điều hướng bằng bàn phím, đọc được ở 100–200% DPI và ở hai ngôn ngữ. |
| F09 | Riêng tư và offline | Các luồng trên hoạt động khi mất mạng. App không mở kết nối ứng dụng ra Internet và không có tài khoản, telemetry, quyền camera/mic, ảnh màn hình, nội dung phím bấm, tọa độ chuột hay tên cửa sổ foreground trong dữ liệu. |
| F10 | Độ ổn định và đóng gói | Chạy với tài khoản chuẩn. Không có cửa sổ trùng, tiến trình mồ côi hoặc ghi đĩa liên tục. Kiểm tra cài mới, nâng cấp, gỡ, khởi động lại và chạy 24 giờ. Đạt các ngưỡng đã duyệt trước khi phát hành. |

## Mặc định và phạm vi

- Sau onboarding, bắt đầu chu kỳ đầu tiên. Từ các lần mở sau, bắt đầu chu kỳ mới. Chạy cùng Windows mặc định tắt và khởi động vào tray nếu người dùng đã bật.
- Đề xuất work 1–180 phút, rest 5–300 giây, idle 1–60 phút hoặc tắt, Smart Idle Reset mặc định bật (5 phút). Idle mặc định 5 phút, theme theo hệ thống, ngôn ngữ tiếng Việt / tiếng Anh.
- Tự hoãn nhắc khi fullscreen và tôn trọng Windows DND mặc định bật. Hỗ trợ thêm **danh sách ứng dụng loại trừ (`.exe`)** và **khung giờ hoạt động**.
- **Ba chế độ nhắc nghỉ (cập nhật v1.0):**
  1. **Nhẹ nhàng (Gentle Popup):** Thẻ nổi góc dưới phải, không cướp focus, có thể hoãn/bỏ qua.
  2. **Khóa màn hình nghỉ mắt (Overlay Lock):** Phủ tối dịu toàn bộ các màn hình kèm vòng thở, hỗ trợ Khóa mềm (giữ `Esc` / nút 2,5 giây) và Khóa cứng (`Ctrl+Alt+Shift+E` khẩn cấp).
  3. **Khóa máy Windows (`Win+L`):** Tự khóa Windows khi tới giờ nghỉ (hoặc riêng cho lượt nghỉ dài), luôn đi kèm cảnh báo trước tối thiểu 5 giây.
- **Nâng cấp v1.0 đã triển khai:** Preset nhanh (`20-20-20`, `Pomodoro 25/5`, `Deep Work 45/5`), nghỉ dài định kỳ, cảnh báo trước 5–30 giây, âm báo kết thúc nghỉ (3 âm sắc), phím tắt toàn cục (`Ctrl+Alt+B`, `Ctrl+Alt+P`), chuỗi ngày (Streak) và chế độ cửa sổ gọn (Compact Card).
