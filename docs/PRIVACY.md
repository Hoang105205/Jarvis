# Dữ liệu trong Jarvis

Jarvis chạy bằng quyền của người dùng Windows hiện tại. Ứng dụng lập danh sách tên tệp và thư mục trong RAM. Trên ổ đĩa cố định, Jarvis theo dõi thay đổi tên và đường dẫn trong lúc chạy. Khi dùng tìm kiếm nội dung, ứng dụng đọc các tài liệu được hỗ trợ trên máy.

- Truy vấn tìm kiếm thông thường được xử lý trên máy. Khi chọn một kết quả web, trình duyệt nhận địa chỉ và từ khóa. Mở liên kết, ứng dụng hay shortcut có thể tạo kết nối mạng.
- Tìm trong dấu trang tắt mặc định. Khi bật, Jarvis đọc tên và URL dấu trang trong các hồ sơ trình duyệt được hỗ trợ.
- Chỉ khi mở mục Clipboard, Jarvis mới yêu cầu danh sách văn bản từ lịch sử clipboard của Windows. Enter chép lại mục đã chọn vào clipboard hệ thống.
- Cài đặt và các cặp từ khóa, đường dẫn bạn từng chọn được lưu dạng văn bản ở `%LOCALAPPDATA%\HuyHoangLuu\Jarvis\settings.json` hoặc `data\settings.json` của bản Portable. Chọn **Quên lựa chọn đã lưu** để xóa các cặp này.
- Jarvis không có tài khoản, theo dõi hành vi từ xa hay tải tự động bản cập nhật. Mục **Xem bản phát hành** mở GitHub.

Huy Hoang Luu · [Liên hệ qua GitHub](https://github.com/Hoang105205/Jarvis/issues). Không đăng thông tin nhạy cảm vào issue công khai.
