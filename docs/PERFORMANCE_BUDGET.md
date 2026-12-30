# Ngân sách hiệu năng

## Ngưỡng đề xuất

| Chỉ số | Cách xét |
| --- | --- |
| CPU nền | Trung bình < 0,5% tổng năng lực CPU logic của máy, tính toàn bộ tiến trình thuộc ứng dụng trong cửa sổ 10 phút sau warm-up. Xét cả tray-only từ đầu và sau khi mở/đóng UI. |
| RAM nền | Mục tiêu < 25 MB (25.000.000 byte) ở p95 tổng private working set, gồm helper/WebView2. Báo thêm tổng working set và private commit để đối chiếu. Ưu tiên xác minh thu hồi trong 60 giây từ lúc đóng cửa sổ cuối. |
| Khởi động | Mục tiêu p95 < 2 giây từ tạo tiến trình tới tray-ready và từ khởi chạy foreground đến frame đầu tiên có thể thao tác, trên máy chuẩn. Báo riêng thời gian mở UI lần đầu từ tray đã chạy. |
| Dung lượng | Bộ cài app đề xuất < 15.000.000 byte, trừ runtime phụ thuộc. Báo kích thước bản offline đầy đủ, payload app sau cài và footprint runtime/data riêng. |
| UI mở | Báo CPU (% trung bình), RAM (p50/p95/đỉnh) với đồng hồ 1 Hz và khi nghỉ. Đề xuất p95 khoảng cách giữa các khung ≤ 33 ms trong đoạn chuyển động trên màn hình 60 Hz. Bật chuyển động khi đo chỉ số này. |
| Ổn định | Chạy 8 giờ và 24 giờ, không crash, không còn tiến trình UI sau khi phần đo thu hồi đã kết thúc. Sau 100 vòng mở/đóng và 24 giờ, p95 nền cuối so với p95 baseline tăng ≤ 5 MB và không tăng liên tục qua các lượt đo. Báo số handle, HWND và tiến trình. |
| Offline / quyền | Kiểm khi ngắt mạng rồi theo dõi kết nối trên máy thử. Các tác vụ F01–F09 chạy với tài khoản Windows chuẩn. |

Các ngưỡng là mục tiêu cần đo trên spike và xác nhận lại khi hoàn thiện bản phát hành. Khi ngoài ngưỡng, cung cấp dữ liệu gốc, phân tích và đề xuất duyệt trước khi chốt.

## Giao thức đo A/B/C và bản phát hành

1. Khoá phiên bản source, compiler và build release x64, tham số installer, renderer và WebView2 Runtime. Ghi OS build, CPU, tổng RAM, DPI, GPU, trạng thái nguồn, máy ảo/thật. Kiểm ít nhất một máy Windows 11 tầm trung làm máy chuẩn và một Windows 10 22H2 cấu hình thấp hơn. Phân biệt kết quả giữa các máy.
2. Gắn mốc trong probe theo clock chung cho process-start, tray-ready, UI-ready sau khi render/enable hành động, window-destroyed. Đo 20 lượt cold và 20 lượt warm cho mỗi nền tảng khi có thể. Cold khởi động từ máy sạch hoặc reboot đã ổn định. Warm dùng cùng user profile và tài nguyên đã nạp. Giữ dữ liệu từng lượt, tính p95 nearest rank.
3. Chạy ít nhất ba lượt cho mỗi kịch bản nền ở mỗi máy. Ghi mỗi giây, bỏ 60 giây đầu khi tính steady state. Chạy tray-only 10 phút trong khoảng không phát sinh nhắc. Mở UI 2 phút với cập nhật 1 Hz, kích hoạt nhắc → đếm → đóng. Ghi tại +5/+15/+30/+60 giây sau đóng và thêm 10 phút nền. Chạy thêm kịch bản tray-only có idle, duplicate và fullscreen để đo theo workload thực. Với soak lặp open/close, xen một số lần nhắc và kiểm số handle/WTS/tiến trình tồn đọng.
4. Gắn tiến trình theo PID + creation time. Theo dõi cây tiến trình từ lúc bắt đầu, lấy cả tiến trình ngắn bằng ETW lifecycle/CPU nếu lấy mẫu bỏ lỡ. Với A, dùng user data folder duy nhất cho probe và đối chiếu process group của WebView2 theo profile để đếm cả helper tách cây. Không gộp tiến trình Edge/WebView không thuộc app. Ghi phương pháp xử lý shared pages, process rời cây, counter thiếu và thời điểm xuất hiện/biến mất.
5. Tính CPU = tổng delta thời gian CPU user+kernel của tiến trình thuộc app / (thời gian đo thực × số CPU logic) × 100. Tính p50/p95/đỉnh trên chuỗi tổng bộ nhớ theo mẫu, ưu tiên counter Private Working Set của Windows. Báo Private Bytes là private commit và Working Set là resident có thể gồm trang dùng chung. Từ ETW hoặc công cụ khung hình Windows ghi interval thực trong đoạn có animation. Thu CSV mốc, mẫu và ghi chú lần chạy.
6. Đo đĩa bằng số lần write/flush và kích thước tệp, xác nhận nền sạch ghi thưa. Kiểm release dưới tài khoản chuẩn trong VM offline từ ảnh snapshot có runtime và, nếu áp dụng, ảnh thiếu WebView2. Ghi kích thước installer theo byte và điều kiện runtime.

