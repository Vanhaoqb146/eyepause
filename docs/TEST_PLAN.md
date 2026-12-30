# Kế hoạch kiểm thử

## Phương pháp

Dùng đồng hồ giả cho Core, adapter giả cho lưu trữ/thông báo và clock Windows thật cho thử tích hợp. Với bản A, chạy unit Rust/frontend, type-check và smoke bản release. Với B/C, chạy Rust và UI smoke tương ứng. Kiểm trên Windows 10 22H2 và Windows 11 x64, ít nhất một máy chuẩn và một cấu hình thấp, tài khoản chuẩn, tiếng Việt + tiếng Anh, light/dark/system. Các mốc clock được đo trên môi trường có tải ổn định. Dữ liệu thu gồm log ứng dụng, CSV và video/screenshot kiểm thử nếu cần. Sản phẩm không có tính năng chụp màn hình.

## Core và dữ liệu

| ID | Phạm vi | Kịch bản và kết quả mong đợi |
| --- | --- | --- |
| C01 | F01 | Giả lập 19:59, 20:00, 20:01. Một ID Pending, đủ 20 giây Active thì Completed một lần. Lấy delta có các mốc không đều và kiểm lượng thời gian. |
| C02 | F02 | Qua ngưỡng idle, app dừng tính tại cutoff suy ra. Lúc đọc, input thưa hơn 2 phút vẫn được tính với mặc định 5 phút. Thử tắt idle, wrap 32-bit, mốc input lùi và lỗi đọc. |
| C03 | F01–F03 | Trì hoãn ba lần liên tiếp. Mỗi lần tối thiểu 5 phút khả dụng, chỉ một ID và một lượt nhắc tự động. Lệnh cũ/sai ID, nhấp đúp và hai lệnh đồng thời không sinh trùng kết quả. Bỏ qua hủy ID. |
| C04 | F01–F02 | Dừng vô hạn, 30 phút, 60 phút và tiếp tục sớm. Kiểm mốc đúng hạn, sleep xen giữa, lock tới hạn và pause khi đang nghỉ. |
| C05 | F01–F02 | Tiêm clock đổi giờ tiến/lùi, đổi múi giờ, deadline trùng lock/suspend và chuỗi resume/unlock đảo thứ tự. Không tự hoàn thành nghỉ hay tăng thời gian làm từ giờ lịch. |
| C06 | F01, F07 | Đổi work/rest khi đang đếm, nhắc, snooze và nghỉ. Chu kỳ hiện tại giữ snapshot. Chu kỳ mới nhận cấu hình. Kiểm phạm vi, lỗi lưu và retry. |
| C07 | F03, F05 | Delay có guard fullscreen/idle. Recheck ngay trước khi hiện. Thử lỗi mở webview và lỗi hiển thị. Chỉ tính lượt nhắc khi trình bày thành công. |
| C08 | F03, F06 | Tiêu chuẩn tự thu sau 30 giây rồi hẹn lại. Không tăng snooze thủ công. Nghiêm ngặt tiếp tục hiển thị khi hợp lệ. Nghỉ ngay trong fullscreen hoặc idle mở một nhắc theo chủ ý. |

Nhóm hồi quy `logic_regressions` dùng đồng hồ giả, tín hiệu phiên giả và tệp tạm để kiểm tra hoãn trong lúc cảnh báo, xác nhận Khóa Windows, bảo toàn thời gian khi nhận lệnh, xóa thống kê giữa lượt nghỉ và bảo vệ schema mới. Chạy bằng `cargo test --locked -p eyepause-core --test logic_regressions`.
| D01 | F06 | Lượt nhắc trước nửa đêm, trì hoãn qua ngày và hoàn thành ngày sau. Kiểm ngày cohort, nghỉ chủ động, mẫu số 0, tuần bắt đầu thứ Hai và tỷ lệ 0–100%. |
| D02 | F06–F07 | Tiêm lỗi đĩa/ACL và crash trước/sau thay tệp. Mở lại một snapshot hợp lệ hoặc báo lỗi cục bộ. Kiểm schema mới hơn, tệp hỏng và nâng cấp từ bản cũ. |
| D03 | F06–F07 | Xóa dữ liệu trong lúc đếm và lúc có commit đang đợi. Giữ config, backup không hồi sinh lịch sử, hiệu ứng của lượt cũ không ghi lại số đã xóa. |
| D04 | F06, F09 | Kiểm payload cục bộ và log, chỉ có dữ liệu tổng hợp và cấu hình đã công bố. Kiểm lưu theo lô và retry có backoff khi ghi lỗi. |

## Windows và giao diện

