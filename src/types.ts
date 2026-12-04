export interface PlatformItem {
  id: string;
  name: string;
  url: string;
  color: string;
  badge: string;
  isBuiltIn?: boolean;
  pinned?: boolean;
}

export interface ProxyConfig {
  enabled: boolean;
  kind: "http" | "socks5";
  host: string;
  port: number;
  username: string;
  /** Mật khẩu chỉ tồn tại tạm trong bộ nhớ khi chỉnh sửa; trên đĩa lưu bằng Windows DPAPI. */
  password: string;
  hasPassword?: boolean;
  bypass: string;
}

/** Cấu hình web riêng của profile (schema v3). */
export interface PrivacyConfig {
  blockReadReceipts: boolean;
  blockTyping: boolean;
}

export interface ProfileWebConfig {
  proxy: ProxyConfig;
  privacy?: PrivacyConfig;
}

export interface ProxyTestResult {
  ok: boolean;
  ip: string;
  latency_ms: number;
  via: string;
  message: string;
}

export interface DownloadDirInfo {
  base: string;
  effective: string;
}

export interface UserGroup {
  id: string;
  name: string;
  color: string;
  pinned?: boolean;
  createdAt: number;
}

export interface AccountProfile {
  id: string;
  name: string;
  platformId: string;
  /** Thứ tự hiển thị (kéo thả để thay đổi). */
  order?: number;
  customUrl?: string;
  avatarDataUrl?: string;
  pinned?: boolean;
  notificationsEnabled?: boolean;
  /** Nhóm người dùng tự tạo (một tài khoản có thể thuộc nhiều nhóm). */
  groupIds?: string[];
  /** Schema v3: cấu hình mạng/vân tay riêng cho từng profile. */
  web?: ProfileWebConfig;
  createdAt: number;
}

export interface ProfileAlertEvent {
  profile_id: string;
  platform: string;
  kind: string;
  unread_count: number;
  title: string;
  body: string;
}

export interface ProfileAlertState {
  unreadCount: number;
  lastTitle?: string;
  lastBody?: string;
}

export type ThemeMode = "light" | "dark" | "system";

export type RailSide = "left" | "right";

export interface WorkspaceSettings {
  muteSound: boolean;
  messagePopups: boolean;
  alwaysOnTop: boolean;
  /** Thu xuống khay hệ thống khi bấm đóng thay vì thoát */
  minimizeToTray: boolean;
  /** Chặn gửi tín hiệu "đã đọc" */
  privacyBlockReadReceipts: boolean;
  /** Chặn gửi tín hiệu "đang gõ" */
  privacyBlockTyping: boolean;
  /** Số WebView giữ chạy đồng thời (0 = không giới hạn) */
  maxLiveWebviews: number;
  /** Cho mọi tài khoản đang ẩn "ngủ" để tiết kiệm RAM/CPU (không báo tin mới khi ngủ) */
  sleepHiddenProfiles: boolean;
  /** Sáng / Tối / Theo hệ thống */
  theme: ThemeMode;
  /** Ẩn toàn bộ khung tài khoản, chỉ còn thanh điều hướng */
  hideAccountPanel: boolean;
  /** Thanh điều hướng đặt ở bên trái hay bên phải ứng dụng */
  railSide: RailSide;
}

export type SidebarFilter =
  | { kind: "all" }
  | { kind: "platform"; id: string }
  | { kind: "group"; id: string };

export interface SnapshotLoadResult {
  status: "missing" | "ok" | "recovered_bak" | "corrupt";
  payload: string | null;
  error: string | null;
}

export interface DownloadEventPayload {
  status: "error" | "interrupted";
  fileName?: string;
  error?: string;
  path?: string;
}
