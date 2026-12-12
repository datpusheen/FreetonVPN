# User-Friendly README (v3.4.0) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rewrite the repository root `README.md` so everyday Windows users immediately understand Freeton VPN v3.4.0's features, installation, and troubleshooting, while keeping system architecture, project structure, and build instructions cleanly organized at the bottom.

**Architecture:** Restructure `README.md` into two clearly separated halves divided by `---`: an approachable, jargon-free Vietnamese user guide on top (hero + download CTA, need-based features, 3-step setup with SmartScreen guidance, Browser Extension summary, and FAQ) and a developer-oriented bottom half (concise v3.4.0 architecture summary, collapsible `<details>` blocks for project structure and build steps, and legal disclaimer).

**Tech Stack:** GitHub Flavored Markdown + HTML `<details>`/`<summary>` blocks, PowerShell verification check.

**Spec:** `docs/superpowers/specs/2026-12-12-readme-user-friendly-design.md`

## Global Constraints
- Edit ONLY `README.md` at the repository root (do not modify `website/`, `browser-extension/README.md`, or any application source code).
- Do not create any extra documentation files.
- Keep the entire `README.md` in Vietnamese, matching the desktop UI.
- Use only existing image assets (`website/assets/images/logo.png`); do not insert fake or non-existent screenshots.
- Keep all technical jargon (`SRP`, `OpenPGP`, `IcmpSendEcho`, `tunnel.dll`, `wireguard.dll`, Named Pipe NDJSON, Rust crate names) out of the user-facing top half.
- Ensure every relative file link (`website/assets/images/logo.png`, `version-rust.json`, `browser-extension/README.md`, `rust/scripts/build_windows.ps1`, `rust/installer/freeton.nsi`, `.github/workflows/static.yml`) resolves to an existing path and matches v3.4.0 behavior.

## Review Focus
1. **Broken relative links or logo path:** Every local link/image in `README.md` resolves to a real file in `e:\proton-node-checker`.
2. **Stale v3.0.0 / `egui` descriptions in active user copy:** Top half strictly describes v3.4.0 (Flutter Material 3 + 3D globe, Cloudflare WARP/WARP+ without Proton account, Game Mode for VALORANT/Minecraft/Roblox, LAN bypass, SmartScreen note).
3. **Broken `<details>` Markdown rendering on GitHub:** Every `<details><summary>...</summary>` block includes a blank line before Markdown tables/lists/code blocks and a matching closing `</details>`.
4. **Technical jargon leaking into top half:** User-facing half avoids internal crate names, DLL filenames, IPC transport protocols, and Win32 API symbols.
5. **Inaccurate architecture/build details at the bottom:** Bottom half correctly documents `FreetonVPN.exe` (Flutter) <-> `freeton-bridge.exe` (stdin/stdout NDJSON) <-> `FreetonVPNService.exe` (Named Pipe) <-> `WireGuardNT`, notes `rust/freeton-app/` as legacy `egui`, and lists Flutter SDK + Rust MSVC + VS Build Tools + Go + Git + NSIS 3 as Windows build prerequisites.

---

### Task 1: Rewrite `README.md` and verify structure, links, and accuracy

**Files:**
- Modify: `README.md:1-84`
- Verify against (read-only): `version-rust.json`, `rust/scripts/build_windows.ps1`, `rust/installer/freeton.nsi`, `browser-extension/README.md`, `website/assets/images/logo.png`, `.github/workflows/static.yml`

