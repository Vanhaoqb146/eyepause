# Đánh giá công nghệ

## Đề xuất trước MVP

**Đề xuất chốt A: Rust + Tauri 2 + React + TypeScript + Tailwind CSS, với cửa sổ nhắc Win32.** Core Rust và tray tồn tại độc lập. Dashboard mở theo yêu cầu và được hủy khi đóng. Trong ba lượt đo, Tauri thu hồi toàn bộ tiến trình WebView2 và duy trì RAM nền dưới ngân sách. Mức RAM cao hơn của WebView2 tập trung vào thời gian dashboard hiển thị. React/HTML/CSS là hướng đã được ưu tiên để phát triển năm màn hình Khoảng thở. [Số đo và điều kiện áp dụng](PROTOTYPE_BENCHMARK.md)

**B là phương án thay thế nếu ưu tiên dashboard mở lâu hoặc giảm phụ thuộc runtime.** Slint/Winit có chi phí RAM khi mở thấp hơn nhiều. Cần kiểm tiếp bàn phím/UI Automation, DPI và chi phí hiện thực UI. **C đặt mốc tối thiểu cho kích thước EXE và RAM**, đổi lấy nhiều công viết và bảo trì giao diện Windows theo thiết kế Khoảng thở.

## So sánh

Các nhận định về chi phí dưới đây là giả thuyết kỹ thuật. Cách lấy số liệu nằm trong [PERFORMANCE_BUDGET.md](PERFORMANCE_BUDGET.md).

| Tiêu chí | A · Tauri 2 + frontend web | B · Slint + Winit | C · windows-rs + Win32 |
| --- | --- | --- | --- |
| CPU/RAM nền | Có thể khởi động chỉ Rust/tray. Đóng hết cửa sổ phải kiểm tra cả quá trình WebView2 thu hồi và bộ nhớ root còn lại. | Native cùng tiến trình. Cần đo vòng lặp nền và heap sau khi bỏ component. | Kiểm soát trực tiếp message loop và lifetime. Mốc đối chứng cho tray-only. |
| CPU/RAM mở UI | Có nhiều tiến trình WebView2, phụ thuộc renderer, GPU và tài nguyên tải. | Phụ thuộc renderer. Dùng Winit + software làm baseline, thử FemtoVG nếu pacing có vấn đề. | Phụ thuộc số HWND và tài nguyên Direct2D/DirectWrite. Cần đo cache và thiết bị đồ họa. |
| Thu hồi khi đóng | Hủy cửa sổ/webview, chọn user data folder riêng, không giữ handle/subscription. Xác minh toàn bộ tiến trình con theo profile. | Ẩn khác với bỏ handle mạnh. Giữ event loop và tray, giải phóng component/renderer nếu backend hỗ trợ. | Hủy HWND và tài nguyên vẽ UI, giữ cửa sổ điều phối/tray. |
| Khởi động | Đo tray-ready và cửa sổ có thể tương tác riêng, gồm lần mở WebView2 đầu. | Khởi tạo renderer có ảnh hưởng đến lần mở đầu. | Số ít phụ thuộc runtime riêng. Vẫn phải đo font và D2D cold start. |
| Dung lượng bộ cài | NSIS theo người dùng. Tách dung lượng phần app khỏi bản mang Evergreen Runtime. | Kích thước tùy renderer và tài nguyên nhúng. Cần khai báo installer bên ngoài framework. | Kích thước tùy feature và assets. Có thể dùng cùng NSIS theo người dùng. |
| Windows API và tray | Tray/single-instance có hỗ trợ sẵn. Dùng adapter windows-rs cho session, power, fullscreen và no-focus. | Tray API và native handle phụ thuộc phiên bản/backend. Đường so sánh dùng tray Win32 chung, xác minh registry và foreground tại HWND. | Gọi API trực tiếp. Tự quản thông điệp tray, Explorer restart, single instance và DPI. |
| UI/animation | CSS và HTML có ngữ nghĩa, kiểm tra nhanh UI. Cần ngừng cập nhật khi ẩn và dựng nội dung offline. | UI khai báo và animation. Cần thử tiếng Việt, High Contrast, UI Automation, focus và menu native. | Win32 controls, Direct2D vẽ vòng, DirectWrite nếu cần text tùy biến. Màn hình, tương tác và khả năng tiếp cận đòi hỏi nhiều công sức nhất. |
| Bảo trì / đóng gói | Hai toolchain, cập nhật WebView2 độc lập, bridge IPC và lockfile cho Rust/JS. NSIS/MSI tích hợp. | Stack UI khai báo riêng, ít phần web hơn. Cần công cụ đóng gói và tích hợp Windows riêng. | Một stack Rust/Win32. Chi phí duy trì focus, theme, DPI, Narrator và rendering cao hơn. |
| Giấy phép | Tauri MIT/Apache-2.0. Dự kiến React/Tailwind theo MIT và TypeScript theo Apache-2.0. Rà phiên bản khóa, notices và điều kiện phân phối WebView2. | Có đường GPL và lựa chọn Royalty-free Desktop/Mobile/Web. Nếu dùng Royalty-free 2.0, thực hiện ghi công bằng AboutSlint hoặc badge trên trang tải theo điều khoản. | windows-rs MIT/Apache-2.0. Rà giấy phép thư viện, công cụ đóng gói và assets trong build thực tế. |

