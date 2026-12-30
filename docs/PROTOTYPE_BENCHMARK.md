# Đối chiếu nguyên mẫu EyePause trên Windows

Chủ dự án đã duyệt Foundation và chọn giao diện Khoảng thở. Cả ba nguyên mẫu có dashboard theo hướng này, dựng bằng Tauri/React, Slint/Winit software hoặc Win32/GDI. Mỗi bản dùng cùng Core Rust, tray Win32 và lời nhắc no-activate Win32. Dashboard cập nhật 1 Hz, mở khi cần và được hủy qua thao tác đóng cửa sổ Windows. [Mã nguồn và cách chạy](../research/spikes/README.md)

## Phép đo

- Windows 11 build 22631 x64, Intel Core i7-1360P với 16 CPU logic, Intel Iris Xe, màn hình 2880×1800 ở 90 Hz, máy cắm điện. Rust 1.94, MSVC 14.44, Tauri 2.13.1 và Slint 1.18.1. WebView2 Evergreen 159.0.4402.78. React 19.3.1, TypeScript 5.9.3, Tailwind 4.3.5 và Vite 7.3.8. [Thông tin máy và SHA-256 của các EXE đã đo](../research/spikes/results/win11-22631/metadata.json)
- Ba lượt cho mỗi nền tảng, xoay thứ tự. Mỗi lượt dùng một tiến trình mới và profile WebView2 mới nếu có. Lấy mẫu mỗi giây trong 15 giây tray-only trước UI, 25 giây UI đang hiển thị và 76 giây từ sau khi đóng. Đo ổn định sau đóng từ giây 60 đến giây 76. Các lượt chạy nối tiếp trên cùng máy.
- CPU gồm thời gian user + kernel của cả Job Object, kể cả tiến trình đã kết thúc, chia cho số CPU logic và thời gian quan sát. RAM dùng tổng private working set (MB thập phân), lấy p95 trong từng lượt bằng nearest rank. Đồng thời ghi tổng working set và private commit từng tiến trình.
- Gắn EXE gốc vào Job Object trước khi cho phép nó chạy. Mỗi mẫu bộ nhớ giữ PID và thời điểm tạo. Kiểm riêng WebView2 qua user-data folder và cây tiến trình để đối chiếu job membership. [Job Object và tiến trình con](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) · [PrivateWorkingSetSize](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2)
- Số đo ưu tiên vòng đời và chi phí tài nguyên của dashboard trên một máy. Mốc sẵn sàng đến từ paint Win32, lần vẽ frontend Tauri và timer Slint sau show. Độ trễ này dùng để đối chiếu theo lượt, còn phép đo khởi động lạnh/ấm với 20 lượt mỗi loại thuộc quy trình phát hành.

## Kết quả

Bảng ghi p95 private working set **cao nhất trong ba lượt** cho từng giai đoạn. Cột sau đóng lấy mẫu từ giây 60 trở đi. MB tính theo 1.000.000 byte.

| Nguyên mẫu | Tray trước mở | Dashboard đang mở | Tray sau đóng | Tiến trình khi mở → sau 5 giây |
| --- | ---: | ---: | ---: | ---: |
| Tauri | 1,63 MB | 115,66 MB | 3,18 MB | 7 → 1 |
| Slint | 1,69 MB | 6,57 MB | 2,47 MB | 1 → 1 |
| Win32 | 1,06 MB | 1,26 MB | 1,21 MB | 1 → 1 |

- CPU nền cả ba mẫu ghi nhận **0,000%** trong các cửa sổ trước mở và sau ổn định ở độ phân giải của bộ đếm. CPU trung bình cao nhất khi dashboard mở theo từng mẫu lần lượt là **0,035%** Tauri, **0,008%** Slint và **0,004%** Win32, tính theo tổng năng lực 16 CPU logic. Mỗi mẫu nằm trong mục tiêu CPU và RAM nền của các lượt ngắn này.
- Khi Tauri mở dashboard, Job Object có tiến trình Rust và sáu tiến trình WebView2. Cả sáu biến mất ở lần lấy mẫu khoảng **1,02–1,04 giây** sau khi dashboard đóng, trong cả ba lượt. Cây còn một tiến trình và không phát hiện tiến trình của profile ngoài Job Object. Tổng working set đỉnh của Tauri khi mở là **360,47 MB** và private commit đỉnh **184,43 MB**. Working set tổng có thể tính trang dùng chung nhiều lần, nên bảng dùng private working set.
- Từ tray đến UI sẵn sàng, Tauri mất **0,522–0,698 giây**, Slint **0,050–0,051 giây** và Win32 **0,017–0,023 giây**. EXE release lần lượt **8,53 MB**, **10,85 MB** và **0,22 MB**. Số byte này là của EXE, còn kích thước bộ cài và Evergreen Runtime được đo riêng trong giai đoạn đóng gói.
- Smoke test của mỗi mẫu xác nhận lần chạy thứ hai thoát mã 0 và mở lại cửa sổ thuộc phiên đầu. Lời nhắc giữ nguyên foreground và mỗi phiên nghỉ hoàn thành một lần sau khoảng 20,2–20,4 giây tính từ lúc gửi lệnh bắt đầu. Tất cả lượt đo đăng ký WTS thành công, dashboard biến mất khi đóng và Job Object rỗng sau khi thoát từ tray.

Đối chiếu **9 lượt hợp lệ**, **1.071 mẫu tổng nhóm** và **1.554 bản ghi tiến trình**. Một lượt Slint bị loại vì dashboard xuất hiện trong giai đoạn tray-only, rồi tiến trình thoát trước khi hết giai đoạn. Lượt thay thế dùng cùng SHA-256, máy và thông số. [Tổng hợp theo lượt](../research/spikes/results/win11-22631/aggregate.csv) · [Log lượt bị loại](../research/spikes/results/win11-22631/03-slint/events.csv) · [Kết quả lượt thay thế](../research/spikes/results/win11-22631-slint-retry/01-slint/summary.json)

Xác minh kỹ thuật gồm build release Rust cho cả ba mẫu, Rustfmt, Clippy với cảnh báo được nâng thành lỗi, ba bài kiểm thử đồng hồ Rust, hai bài kiểm thử bộ đo Python, TypeScript type-check và build frontend production. Từng SHA-256 của EXE đã đối chiếu lại với metadata lúc đo.

## Đề xuất chốt công nghệ

**Dùng Rust + Tauri 2 + React + TypeScript + Tailwind CSS cho MVP và giữ cửa sổ nhắc Win32.** Giữ Core và tray thường trực, tạo dashboard lúc người dùng mở và hủy webview bằng đường đóng cửa sổ. Đây là điều kiện để Tauri giữ mức RAM nền đã quan sát. Trong phiên mở dashboard, Slint dùng ít RAM hơn và mở nhanh hơn. Slint là phương án thay thế nếu dashboard cần mở lâu hoặc nếu phạm vi triển khai thay đổi để ưu tiên máy thiếu WebView2. Win32 có footprint thấp nhất và chi phí hiện thực hóa UI tùy biến cao nhất.

Các bài đo 10 phút, 100 lần mở/đóng, 24 giờ, Windows 10 và bộ cài offline sẽ xác nhận lựa chọn trên MVP. Cửa sổ nhắc trong ba mẫu dùng thiết kế native chung. Vòng đời cửa sổ, snapshot của Core và phép đo toàn cây tiến trình nên được giữ làm bài kiểm hồi quy khi bổ sung các màn hình Khoảng thở.