Nguồn đối chiếu phạm vi tiến trình và chỉ số. [WebView2 process model](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model), [Process memory counters](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex)

## Kết quả nguyên mẫu và Foundation

Đo đối chiếu ba nền tảng release đã thực hiện trên Windows 11. Số đo toàn cây tiến trình và giới hạn áp dụng của lượt đo nằm trong [báo cáo nguyên mẫu](PROTOTYPE_BENCHMARK.md). Các kịch bản 10 phút, nhiều máy Windows và chạy bền ở trên sẽ được dùng để xác nhận bản MVP.

Phép đo dưới đây thuộc Foundation và dùng Windows 11 build 22631 cùng MinGW GCC. Nó tạo mốc tham chiếu cho việc đọc tín hiệu Windows trước khi ba nguyên mẫu release được build.

Đã chạy một lần [probe Win32](../research/win32-probe.c) trên máy Windows 11 build 22631 x64, 16 CPU logic, MinGW UCRT GCC 14.2.0. Mẫu giữ một HWND ẩn, dùng message loop và gọi `GetLastInputInfo` mỗi 2 giây. Nó không tạo tray hoặc UI. Kết quả gốc:

| Phép đo | Kết quả |
| --- | --- |
| Thời lượng awake | 60,074 giây |
| Đọc input và bộ nhớ | 30/30 mỗi loại |
| Working set trung bình / đỉnh | 6.005.009 / 6.033.408 byte |
| CPU process thời gian user + kernel | Bộ đếm không tăng trong lượt này ở độ phân giải của phép đo |
| WTS đăng ký / hủy đăng ký | Cả hai thành công |
| Session / power event quan sát | 0 / 0, không chủ động lock hay sleep trong phép đo |
| Kích thước EXE probe | 20.992 byte |

Chạy lại từ thư mục dự án bằng GCC MinGW khả dụng. Dùng tệp EXE tạm có tên riêng để tránh ghi đè và kiểm mã thoát của probe.

```powershell
$probe = Join-Path ([System.IO.Path]::GetTempPath()) ("eyepause-win32-" + [guid]::NewGuid() + ".exe")
gcc -std=c17 -Wall -Wextra -Werror -O2 -s research/win32-probe.c -o $probe -lwtsapi32 -lpsapi
if ($LASTEXITCODE -eq 0) { & $probe }
$probeExit = $LASTEXITCODE
if (Test-Path -LiteralPath $probe) { Remove-Item -LiteralPath $probe }
if ($probeExit -ne 0) { throw "Win32 probe failed with exit code $probeExit" }
```
