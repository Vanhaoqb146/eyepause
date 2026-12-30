# Chiến lược phát hành

## Đích phát hành

| Hạng mục | Đề xuất |
| --- | --- |
| Máy mục tiêu | Windows 11 x64 trên bản Windows hiện còn được hỗ trợ khi phát hành. Kiểm tương thích riêng Windows 10 22H2 x64. Chốt build/edition cụ thể trước RC, kiểm trên máy thật hoặc VM. |
| Bản chính | NSIS EXE x64, per-user. Người dùng chuẩn có thể cài, chạy, cập nhật và gỡ EyePause. MSI dành cho triển khai tổ chức nếu có nhu cầu. |
| Xử lý WebView2 nếu chọn A | Bản app nhẹ kiểm runtime trước cài, với máy thiếu runtime hiển thị hướng dẫn dùng bản offline đầy đủ. Bản offline cho máy thiếu runtime mang Evergreen Standalone Installer hoặc cung cấp cùng runtime offline theo điều khoản Microsoft. Thử cài user thường và mạng tắt thật. Ghi kích thước riêng cho bản offline. |
| Bản portable | Đánh giá sau MVP. Nếu có, xác định rõ phụ thuộc runtime, lưu dữ liệu và hành vi autostart trước khi quảng bá. |
| Phiên bản | `0.x.y` cho bản thử nghiệm. RC dùng `1.0.0-rc.N` trước `1.0.0`. Phiên bản app, tên tệp và metadata phải truy được đến tag/commit. |
| Kênh | Trang tải trên lepcodeai.com kèm hệ điều hành hỗ trợ, tên publisher, kích thước, notes, hướng dẫn runtime và SHA-256 cho từng tệp. |

Vòng đời Windows 10 Home/Pro kết thúc 14/10/2025. Microsoft công bố cập nhật Edge/WebView2 cho Windows 10 22H2 đến ít nhất tháng 10/2028. Kiểm tra tương thích ứng dụng là cam kết riêng theo ma trận EyePause. [Windows 10 lifecycle](https://learn.microsoft.com/en-us/lifecycle/products/windows-10-home-and-pro), [Edge và WebView2 lifecycle](https://learn.microsoft.com/en-us/DeployEdge/microsoft-edge-support-lifecycle), [Phân phối WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution), [Tauri Windows Installer](https://v2.tauri.app/distribute/windows-installer/)

## Cài đặt và nâng cấp

1. Cài theo user, kiểm đường dẫn chứa unicode/khoảng trắng. Sau cài mở onboarding khi người dùng chọn. Chỉ tạo mục Run cho autostart sau khi bật tính năng. Bản offline đầy đủ phải qua tình huống có và thiếu WebView2 nếu nền tảng yêu cầu.
2. Lúc nâng cấp, yêu cầu đóng bản đang chạy, kiểm trạng thái lock dữ liệu và đợi flush. Giữ app ID, publisher và thư mục dữ liệu. Migration đọc tối thiểu bản phát hành trước đó và lỗi phải cho phép khôi phục dữ liệu từ backup.
3. Khi gỡ, dừng tiến trình, bỏ shortcut, mục Run và file cài đặt/installer. Đề xuất giữ cấu hình/thống kê mặc định và cung cấp lựa chọn rõ để xóa dữ liệu cá nhân của EyePause. Runtime Evergreen dùng chung do hệ thống quản lý.
4. MVP cập nhật thủ công qua trang tải. Nếu thêm updater sau này, dùng cơ chế ký metadata/gói theo framework, xác minh nguồn, chọn quyền mạng minh bạch và kiểm offline vẫn chạy được.

## CI và xác minh gói

- Pull request chạy pipeline Windows x64 với bản build khóa phiên bản. Trước release chạy format, lint, type-check nếu có frontend, unit/integration, build release và smoke test installer. Pin GitHub Actions bên thứ ba theo commit SHA đầy đủ, cấp token read-only mặc định. Môi trường ký riêng chỉ mở cho tag được duyệt. [GitHub Actions secure use](https://docs.github.com/en/actions/reference/security/secure-use)
- Trước khi công bố, ký Authenticode cho app và installer theo publisher đã xác minh, timestamp và kiểm chữ ký sau khi đóng gói. Sử dụng Artifact Signing nếu chủ dự án đáp ứng điều kiện, hoặc chứng thư code signing từ nhà cung cấp phù hợp. Kiểm trải nghiệm SmartScreen và tên publisher trên tệp tải mới có Mark of the Web. [SmartScreen và chữ ký](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
- Tạo SHA-256 từ chính file đã ký và đã upload, lưu manifest và xác minh lại từ bản tải thử. Công bố cùng chuyển đổi schema, hướng dẫn cài offline, yêu cầu runtime và notices cho mọi thành phần phân phối. Phát hành cần quyết định giấy phép EyePause riêng với việc miễn phí tải.