| ID | Phạm vi | Kịch bản và kết quả mong đợi |
| --- | --- | --- |
| W01 | F02 | Lock/unlock, switch user/disconnect/reconnect và khởi chạy trong trạng thái tín hiệu chưa sẵn sàng. Không nhắc lúc khóa, không tính khoảng khóa, tiếp tục đúng phần còn lại. |
| W02 | F02 | Sleep, hibernate hoặc Modern Standby trên thiết bị phù hợp. Thử Working, Snoozed, Pending và Active. Thời gian ngủ không tính. Active trở Pending. Lặp ba lần mỗi trường hợp hỗ trợ. |
| W03 | F04 | Đóng dashboard, kiểm tray/core còn chạy, mở lại giữ trạng thái. Chạy đồng thời 10 lượt mở shortcut, cuối cùng chỉ một core có lock ghi. Restart Explorer, tray xuất hiện lại. Thoát làm sạch toàn bộ cửa sổ/tray. |
| W04 | F03, F05 | Video, trình chiếu, game borderless và exclusive nếu thiết bị hỗ trợ, maximize có taskbar và fullscreen ở monitor phụ. Đúng hành vi hoãn, không im mãi khi điều kiện đã hết. |
| W05 | F03 | Mở Notepad và gõ trong lúc lời nhắc tự động xuất hiện. Đo foreground HWND trước/sau, xác nhận toàn bộ ký tự thử ở lại Notepad với cả hai chế độ. Mở nhắc từ tray bằng bàn phím, Tab đến mọi hành động. |
| W06 | F04, F07 | Bật/tắt autostart ở tài khoản chuẩn, đăng xuất/đăng nhập và kiểm chỉ khởi động vào tray sau onboarding. Thử run path chứa dấu và khoảng trắng. |
| W06a | F04, F07 | Trên tài khoản thử, cập nhật từ v1.0.1 với autostart đã bật và mục Run bị mất. Bỏ chọn mở app sau khi cài. Kiểm mục `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\EyePause` trỏ đúng tới exe mới với `--background`. Lặp với tùy chọn tắt để xác nhận mục Run không được tạo. Nếu Windows Startup Apps đang tắt EyePause, xác nhận cập nhật không đổi trạng thái đó. Gỡ ứng dụng và kiểm mục Run được xóa. |
| U01 | F07–F08 | Onboarding mặc định/tùy chỉnh, sửa dữ liệu lỗi, reset theme theo hệ thống, đổi locale khi app đang chạy, thống kê chưa có dữ liệu. |
| U02 | F03, F08 | Đổi scale 100/125/150/200%, di chuyển qua màn hình với DPI khác nhau, taskbar ở cạnh khác. Cửa sổ nhắc nằm trong work area, chữ/nút không cắt. |
| U03 | F03, F08 | Tab, Enter, Esc phù hợp, Narrator đọc tên/giá trị và bảng tương đương, High Contrast, giảm chuyển động. Lấy tương phản mọi theme. Không đọc countdown mỗi giây. |
| U04 | F03, F06–F08 | Kiểm giao diện rỗng, lỗi đọc/ghi, độ dài bản dịch, vùng 36 DIP, biểu trưng ở 16/24/32 px, thanh tiêu đề và tooltip tray. |

## Hiệu năng và phát hành

| ID | Phạm vi | Kịch bản và kết quả mong đợi |
| --- | --- | --- |
| P01 | F04, F10 | Tray-only trước và sau UI, toàn cây process, cooldown 60 giây. Báo p95 RAM và CPU trung bình theo ngân sách. |
| P02 | F10 | Cold/warm start, open-from-tray, cùng mốc UI có thể thao tác. Kiểm size app/runtime theo byte. |
| P03 | F03, F10 | 100 vòng mở/đóng UI, thử nhắc khi dashboard đóng, đo frame và memory slope. Không cửa sổ hoặc process UI mồ côi. |
| P04 | F10 | Chạy bền 8 giờ và 24 giờ, workload lập lịch và checkpoint đối chiếu, thu CPU/RAM/handles, sự kiện lỗi, tỷ lệ thực thi timer và dữ liệu sau restart. |
| R01 | F07, F09–F10 | Cài offline với mạng bị ngắt, máy có/thiếu runtime nếu áp dụng. Chạy toàn bộ luồng MVP tài khoản chuẩn và xác minh outbound traffic do app khởi phát. |
| R02 | F06, F10 | Nâng cấp từ **bản đã phát hành liền trước** hoặc seed tương đương trước v1, khôi phục file khi migration lỗi. Gỡ với cả chế độ giữ/xóa dữ liệu. |
| R03 | F10 | Tải installer như người dùng thật, kiểm dung lượng, chữ ký và timestamp, SHA-256, tiêu đề publisher và trải nghiệm SmartScreen theo policy VM. |
| R04 | F09–F10 | Đối chiếu notice giấy phép, tệp phát hành, ngôn ngữ và bản Windows được công bố với ma trận đã chạy. |

[Ngân sách và giao thức đo](PERFORMANCE_BUDGET.md)
