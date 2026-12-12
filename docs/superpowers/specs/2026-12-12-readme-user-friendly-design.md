# Thiết kế viết lại README thân thiện cho người dùng phổ thông (v3.4.0)

**Nhánh:** `master` · **Ngày:** 2026-12-12 · **Quy mô:** Thay đổi nhỏ

## Mục tiêu & Lý do
Cập nhật [README.md](../../../README.md) ở gốc repo theo hướng thân thiện, dễ hiểu cho **người dùng Windows phổ thông** (vào repo là nắm được công dụng, tải về cài và dùng ngay), đồng thời đẩy toàn bộ nội dung **kiến trúc, cấu trúc mã nguồn và hướng dẫn tự build** xuống phần cuối trang. Đồng bộ hoàn toàn nội dung README từ bản `v3.0.0` (Rust `egui` cũ) lên đúng thực tế **v3.4.0** hiện tại.

## Phạm vi đạt được (Goals)
1. **Nửa trên dành cho người dùng phổ thông (ngôn ngữ đời thường, không nhồi thuật ngữ kỹ thuật):**
   - Phần đầu dùng logo hiện có (`website/assets/images/logo.png`), mô tả ngắn gọn và nút/link tải bộ cài Windows x64 mới nhất (`FreetonVPN-Setup-x64.exe`).
   - Nhóm tính năng nổi bật theo nhu cầu thực tế: lướt web riêng tư (Proton VPN Free + Cloudflare WARP/WARP+ không cần tài khoản), chơi game ổn định hơn (Game Mode đo ping thật cho VALORANT, Minecraft, Roblox), trải nghiệm hằng ngày (giao diện Material 3 với địa cầu 3D, không hỏi UAC khi bật/tắt, giữ truy cập mạng LAN nội bộ, tự cập nhật an toàn).
   - Hướng dẫn **Cài đặt & Sử dụng trong 3 bước** (nêu rõ 2 lựa chọn đăng nhập Proton hoặc bật nhanh Cloudflare WARP, kèm lưu ý vượt cảnh báo Windows SmartScreen khi mở bộ cài lần đầu).
   - Một mục gọn riêng cho **Browser VPN Extension** (Chromium & Firefox) giải thích rõ khác biệt với bản Desktop (chỉ bảo vệ lưu lượng trong trình duyệt, không tạo tunnel toàn máy).
   - Mục **Câu hỏi thường gặp (FAQ)** trả lời ngắn 4–5 thắc mắc phổ biến (miễn phí, tài khoản Proton vs WARP, SmartScreen, Game Mode/LAN, gỡ cài đặt sạch).
2. **Nửa dưới dành cho lập trình viên (tách sau đường phân cách rõ ràng ở cuối trang):**
   - Tóm tắt **Kiến trúc hệ thống** theo đúng thực tế v3.4.0 (`FreetonVPN.exe` Flutter M3 ↔ `freeton-bridge.exe` qua stdin/stdout NDJSON ↔ `FreetonVPNService.exe` qua Named Pipe ↔ `WireGuardNT` `tunnel.dll` + `wireguard.dll`).
   - Dùng thẻ thu gọn `<details>` cho **Cấu trúc dự án** (ghi nhận `rust/freeton-app/` là UI `egui` cũ giữ tham khảo) và **Hướng dẫn tự build & đóng gói** (`rust/scripts/build_windows.ps1` gồm Flutter SDK, Rust, VS Build Tools, Go, NSIS 3; và build Browser Extension).
   - Kết thúc ở đáy trang bằng **Tuyên bố pháp lý**.

## Ngoài phạm vi & Ràng buộc (Non-goals & Constraints)
- **Không sửa** `website/`, `browser-extension/README.md`, hoặc bất kỳ mã nguồn nào trong `flutter/`, `rust/`, `browser-extension/`.
- **Không tạo** thêm file tài liệu mới (mọi nội dung nằm trong `README.md`).
- **Không chèn** ảnh chụp màn hình giả hoặc liệt kê tính năng chưa có; chỉ dùng logo hiện có trong repo.
- **Giữ tiếng Việt** thống nhất với giao diện app và `README.md` hiện tại.
- Mọi đường dẫn tương đối (`version-rust.json`, `browser-extension/README.md`, `rust/scripts/build_windows.ps1`, `rust/installer/freeton.nsi`, `.github/workflows/static.yml`, `website/assets/images/logo.png`) phải khớp chính xác với cây thư mục hiện tại.

## Phương án đã cân nhắc
- **Đã chọn — Hướng 2 (Thân thiện + FAQ + Thu gọn kỹ thuật ở cuối):** Xử lý trọn vẹn rào cản của người dùng phổ thông (SmartScreen, WARP không cần nick Proton, khác biệt với extension) ở nửa trên và giữ nửa dưới gọn gàng bằng `<details>`.
- **Loại — Hướng 1 (Landing-page tối giản):** Đọc nhanh nhưng bỏ trống phần giải đáp khúc mắc phổ biến khi người mới tự cài trên Windows.
- **Loại — Hướng 3 (Tách `docs/DEVELOPMENT.md` riêng):** Phát sinh thêm file phải bảo trì đồng bộ và tách khỏi chính `README.md`.

## Phần để lại cho bước triển khai
Cách diễn đạt chi tiết, trình bày badge/bảng/callout cho dễ đọc trên GitHub và rà soát lại mọi đường dẫn trong [README.md](../../../README.md).
