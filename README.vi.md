<div align="center">

# Discord Bot

<p>
  <img src="https://img.shields.io/badge/Version-v2.4.2-10B981?style=for-the-badge" alt="Version"/>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Edition_2024-DEA584?style=for-the-badge&logo=rust&logoColor=black" alt="Rust"/></a>
  <a href="https://github.com/serenity-rs/serenity"><img src="https://img.shields.io/badge/Serenity-0.12-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Serenity"/></a>
  <a href="https://tokio.rs/"><img src="https://img.shields.io/badge/Tokio-1.44-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Tokio"/></a>
  <a href="https://www.sqlite.org/"><img src="https://img.shields.io/badge/SQLite-WAL-003B57?style=for-the-badge&logo=sqlite&logoColor=white" alt="SQLite"/></a>
  <a href="https://www.docker.com/"><img src="https://img.shields.io/badge/Docker-Ready-2496ED?style=for-the-badge&logo=docker&logoColor=white" alt="Docker"/></a>
</p>

<p>
  <a href="README.md">English</a> · <strong>Tiếng Việt</strong>
</p>

</div>

---

## Hướng dẫn sử dụng lệnh

### Chung

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/help` | Mọi thành viên | Xem danh sách lệnh |
| `/ping` | Mọi thành viên | Xem độ trễ API, thời gian hoạt động và RAM |
| `/server` | Mọi thành viên | Xem thống kê tổng quan của server |
| `/userinfo [member]` | Mọi thành viên | Xem thông tin và avatar gốc của thành viên |

### Phòng Voice tạm

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/voice info` | Thành viên trong phòng | Xem trạng thái phòng voice hiện tại |
| `/voice claim` | Thành viên trong phòng | Nhận quyền chủ phòng khi chủ cũ đã rời đi |
| `/voice lock` | Chủ phòng | Khóa phòng voice |
| `/voice unlock` | Chủ phòng | Mở khóa phòng voice |
| `/voice hide` | Chủ phòng | Ẩn phòng voice khỏi danh sách kênh |
| `/voice show` | Chủ phòng | Hiện lại phòng voice cho mọi người |
| `/voice limit <count>` | Chủ phòng | Giới hạn số người vào phòng, nhập `0` để bỏ giới hạn |
| `/voice rename <name>` | Chủ phòng | Đổi tên phòng voice |

### Cấu hình Server

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/config view` | Manage Server | Xem toàn bộ cấu hình hiện tại |
| `/config language <lang> [reset_templates]` | Manage Server | Đổi ngôn ngữ bot giữa `en` và `vi` |
| `/config channels` | Manage Server | Chọn kênh `welcome`, `farewell`, `boost`, `roles` |
| `/config room-name <format>` | Manage Server | Đặt mẫu tên phòng voice mặc định chung bằng `{name}` và/hoặc `{number}` |
| `/config toggle <feature> <enabled>` | Manage Server | Bật hoặc tắt thông báo `welcome`, `welcome_dm`, `farewell`, `boost` |
| `/config clear <setting>` | Manage Server | Xóa cấu hình kênh đã lưu hoặc đặt lại mẫu tên phòng mặc định (`room_name`) |

### Quản lý kênh JTC (Join-to-Create)

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/jtc add [channel] [trigger_name] [category] [name_template] [limit] [locked] [hidden]` | Manage Server | Gắn kênh voice có sẵn hoặc để bot tự tạo kênh JTC mới với danh mục, mẫu tên (`{name}`, `{number}`), giới hạn người và trạng thái khóa/ẩn mặc định riêng |
| `/jtc edit <channel> [category] [clear_category] [name_template] [clear_name_template] [limit] [locked] [hidden]` | Manage Server | Chỉnh sửa cấu hình của một JTC đã tồn tại hoặc đặt lại danh mục/mẫu tên về mặc định |
| `/jtc remove <channel> [delete_channel]` | Manage Server | Gỡ cấu hình JTC (tùy chọn `delete_channel:true` để xóa luôn kênh voice trên Discord) |
| `/jtc list` | Manage Server | Xem toàn bộ danh sách JTC đang hoạt động (tối đa 25/server) và số phòng tạm đang mở |
| `/jtc clear` | Manage Server | Gỡ toàn bộ cấu hình JTC trong server |

### Tự chọn Role

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/roles panel [channel] [mode]` | Manage Roles | Tạo bảng chọn role dạng `reactions` hoặc `buttons` |
| `/roles add <role> <emoji> [label] [button_label] [message_id] [channel]` | Manage Roles | Gắn emoji với role vào bảng hoặc tin nhắn bất kỳ |
| `/roles remove [role] [emoji] [message_id]` | Manage Roles | Gỡ role hoặc emoji khỏi bảng |
| `/roles list` | Manage Roles | Xem tất cả liên kết emoji và role đang hoạt động |
| `/roles clear [message_id]` | Manage Roles | Xóa liên kết role của một tin nhắn hoặc toàn server |

### Quản lý Emoji

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/emoji list` | Manage Server | Xem danh sách token `{emoji_name}` có sẵn và tự tạo |
| `/emoji set <name> <emoji>` | Manage Server | Tạo hoặc cập nhật emoji để dùng bằng `{emoji_name}` |
| `/emoji remove <name>` | Manage Server | Xóa emoji tự tạo hoặc khôi phục emoji mặc định |
| `/emoji reset` | Manage Server | Khôi phục toàn bộ emoji về mặc định |

### Tùy chỉnh Template

| Lệnh | Quyền hạn | Mô tả |
| :--- | :--- | :--- |
| `/template edit <type>` | Manage Server | Mở form chỉnh nội dung, màu hex và ảnh banner |
| `/template button <type> <label>` | Manage Server | Đổi chữ trên nút chuyển hướng của thẻ welcome |
| `/template preview <type>` | Manage Server | Xem trước giao diện template (bao gồm cả bảng điều khiển phòng voice `jtc`) |
| `/template variables` | Manage Server | Xem danh sách biến động và token `{emoji_name}` |
| `/template reset <type>` | Manage Server | Khôi phục một hoặc toàn bộ template về mặc định |

---

## Điểm mới (Giao diện Components V2)

- **Panel phòng Voice JTC im lặng (`@silent`):** Bảng điều khiển và thông báo tự động chuyển chủ phòng được gửi kèm cờ `SUPPRESS_NOTIFICATIONS` (không kêu chuông/nhảy chấm đỏ) và tắt ping. Hai nút bật/tắt **Khóa/Mở khóa** và **Ẩn/Hiện** đặt nằm ngang ngay bên cạnh trạng thái trong khung `Container`, 6 nút còn lại (`Đổi tên`, `Giới hạn`, `Cấp quyền` / `Đuổi`, `Chuyển chủ`, `Nhận phòng`) xếp gọn 2 hàng `3 + 3` bên dưới.
- **Bảng chọn Role nút ngang (`/roles panel mode:buttons`):** Mỗi dòng role có nút bật/tắt nằm ngang ngay bên phải trong khung `Container` (tự động chuyển sang dàn hàng nút bên dưới khi vượt quá 10–11 role để luôn nằm trong giới hạn 40 components của Discord, hỗ trợ tối đa 25 role).
- **Thẻ hiện đại:** `Welcome`, `Welcome DM` và `/userinfo` dùng khung `Container` với avatar bo góc bên phải và nút link nằm ngang ở dòng cuối.
