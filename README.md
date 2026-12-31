# EyePause

**Tác giả:** Văn Hào - Lép Code AI ([lepcodeai.com](https://lepcodeai.com))

[![Tải EyePause v1.1.0 Setup](https://img.shields.io/badge/T%E1%BA%A3i%20b%E1%BA%A3n%20c%C3%A0i%20%C4%91%E1%BA%B7t-Windows%20x64%20(Setup.exe)-2f5d50?style=for-the-badge&logo=windows)](https://github.com/Vanhaoqb146/eyepause/releases/download/v1.1.0/EyePause_1.1.0_x64-setup.exe)
[![Tải EyePause v1.1.0 Portable](https://img.shields.io/badge/B%E1%BA%A3n%20Portable-.zip%20(Kh%C3%B4ng%20c%E1%BA%A7n%20c%C3%A0i)-4a5568?style=for-the-badge)](https://github.com/Vanhaoqb146/eyepause/releases/download/v1.1.0/EyePause_1.1.0_x64_portable.zip)
[![GitHub Release](https://img.shields.io/badge/Release-v1.1.0-blue?style=for-the-badge)](https://github.com/Vanhaoqb146/eyepause/releases/latest)

EyePause là ứng dụng Windows giúp hình thành thói quen nghỉ mắt theo quy tắc 20–20–20 (và hỗ trợ thêm Pomodoro, Deep Work, nghỉ dài định kỳ, kèm **Nhắc việc gọn nhẹ**). Core Rust, System Tray, cảnh báo trước khi nghỉ, thẻ nhắc nhẹ và màn hình khóa nghỉ mắt đa màn hình chạy hoàn toàn native, không cần WebView2 ở chế độ nền. Dashboard **Khoảng thở v2** (Tauri 2 + React + TypeScript + Tailwind CSS) chỉ được khởi tạo khi mở và hủy WebView2 ngay khi đóng cửa sổ để giữ RAM nền cực nhẹ (~2–4 MB).

## Tải về & Cài đặt (Windows 10/11 x64 — v1.1.0)

| Phiên bản | Tải trực tiếp | Dung lượng | Ghi chú |
| --- | --- | ---: | --- |
| **Bộ cài đặt chuẩn (Khuyên dùng)** | [EyePause_1.1.0_x64-setup.exe](https://github.com/Vanhaoqb146/eyepause/releases/download/v1.1.0/EyePause_1.1.0_x64-setup.exe) | ~2.4 MB | Cài nhanh, tạo shortcut Start Menu, giữ tùy chọn tự khởi động khi cập nhật |
| **Bản Portable (Chạy ngay)** | [EyePause_1.1.0_x64_portable.zip](https://github.com/Vanhaoqb146/eyepause/releases/download/v1.1.0/EyePause_1.1.0_x64_portable.zip) | ~3.3 MB | Giải nén và mở `EyePause.exe`, không cần cài đặt |
| **Mã kiểm tra toàn vẹn** | [SHA256SUMS.txt](https://github.com/Vanhaoqb146/eyepause/releases/download/v1.1.0/SHA256SUMS.txt) | 195 B | Hoặc xem toàn bộ tại [Releases](https://github.com/Vanhaoqb146/eyepause/releases/latest) |

> **Lưu ý Windows SmartScreen:** Do bản phát hành cá nhân chưa ký số Authenticode, lần đầu mở có thể hiện *"Windows protected your PC"*. Bạn bấm **More info** → **Run anyway** để chạy (có thể đối chiếu mã SHA-256 trong `SHA256SUMS.txt`).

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

Đóng gói bản phát hành v1.1.0. Bộ cài NSIS, ZIP portable và `SHA256SUMS.txt` được đặt trong `dist\release-v1.1.0\`.

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\package-release.ps1
```

### EyePause v1.1.0

- Thêm tính năng **Nhắc việc (`Reminders`)**: hẹn theo *Sau X phút*, *Theo giờ cố định* (`1 lần`, `Hằng ngày`, `Thứ 2–6`), hoặc *Lặp chu kỳ* (mỗi `N` phút), lưu cục bộ tại `%LOCALAPPDATA%\EyePause\reminders.json`.
- Thêm thẻ popup Win32 `WS_EX_NOACTIVATE` sắc vàng riêng (`NHẮC VIỆC`) tự xếp tầng không đè popup nghỉ mắt, tự chờ hết khóa màn hình / DND, kèm nhắc tiếp ngay trên Trang chủ và mục `Nhắc việc` trên Tray menu.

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