Tài liệu nền tảng. [Kiến trúc và giấy phép Tauri](https://v2.tauri.app/concept/architecture/), [System Tray](https://v2.tauri.app/learn/system-tray/), [Single instance](https://v2.tauri.app/plugin/single-instance/), [Capabilities](https://v2.tauri.app/security/capabilities/), [Windows Installer](https://v2.tauri.app/distribute/windows-installer/), [Mô hình WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model).

Tài liệu đối chiếu. [Slint backends và renderers](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/), [Slint event loop](https://docs.rs/slint/latest/slint/fn.run_event_loop_until_quit.html), [Điều khoản Slint Royalty-free 2.0](https://slint.dev/legal/royalty-free/), [Windows bindings](https://microsoft.github.io/windows-docs-rs/), [Direct2D và DirectWrite](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-and-directwrite).

## Spike tối thiểu và tiêu chí chọn

1. Dùng một bộ điều phối đơn giản chung cho cả ba ứng viên. Mỗi bản release có tray, cửa sổ đọc một snapshot, một vòng đếm 1 Hz và cửa sổ nhắc nhỏ với thao tác bàn phím. Dùng cùng nội dung, kích thước cửa sổ, workload, profile thử nghiệm và kịch bản chuyển trạng thái.
2. Với A, đo lúc khởi động không tạo webview và sau lần mở/đóng đầu tiên. Nếu cần, đo thêm biến thể nhắc native trong cùng bộ thử. Với B, khóa renderer. Với C, dùng HWND thật, một control nhận focus và vòng Direct2D. Giữ các giao diện đủ nhỏ để kiểm trait khác nhau của nền tảng.
3. Rà blocker chức năng trước: tray sống sau đóng, instance thứ hai mở lại UI, tự nhắc không cướp foreground, bàn phím có thể mở lời nhắc từ tray, suspend/resume không cộng thời gian ngủ. Rồi so theo ngân sách nền, startup và kích thước. Nếu nhiều phương án đạt, ưu tiên A vì chi phí hiện thực hóa năm màn hình và hệ UI. Nếu không phương án nào đạt, trình số đo và thay đổi đề xuất tại cổng.

### Bằng chứng hiện tại

Các nguồn trên xác nhận khả năng API và đường đóng gói. Báo cáo đối chiếu mới ghi kết quả của ba nguyên mẫu release trên Windows 11. Các phép đo ứng dụng hoàn chỉnh, Windows 10, bộ cài và chạy bền được theo dõi ở [ngân sách hiệu năng](PERFORMANCE_BUDGET.md). [Kết quả đo nguyên mẫu](PROTOTYPE_BENCHMARK.md)
