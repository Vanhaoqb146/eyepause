# EyePause · Nguyên mẫu đối chiếu Windows

Ba chương trình dùng cùng Core Rust, tray Win32, nhắc no-activate và đồng hồ 1 Hz. Mỗi lớp UI tạo dashboard Khoảng thở khi được yêu cầu và hủy dashboard khi đóng. Slint dùng Winit + software renderer với accessibility, Win32 dùng GDI và native buttons, Tauri dùng WebView2 Evergreen với React/TypeScript/Tailwind. Hộp nhắc Win32 dùng chung, vì vậy số đo dashboard cho thấy chi phí riêng của nền tảng. Bộ đo kích hoạt lời nhắc riêng sau khi hoàn thành đo tài nguyên.

Mẫu dùng quy tắc 20 phút và 20 giây, với các thao tác tối thiểu để so sánh. Nó đọc tín hiệu input và đăng ký session/power, nhưng chưa áp dụng chính sách idle/fullscreen, khôi phục đầy đủ trạng thái phiên hoặc làm thống kê/tùy chọn riêng của MVP.

## Build trên Windows x64

Cần Rust 1.94 hoặc mới hơn, Visual Studio C++ Build Tools/Windows SDK, Node.js 24 và WebView2 Evergreen. Mở PowerShell từ môi trường build x64 của Visual Studio. [Điều kiện build trên Windows](https://v2.tauri.app/start/prerequisites/#windows)

```powershell
./research/spikes/build.ps1
```

Lệnh build frontend production, dùng hai lockfile và sinh ba EXE trong `target/release` của thư mục này. Mở một EXE và dùng menu tray Mở EyePause để hiện dashboard. Bấm dấu X để hủy dashboard. Menu Thoát dừng toàn bộ nguyên mẫu. Mỗi nguyên mẫu có tray riêng, do đó có thể thử tay lần lượt. Đóng mọi mẫu đang chạy trước khi benchmark và để runner tự thao tác với tray và dashboard trong lúc đo.

Trên máy nghiên cứu, script cũng hỗ trợ đường dẫn Rust và các thư mục MSVC/SDK tách riêng thông qua `-RustBin` và `-PortableTools`. Trong môi trường build Windows chuẩn, không cần hai tùy chọn đó.

## Đo và đọc kết quả

Chạy với Python 3.11+ x64, `pywin32` và `psutil`. Dùng một thư mục kết quả chưa tồn tại.

```powershell
python -m pip install pywin32 psutil
python research/spikes/benchmark.py research/spikes/results/repeat --smoke
```

Runner mở dashboard tự động rồi đóng bằng thông điệp `WM_CLOSE` thông thường. Mỗi nguyên mẫu chạy riêng lẻ, đổi thứ tự giữa các lượt. Runner giữ app trong Job Object từ trước khi nó chạy và lấy CPU tích lũy của cả job, tính cả tiến trình đã kết thúc. Đối chiếu riêng cây thuộc profile WebView2 mới của mỗi lần chạy. Runner sẽ báo lỗi nếu thấy tiến trình của profile nằm ngoài job. Mỗi tiến trình sống được lấy private working set, working set, private commit và số handle.

Mỗi lượt ghi `samples.csv` cho tổng nhóm, `processes.csv` cho từng PID cùng thời điểm tạo, `events.csv` cho mốc ứng dụng và `summary.json` cho phép đối chiếu. Tuỳ chọn `--smoke` thử mở thêm một bản, đọc foreground khi hiện nhắc và chờ một phiên nghỉ hoàn thành cho lượt đầu mỗi mẫu. Runner không yêu cầu nâng quyền.

Chạy `python research/spikes/benchmark.py --help` để đổi thời lượng hoặc chọn nền tảng. Các lượt ngắn phù hợp so vòng đời UI. Kịch bản dài, thiết bị thứ hai và các kiểm thử phát hành được ghi trong [ngân sách hiệu năng](../../docs/PERFORMANCE_BUDGET.md).

[Báo cáo so sánh](../../docs/PROTOTYPE_BENCHMARK.md) · [CSV tổng hợp](results/win11-22631/aggregate.csv)
