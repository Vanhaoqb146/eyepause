# EyePause

**Tác giả:** Văn Hào - Lép Code AI ([lepcodeai.com](https://lepcodeai.com))

EyePause là ứng dụng Windows giúp hình thành thói quen nghỉ mắt theo quy tắc 20–20–20 (và hỗ trợ thêm Pomodoro, Deep Work, nghỉ dài định kỳ). Core Rust, System Tray, cảnh báo trước khi nghỉ, thẻ nhắc nhẹ và màn hình khóa nghỉ mắt đa màn hình chạy hoàn toàn native, không cần WebView2 ở chế độ nền. Dashboard **Khoảng thở v2** (Tauri 2 + React + TypeScript + Tailwind CSS) chỉ được khởi tạo khi mở và hủy WebView2 ngay khi đóng cửa sổ để giữ RAM nền cực nhẹ (~2–4 MB).

## Tính năng chính (v1.0)

- **Chu kỳ linh hoạt & Preset 1 chạm:** `20-20-20`, `Pomodoro 25/5`, `Deep Work 45/5`, `Tùy chỉnh`, kèm **Nghỉ dài định kỳ**.
- **3 chế độ nhắc & khóa màn hình:**
  1. **Popup nhẹ nhàng:** Thẻ nổi bo góc Win11 ở góc dưới phải, không cướp focus khi đang gõ.
  2. **Khóa màn hình nghỉ mắt (Multi-Monitor Overlay Lock):** Phủ tối dịu toàn bộ các màn hình kèm vòng thở 20 giây anti-aliased; chọn được **Khóa mềm** (giữ `Esc` / giữ nút 2,5 giây để thoát) hoặc **Khóa cứng** (luôn có tổ hợp khẩn cấp `Ctrl+Alt+Shift+E`).
  3. **Khóa máy Windows (`Win+L`):** Tự khóa phiên Windows khi tới giờ nghỉ (hoặc dùng riêng cho lượt nghỉ dài).
- **Cảnh báo trước khi nghỉ (Pre-break Countdown 5–30s):** Pill đếm ngược gọn nhẹ giúp người dùng kịp lưu file hoặc hoãn `+5p`.
- **Tập trung thông minh:** Tự nhận biết Idle, **Smart Idle Reset** (tự reset chu kỳ mới nếu rời máy đủ lâu), hoãn khi fullscreen, tôn trọng Windows DND / Focus Assist, **danh sách ứng dụng loại trừ** (chỉ kiểm tên `.exe`), khung giờ hoạt động hàng ngày.
- **Âm thanh cục bộ & Phím tắt toàn cục:** 3 âm báo tổng hợp nội bộ (`SoftChime`, `Woodblock`, `CalmBowl`) phát cả khi hết giờ nghỉ, phím tắt `Ctrl+Alt+B` (nghỉ ngay) & `Ctrl+Alt+P` (tạm dừng).
- **Thống kê & Chuỗi ngày (Streak):** Lưu cục bộ hoàn toàn offline tại `%LOCALAPPDATA%\EyePause\`, biểu đồ tuần T2–CN, tỷ lệ hoàn thành nhắc, xóa thống kê an toàn 2 bước.
- **Giao diện Khoảng thở v2:** Lấy cảm hứng từ bố cục calm minimalist, hỗ trợ Light / Dark / System, **chế độ cửa sổ gọn (Compact Card)**, song ngữ **Tiếng Việt / English**.

## Build & Kiểm thử

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\build.ps1 -RunTests
```

File thực thi sau khi build: `target\release\eyepause.exe`.

Đóng gói bản phát hành v1.0.2. Bộ cài NSIS, ZIP portable và `SHA256SUMS.txt` được đặt trong `dist\release-v1.0.2\`.

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package-release.ps1
```

### EyePause v1.0.2

- Bộ cài khôi phục tự khởi động cùng Windows sau khi cập nhật nếu người dùng đã bật tùy chọn. Người dùng có thể bỏ qua bước mở EyePause sau khi cài.

### EyePause v1.0.1

- Cảnh báo nghỉ tự hoãn khi vào toàn màn hình hoặc bật chế độ Không làm phiền trong lúc đếm ngược.
- Lượt nghỉ bằng Khóa Windows được tính từ lúc hệ thống xác nhận khóa. Nút Nghỉ ngay trong chế độ này gửi yêu cầu khóa.
- Bộ đếm giữ phần thời gian đã trôi khi đổi cài đặt. Xóa thống kê giữa lượt nghỉ cũng loại kết quả của lượt cũ.
- Khi mở dữ liệu có schema mới hơn, bản cũ bảo toàn tệp chính và bản sao lưu.

Bản cập nhật dùng lại cấu hình và thống kê tại `%LOCALAPPDATA%\EyePause\`. Nếu máy thiếu WebView2, bộ cài cần Internet để tải runtime. Bản portable dùng WebView2 đã có trên máy.

## Tài liệu

| Tài liệu | Nội dung |
| --- | --- |
| [Kế hoạch triển khai](PLAN.md) | Lộ trình các giai đoạn và trạng thái |
| [Yêu cầu sản phẩm](docs/PRODUCT_REQUIREMENTS.md) | Phạm vi chức năng v1.0 |
| [Kiến trúc](docs/ARCHITECTURE.md) | Ranh giới mô-đun, tích hợp Windows và dữ liệu cục bộ |
| [Máy trạng thái](docs/STATE_MACHINE.md) | Đồng hồ, thứ tự sự kiện và quy tắc chuyển trạng thái |
| [Thiết kế UI/UX](docs/UI_UX_DESIGN.md) | Thiết kế Khoảng thở và hệ thống màn hình |
| [Các quyết định](docs/DECISIONS.md) | Các quyết định kỹ thuật & sản phẩm đã chốt |
| [Kết quả đo nguyên mẫu](docs/PROTOTYPE_BENCHMARK.md) | Bằng chứng benchmark lịch sử (`research/spikes/`) |
