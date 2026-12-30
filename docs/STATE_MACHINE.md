# Máy trạng thái

Core là nguồn thời gian duy nhất. Engine nhận một mốc monotonic trên mỗi sự kiện và tính delta từ mốc trước. Scheduler chờ deadline hoặc sự kiện Windows. Timer giao diện dùng snapshot để vẽ số còn lại và không phát sinh lượt nhắc.

## Mô hình

| Trạng thái hiển thị | Ý nghĩa |
| --- | --- |
| Working | Chu kỳ làm việc đang đếm. |
| Idle | Phiên khả dụng nhưng không có input quá ngưỡng. Lớp trạng thái này che Working hoặc Break Pending chưa bắt đầu. |
| Paused | Dừng thủ công vô hạn hoặc có hạn 30/60 phút. Che trạng thái bên dưới. |
| Pre Break | Cảnh báo đếm ngược trước lượt nghỉ. Nếu bị hoãn trong lúc hiển thị, cảnh báo được ẩn và chạy lại đủ thời lượng khi điều kiện cho phép. |
| Break Pending | Đã đến hạn hoặc người dùng yêu cầu nghỉ ngay. Một lượt nghỉ chờ hành động. Có thể hoãn việc hiển thị khi fullscreen. |
| Break Active | Người dùng đã bắt đầu nghỉ. Chỉ tính hoàn thành khi đủ thời lượng với session khả dụng. |
| Snoozed | Lượt nghỉ được dời. Cùng một ID được dùng cho tất cả lần trì hoãn. |
| Suspended | Máy sleep/hibernate, phiên lock/disconnect, hoặc cần chờ xác thực lại session khi khởi động/resume. Che các trạng thái khác. |

Lưu pha nghiệp vụ `Working | PreBreak | BreakPending | BreakActive | Snoozed` và các tín hiệu độc lập về khóa phiên, ngắt kết nối, sleep, tạm dừng, idle và fullscreen. Thứ tự ưu tiên hiển thị bắt đầu từ Suspended rồi Paused. Fullscreen, DND và ứng dụng loại trừ hoãn lời nhắc tự động, kể cả khi cảnh báo đã xuất hiện.

## Chuyển trạng thái

| Sự kiện | Điều kiện / thao tác | Kết quả |
| --- | --- | --- |
| Bắt đầu / chạy lại ứng dụng | Có onboarding hợp lệ. Chờ session sẵn sàng. | Tạo Working theo cấu hình hiện hành, bắt đầu ngay khi khả dụng. |
| Delta hợp lệ | Working, session khả dụng, không pause và chưa tới ngưỡng idle. | Trừ phần thời gian hợp lệ, cộng thời gian làm việc. Khi về 0 tạo một ID và chuyển Break Pending. |
| Nhắc sẵn sàng | Break Pending, không bị che, đủ điều kiện fullscreen. Lệnh Nghỉ ngay được phép bỏ qua điều kiện idle và fullscreen cho lần trình bày do người dùng yêu cầu. | Gọi hiệu ứng hiển thị một lần cho ID/lần trình bày. Chỉ tăng lượt nhắc/âm khi lần tự động đầu tiên hiện thành công. Không tính cửa sổ mở theo hành động nghỉ ngay. Nếu hiện lỗi, giữ Pending, báo qua tray và retry có backoff khi đủ điều kiện. |
| Idle / có input lại | Working hoặc Break Pending và không đang pause/suspend. | Cắt delta tính làm việc tại ngưỡng idle suy ra từ mẫu, giữ phần còn lại. Ẩn nhắc tự động đang chờ nếu cần, khôi phục cùng ID khi đủ điều kiện và người dùng quay lại. Tắt idle giữ toàn bộ thời gian awake ở phiên khả dụng. |
| Fullscreen vào/ra | Tự hoãn được bật, lời nhắc tự động đang chờ. | Ẩn/hoãn pop-up và âm khi vào. Khi ra, trình bày lại cùng ID nếu đủ điều kiện. Working và Snoozed tiếp tục đếm theo luật tương ứng. Không chặn nghỉ chủ động. |
| Nghỉ mắt ngay | Session khả dụng. | Từ Working, Paused hoặc Snoozed, chuyển sang Pending và hiển thị theo chủ ý. Tái dùng ID khi đã có lượt, gỡ pause nếu đang pause. Nếu đã Pending/Active, chỉ mở lại bề mặt hiện, không tạo lượt mới. |
| Bắt đầu nghỉ | Pending và ID đúng, session khả dụng, không pause. | Break Active với thời lượng đã chụp cho chu kỳ, dừng ghi nhận thời gian làm việc. Không phụ thuộc input trong lúc nhìn xa. |
| Để sau / Đóng lời nhắc đang chờ | Pending và ID đúng. | Snoozed 5 phút, tăng một lần trì hoãn. Đếm khi máy thức, phiên mở khóa và không pause, kể cả khi idle. Hết hạn chuyển Pending, đợi đủ điều kiện hiện lại. |
| Bỏ qua / Kết thúc sớm | Pending hoặc Active và ID đúng. | Tăng lượt bỏ qua phù hợp, hủy ID và bắt đầu Working mới với cấu hình mới nhất. |
| Hết thời gian nghỉ | Active và thời lượng được ghi nhận đã đủ. | Tăng hoàn thành đúng một lần, hủy ID và bắt đầu Working mới. |
| Tạm dừng / tiếp tục | Có thể dùng từ mọi pha còn phiên. | Đóng bề mặt nhắc, bảo toàn pha. Nếu đang Active, lượt bị gián đoạn về Pending và phải bắt đầu lại đủ thời lượng. Tiếp tục gỡ pause, kiểm lại idle/lock/fullscreen trước khi hiện. |
| Hết pause 30/60 phút | Deadline monotonic awake, bao gồm thời gian máy thức khi khóa. | Gỡ pause dù bị che bởi Suspended. Tiếp tục chỉ khi session khả dụng. Máy ngủ không ăn vào thời lượng pause. |
| Lock/disconnect/suspend | Nguồn Windows báo mất khả dụng. | Ẩn lời nhắc. Bảo toàn Working, Pending, Snoozed. Active trở về Pending cùng ID, không ghi hoàn thành. Cần bắt đầu lại đủ thời lượng. |
| Unlock/reconnect/resume | Đã đối chiếu được cả trạng thái nguồn và phiên. | Chỉ gỡ cờ tương ứng. Tái lấy mẫu idle và fullscreen, lập lịch từ phần thời lượng còn lại. Bỏ cờ power khi có resume, giữ trạng thái session chưa xác thực đến khi kiểm tra xong. |
| Đổi cấu hình | Hợp lệ và đã lưu. | Mốc work/rest đã chụp giữ nguyên đến chu kỳ mới. Idle, fullscreen, âm, theme và ngôn ngữ áp dụng cho lần đánh giá kế tiếp. |
| Thoát | Lệnh từ tray hoặc kết thúc phiên Windows. | Chặn lệnh mới, thử flush có giới hạn thời gian, hủy cửa sổ và adapter. Khi mở lại, tạo chu kỳ mới. |

