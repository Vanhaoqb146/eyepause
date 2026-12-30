# Thiết kế UI/UX

## Hai hướng khảo sát

| | A · Khoảng thở | B · Tĩnh sắc |
| --- | --- | --- |
| Bố cục | Cửa sổ 640×450 DIP, đồng hồ vòng lệch trái. Trạng thái, thời điểm nghỉ và hai hành động nằm bên phải. Kết quả trong ngày đặt ở một dải dưới. | Cửa sổ 420×500 DIP, vệt thời gian dạng thanh mảnh dưới đồng hồ chữ, hành động xếp dọc. Tập trung vào một luồng dùng với chuột hoặc bàn phím trong cửa sổ hẹp. |
| Chất liệu | Nền giấy sáng hơi xanh, đối lập bằng chữ than, xanh lá đậm cho hành động chính, số rõ nét. Có theme tối tương ứng. | Nền than pha lục, chữ sáng và chỉ báo mint. Theme sáng giữ bố cục hẹp. |
| Điểm mạnh | Dễ biết còn bao lâu, sắp nghỉ lúc nào và hôm nay đạt gì trong một lần nhìn. | Chiếm ít chiều ngang, phù hợp với người giữ app cạnh tài liệu. |
| Đánh đổi | Cần bố cục xếp dọc trên màn hình hẹp hoặc DPI cao. | Ít không gian cho thống kê vắn tắt và chuỗi tiếng Việt dài. Thêm thao tác nếu mở chi tiết. |

Đề xuất **A · Khoảng thở** cho MVP. A giữ đồng hồ vòng và sắc xanh dịu làm tín hiệu chính, đưa hành động ra khỏi vòng và ưu tiên vị trí nhất quán trong cửa sổ nhắc. Hai ảnh FocusFlow cung cấp tham chiếu về nhịp thị giác, typography và tương phản sáng/tối. Bố cục, dấu hiệu nhận diện và câu chữ của EyePause được thiết kế riêng cho nghỉ mắt. [Bản xem hai hướng và năm màn hình](visuals/ui-concepts.html)

## Năm màn hình

| Màn hình | Bố cục và tương tác |
| --- | --- |
| Onboarding | Một bước giải thích 20–20–20 bằng câu ngắn. Hai trường thời lượng có đơn vị, checkbox mở cùng Windows để trống. Hành động chính Bắt đầu dùng giá trị hiện tại. Lỗi gắn với từng trường và đưa focus vào trường lỗi. |
| Trang chính | Thanh tiêu đề tiêu chuẩn có tên EyePause, tiếp cận Thống kê và Cài đặt bằng bàn phím. Vòng đếm kèm trạng thái và giờ nghỉ dự kiến. Thay dự báo bằng nguyên nhân khi đang tạm dừng, idle hoặc fullscreen chờ. Tạm dừng/Tiếp tục và Nghỉ ngay đều thao tác được. Mở lại từ tray giữ trạng thái thật. |
| Cửa sổ nhắc | Khoảng 352×240 DIP, neo góc dưới phải work area của màn hình foreground, chừa ít nhất 16 DIP và dịch vào trong nếu cần. Dòng chính “Nhìn một điểm cách khoảng 6 mét”. Vòng lúc chờ hiển thị thời lượng nghỉ. Chỉ bắt đầu đếm khi chọn Bắt đầu nghỉ. Hai hành động còn lại là Để sau 5 phút và Bỏ qua. Sau khi bắt đầu, hiện thời gian và Kết thúc sớm. |
| Thống kê | Chuyển Hôm nay/Tuần này. Các chỉ số theo yêu cầu F06. Tuần có biểu đồ 7 cột cho lượt nghỉ hoàn thành, chú thích số thật và bảng ngày tương đương cho screen reader. Tỷ lệ dùng cả tử và mẫu. Khi chưa có lượt nhắc, dùng dấu gạch và giải thích bằng một câu. |
| Cài đặt | Ba nhóm Chu kỳ và nhắc, Giao diện, Dữ liệu. Lưu khi xác nhận và báo phạm vi áp dụng. Âm báo có chạy thử chủ động. Xóa thống kê xác nhận hai bước, báo lỗi nếu ghi thất bại. |

## Nhắc nhở và khả năng tiếp cận

- Chế độ Tiêu chuẩn thu cửa sổ chờ sau 30 giây và hẹn lại sau 5 phút. Chế độ Nghiêm ngặt duy trì cửa sổ gọn đến khi xử lý, vẫn tuân theo tạm dừng, lock và fullscreen. Dùng một âm hiệu ngắn đóng gói cục bộ nếu người dùng bật, tối đa một lần cho mỗi lượt nhắc. Đề xuất dùng âm báo hệ thống nếu chất lượng và hành vi phù hợp.
- Một lời nhắc tự hiện không đưa focus từ ứng dụng đang gõ. Phím điều hướng chỉ đi vào nếu người dùng chủ động mở từ tray hoặc tương tác với lời nhắc. Khi mở chủ động, focus vào hành động chính, thứ tự Tab theo thứ tự đọc. Tiếng đọc trợ năng chỉ thông báo thay đổi trạng thái quan trọng, không đọc số mỗi giây.
- Hiển thị ở 100%, 125%, 150% và 200% DPI. Hỗ trợ theme hệ thống và high contrast bằng token hệ thống khi bật. Tương phản chữ thường tối thiểu 4,5:1 và đồ họa tương tác 3:1. Focus ring 2 DIP, vùng bấm chính ít nhất 36 DIP. Dùng Segoe UI Variable với fallback Segoe UI, số dạng tabular. Giảm/chặn chuyển động theo thiết lập hệ thống.
- Dùng chuyển trạng thái 120–180 ms bằng opacity/translation nhẹ và làm mượt vòng chỉ khi cửa sổ đang hiển thị. Không chạy animation nền. Giữ tín hiệu trạng thái ở nhãn chữ và hình dạng đồng thời.

## Nhận diện và màu

Biểu trưng đề xuất là một vòng mở ở phía trên, ôm hai nét song song biểu thị tạm dừng. Logo chữ đi cùng dấu vòng mở trên onboarding. App icon dùng dấu trắng trên nền xanh đậm, bản tray đơn sắc có nét đủ dày ở 16 px, cặp sáng/tối và bản High Contrast. Bản xem chứa dấu nhận diện. Khi đóng gói, xuất ICO 16/24/32/48/256 px và kiểm tra tray tại 100–200% DPI.

| Vai trò | Sáng | Tối |
| --- | --- | --- |
| Nền cửa sổ | `#F4F7F2` | `#17201D` |
| Bề mặt nhóm | `#FFFFFF` | `#222D28` |
| Chữ chính | `#172A22` | `#EDF6F0` |
| Chữ phụ | `#475D53` | `#AEC3B7` |
| Hành động và vòng | `#21624D` | `#99D9BA` |
| Chữ trên hành động | `#FFFFFF` | `#17201D` |
