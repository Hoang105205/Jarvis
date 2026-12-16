# Jarvis · Cài đặt và sử dụng

**Huy Hoang Luu** · Windows 10 22H2 và Windows 11 trên máy x64

## 1. Chọn bản tải

Mở https://github.com/Hoang105205/Jarvis/releases/latest và xem mục **Assets**.

- Chọn **Jarvis-Setup-2.0.0-x64.exe** để cài cho tài khoản hiện tại. Có thể bật tùy chọn khởi động cùng Windows.
- Chọn **Jarvis-Portable-2.0.0-x64.zip** để chạy trực tiếp sau khi giải nén. Giữ nguyên tệp portable.flag để cài đặt nằm cạnh ứng dụng.
- Tệp Source code dành cho lập trình viên.

Tải thêm SHA256SUMS.txt. Trong thư mục tải xuống, mở PowerShell và chạy lệnh tương ứng.

```powershell
Get-FileHash .\Jarvis-Setup-2.0.0-x64.exe -Algorithm SHA256
Get-FileHash .\Jarvis-Portable-2.0.0-x64.zip -Algorithm SHA256
```

So sánh với dòng đúng tên tệp. Nếu khác, không chạy tệp. Mã băm giúp kiểm tra tệp tải về nhưng không thay thế chữ ký nhà phát hành. Bản này chưa ký số. Không tắt Defender nếu nhận cảnh báo.

## 2. Mở lần đầu

Thoát launcher cũ ở khay hệ thống. Cài Setup và chọn **Open Jarvis**, hoặc giải nén ZIP vào thư mục có quyền ghi và chạy **Jarvis.exe**. Mặc định Jarvis tìm trên các ổ đĩa cố định mà tài khoản có thể đọc. Trong lúc quét, một số tệp chưa xuất hiện. Chờ dòng trạng thái kết thúc trước khi kết luận thiếu kết quả.

Gõ tên ứng dụng, tệp hoặc thư mục. Không cần gõ dấu tiếng Việt. Dùng ↑ và ↓ để chọn, Enter để mở. Bấm Ctrl + Enter để hiện vị trí trong Explorer. Chỉ mở tệp bạn tin cậy.

### Kéo thả tệp trong bản phát triển sau v2.0.0

1. Mở ứng dụng đích ở vùng nhận tệp. Nhấn **Alt + Space** rồi gõ tên tệp.
2. Kiểm tra đường dẫn. Giữ chuột trái trên dòng kết quả và kéo ra ngoài. Jarvis tạm ẩn.
3. Thả vào vùng đính kèm hoặc vùng tải lên. Ứng dụng nhận quyết định có tải lên ngay hay chờ xác nhận. Jarvis giữ nguyên tệp gốc. Nhấn **Esc** trước khi thả để hủy.

Mỗi lần kéo một tệp. Nếu con trỏ báo không cho thả, thử vùng nhận tệp khác. Một số trang chỉ hỗ trợ nút chọn tệp. Cửa sổ chạy với quyền quản trị có thể chặn thao tác từ Jarvis.

## 3. Dùng bàn phím

| Phím | Tác dụng |
| --- | --- |
| Alt + Space | Hiện hoặc ẩn Jarvis khi ứng dụng đang chạy |
| Ctrl + A | Chọn toàn bộ nội dung ô tìm kiếm |
| Page Up / Page Down | Lùi hoặc tiến tối đa năm kết quả |
| Ctrl + 0 | Về trang chính và xóa truy vấn |
| Ctrl + 1 | Ứng dụng |
| Ctrl + 2 | Tệp gần đây hoặc lọc tìm tệp và thư mục |
| Ctrl + 3 | Cài đặt Windows và thao tác hệ thống |
| Ctrl + 4 | Lịch sử văn bản của clipboard Windows |
| Tab / Shift + Tab | Chuyển nhóm |
| Ctrl + , | Giao diện, phím tắt, dấu trang và ổ đĩa |
| F5 | Quét lại |
| Esc | Ẩn xuống khay |
| Alt + F4 | Thoát Jarvis |

Bấm biểu tượng Jarvis cạnh đồng hồ để mở lại. Bấm chuột phải để thoát. Nếu Alt + Space đã bị chiếm, di chuột lên biểu tượng để xem phím đang dùng. Jarvis có thể chuyển sang Ctrl + Alt + Space hoặc Ctrl + Space. Muốn mở ẩn từ terminal, dùng `.\Jarvis.exe --background`.

