# Các quyết định

| ID | Đề xuất cần duyệt | Điều kiện xác nhận |
| --- | --- | --- |
| D-01 | Đã chốt **Rust + Tauri 2 + React + TypeScript + Tailwind CSS** cho Dashboard (hủy WebView2 khi đóng), kết hợp **Native Win32 + Custom SDF-DIB Anti-Aliased Renderer** cho Tray, Pre-Break Pill, Gentle Card và Multi-Monitor Break Overlay Lock. | Giữ RAM nền ~2–4 MB, hiển thị nhắc & khóa màn hình tức thì (< 20 ms), đồ họa đồng bộ Light/Dark. [Báo cáo nguyên mẫu](PROTOTYPE_BENCHMARK.md) |
| D-02 | Nâng cấp giao diện lên **Khoảng thở v2** (lấy cảm hứng từ FocusFlow: vòng đếm trung tâm, nút pill, preset trên header, Light/Dark 1 chạm, chế độ cửa sổ gọn) và nhận diện vòng mở. | Đã duyệt triển khai v1.0. |
| D-03 | Bổ sung 3 chế độ nhắc nghỉ (**Nhẹ nhàng / Khóa màn hình Overlay Soft-Strict / Khóa Windows Win+L**), cảnh báo trước khi nghỉ (5–30s), Smart Idle Reset, Nghỉ dài định kỳ, App Exclusions, DND, khung giờ hoạt động, chuông báo hết nghỉ và phím tắt toàn cục. | Chủ dự án duyệt mở rộng ngày 29/12/2026. |
| D-04 | Dữ liệu tổng hợp lưu cục bộ theo ngày, bộ đếm phiên bắt đầu mới sau thoát. Cài lại giữ cấu hình/thống kê theo mặc định khi gỡ, người dùng có thể chọn xóa. | Duyệt quy tắc bảo toàn dữ liệu, mẫu số tỷ lệ và lựa chọn gỡ. |
| D-05 | Windows x64, Windows 10 22H2 và Windows 11, EXE per-user, tải từ lepcodeai.com. MVP cập nhật thủ công. | Duyệt ma trận tương thích, giấy phép mã nguồn/sản phẩm, danh tính ký, ngân sách ký và cách cung cấp runtime offline nếu chọn A. |
| D-06 | Dùng các ngưỡng Foundation làm tiêu chí vào MVP và phát hành, với CPU/RAM định nghĩa theo toàn cây tiến trình. | Duyệt máy chuẩn và quy trình đo. Mọi thay đổi ngưỡng phải đối chiếu kết quả đo. |

## Rủi ro cần giải quyết

| Rủi ro | Cách đóng |
| --- | --- |
| WebView2 giữ process hoặc cache sau khi hủy UI | Nguyên mẫu Tauri đã qua ba lượt kiểm vòng đời với profile riêng. Lặp lại P01/P03 khi thêm màn hình và hiệu ứng vào MVP. |
| Popup no-focus hoạt động khác khi tạo HWND/webview và DPI thay đổi | Thử W05 trên cả OS, thử đường nhắc native nếu cần và giữ truy cập bằng bàn phím từ tray. |
| Idle suy ra từ input, dễ coi đọc/xem dài là rời máy | Cho tắt hoặc chỉnh ngưỡng, hiển thị rõ trạng thái idle, kiểm C02 với hoạt động đọc. |
| Fullscreen heuristic có thể nhầm maximize, exclusive game, remote session hoặc monitor phụ | Thử W04, kiểm pixel ở nhiều DPI, đánh giá lại trước khi nhắc và giữ tạm dừng thủ công. |
| Lock/resume trùng nhau hoặc thiếu sự kiện khi đổi phiên | Lưu cờ riêng, refresh session, dùng awake clock, thử W01/W02 và fail-safe khi không chắc. |
| Bản offline có kích thước lớn hoặc runtime không cài được dưới tài khoản chuẩn | Thử trên ảnh không có runtime, quyết định kênh gói offline sau kết quả R01. |
| Phiên ký và danh tiếng SmartScreen chưa có | Chủ dự án xác định publisher/chi phí, thực nghiệm R03. |
| Đo đủ 24 giờ và ma trận Win10 còn chờ | Đối chiếu ba nguyên mẫu đã hoàn tất trên một máy Windows 11. Tái đo bản MVP trên ma trận máy/OS đã duyệt và chạy đủ các kịch bản dài. |