## Đồng hồ và bất biến

- Chu kỳ và giờ làm dùng delta awake. Pause có hạn dùng deadline cùng clock. Giờ dự kiến trên UI chỉ là phép chiếu lịch khi Working, thay bằng trạng thái khi không thể dự báo. Đổi giờ lịch không chuyển máy trạng thái.
- Khi nhận lệnh người dùng, Core cập nhật phần thời gian đã trôi qua trong trạng thái cũ. Chỉ tick được kích hoạt chuyển pha theo thời hạn, để lệnh tạm dừng hoặc bỏ qua tại hạn được ưu tiên.
- Chế độ Khóa Windows chờ sự kiện khóa phiên xác nhận trong 5 giây. Sự kiện ngắt kết nối không xác nhận khóa. Thời gian nghỉ khóa máy tính từ sự kiện khóa đến mở khóa bằng đồng hồ monotonic awake. Nếu lời gọi thất bại hoặc hết hạn xác nhận, EyePause bỏ yêu cầu và không gán một lần khóa về sau cho lượt cũ.
- Idle được quan sát qua mẫu, không biết chính xác mọi khoảng input xen kẽ. Dùng lịch sử mẫu ngắn để tách phần delta tại cutoff có thể suy ra, chặn phần delta mơ hồ qua các khoảng mất mẫu dài. Tín hiệu đọc lỗi được đánh dấu không chắc chắn và được lấy lại, không tự động nhắc chừng nào session/tín hiệu idle bắt buộc chưa hợp lệ. Khi idle detector tắt, bỏ qua yêu cầu nguồn idle.
- Delta hoạt động chia ranh giới khi vượt deadline để cập nhật đúng cửa sổ thời gian. Break Pending và Snoozed vẫn cộng thời gian làm việc đủ điều kiện, trong khi countdown làm việc đã dừng. Khi lệnh lock/suspend trùng deadline hoàn thành, xử lý chặn phiên trước để không ghi hoàn thành nhầm. Với sự kiện còn lại cùng mốc, xử lý cờ an toàn phiên → lệnh người dùng hợp lệ → deadline → hiệu ứng hiển thị.
- Một lần nhắc chỉ có một ID, một cửa sổ, và tối đa một kết quả hoàn thành/bỏ qua. Bấm lặp hoặc nhận completion sau khi ID bị hủy là no-op. Báo thành công khi cửa sổ hiển thị sau khi đã kiểm lại ID và điều kiện. Cấu hình âm thanh có hiệu lực với lần phát kế tiếp.
- Thời điểm tạo lượt, lần hiển thị đầu tiên và hiệu ứng đóng do Core điều phối. Ở chế độ tiêu chuẩn, tự thu lời nhắc chưa được đụng đến sau 30 giây hiển thị và hẹn lại sau 5 phút, không tăng bộ đếm trì hoãn thủ công. Chế độ nghiêm ngặt giữ lời nhắc chủ động đến khi xử lý hoặc có điều kiện chặn. Cả hai tiếp tục ưu tiên lock, pause và fullscreen.