## 4. Tìm đúng thứ cần mở

- **Tên tệp** · Gõ `hop dong .pdf .docx`. Dấu chấm lọc đuôi tệp. Có thể chọn nhiều đuôi.
- **Nội dung** · Gõ `in: ngân sách` hoặc `nd: ngân sách`. Jarvis đọc theo yêu cầu các tệp văn bản, mã nguồn và nội dung XML trong DOCX, XLSX, PPTX. Tìm nội dung không hỗ trợ PDF, tệp quét ảnh hoặc mã hóa. Để tránh khóa máy, mỗi lượt có giới hạn thời gian, dung lượng và số kết quả. Kết quả có thể chưa đầy đủ.
- **Đường dẫn** · Thử `%APPDATA%` hoặc `~\Downloads`.
- **Máy tính** · Thử `sqrt(144)`, `2^10`, `255 to hex`, `10 km to mi`, `37 c to f`. Enter sao chép kết quả.
- **Web** · Dùng `yt`, `maps`, `gh` hoặc `wiki` kèm từ khóa. Chỉ mở trình duyệt khi bạn chọn kết quả web.
- **Dấu trang** · Bật trong cài đặt để tìm trong Chrome, Edge, Brave, Cốc Cốc và Vivaldi.
- **Nguồn điện** · Jarvis mở hộp thoại Windows để bạn chọn và xác nhận thao tác.
- **CLI** · Trong thư mục ứng dụng chạy `.\jarvis-cli.exe q --in "D:\Tai lieu" --files --json bao cao .pdf`. CLI tự quét phạm vi đã chỉ định. Không có --in thì quét các ổ cố định. Có thể dùng --folders, --exact và -n. Mã thoát 0 nếu có kết quả, 1 nếu trống, 2 nếu sai cú pháp.

## 5. Xử lý sự cố

Không thấy tệp? Kiểm tra bộ lọc, ổ đĩa được bật và quyền truy cập. Thay đổi danh sách ổ có hiệu lực sau khi thoát và mở lại Jarvis. Nhấn F5 nếu hệ thống bỏ lỡ thay đổi. Ứng dụng bỏ qua mục ẩn, mục hệ thống và không đi sâu vào thư mục chuyển hướng. Không quét ổ mạng. Chỉ mục trong RAM được tạo lại mỗi lần chạy.

Nếu giao diện khó đọc, tắt hiệu ứng kính. Nếu clipboard trống, kiểm tra Win + V. Trước khi gửi báo lỗi, che tên tệp và dữ liệu riêng tư.

## 6. Cập nhật hoặc gỡ

### Đã cài bằng Setup

1. Tải **Jarvis-Setup-2.0.0-x64.exe** từ [Releases](https://github.com/Hoang105205/Jarvis/releases/latest) và kiểm tra mã băm như bước 1.
2. Mở bộ cài bằng tài khoản Windows đã dùng trước đó. Bấm **Install**. Setup dùng lại thư mục cũ và đóng bản Jarvis trong thư mục đó. Giữ các tùy chọn khởi động cùng Windows và lối tắt nếu bạn vẫn muốn dùng.
3. Chọn **Open Jarvis** rồi **Finish**. Kiểm tra phiên bản trong **Settings → Apps**. Giao diện, phím tắt và lựa chọn tìm kiếm vẫn lưu trong `%LOCALAPPDATA%\HuyHoangLuu\Jarvis`.

Nếu Setup yêu cầu thoát, hãy đóng Jarvis từ khay hệ thống và thử lại. Điều này có thể xảy ra khi một bản Portable đang chạy từ thư mục khác. Tệp cập nhật là **Jarvis-Setup**. Mở riêng **Jarvis.exe** chỉ khởi chạy ứng dụng.

### Đang dùng Portable

Thoát Jarvis ở khay hệ thống. Giải nén toàn bộ ZIP mới vào đúng thư mục cũ và cho phép thay tệp trùng tên. Giữ `portable.flag` và thư mục `data`, sau đó mở **Jarvis.exe**. Setup và Portable lưu tùy chọn ở hai nơi riêng biệt.

### Gỡ ứng dụng

Chọn **Settings → Apps → Jarvis → Uninstall** hoặc xóa thư mục Portable. Muốn xóa cả tùy chọn cục bộ của bản cài, xóa thư mục `%LOCALAPPDATA%\HuyHoangLuu\Jarvis` sau khi thoát.
