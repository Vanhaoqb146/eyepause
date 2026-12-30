# Kế hoạch triển khai EyePause v1.0

## Trạng thái các giai đoạn

| Giai đoạn | Trạng thái | Kết quả |
| --- | --- | --- |
| 0. Research & Benchmark | Hoàn thành | Bộ tài liệu Foundation và 3 spike đối chiếu Tauri/Slint/Win32 trong `research/spikes/`. |
| 1. Pure Rust Core Engine | Hoàn thành | `crates/eyepause-core`: Settings/Presets, Stats/Streaks, State Machine (Pre-break, Overlay Lock, OS Lock, Long Break, Smart Idle Reset, Focus/App Exclusions, Active Hours), Atomic Storage và 15 unit tests. |
| 2. Native Win32 Host & Visuals | Hoàn thành | `src-tauri/src/win/`: Activity/Fullscreen/DND/Process monitor, Autostart HKCU, WAV Audio synthesizer, SDF-DIB anti-aliased Renderer, Pre-Break Pill, Gentle Card, Multi-Monitor Overlay Lock (Soft/Strict + Emergency Chord), Adaptive Tray Icon & Menu, Global Hotkeys. |
| 3. Tauri 2 Shell & Dashboard UI | Hoàn thành | `src-tauri/` + `web/`: Onboarding, Timer (Khoảng thở v2 + Compact Card, popover tùy chỉnh nhanh, menu tạm dừng tách nút), Bento Stats (vòng nhịp bảo vệ mắt + biểu đồ tuần tương tác Lượt nghỉ / Tập trung), Settings thống nhất tự động lưu (3 gói cấu hình 1 chạm + mục Tùy chọn nâng cao thu gọn, chọn ứng dụng loại trừ đang chạy / file `.exe`), Light/Dark/System, Vi/En, chữ ký tác giả góc phải dưới. |
| 4. Kiểm thử & Đóng gói phát hành | Sẵn sàng RC | Đóng gói `EyePause_1.0.0_x64-setup.exe` (NSIS), `EyePause_1.0.0_x64_portable.zip` và `SHA256SUMS.txt` qua `scripts/package-release.ps1`; các kiểm chứng sau build gồm chạy bền 24 giờ, Windows 10 22H2 và ký số Authenticode khi phát hành diện rộng trên lepcodeai.com. |

## Cổng xác nhận kỹ thuật trước phát hành

- `cargo test --workspace` pass 100% (15/15)
- `npm run build` (`tsc --noEmit && vite build`) pass 100%
- `target/release/eyepause.exe --background` chạy ổn định, single-instance exit `0`, RAM nền dưới ngân sách 25 MB.
- Đóng gói phát hành v1.0.0: `EyePause_1.0.0_x64-setup.exe`, `EyePause_1.0.0_x64_portable.zip`, `SHA256SUMS.txt` trong `dist/release-v1.0.0/`.
- Bản sửa lỗi v1.0.1 được đóng gói riêng tại `dist/release-v1.0.1/`, gồm NSIS, bản portable và checksum.
- Kiểm chứng trực quan các màn hình Dashboard (Light, Dark, Compact, Onboarding, Stats, Settings, EN/VI) trên Chromium.
- Các bước phát hành công khai sau RC: chạy bền 24 giờ thực tế, thử nghiệm Windows 10 22H2 và ký số Authenticode.
