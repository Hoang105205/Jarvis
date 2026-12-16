# Build và phát hành Jarvis

Dùng Windows x64, Rust stable với Cargo, Rustfmt và Clippy. Với Rust GNU cần GCC và windres (MSYS2 UCRT64). Với MSVC, mở Developer PowerShell có Windows SDK, rc.exe và bộ công cụ C++. Bản phát hành được build với Rust GNU trên Windows 10 x64. Để đóng gói cần thêm Inno Setup 6.

```powershell
git clone https://github.com/Hoang105205/Jarvis.git
cd Jarvis
cargo test --release --locked
cargo build --release --locked
.\target\release\jarvis.exe
```

## Phát hành thủ công

1. Đồng bộ phiên bản trong Cargo.toml, Cargo.lock, tools/Jarvis.iss, tools/release.ps1, assets/windows.rc, assets/desktop.manifest và đường dẫn tải. Kiểm tra giấy phép các thư viện trong THIRD-PARTY.txt. Nếu thay ảnh gốc, dùng tools/icon.ps1 tạo lại ICO.
2. Chạy `.\tools\release.ps1 -Compiler "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"`. Script kiểm tra định dạng, Clippy, test và build, sau đó ghi tệp vào dist.
3. Kiểm tra ZIP trên tài khoản thường. Mở Jarvis, tìm tệp thử, đổi tên và xóa tệp. Thử phím tắt, giao diện sáng tối, máy tính và khay hệ thống. Kiểm tra cả cài, nâng cấp và gỡ Setup trên máy thử trước khi phân phối rộng.
4. Đẩy commit đã kiểm tra lên main. Tạo GitHub Release tại đúng commit, đính kèm Setup, Portable và SHA256SUMS.txt. Tải lại và so sánh mã băm. Không thay tệp đã phát hành nếu mã đã đổi.

### Kiểm tra ô tìm kiếm trên nền kính

Bật hiệu ứng kính. Đặt Jarvis trước cửa sổ trắng, gõ `resume tiếng Việt`, rồi bôi đen một phần từ khóa. Lặp lại trên nền đen ở cả giao diện sáng và tối. Chữ, vùng chọn và con trỏ phải rõ trên cả hai nền. Kiểm tra trên cửa sổ thật vì ảnh minh họa không dùng ô nhập của Windows.

## Tổ chức mã

- src/disk.rs lập chỉ mục thư mục và theo dõi thay đổi.
- src/catalog.rs đọc các nguồn ứng dụng và lối tắt của Windows.
- src/intent.rs xử lý phép tính, đơn vị và truy vấn web.
- src/session.rs điều phối tìm kiếm và tùy chọn người dùng.
- src/main.rs, src/desktop.rs và src/view.rs xử lý cửa sổ, phím tắt, khay hệ thống và giao diện.
- src/bin/jarvis-cli.rs là tiện ích dòng lệnh độc lập.

Jarvis · Huy Hoang Luu
