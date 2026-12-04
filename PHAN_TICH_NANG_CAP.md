# Phân tích nâng cấp — Henry Chat Pro v3.0.0

> Tài liệu chỉ phân tích, **không thay đổi production code**. Mọi tham chiếu dạng `file:dòng` dựa trên commit `b0cfd24` (nhánh `main`).
> Quy ước: ✅ = đã xác nhận bằng code/lệnh; ⚠️ = suy luận từ code, cần xác minh thực tế trên Windows.

## Mục lục

0. [Tóm tắt nhanh (Top 5)](#0-tóm-tắt-nhanh-top-5)
1. [Kết quả kiểm tra build](#1-kết-quả-kiểm-tra-build)
2. [Bản đồ kiến trúc](#2-bản-đồ-kiến-trúc)
3. [Bug đã xác nhận](#3-bug-đã-xác-nhận)
4. [Tính năng dang dở / stub](#4-tính-năng-dang-dở--stub)
5. [Bảo mật](#5-bảo-mật)
6. [Code health](#6-code-health)
7. [Roadmap P0/P1/P2](#7-roadmap-p0p1p2)
8. [Sprint sửa lỗi đầu tiên (5 hạng mục)](#8-sprint-sửa-lỗi-đầu-tiên-5-hạng-mục)
9. [Kế hoạch cập nhật: Bảo mật · Chạy nhẹ · Mượt](#9-kế-hoạch-cập-nhật-bảo-mật--chạy-nhẹ--mượt)
10. [Tiến độ thực hiện](#10-tiến-độ-thực-hiện-cập-nhật-2026-11-22)
11. [Kế hoạch nâng cấp theo nhánh hiện tại](#11-kế-hoạch-nâng-cấp-theo-nhánh-hiện-tại)
12. [Cài đặt và phát hành Windows 3.1](#12-cài-đặt-và-phát-hành-windows-31)

---

## 0. Tóm tắt nhanh (Top 5)

| # | Phát hiện | Mức độ | Bằng chứng chính |
|---|-----------|--------|------------------|
| 1 | **Privacy mode (chặn "đã xem"/"đang gõ") không hoạt động end-to-end**: frontend không bao giờ gửi cấu hình `privacy` sang Rust, nên script chặn không bao giờ được inject. Khi được inject thì XHR bị chặn sẽ treo vĩnh viễn. | major | `src/App.tsx:196-199`, `src-tauri/src/lib.rs:1368`, `lib.rs:2988-2996` |
| 2 | **Bản sao lưu `workspace_snapshot.json` có thể bị ghi đè/không được dùng** → rủi ro mất danh sách tài khoản khi localStorage bị xoá. | major | `src/App.tsx:463`, `App.tsx:926-1037` |
| 3 | **LAN share mở TCP listener trên mọi interface, không xác thực, tự khởi động** — bất kỳ máy nào trong LAN cũng có thể ghi file (kích thước không giới hạn) vào thư mục Downloads. | critical (security) | `src-tauri/src/lan.rs:105`, `lan.rs:131-188`, `lib.rs:2731` |
| 4 | **Trả lời nhanh từ thông báo gõ vào cuộc trò chuyện đang mở**, không phải cuộc trò chuyện vừa gửi thông báo → có thể **gửi nhầm người**; luôn báo "sent" dù không tìm thấy ô nhập. | major | `lib.rs:2141-2239` |
| 5 | **Secrets lưu plaintext & bề mặt tấn công rộng**: mật khẩu proxy trong localStorage + file snapshot, "kho mật khẩu" bridge lưu JSON thô, relay proxy local không xác thực, `csp: null`, tự cấp quyền mic/camera cho mọi trang. | major | `App.tsx:23-31,1557`, `lib.rs:2118`, `bridge.rs:20-52`, `net.rs:254`, `tauri.conf.json:31`, `lib.rs:1844-1848` |

Ngoài ra: `src/App.tsx` là 1 component duy nhất 3.785 dòng (57 `useState`, 27 `useEffect`), không có test, không lint/CI, `callTauri` nuốt mọi lỗi.

---

## 1. Kết quả kiểm tra build

Môi trường: Ubuntu 22.04 (VM), Node v24 (qua nvm), npm 11, Rust/cargo 1.99.1.

| Bước | Lệnh chính xác | Kết quả |
|------|----------------|---------|
| Cài dependency | `npm install` | ✅ OK. Cảnh báo `2 vulnerabilities (1 moderate, 1 high)` — `esbuild <=0.24.2` qua `vite` (advisory GHSA-67mh-4wv8-2f99, dev server). `npm audit fix --force` sẽ nâng lên Vite 8 (breaking). Lưu ý: `npm install` trên Linux làm thay đổi `package-lock.json` (−56 dòng, optional deps theo nền tảng) — đã revert, không commit. |
| Typecheck | `npx tsc --noEmit -p .` | ✅ exit 0, 0 lỗi. **Nhưng** `tsconfig.json` đặt `"strict": false`. |
| Typecheck chặt hơn | `npx tsc --noEmit -p . --noUnusedLocals --noUnusedParameters` | 2 lỗi: `src/App.tsx(1801,9): TS6133 'toggleAccountGroup' is declared but its value is never read.` và `src/main.tsx(1,1): TS6133 'React' is declared but its value is never read.` (`--strict` riêng lẻ: 0 lỗi.) |
| Build frontend | `npx vite build` | ✅ OK (Vite 5.4.21, 38 modules, JS ~223 KB, CSS ~43 KB). |
| Rust (Linux host) | `cd src-tauri && cargo check` | ✅ exit 0, **10 warnings**: `lib.rs:1585` `raw_hwnd` unused; `lib.rs:2434` `url` unused (→ `open_system_browser` là no-op ngoài Windows); `lib.rs:2640` `mut` thừa; các stub `win32_*` không dùng (`lib.rs:260,308,362`); `bridge.rs:20,30,42,55` không dùng ngoài Windows. |
| Rust (Windows target) | `rustup target add x86_64-pc-windows-gnu` rồi `cargo check --target x86_64-pc-windows-gnu --target-dir target-win` | Lần 1 ❌ exit 101: `tauri-winres ... NotAttempted("x86_64-w64-mingw32-windres")` (thiếu toolchain MinGW trên VM — lỗi môi trường, không phải lỗi code). Sau `sudo apt-get install -y mingw-w64`: ✅ exit 0, **0 warnings**. |
| `cargo build`/`tauri build`, chạy app | — | ❌ Không chạy: app phụ thuộc WebView2 + Win32 (nhúng HWND), VM là Linux nên không thể kiểm tra runtime. Các mục ⚠️ bên dưới cần xác minh trên Windows. |
| Test | — | Không có test nào (không có script `test` trong `package.json`, không có `#[test]` trong Rust). |

---

## 2. Bản đồ kiến trúc

### 2.1 Cấu trúc thư mục

```
henry-chat-pro/
├─ index.html, vite.config.ts (port 1420, strictPort), tsconfig.json (strict:false)
├─ src/
│  ├─ main.tsx            → render <App/>
│  ├─ App.tsx  (3.785 dòng, ~144 KB) → TOÀN BỘ UI + state + gọi Tauri
│  ├─ styles.css (2.584 dòng)
│  └─ assets/logo.png
├─ public/favicon.png
├─ src-tauri/
│  ├─ tauri.conf.json, capabilities/default.json, Cargo.toml, build.rs
│  └─ src/
│     ├─ main.rs   → desktop_bubble_chat_pro_lib::run()
│     ├─ lib.rs    (3.046 dòng) → WebView/profile, Win32 embed, tray, thông báo, privacy, commands
│     ├─ bridge.rs (255)  → WebView2 postMessage bridge + JSON store
│     ├─ lan.rs    (418)  → UDP discovery + TCP text/file
│     └─ net.rs    (534)  → proxy HTTP/SOCKS5, relay có auth, test proxy
├─ scripts/launcher.ps1 (390 dòng), CLEAN_AND_RUN.bat, KHOI_CHAY_UNG_DUNG.vbs
├─ setup.mjs.js → tạo icon placeholder
└─ value/readme.txt (thư mục lạc, không được dùng)
```

### 2.2 Mô hình runtime

- **Cửa sổ `main`** (React, local `index.html`): sidebar/rail tài khoản, nhóm, cài đặt, inbox thông báo, LAN panel.
- **Cửa sổ `notif`** (cùng bundle React, `IS_NOTIF_WINDOW` tại `App.tsx:277-283`): chỉ vẽ trung tâm thông báo; được tạo động ở `lib.rs:2640`.
- **Mỗi tài khoản = 1 `WebviewWindow` riêng** tải URL từ xa (Zalo/Messenger/Telegram/WhatsApp/custom), data dir riêng `app_local_data_dir/chat_profiles/<platform>/<profile_id>` (`lib.rs:1778-1783`), trên Windows được **nhúng làm child HWND** vào cửa sổ main (`lib.rs:362` & các hàm `win32_*`). Do WebView là cửa sổ native nằm trên DOM, mọi modal React phải gọi `set_modal_overlay_mode` để ẩn WebView (`App.tsx:621-630, 1088-1090`).
- **Giới hạn RAM**: `max_live_webviews` + vòng lặp eviction 60s (`lib.rs:1412`, `lib.rs:2803`).

### 2.3 Kênh giao tiếp Frontend ⇄ Rust

| Hướng | Cơ chế | Ví dụ |
|-------|--------|-------|
| React → Rust | `invoke` qua wrapper `callTauri` (`App.tsx:286-297`) | `switch_active_chat_account`, `close_chat_window`, `send_chat_message`, `lan_send_file`, `save_workspace_snapshot`, `open_system_browser`, `confirm_and_exit_app`… (đăng ký tại `lib.rs:2875-2915`) |
| Rust → React | `app.emit_to("main", …)` / `app.emit(…)` + `listen` | `bch-profile-event` (`lib.rs:131`), `bch-tray-select-profile` (`lib.rs:2711, 2786`), `bch-bridge-message` (`bridge.rs:109`), `bch-lan-peers/message/file` (`lan.rs:159,178,248`) |
| Trang web từ xa → Rust | (1) **Title IPC**: script inject đặt `document.title = "__BCH_EVENT__:…"`/`"__BCH_SWITCH_PROFILE__:…"`, Rust bắt sự kiện đổi title (`lib.rs:135-161`). (2) **WebView2 `chrome.webview.postMessage`** → `bridge::handle_message` (chỉ Windows). | thông báo tin mới, cuộc gọi đến, số chưa đọc |
| Rust → Trang web từ xa | `initialization_script` lúc tạo WebView (monitor, privacy, bridge shim) + `win.eval(js)` | `send_chat_message` (`lib.rs:2236`), `set_privacy_mode` |

### 2.4 Luồng chọn tài khoản

`selectedAccountId` đổi → effect `App.tsx:1092-1110` gọi `switch_active_chat_account(platform, url, profileId, sidebarWidth, webConfig)` → Rust (`lib.rs:1732-1971`): nếu chưa có WebView thì tạo (proxy args, inject scripts, auto-allow mic/camera, `on_new_window` → mở trình duyệt hệ thống), nhúng HWND, ẩn WebView cũ, cập nhật `last_used`, có thể evict WebView ít dùng.

### 2.5 Lưu trữ dữ liệu

| Dữ liệu | Nơi lưu | Mã hoá |
|---------|---------|--------|
| Accounts, platforms, groups, settings, notifications, selected, tombstones | `localStorage` (`App.tsx:201-208`) | Không |
| Bản sao accounts+platforms (gồm proxy user/pass) | `app_local_data_dir/workspace_snapshot.json` (`lib.rs:2118-2137`) | Không |
| Cookie/phiên đăng nhập | WebView2 user data dir từng profile | DPAPI của Chromium |
| Bridge store (`storage:set`) | `bridge_store/<platform>/<profile>/store.json` (`bridge.rs:20-52`) | Không |

---

## 3. Bug đã xác nhận

| ID | Mức độ | Bug | Bằng chứng | Triệu chứng người dùng |
|----|--------|-----|------------|------------------------|
| B1 ✅ | **major** | Privacy mode không bao giờ được áp dụng | `webConfigJson` chỉ serialize `{ proxy }` (`App.tsx:196-199`), bỏ qua `acc.web.privacy`. Rust chỉ inject interceptor khi `web_config.privacy` bật (`lib.rs:1368`). Không có UI nào đặt `privacy` per-profile (chỉ có toggle toàn cục `App.tsx:3335-3347`). `set_privacy_mode` (`lib.rs:2542-2563`) chỉ set `window.__BCH_PRIVACY__`, vô tác dụng khi chưa có interceptor; `state.privacy_mode` được ghi nhưng không bao giờ đọc. | Bật "Chặn đã xem / Chặn đang gõ" trong Cài đặt nhưng bên kia vẫn thấy "đã xem"/"đang soạn tin". |
| B2 ✅ | **major** | Interceptor XHR làm treo request | `XMLHttpRequest.prototype.send` override trả về sớm, chỉ set `status=200`, không bao giờ phát `readystatechange`/`load`/`loadend` (`lib.rs:2988-2996`). Từ khoá chặn rộng (`typing`… quanh `lib.rs:2937`). | Khi B1 được sửa: một số thao tác của Zalo/Messenger có thể "đứng" (spinner vô hạn) hoặc chặn nhầm request không liên quan. |
| B3 ✅ | **major** | Khôi phục từ snapshot bị bỏ qua và snapshot có thể bị ghi đè | Khi localStorage trống, `accounts` được seed bằng `DEFAULT_ACCOUNTS` demo (`App.tsx:463`), nên điều kiện khôi phục `baseAccounts.length === 0` (`App.tsx:975`) không bao giờ đúng. Đồng thời effect `save_workspace_snapshot` (`App.tsx:1032-1037`) chạy ngay lần mount với danh sách demo/rỗng, song song với `load_workspace_snapshot` (`App.tsx:930-933`) → race. | Sau khi WebView2/localStorage bị reset, người dùng thấy 4 tài khoản demo thay vì danh sách thật; bản sao lưu trên đĩa có thể bị ghi đè bằng danh sách demo (mất tên/URL/proxy). Phiên đăng nhập chỉ được dựng lại dạng "Khôi phục · <id>". |
| B4 ✅ | **major** | Trả lời nhanh có thể gửi nhầm cuộc trò chuyện | `send_chat_message` chỉ `eval` script vào WebView của profile (`lib.rs:2217-2239`); script tìm ô nhập của **cuộc trò chuyện đang mở** (`lib.rs:2141-2190`), không điều hướng tới hội thoại đã tạo thông báo. Fallback chọn bất kỳ `contenteditable`/`textarea` hiển thị thấp nhất (`lib.rs:2156-2163`) — có thể là ô tìm kiếm. `catch(e){}` nuốt lỗi; Rust trả `"sent"` vô điều kiện. Platform custom có selector rỗng (`lib.rs:2207`). | Trả lời từ inbox/toast có thể đến sai người; UI báo "đã gửi" dù không gửi được. |
| B5 ✅ | minor | Listener chết `bch-open-notification-center` | `App.tsx:1282` lắng nghe nhưng Rust không bao giờ emit (chỉ có `bch-profile-event`, `bch-tray-select-profile`, `bch-bridge-message`, `bch-lan-*`). | Hành động "mở trung tâm thông báo" từ khay (nếu dự định có) không hoạt động. |
| B6 ⚠️ | major | Tắt "thu nhỏ xuống khay" → đóng cửa sổ nhưng process có thể vẫn chạy ngầm | Nhánh `minimize == false` không gọi `prevent_close`/`app.exit` mà chỉ ẩn (`lib.rs:2863-2869`); các WebView profile và cửa sổ `notif` vẫn tồn tại ẩn nên Tauri không thoát. `allow_exit` được ghi (`lib.rs:2464`) nhưng không bao giờ đọc. | Bấm X → app biến mất nhưng vẫn ngốn RAM, vẫn nhận thông báo; mở lại có thể bị launcher kill cưỡng bức. |
| B7 ⚠️ | minor | Balloon khay tạo icon "ma" | `show_tray_balloon` gọi `Shell_NotifyIconW(NIM_ADD)` với HWND main + `uID=1` và không có icon, mỗi lần đóng cửa sổ (`lib.rs:2606-2629`), không phải icon của `TrayIcon` Tauri; không bao giờ `NIM_DELETE`. | Icon trống/thừa ở khay hệ thống; balloon lúc hiện lúc không. |
| B8 ✅ | minor | `open_system_browser` không làm gì ngoài Windows | Toàn bộ thân hàm nằm trong `#[cfg(target_os = "windows")]`; cargo cảnh báo `url` unused (`lib.rs:2434`). Tương tự embed HWND chỉ có trên Windows (stub rỗng `lib.rs:260,308,362`). Trong khi `tauri.conf.json` bundle `targets: "all"`. | Trên macOS/Linux: nút "Mở bằng trình duyệt" im lặng; WebView không nhúng vào khung. Thực tế app **chỉ chạy được trên Windows**. |
| B9 ✅ | minor | Effect chuyển tài khoản chạy lại thừa | Deps gồm `leftInset` và `flashStatus` (`App.tsx:1110`) → mỗi lần thay đổi độ rộng sidebar/rail sẽ gọi lại `switch_active_chat_account` (đi qua `window_op_lock`, ẩn/hiện WebView). | Giật/nháy khung chat khi kéo sidebar hoặc mở/đóng panel. |
| B10 ✅ | minor | Mở Inbox hoặc LAN panel ẩn luôn khung chat | `anyModalOpen` gồm `showInbox`, `showLan` (`App.tsx:627-628`) → `set_modal_overlay_mode(true)`. | Không thể vừa xem inbox vừa chat. (Có thể là chủ ý do giới hạn native WebView — nên ghi rõ trong UI.) |
| B11 ✅ | minor | Xoá profile báo thành công trước khi xoá xong | `delete_chat_profile_completely` xoá trong thread nền, retry 8 lần rồi im lặng bỏ qua (`lib.rs:2325-2347`); UI báo "Đã xóa … cùng dữ liệu đăng nhập" ngay (`App.tsx:1701-1709`). | Dữ liệu đăng nhập có thể còn trên đĩa khi file bị khoá; người dùng không được biết. |
| B12 ✅ | minor | `icon.icns` giả & script tạo icon thiếu | `src-tauri/icons/icon.icns` chỉ 70 byte (PNG 1×1 do `setup.mjs.js:35` tạo); `setup.mjs.js:4` tham chiếu `scripts/make-icons.ps1` không tồn tại. | Bundle macOS (nếu thử) hỏng icon; hướng dẫn tái tạo icon không dùng được. |
| B13 ✅ | minor | `TS6133`: `toggleAccountGroup` không dùng (`App.tsx:1801`), `React` import thừa (`main.tsx:1`) | `tsc --noUnusedLocals` | Không ảnh hưởng người dùng; dấu hiệu tính năng gán nhóm nhanh bị bỏ dở (xem U4). |

---

## 4. Tính năng dang dở / stub

| ID | Hạng mục | Bằng chứng | Trạng thái |
|----|----------|------------|------------|
| U1 | **Privacy mode** | Xem B1/B2. Kiểu `PrivacyConfig` có (`App.tsx:34-37, 41`) nhưng không có UI per-profile, không được gửi xuống Rust. | Started, không nối end-to-end |
| U2 | **Telegram media viewer fix** bị tắt cứng | `let telegram_media_fix_enabled: bool = false;` (`lib.rs:1375-1381`) → hàm `build_telegram_injection_script` (~`lib.rs:827-1355`, ~530 dòng) là dead code. | Tắt tạm, chưa xác nhận lại |
| U3 | **Bridge "kho mật khẩu (P3) & tiện ích (P4)"** | Comment đầu `bridge.rs:1-14`; `addons:list` luôn trả `[]` (`bridge.rs:104`); store plaintext; UI chỉ có nút "ping bridge" (`App.tsx:1467-1490`). | Nền móng, chưa có tính năng |
| U4 | Gán nhóm nhanh cho tài khoản | `toggleAccountGroup` (`App.tsx:1801-1812`) không được gọi ở đâu. | Dead code |
| U5 | Mở trung tâm thông báo từ khay | Listener `App.tsx:1282` không có emitter (B5). | Nửa vời |
| U6 | Hỗ trợ đa nền tảng | Win32-only embed, `open_system_browser`, tray balloon, RAM trim (`lib.rs:164-…`), WebView2 bridge; `icon.icns` giả; bundle `targets: "all"`. | Chỉ Windows thực sự hoạt động |
| U7 | LAN share | Không pairing/xác nhận nhận file, giới hạn 80 MB chỉ ở phía gửi (`App.tsx:857`), file đi qua IPC dạng base64 (`App.tsx:862-871`), `device_id` sinh lại mỗi lần chạy (`lan.rs:45`), không lịch sử, không tiến trình. | Prototype |
| U8 | Trả lời nhanh | Không điều hướng tới hội thoại đích, không xác nhận đã gửi (B4); custom platform không có selector. | Prototype |
| U9 | Script tạo icon | `scripts/make-icons.ps1` được tham chiếu nhưng không có (B12). | Thiếu file |
| U10 | Thư mục `value/readme.txt` | Không được tham chiếu ở đâu. | Rác repo |

Không tìm thấy comment `TODO`/`FIXME` nào trong `src/`, `src-tauri/src/`, `scripts/` — các phần dang dở chỉ lộ ra qua cờ `false` cứng, stub và listener/hàm không được dùng.

---

## 5. Bảo mật

> Ứng dụng không dùng API key của dịch vụ AI/LLM nào; "secrets" ở đây là **mật khẩu proxy**, **cookie phiên đăng nhập** và dữ liệu "kho mật khẩu" dự kiến.

| ID | Mức độ | Vấn đề | Bằng chứng | Đề xuất |
|----|--------|--------|------------|---------|
| S1 | **critical** | **LAN listener không xác thực, mở trên mọi interface, tự khởi động** | `TcpListener::bind("0.0.0.0:0")` (`lan.rs:105`); `lan::start` gọi ngay trong `setup` dù người dùng chưa mở LAN (`lib.rs:2731`); header JSON đọc bằng `read_line` không giới hạn độ dài (`lan.rs:138`); file ghi thẳng vào Downloads với `size` tự khai báo, không giới hạn (`lan.rs:163-188`); thread mỗi kết nối không giới hạn; trường `from` tự khai báo (giả mạo được); không mã hoá. | Chỉ bật LAN khi người dùng mở panel; pairing bằng mã PIN/khoá chia sẻ; hỏi xác nhận trước khi nhận file; giới hạn kích thước header & file, số kết nối; xoá file dở khi lỗi; cân nhắc TLS/Noise. |
| S2 | major | **Mật khẩu proxy lưu plaintext** | `ProxyConfig.password` trong state (`App.tsx:23-31`), lưu vào `localStorage` (`App.tsx:1557`) và vào `workspace_snapshot.json` (`App.tsx:1034-1036` → `lib.rs:2118-2137`). | Lưu bằng Windows Credential Manager/DPAPI (crate `keyring`), chỉ giữ tham chiếu trong JSON. |
| S3 | major | **Relay proxy local không xác thực** | `TcpListener::bind(("127.0.0.1", 0))` (`net.rs:254`) tự chèn `Proxy-Authorization` cho mọi kết nối; relay không bao giờ dừng khi đổi cấu hình. | Bất kỳ process nào trên máy dùng được proxy trả phí của người dùng. Thêm token bí mật/kiểm tra PID, dọn relay cũ. |
| S4 | major | **`csp: null` + `withGlobalTauri: true`** | `tauri.conf.json:13, 31`. Cửa sổ `main`/`notif` có toàn quyền gọi mọi command custom (không có app ACL cho command riêng; `capabilities/default.json` chỉ khai `core:default`). | Đặt CSP chặt cho bundle local (`default-src 'self'`); tắt `withGlobalTauri` (code đã import `@tauri-apps/api` nên không cần); định nghĩa permission cho từng command. |
| S5 | major | **`open_system_browser` nhận URL tuỳ ý** | `rundll32.exe url.dll,FileProtocolHandler <url>` không kiểm tra scheme (`lib.rs:2434-2455`); fallback PowerShell `Start-Process '<url>'` (`lib.rs:2450`, có escape `'`). `on_new_window` có lọc http/https (`lib.rs:1855-1875`) nhưng command thì không. | `FileProtocolHandler` mở được `file://`, đường dẫn `.exe`, UNC. Chỉ cho phép `http`/`https` (parse bằng `url::Url`), bỏ fallback PowerShell. |
| S6 | major | **Tự cấp quyền mic/camera cho mọi trang** | `PermissionKind::Microphone \| Camera => Allow` (`lib.rs:1844-1848`), áp dụng cho cả platform custom và trang được điều hướng tới trong WebView. | Chỉ auto-allow cho origin của platform đã biết; còn lại hỏi người dùng. |
| S7 | minor | **Title IPC có thể bị giả mạo** | Bất kỳ script nào trong trang chat (quảng cáo, link mở trong WebView) đặt `document.title` dạng `__BCH_EVENT__:` / `__BCH_SWITCH_PROFILE__:` (`lib.rs:135-161`). | Có thể spam thông báo/cuộc gọi giả và chuyển profile. Thêm nonce bí mật sinh mỗi lần tạo WebView, kiểm tra origin. |
| S8 | minor | **Bridge store plaintext, không giới hạn** | `fs::write` JSON thô (`bridge.rs:42-52`), `storage:set` không giới hạn kích thước; được quảng bá là nền cho "kho mật khẩu". | Không được làm password vault trên nền này nếu chưa mã hoá (DPAPI/age) và giới hạn origin. |
| S9 | minor | **Giảm bảo vệ trình duyệt** | `--disable-features=msTrackingPrevention,ThirdPartyStoragePartitioning,BlockThirdParty…` (`lib.rs:1890`). | Cần cho đăng nhập một số dịch vụ, nhưng nên giới hạn theo platform. |
| S10 | minor | **Path traversal tiềm ẩn qua `profile_id`/`platform`** | Label được sanitize (`lib.rs:1453`) nhưng đường dẫn dùng giá trị thô: `join(&platform).join(&profile_id)` (`lib.rs:1780-1783`, `lib.rs:2329-2332`), sau đó `remove_dir_all` trong luồng xoá. ID có thể đến từ snapshot/localStorage bị sửa. | Sanitize/validate `^[A-Za-z0-9_-]+$` ở Rust (giống `bridge.rs:22-27`), kiểm tra đường dẫn nằm trong `chat_profiles`. |
| S11 | minor | **Launcher** | `-ExecutionPolicy Bypass`; `Stop-Process -Force` app đang chạy (`scripts/launcher.ps1:252`) — có thể mất dữ liệu WebView chưa flush. | Gửi yêu cầu thoát êm trước, chỉ kill khi timeout. |
| S12 | minor | **Dependency** | `esbuild <=0.24.2` (qua Vite 5) — chỉ ảnh hưởng dev server. | Nâng Vite ≥6 có kế hoạch. |

**Shell/command access từ frontend**: không có plugin `shell`/`fs`/`process` của Tauri; truy cập shell duy nhất là `rundll32`/`powershell` trong `open_system_browser` (S5) và `on_new_window`. Trang từ xa **không** gọi được `invoke` (không nằm trong capability), nhưng tương tác được qua title IPC (S7) và WebView2 bridge (S8).

---

## 6. Code health

### 6.1 `src/App.tsx` nguyên khối
- 3.785 dòng; 1 component `App()` từ `App.tsx:452` tới cuối file; **57 `useState`, 27 `useEffect`**; types (`App.tsx:14-163`), helpers, hằng số, persistence, event bus, toàn bộ JSX modal/panel/inbox/LAN trong cùng file.
- Hậu quả: mọi thay đổi state re-render toàn bộ cây; dễ sinh bug deps (B9); không thể test đơn vị; effect lồng nhau phụ thuộc thứ tự (B3).
- Đề xuất tách:
  - `types.ts`, `constants.ts`, `lib/storage.ts` (`loadJson`/`saveJson`), `lib/tauri.ts` (`callTauri` + typed commands)
  - hooks: `useAccounts`, `useSettings`, `useNotifications`, `useLan`, `useTauriEvents`, `useActiveWebview`
  - components: `Sidebar`, `Rail`, `AccountEditor`, `SettingsModal`, `InboxPanel`, `LanPanel`, `NotificationWindow`, `GroupManager`
  - Cân nhắc store nhỏ (Zustand) hoặc `useReducer` + context cho accounts/settings.

### 6.2 `src-tauri/src/lib.rs` nguyên khối
- 3.046 dòng trộn: Win32 FFI, state, script JS dạng string khổng lồ (monitor/privacy/telegram/reply), tray, commands. Nên tách `win32.rs`, `scripts/*.js` (dùng `include_str!`), `profiles.rs`, `tray.rs`, `notify.rs`, `privacy.rs`.

### 6.3 Trùng lặp
- Hai bản base64 tự viết: `net.rs:73` và `lan.rs:305` (nên dùng crate `base64`).
- `open_chat_window` và `toggle_chat_window` là wrapper giống hệt (`lib.rs:1975-2017`).
- Logic sanitize tên rải rác (`make_window_label` `lib.rs:1453`, `bridge.rs:22-27`, không áp cho path ở `lib.rs:1780`).
- Nhiều chỗ gọi `set_profile_notifications_enabled` lặp lại (`App.tsx:1562, 1619, 1838`).

### 6.4 Xử lý lỗi
- `callTauri` bắt mọi lỗi, `console.warn`, trả `null` (`App.tsx:286-297`) → UI không phân biệt "không có dữ liệu" và "lỗi", thông điệp lỗi Rust bị mất.
- Rust: rất nhiều `let _ = …` và `.ok()` bỏ qua lỗi (ví dụ `bridge.rs:50`, `lib.rs:2339`); `Mutex::lock().ok()` che poisoning.
- Command `async` dùng `std::sync::Mutex` và I/O blocking (ví dụ `TcpStream::connect` không timeout ở `lan.rs:376, 403`) → có thể chặn runtime.
- Hack thời gian: `setTimeout(focus_chat_window, 350/1200)` (`App.tsx:2212-2213`), `sleep 1200ms` khi thoát.
- `localStorage.setItem` không try/catch (`App.tsx:900`).

### 6.5 Tooling & test
- Không có test (frontend lẫn Rust), không ESLint/Prettier, không `cargo clippy`/`fmt` trong quy trình, không CI.
- `tsconfig` `strict: false`; `package.json` không có script `typecheck`/`lint`/`test`.
- Comment doc đặt sai chỗ (`lib.rs:2372-2373`), tên cũ "BubbleChatPro" còn trong launcher/log (`scripts/launcher.ps1:24-25, 194`), identifier `com.theanh.bubblechathubpro`, lib crate `desktop_bubble_chat_pro_lib`.

---

## 7. Roadmap P0/P1/P2

Ước lượng: **S** ≤ 0,5 ngày · **M** 1–2 ngày · **L** 3–5 ngày · **XL** > 1 tuần (1 dev quen codebase).

### P0 — Sửa ngay (an toàn & mất dữ liệu)

| # | Hạng mục | Liên quan | Effort |
|---|----------|-----------|--------|
| P0-1 | LAN: không tự start; pairing/xác nhận; giới hạn header/file/kết nối; xoá file dở | S1, U7 | M |
| P0-2 | Sửa khôi phục snapshot: không seed demo khi có snapshot, chỉ ghi snapshot sau khi load xong, ghi kèm bản `.bak` | B3 | S–M |
| P0-3 | `open_system_browser`: allowlist `http/https`, bỏ fallback PowerShell | S5 | S |
| P0-4 | Trả lời nhanh: tắt "Gửi" tự động (chỉ "điền"), hoặc điều hướng tới hội thoại đích + xác nhận kết quả từ script | B4 | S (tạm) / L (đúng) |
| P0-5 | Validate `platform`/`profile_id` ở Rust trước mọi thao tác file system | S10 | S |

### P1 — Quan trọng (tính năng hỏng, bảo mật trung bình)

| # | Hạng mục | Liên quan | Effort |
|---|----------|-----------|--------|
| P1-1 | Privacy mode end-to-end: gửi `privacy` trong `webConfigJson`, inject interceptor theo cờ toàn cục, sửa XHR (phát event giả đầy đủ), thu hẹp từ khoá; hoặc ẩn tính năng cho tới khi xong | B1, B2, U1 | M |
| P1-2 | Mật khẩu proxy → Credential Manager (`keyring`); loại khỏi localStorage/snapshot | S2 | M |
| P1-3 | Relay proxy: token xác thực + dọn relay cũ | S3 | M |
| P1-4 | CSP chặt, tắt `withGlobalTauri`, permission cho command custom | S4 | M |
| P1-5 | Mic/camera chỉ auto-allow cho origin platform đã biết | S6 | S |
| P1-6 | Thoát đúng khi tắt minimize-to-tray; sửa tray balloon dùng API Tauri/notification | B6, B7 | S–M |
| P1-7 | `callTauri` trả lỗi có kiểu (`Result`) + toast lỗi; xoá profile trả kết quả thật | 6.4, B11 | M |
| P1-8 | Nonce cho title IPC | S7 | S |

### P2 — Nâng cấp nền tảng

| # | Hạng mục | Liên quan | Effort |
|---|----------|-----------|--------|
| P2-1 | Tách `App.tsx` thành hooks/components (theo 6.1), từng bước, không đổi hành vi | 6.1 | XL |
| P2-2 | Tách `lib.rs`, đưa script JS ra file riêng `include_str!` | 6.2 | L |
| P2-3 | Tooling: ESLint + Prettier, `strict: true`, `cargo clippy/fmt`, GitHub Actions (typecheck, build, `cargo check --target x86_64-pc-windows-msvc` trên `windows-latest`) | 6.5 | M |
| P2-4 | Test: Vitest cho helpers/hooks (storage, restore, normalizeProxy), Rust unit test cho `net.rs`/`lan.rs`/`bridge.rs` | 6.5 | L |
| P2-5 | Quyết định Telegram media fix: xác nhận & bật, hoặc xoá ~530 dòng dead code | U2 | S–M |
| P2-6 | Bridge/password vault: thiết kế lại có mã hoá trước khi phát triển P3/P4 | U3, S8 | XL |
| P2-7 | Phạm vi nền tảng: giới hạn bundle `targets` về `nsis`/`msi` cho tới khi hỗ trợ macOS/Linux thật; dọn `icon.icns`, `setup.mjs.js`, `value/` | B8, B12, U6, U9, U10 | S |
| P2-8 | Nâng Vite ≥6 (esbuild advisory), dọn dependency | S12 | S–M |
| P2-9 | Tối ưu effect chuyển tài khoản (bỏ `leftInset` khỏi trigger, dùng `set_layout_insets` riêng) | B9 | S |
| P2-10 | Đổi tên còn sót ("BubbleChatPro", identifier) — cần migration data dir | 6.5 | M |

---

## 8. Sprint sửa lỗi đầu tiên (5 hạng mục)

Mục tiêu: chặn rủi ro bảo mật lớn nhất và mất dữ liệu, đồng thời đặt lưới an toàn trước khi refactor. Tổng ~5–7 ngày công.

1. **P0-1 — Khoá LAN share** (M): start theo yêu cầu, pairing PIN, xác nhận nhận file, giới hạn kích thước/kết nối.
2. **P0-2 — Sửa khôi phục snapshot** (S–M): bỏ seed demo khi đã có snapshot/profile dirs, chặn ghi snapshot trước khi restore xong, giữ bản `.bak`.
3. **P0-3 + P0-5 — Hardening command** (S): allowlist scheme cho `open_system_browser`, validate `platform`/`profile_id` ở Rust.
4. **P0-4 — Trả lời nhanh an toàn** (S): tạm thời chỉ "điền" vào ô soạn thảo + focus đúng profile, không tự nhấn Enter; script trả kết quả thật về Rust.
5. **P1-1 (rút gọn) + P2-3 (tối thiểu) — Privacy mode & lưới an toàn** (M): hoặc sửa privacy end-to-end, hoặc ẩn toggle cho tới khi sửa; thêm script `typecheck`/`lint` và workflow CI chạy `tsc`, `vite build`, `cargo check` trên Windows runner.

Sau sprint 1: tiến hành P1-2/P1-3/P1-4 (secrets & CSP), rồi bắt đầu tách `App.tsx` (P2-1) dưới bảo vệ của CI + test.

---

## 9. Kế hoạch cập nhật: Bảo mật · Chạy nhẹ · Mượt

> Bổ sung theo yêu cầu của chủ dự án: ưu tiên **bảo mật**, **độ mượt** và **chạy nhẹ**. Mục này **thay thế mục 8** làm thứ tự thực hiện khuyến nghị; mục 7 vẫn là danh sách đầy đủ.
> Các con số hiệu năng dưới đây là **ước lượng từ code**, chưa đo trên Windows (VM phân tích là Linux, không chạy được WebView2).

### 9.1 Vì sao app nặng / giật (bằng chứng trong code)

| # | Nguyên nhân | Bằng chứng | Ảnh hưởng |
|---|-------------|------------|-----------|
| H1 | Mỗi tài khoản = 1 WebView2 với user data dir riêng → mỗi tài khoản là 1 nhóm process Edge riêng; mặc định giữ 3 WebView sống | `lib.rs:1778-1783`, `lib.rs:111` (`max_live_webviews = 3`) | RAM tăng gần tuyến tính theo số tài khoản đang mở |
| H2 | WebView bị ẩn vẫn chạy JS bình thường (không suspend); script giám sát quét DOM mỗi 1,6 s ở **mọi** WebView sống, Telegram quét cả danh sách chat mỗi vòng | `lib.rs:753-814` (`setInterval(pollPassiveStatus, 1600)`) | CPU nền liên tục, tốn pin |
| H3 | `trim_process_ram` gọi `SetProcessWorkingSetSize` cho **process chính** sau mỗi lần evict/tối ưu — chỉ làm số trong Task Manager giảm tạm, sau đó page fault nạp lại | `lib.rs:166-183`, `lib.rs:1450`, `lib.rs:2368` | Giật ngay sau khi "tối ưu RAM" |
| H4 | Eviction WebView dư chạy theo vòng 60 s | `lib.rs:2803-2806` | WebView thừa sống thêm tới 60 s |
| H5 | Effect chuyển tài khoản phụ thuộc `leftInset` → kéo sidebar/mở panel là gọi lại `switch_active_chat_account` (qua `window_op_lock`) | `App.tsx:1092-1110` | Khung chat nháy/giật |
| H6 | `App.tsx` là 1 component (57 `useState`, 27 `useEffect`) → mỗi thông báo/toast/unread re-render toàn bộ UI | `App.tsx:452` trở đi | Giao diện lag khi nhiều tin đến |
| H7 | LAN tự khởi động: UDP broadcast mỗi 3 s + TCP listener + thread, dù không dùng | `lib.rs:2731`, `lan.rs:192-223` | Tốn tài nguyên + rủi ro bảo mật (S1) |
| H8 | Relay proxy không được dọn khi đổi cấu hình | `net.rs:254` | Rò rỉ thread/port |
| H9 | Modal/Inbox/LAN panel phải ẩn native WebView | `App.tsx:621-630` | Nháy trắng khi mở/đóng panel |
| H10 | CSS: `backdrop-filter` (3 chỗ) + animation `infinite` cho cảnh báo cuộc gọi | `styles.css:694, 865, 936, 1011, 1110` | Tải GPU nhẹ trên máy yếu |
| H11 | `Cargo.toml` không có `[profile.release]` tuỳ chỉnh | `src-tauri/Cargo.toml` | Binary lớn hơn cần thiết |

### 9.2 Lộ trình theo giai đoạn

Effort: **S** ≤ 0,5 ngày · **M** 1–2 ngày · **L** 3–5 ngày · **XL** > 1 tuần.

**Giai đoạn 0 — Đo baseline & lưới an toàn (~1 ngày)**

| Việc | Effort |
|------|--------|
| Đo trên Windows: RAM với 3 và 6 tài khoản, CPU idle 5 phút, thời gian chuyển tài khoản, thời gian khởi động (Task Manager / `Get-Process msedgewebview2`) | S |
| CI GitHub Actions trên `windows-latest`: `tsc --noEmit`, `vite build`, `cargo check` | S–M |

**Giai đoạn 1 — Bảo mật P0 (~1 tuần)**

| Việc | Liên quan | Effort |
|------|-----------|--------|
| LAN tắt mặc định, chỉ bật khi mở panel; pairing PIN; xác nhận trước khi nhận file; giới hạn header/file/số kết nối | S1, H7 | M |
| `open_system_browser` chỉ cho `http`/`https`, bỏ fallback PowerShell | S5 | S |
| Validate `platform`/`profile_id` (`^[A-Za-z0-9_-]+$`) ở Rust trước mọi thao tác file | S10 | S |
| Trả lời nhanh: chỉ "điền" vào ô soạn, không tự Enter; script trả kết quả thật | B4 | S |
| Sửa khôi phục snapshot (không seed demo khi có snapshot, chỉ ghi sau khi load xong, giữ `.bak`) | B3 | S–M |

**Giai đoạn 2 — Chạy nhẹ (~1–1,5 tuần)**

| Việc | Liên quan | Lợi ích dự kiến | Effort |
|------|-----------|-----------------|--------|
| Cho WebView bị ẩn "ngủ": `ICoreWebView2_3::TrySuspend` + `ICoreWebView2_19::MemoryUsageTargetLevel = Low`; `Resume` khi chọn lại | H1, H2 | Giảm RAM/CPU lớn nhất | M |
| Tuỳ chọn mỗi tài khoản: "Luôn chạy nền để nhận thông báo" / "Cho ngủ" (WebView ngủ sẽ không phát thông báo) | H1, H2 | Người dùng tự cân bằng RAM ↔ thông báo | S |
| Thay polling 1,6 s bằng `MutationObserver` (title/badge); khi ẩn chỉ quét thưa 5–10 s | H2 | Ít đánh thức CPU | M |
| Bỏ `trim_process_ram`; evict ngay khi chuyển tài khoản thay vì chờ vòng 60 s | H3, H4 | Hết giật sau "tối ưu RAM" | S |
| Lazy start: chỉ tạo WebView của tài khoản đang chọn khi khởi động | H1 | Khởi động nhanh | S |
| Dọn relay proxy cũ khi đổi cấu hình/đóng profile | H8 | Hết rò rỉ thread | S |
| Thêm `[profile.release]`: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "abort"`, `opt-level = "s"` | H11 | Binary nhỏ hơn | S |

**Giai đoạn 3 — Mượt + sửa tính năng hỏng (~1 tuần)**

| Việc | Liên quan | Effort |
|------|-----------|--------|
| Tách cập nhật vị trí/kích thước khung chat (command riêng, chỉ `SetWindowPos`) khỏi `switch_active_chat_account` | H5, B9 | S–M |
| Đưa notifications/toasts/alerts vào store riêng (Zustand hoặc context tách), `React.memo` cho sidebar/rail/khung chat | H6 | M |
| `callTauri` trả lỗi có kiểu + toast lỗi; xoá profile trả kết quả thật | 6.4, B11 | M |
| Privacy mode: sửa end-to-end (gửi `privacy` trong `webConfigJson`, XHR giả lập đủ event) hoặc ẩn toggle | B1, B2 | M |
| Thoát hẳn khi tắt minimize-to-tray; thay balloon bằng notification của Tauri | B6, B7 | S–M |
| Giảm `backdrop-filter`, hỗ trợ `prefers-reduced-motion`; cân nhắc ảnh chụp WebView (`CapturePreview`) làm nền khi mở modal để hết nháy trắng | H9, H10 | S (CSS) / L (CapturePreview) |

**Giai đoạn 4 — Bảo mật P1 + dọn code (2–3 tuần)**

| Việc | Liên quan | Effort |
|------|-----------|--------|
| Mật khẩu proxy → Windows Credential Manager (crate `keyring`), loại khỏi localStorage/snapshot | S2 | M |
| Relay proxy có token xác thực | S3 | M |
| CSP chặt cho bundle local, tắt `withGlobalTauri`, permission cho từng command | S4 | M |
| Mic/camera chỉ auto-allow cho origin Zalo/Messenger/Telegram/WhatsApp | S6 | S |
| Nonce cho title IPC | S7 | S |
| Tách `App.tsx` thành hooks/components, tách `lib.rs`, script JS ra file `include_str!` | 6.1, 6.2 | XL |
| Test: Vitest (storage, restore, proxy normalize) + Rust unit test (`lan.rs`, `net.rs`, `bridge.rs`) | 6.5 | L |

### 9.3 Sprint 1 khuyến nghị (~1,5 tuần, tối đa 5 hạng mục)

1. **Khoá LAN share** — tắt mặc định, pairing PIN, xác nhận nhận file, giới hạn kích thước (bảo mật + bớt tải nền).
2. **Sửa khôi phục snapshot** — chống mất danh sách tài khoản.
3. **WebView ẩn "ngủ"** — `TrySuspend` + `MemoryUsageTargetLevel=Low`, kèm tuỳ chọn "luôn chạy nền" cho tài khoản cần thông báo; bỏ `trim_process_ram`.
4. **Hết nháy khi chuyển tài khoản / kéo sidebar** — tách command cập nhật bounds khỏi `switch_active_chat_account`.
5. **CI + đo baseline** — chạy `tsc`, `vite build`, `cargo check` trên Windows; ghi số RAM/CPU trước–sau để chứng minh hiệu quả.

### 9.4 Tiêu chí hoàn thành (đề xuất, đo trên Windows)

| Chỉ số | Mục tiêu |
|--------|----------|
| RAM khi mở 6 tài khoản, chỉ 1 hiển thị | Giảm rõ rệt so với baseline (mục tiêu ≥ 30%) |
| CPU idle 5 phút | Gần 0% khi tất cả tài khoản ẩn đang "ngủ" |
| Chuyển tài khoản đã mở | Không nháy trắng, < 200 ms cảm nhận |
| Kéo sidebar / mở panel | Không gọi lại `switch_active_chat_account` |
| Cổng mạng mở khi chưa dùng LAN | Không có |

---

## 10. Tiến độ thực hiện (cập nhật 2026-11-22)

> Mục này dành cho người/phiên làm việc tiếp theo. Đọc mục này trước, rồi mới xem mục 9 (lộ trình).

### 10.1. Làm việc ở đâu

- Thư mục dự án trên máy Windows của Henry: `C:\Users\Henry\Downloads\desktop-bubble-chat-pro` (remote `origin` = `xxquachtheanhxx/henry-chat-pro`).
- **Nhánh thử đang dùng: `devin/1795281350-ui-polish`**. Nhánh này gộp toàn bộ bản sửa của PR #2 đến PR #11 cộng các bản sửa sau đó. Làm tiếp trên nhánh này.
- `main` chưa có bản sửa nào: **chưa PR nào được merge**. Không merge khi Henry chưa yêu cầu.
- Build và chạy bản release (giống `scripts\launcher.ps1`):
  ```
  npm run build
  cargo build --release --features tauri/custom-protocol --manifest-path src-tauri\Cargo.toml
  src-tauri\target\release\henry-chat-pro.exe
  ```
  Phải đóng `henry-chat-pro.exe` đang chạy trước khi build, nếu không cargo không ghi đè được file exe. Build release đầy đủ mất khoảng 4 phút.
- Kiểm tra nhanh trước khi commit: `npx tsc --noEmit -p .`, `npm run build`, `cargo check --manifest-path src-tauri\Cargo.toml`.

### 10.2. Các PR đã mở (tất cả đang mở, chưa merge)

| PR | Nội dung | Base |
|---|---|---|
| #1 | File phân tích này | `main` |
| #2 | CI build trên Windows (`tsc`, `vite build`, `cargo check`) | `main` |
| #3 | Không mất danh sách tài khoản khi localStorage trống (snapshot restore) | `main` |
| #4 | LAN: chỉ chạy khi mở panel, bắt buộc mã ghép đôi, giới hạn file 100 MB và số kết nối | `main` |
| #5 | Hết nháy khung chat khi kéo/mở sidebar hoặc sửa tài khoản khác | `main` |
| #6 | Tài khoản ẩn chạy chế độ ít RAM; tuỳ chọn cho "ngủ" (`TrySuspend`) | `main` |
| #7 | Khung chat trống khi mở lại từ khay; icon ghim mở danh sách tài khoản của nền tảng | `main` |
| #8 | Hiệu ứng tin nhắn mới giống cuộc gọi; báo ở khay/taskbar khi app ẩn; mở tạm panel khi có cuộc gọi | `main` |
| #9 | Chỉ mở link `http`/`https`; kiểm tra `platform`/`profile_id`; trả lời nhanh chỉ điền, không tự gửi; báo lỗi thật; thoát hẳn khi tắt "thu xuống khay"; privacy mode áp dụng cho WebView | `devin/1795277674-sprint1-all` |
| #10 | Telegram quét danh sách chat ~8 giây/lần; bỏ `trim_process_ram` và nút "Giải phóng RAM"; `[profile.release]` nhỏ hơn; bỏ `backdrop-filter` | `devin/1795277674-sprint1-all` |
| #11 | Lỗi nhập liệu hiện trong app thay cho `alert()`; empty state nhóm; `prefers-reduced-motion` | `devin/1795277674-sprint1-all` |

Sửa thêm trực tiếp trên nhánh thử, chưa có PR riêng:

- Commit `15e43be`: cửa sổ "Trung tâm thông báo" (label `notif`) bị trắng nội dung và nằm đè trên màn hình sau khi mở một tài khoản từ khay/thông báo. Nguyên nhân theo đọc code: cửa sổ `notif` cũng nhận sự kiện `bch-tray-select-profile` và gọi `closeAllModals()`, làm tắt luôn bảng thông báo là nội dung duy nhất của nó. Đã sửa trong `src/App.tsx` và đã build/mở bản release mới trên Windows; **đang chờ Henry xác nhận giao diện thông báo thực tế**.

### 10.3. Trạng thái kiểm thử

- Đã qua trên máy ảo Linux và CI Windows: `tsc`, `vite build`, `cargo check` (kể cả target Windows).
- Đã build và khởi động được bản release trên máy Windows của Henry (22/11/2026, commit `6c290db`, trước bản sửa `15e43be`).
- Henry đã xác nhận: bấm icon tài khoản ghim trên thanh bên hoạt động tốt (không đổi hành vi này nếu không cần).
- Henry báo: mở lại app từ khay "chưa hoạt động hoàn toàn", khung chat chỉ hiện khi chọn profile khác. Đã thêm vẽ lại nhiều lần sau khi hiện cửa sổ (PR #7) nhưng chưa hết lỗi; đọc code cho thấy WebView2 con có thể vẫn ở trạng thái suspend/ẩn sau khi main window restore. Đã thêm đánh thức `set_webview_power(..., suspended=false, invisible=false)`, reset bounds và repaint lặp lại sau 150ms/450ms/1200ms; **đang chờ Henry xác nhận trên bản release mới**.
- Henry báo: "app bị treo bảng thông báo" (xem commit `15e43be` ở trên); bản release mới đã build/mở nhưng **chưa được Henry xác nhận**.
- Henry yêu cầu thêm: click ra ngoài thì ẩn trung tâm thông báo; double-click icon khay mở app; khi mở lại app thì hiện lại khung chat của profile dùng lần cuối. Đã sửa: cửa sổ `notif` tự ẩn khi mất focus và không còn đặt `modal_overlay_open`, double-click trái trên icon khay gọi `reveal_main_window`, `selectedAccountId` được lưu/khôi phục trong `workspace_snapshot.json`, và sau lệnh tạo WebView đầu tiên app gọi lại `show_main_window`.
- Đã kiểm tra nhanh trên Windows bằng cách khởi động lại release: cửa sổ chính hiện lại và WebView con của profile đang chọn xuất hiện; **vẫn cần Henry xác nhận thao tác tay với khay/thông báo**.
- Henry báo click nhóm trên thanh điều hướng tự đổi sang profile mặc định và yêu cầu thêm ghim nền tảng/nhóm/profile cùng danh sách profile dùng gần đây/đang chạy nền. Đã sửa: đổi bộ lọc không còn tự đổi `selectedAccountId`; `PlatformItem.pinned` và `UserGroup.pinned` cho phép ghim lên rail; bảng nổi rail hỗ trợ ghim/bỏ ghim; nút `🕘` trên rail mở danh sách “Dùng gần đây” dựa trên `bch_pro_recent_profiles_v1`; command Rust `list_running_chat_profiles` liệt kê profile còn WebView đang chạy nền.
- Henry yêu cầu phím tắt chuyển nhanh giữa các profile đang mở. Đã sửa: `Ctrl+Tab` / `Ctrl+Shift+Tab` và `Ctrl+PageDown` / `Ctrl+PageUp` chỉ vòng qua profile có WebView đang tồn tại; `Alt+1…9` mở nhanh profile đang chạy; `Ctrl+1…9` giữ nguyên chọn theo danh sách đang lọc; bridge WebView2 chuyển phím tắt từ trong trang chat về cửa sổ chính để phím vẫn hoạt động khi đang gõ/chat.
- Henry yêu cầu file tải tự lưu vào thư mục Downloads của máy hoặc thư mục người dùng chọn, gộp trong thư mục con của ứng dụng. Đã sửa: mỗi WebView profile gắn `DownloadStarting` (qua `ICoreWebView2_4`) đặt đích về `<base>/Henry Chat Pro/<platform>/<tên (id) profile>/<file>`; mặc định `<base>` là thư mục Downloads của OS, còn Cài đặt cho phép chọn/đặt lại thư mục gốc (lưu `download_settings.json` trong app local data) và mở thư mục bằng Explorer; file LAN cũng nằm dưới `<base>/Henry Chat Pro/LAN`; tên file/thư mục được chuẩn hoá ký tự cấm và tên reserved của Windows; đường dẫn đích được "giữ chỗ" để file trùng tên được đổi thành `name (1).ext`, `name (2).ext`... và nhả khi download kết thúc. Logic đường dẫn/reservation ở `src-tauri/src/download_utils.rs` với unit test; **đang chờ Henry xác nhận tải thực tế**.
- **Chưa thử trên Windows:** thông báo tin nhắn mới, cuộc gọi đến và nghe/gọi, trả lời nhanh từ cửa sổ thông báo, thoát hẳn khi tắt "thu xuống khay", privacy mode sau khi tải lại, xoá tài khoản, đo RAM/CPU trước và sau, phím tắt mới bên trong WebView chat, luồng tải file/chọn thư mục tải mới.

### 10.4. Việc còn lại (theo thứ tự đề xuất)

1. Đã build lại nhánh thử (có `15e43be` và các sửa mới), mở app trên Windows; **đang chờ xác nhận bảng thông báo hết lỗi**.
2. Xác nhận trên Windows các mục "chưa thử" ở 10.3, sửa lỗi nào còn.
3. Đã thêm sửa theo nguyên nhân khả dĩ của khung chat trống khi mở lại từ khay; **đang chờ xác nhận thực tế**.
4. Đã dọn thread relay proxy cũ theo owner khi đóng/xoá/evict profile, lỗi tạo WebView và sau khi test proxy; đã thêm unit test cho việc chia sẻ/giải phóng relay (`src-tauri/src/net.rs`, `REGISTRY`).
5. Đã sửa điều hướng rail: lọc nhóm/nền tảng không tự đổi profile; có ghim platform/group/profile; có mục “Dùng gần đây” và trạng thái “Chạy nền” từ WebView còn tồn tại. Bản release mới đã mở; **đang chờ Henry xác nhận thao tác thực tế**.
6. Đã sửa luồng tải file: `DownloadStarting` gắn cho mọi WebView profile, đích `<base>/Henry Chat Pro/<platform>/<profile>/<file>`; thư mục gốc tùy chọn trong Cài đặt (có chọn/đặt lại/mở); file LAN vào `<base>/Henry Chat Pro/LAN`; chống trùng tên bằng reservation và chuẩn hoá tên Windows. Bản release đã build và mở (PID mới); **đang chờ Henry tải thử và kiểm tra thư mục**.
7. Tách `src/App.tsx` thành hooks/components có `React.memo`, để thông báo/toast không vẽ lại toàn bộ giao diện.
8. Bảo mật P1 (mục 9): mật khẩu proxy vào Windows Credential Manager, CSP, tắt `withGlobalTauri`, mã hoá mã ghép đôi LAN, nonce cho title IPC, giới hạn tự cấp quyền mic/camera.
9. Đo RAM/CPU trên Windows theo tiêu chí ở mục 9.

### 10.5. Quyết định của Henry cần giữ

- Bỏ qua giới hạn 14 ngày của Zalo Web: không nghiên cứu, không bypass.
- Trả lời nhanh không tự gửi: chỉ điền vào ô chat để người dùng kiểm tra người nhận.
- Mã ghép đôi LAN hiện gửi không mã hoá trong mạng LAN; Henry chưa quyết có cần mã hoá trước khi merge PR #4 hay không.
- `src-tauri/target-win/` là thư mục sinh ra khi check target Windows trên Linux, không commit.

## 11. Kế hoạch nâng cấp theo nhánh hiện tại

Rà soát ngày 04/12/2026 trên `devin/1795281350-ui-polish`, commit `172e836`. Dùng nhánh này làm mốc đối chiếu khi xử lý các mục còn lại. Giữ hành vi ghim và phím tắt profile hiện tại, chỉ điền bản nháp khi trả lời nhanh, giữ nguyên giới hạn của Zalo Web. Các mốc 3.0.x, 3.1 và 3.2 dưới đây là đề xuất.

### 11.1. Hiện trạng đã đối chiếu

React/Vite chạy cả cửa sổ chính lẫn trung tâm thông báo. Tauri/Rust quản lý một WebView2 và thư mục phiên đăng nhập riêng cho mỗi profile. Trên Windows, WebView chat được nhúng qua HWND. Kiểm thử bố cục, focus và khay hệ thống cần chạy trên app desktop.

- Nhánh hiện tại đã có CI Windows, chạy typecheck, build frontend và `cargo check`. Đã có unit test Rust cho đường dẫn tải file và vòng đời relay proxy. [CI](.github/workflows/ci.yml), [download_utils.rs](src-tauri/src/download_utils.rs), [net.rs](src-tauri/src/net.rs).
- Mã hiện tại đã chờ đọc snapshot trước khi tự lưu, tách lệnh cập nhật bố cục khỏi việc chuyển profile, tự thoát khi chọn đóng hẳn, khởi động LAN khi mở bảng LAN lần đầu và yêu cầu mã ghép đôi để trao đổi dữ liệu. Trả lời nhanh chỉ điền bản nháp. Cấu hình quyền riêng tư toàn cục đã đi vào WebView và có cơ chế giữ qua lần tải lại. Ca thực tế theo từng dịch vụ vẫn cần chạy. [App.tsx](src/App.tsx), [lib.rs](src-tauri/src/lib.rs), [lan.rs](src-tauri/src/lan.rs).
- Trên máy Windows hiện tại, `npm.cmd run build`, `tsc --noEmit -p . --strict` và `cargo test --locked --offline --manifest-path src-tauri/Cargo.toml` đều qua. Rust qua 5/5 test. Bundle frontend khoảng 233 kB JS và 46 kB CSS trước gzip. Kiểm tra thêm `--noUnusedLocals --noUnusedParameters` còn hai mục thừa là `toggleAccountGroup` và import `React` trong `main.tsx`. Ma trận thao tác trên bản đóng gói ở mục 11.5 vẫn cần chạy.

### 11.2. P0 — Ổn định dữ liệu và thao tác chính cho 3.0.x

| Thứ tự | Công việc | Tiêu chí nghiệm thu |
| --- | --- | --- |
| 1 | Để cửa sổ chính sở hữu trạng thái workspace. `notif` hiện chạy chung `App`, gồm các effect lưu danh sách, lựa chọn, snapshot và chuyển WebView. Chuyển `notif` sang nhận dữ liệu và gửi yêu cầu thao tác cho cửa sổ chính. | Mở/ẩn/mở lại `notif` trong lúc đổi profile, đổi cài đặt hoặc thêm/xóa tài khoản. Khung chat, tài khoản đang chọn và snapshot giữ trạng thái mới nhất của cửa sổ chính. |
| 2 | Làm chắc việc lưu và khôi phục. Phân biệt snapshot chưa tồn tại, lỗi đọc và dữ liệu hỏng. Kiểm tra schema, ghi tuần tự, giữ bản hợp lệ gần nhất và lưu đủ cấu hình workspace, gồm nhóm, ghim, cài đặt và trạng thái profile đã xóa. Tương thích dữ liệu 3.0.0 và giữ thư mục phiên theo profile. | Xóa dữ liệu trình duyệt của bản thử, khôi phục snapshot cũ, đọc JSON hỏng và khởi động lại sau khi ngắt ghi. Khôi phục được dữ liệu hợp lệ, báo rõ lỗi và giữ phiên đăng nhập. |
| 3 | Trả kết quả thật cho hai thao tác. Điền bản nháp cần phản hồi từ WebView sau khi ô soạn thảo được điền và giữ bản nháp nếu thao tác thất bại. Xóa profile cần báo đang chờ hoặc thất bại khi còn tệp bị khóa, kèm cách thử lại. | Bản nháp còn nguyên nếu profile chưa mở, ô soạn thảo chưa sẵn sàng hoặc trang không được hỗ trợ. Giao diện chỉ báo xóa hoàn tất sau khi thư mục phiên đã được xóa. Khởi động lại không làm profile đã xóa xuất hiện trở lại. |
| 4 | Thêm `cargo test --locked` vào CI hiện có, rồi bổ sung test cho các ca khôi phục và dữ liệu cũ ở trên. Chạy ma trận thủ công trên bản Windows đóng gói trước khi phát hành. | Build, typecheck và test Rust qua. Kiểm tra bằng tài khoản thử cho các ca ở mục 11.5. Lưu kết quả theo commit và phiên bản WebView2. |

Điểm vào cho các mục trên là [effect khôi phục và ghi snapshot](src/App.tsx#L1011), [lệnh lưu snapshot](src-tauri/src/lib.rs#L2561), [trả lời nhanh](src-tauri/src/lib.rs#L2660) và [xóa profile](src-tauri/src/lib.rs#L2743).

### 11.3. P1 — Bảo mật và độ tin cậy cho 3.1

- Chuyển mật khẩu proxy khỏi `localStorage` và JSON sang Windows Credential Manager. Di chuyển theo profile, xác nhận đọc được thông tin mới rồi mới xóa bản cũ. Kiểm tra proxy HTTP/SOCKS5 có và không có xác thực, cùng khả năng mở lại profile sau nâng cấp. [App.tsx](src/App.tsx#L205), [net.rs](src-tauri/src/net.rs).
- Thu hẹp quyền WebView. Kiểm tra nguồn và profile của thông điệp bridge, chỉ bật thao tác cần thiết, giới hạn kích thước dữ liệu, ràng buộc nguồn cho các sự kiện đổi tiêu đề. Cấp mic/camera theo nguồn tin cậy và lựa chọn người dùng. Bật CSP cho giao diện nội bộ sau khi kiểm tra tương thích và đánh giá bỏ `withGlobalTauri`. Nghiệm thu qua đăng nhập, thông báo, phím tắt và nghe/gọi. [bridge.rs](src-tauri/src/bridge.rs#L146), [lib.rs](src-tauri/src/lib.rs#L2221), [tauri.conf.json](src-tauri/tauri.conf.json).
- Cho người dùng bật/tắt chia sẻ LAN rõ ràng và hiển thị lỗi khởi tạo để thử lại. Truyền file theo luồng từ Rust để giảm bộ nhớ tạm do base64. Ước lượng riêng phương án ghép đôi có mã hóa vì ảnh hưởng tương thích giữa hai máy. Kiểm thử sai mã, hết hạn, ngắt giữa chừng, tải đồng thời và kết nối tới bản cũ. [App.tsx](src/App.tsx#L867), [lan.rs](src-tauri/src/lan.rs).
- Đưa lỗi tải WebView2 lên giao diện, gồm thư mục không ghi được, tải bị hủy, tải gián đoạn và trạng thái thư mục đích. Kiểm tra đích mặc định, đích tùy chỉnh sau khi mở lại, trùng tên khi tải đồng thời và xử lý khi thư mục đã chọn không còn khả dụng. [lib.rs](src-tauri/src/lib.rs#L1671), [download_utils.rs](src-tauri/src/download_utils.rs).

### 11.4. P2 — Hiệu năng và bảo trì cho 3.2

- Đo bản release hiện tại với 1, 3 và 10 profile đã mở lần lượt, ghi số WebView còn sống, tổng RAM/CPU cây tiến trình app và WebView2, thời gian mở nguội, đổi profile đang mở, mở lại profile đã giải phóng và phục hồi từ khay. Đo cả khi có tin nhắn và khi app nằm ở khay. Dùng cùng cấu hình phần cứng, WebView2 và profile khi so sánh.
- Dựa vào số đo để chỉnh chính sách ngủ và giải phóng WebView. Ưu tiên giữ các profile cần nhận thông báo. Kiểm tra vòng đời khi profile đang có cuộc gọi hoặc lượt tải. Tách số đo chuyển nhanh và chuyển nguội để thấy đúng chi phí. [lib.rs](src-tauri/src/lib.rs#L1478).
- Tách `App.tsx` theo workspace, thông báo, LAN và cài đặt. Ở Rust, tách theo vòng đời WebView, thông báo, tải file và lưu trữ, giữ giao diện lệnh Tauri tương thích trong từng bước. Thực thi TypeScript `strict` qua CI, xử lý hai mục thừa trước khi bật kiểm tra biến không dùng. Cập nhật dependency theo nhóm nhỏ sau khi có đủ kiểm thử hồi quy.
- Chuẩn hóa hướng dẫn build và đóng gói cho Windows. Dùng cài dependency theo lockfile và cung cấp bộ cài kiểm thử từ CI. Xác minh cài mới và nâng cấp tại chỗ bằng bộ dữ liệu 3.0.0 trước khi phát hành.

### 11.5. Ma trận kiểm thử Windows trước khi phát hành

| Luồng | Ca nghiệm thu |
| --- | --- |
| Khay và khung chat | Thu xuống khay, mở bằng double-click, mở bằng thông báo, đổi cửa sổ đang focus, khôi phục profile dùng lần cuối, đóng hẳn khi tắt thu xuống khay. Thử lặp lại và thử trên hai mức DPI. |
| Nhiều profile | Mở hai tài khoản cùng nền tảng để xác nhận cách ly phiên. Lọc nhóm/nền tảng giữ nguyên profile đang chọn. Dùng phím chuyển profile từ ô chat và kiểm tra danh sách đang chạy sau khi đóng hoặc giải phóng WebView. |
| Thông báo và gọi | Nhận tin khi app hiện, ở khay và có profile nền. Mở đúng profile từ thông báo, kiểm tra chế độ điền bản nháp, quyền mic/camera và nghe/gọi theo nền tảng hỗ trợ. |
| Tải file và LAN | Kiểm tra tải mặc định/tùy chỉnh, tên tiếng Việt, trùng tên, hủy tải, thư mục mất quyền ghi, gửi/nhận hai máy và gián đoạn giữa chừng. |
| Dữ liệu và nâng cấp | Sao lưu/khôi phục, nâng cấp giữ nhóm/ghim/phiên đăng nhập, khởi động với JSON hỏng, xóa profile khi tệp còn khóa. Thử quyền riêng tư sau khi tải lại trên từng dịch vụ hỗ trợ. |

## 12. Cài đặt và phát hành Windows 3.1

Phiên bản 3.1 bỏ chia sẻ LAN, cuộc gọi ở cấp ứng dụng và trung tâm thông báo. Công tắc **Cài đặt → Thông báo → Hiện popup tin nhắn ở góc dưới bên phải** áp dụng cho các tài khoản đã bật thông báo. Có thể bấm popup để mở tài khoản tương ứng.

### Bản portable

Chạy `npm run build:portable`. Giải nén `dist-portable/Henry-Chat-Pro-Portable-Windows-x64.zip` vào thư mục có quyền ghi. Mở `Henry Chat Pro Portable.exe` và giữ `portable.flag` cạnh tệp exe. Ứng dụng lưu cấu hình, phiên WebView2 và thư mục tải mặc định trong `data/` cạnh exe. Windows cần có Microsoft Edge WebView2 Runtime. Phiên đăng nhập khi chuyển sang máy hoặc tài khoản Windows khác phụ thuộc vào cơ chế bảo vệ dữ liệu của WebView2.

### Phát hành bản có cập nhật tự động

1. Tạo cặp khóa ký Tauri bằng `npm run tauri -- signer generate --write-keys <đường-dẫn-ngoài-repo>`. Giữ khóa riêng và mật khẩu ở nơi an toàn.
2. Trong GitHub Actions của kho nguồn, lưu nội dung khóa công khai vào biến `HENRY_UPDATER_PUBLIC_KEY`, nội dung khóa riêng vào secret `TAURI_SIGNING_PRIVATE_KEY` và mật khẩu vào secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` nếu có.
3. Đồng bộ phiên bản trong `package.json`, `Cargo.toml` và `tauri.conf.json`, rồi đẩy tag ổn định tương ứng, ví dụ `v3.1.0`. Workflow [Release Windows](.github/workflows/release-windows.yml) tạo bộ cài NSIS, ZIP portable và manifest `latest.json` cho cả hai loại bản phát hành. Máy người dùng cần truy cập được GitHub Release.

Bản phát hành từ workflow kiểm tra bản mới khi mở ứng dụng, định kỳ khi ứng dụng đang chạy và qua nút **Kiểm tra cập nhật** trong Cài đặt. Sau khi gói tải xuống vượt qua xác thực chữ ký và phiên bản, bản cài đặt chạy bộ cài NSIS. Bản portable thay tệp exe rồi mở lại với cùng thư mục dữ liệu.