**Interfaces:**
- Produces: Complete `README.md` containing:
  1. Top hero block (`website/assets/images/logo.png` centered, product summary, Windows 10/11 64-bit & Browser badges, direct download links to GitHub Releases and `version-rust.json`).
  2. `## Freeton VPN làm được gì?` grouped by user needs (Lướt web riêng tư với Proton Free hoặc Cloudflare WARP/WARP+ không cần tài khoản; Chơi game ổn định hơn với Game Mode cho VALORANT, Minecraft, Roblox; Dùng hằng ngày mượt mà với giao diện 3D Material 3, 4 bảng màu, chạy khay hệ thống không hỏi UAC, cho phép mạng LAN nội bộ, tự cập nhật kiểm tra an toàn).
  3. `## Bắt đầu trong 3 bước` (Tải & cài `FreetonVPN-Setup-x64.exe` kèm lưu ý Windows SmartScreen → Chọn Proton hoặc bật Cloudflare WARP → Bấm kết nối / thử Game Mode; kèm hướng dẫn gỡ cài đặt sạch).
  4. `## Chỉ muốn dùng trên trình duyệt?` (tóm tắt Browser Extension cho Chrome/Edge/Firefox, nêu rõ chỉ bảo vệ trong trình duyệt, link sang `browser-extension/README.md`).
  5. `## Câu hỏi thường gặp (FAQ)` (5 câu hỏi thực tế: miễn phí, cần tài khoản Proton không, cảnh báo SmartScreen, Game Mode & mạng LAN, gỡ cài đặt).
  6. Horizontal rule `---` followed by `## Dành cho lập trình viên (Kỹ thuật & Kiến trúc)`:
     - `### Kiến trúc tổng quan (v3.4.0)`: concise text flow `FreetonVPN.exe (Flutter M3)` ↔ `freeton-bridge.exe (Rust, stdin/stdout NDJSON)` ↔ `FreetonVPNService.exe (Windows Service, Named Pipe)` ↔ `WireGuardNT (tunnel.dll + wireguard.dll)`.
     - `<details><summary>Cấu trúc dự án</summary>` table covering `flutter/`, `rust/freeton-core/`, `rust/freeton-bridge/`, `rust/freeton-service/`, `rust/freeton-app/` (legacy), `rust/scripts/build_windows.ps1`, `rust/installer/freeton.nsi`, `version-rust.json`, `version.json` (legacy), `browser-extension/`, `website/`, `docs/`, `archive/`, `dist/`.
     - `<details><summary>Tự build & đóng gói từ mã nguồn</summary>` covering Windows Desktop (`flutter` SDK, Rust `stable-x86_64-pc-windows-msvc` + VS Build Tools C++ & WinSDK, Go, `git`, NSIS 3, command `powershell -NoProfile -ExecutionPolicy Bypass -File .\rust\scripts\build_windows.ps1` and its 4 stages/outputs) and Browser Extension (`npm ci --prefix .\browser-extension` + `.\browser-extension\build.ps1`).
  7. `## Tuyên bố pháp lý` at the very end.

- [ ] **Step 1: Verify target paths and current version metadata before writing**

Run:
```powershell
Test-Path website/assets/images/logo.png, version-rust.json, browser-extension/README.md, rust/scripts/build_windows.ps1, rust/installer/freeton.nsi, .github/workflows/static.yml
```
Expected: All return `True` (`6` `True` lines), and `version-rust.json` is `"3.4.0"`.

- [ ] **Step 2: Write the new user-friendly `README.md`**

Overwrite `README.md` with the structured two-half layout defined in the **Interfaces** block above, ensuring blank lines inside `<details>` before/after Markdown blocks, clear everyday Vietnamese on top, and zero internal technical jargon above `---`.

- [ ] **Step 3: Run automated link, tag, and content checks on `README.md`**

Run:
```powershell
$content = Get-Content -Raw -Encoding UTF8 .\README.md
$links = [regex]::Matches($content, '!?\[[^\]]+\]\(([^)#]+)(?:#[^)]+)?\)|<img[^>]+src="([^"]+)"') |
  ForEach-Object { if ($_.Groups[1].Value) { $_.Groups[1].Value } else { $_.Groups[2].Value } } |
  Where-Object { $_ -and $_ -notmatch '^https?://' }
$missing = $links | Where-Object { -not (Test-Path -LiteralPath $_) }
$openDetails = ([regex]::Matches($content, '<details>')).Count
$closeDetails = ([regex]::Matches($content, '</details>')).Count
$topHalf = ($content -split "`r?`n---`r?`n", 2)[0]
$leakedTerms = @('eframe', 'egui', 'IcmpSendEcho', 'tunnel\.dll', 'wireguard\.dll', 'Named Pipe', 'NDJSON', 'OpenPGP', 'SRP') |
  Where-Object { $topHalf -match $_ }
[pscustomobject]@{
  LocalLinksChecked = @($links).Count
  MissingPaths = ($missing -join ', ')
  OpenDetails = $openDetails
  CloseDetails = $closeDetails
  HasV340 = ($content -match '3\.4\.0')
  LeakedTopTerms = ($leakedTerms -join ', ')
}
```
Expected:
- `LocalLinksChecked` > 0
- `MissingPaths` is empty
- `OpenDetails` equals `CloseDetails` (`2`)
- `HasV340` is `True`
- `LeakedTopTerms` is empty

- [ ] **Step 4: Visually inspect rendered Markdown structure in `README.md` and check `git status`**

Read the complete `README.md` and run `git status` to verify only `README.md` (plus spec and plan files) were modified/created and no unintended files were touched.

- [ ] **Step 5: Commit the spec, plan, and updated `README.md`**

```powershell
git add docs/superpowers/specs/2026-12-12-readme-user-friendly-design.md docs/superpowers/plans/2026-12-12-readme-user-friendly.md README.md
git commit -m "docs: rewrite README for everyday users and move tech details to bottom"
```
