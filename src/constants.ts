import { AccountProfile, PlatformItem, ProxyConfig } from "./types";

export const RAIL_WIDTH = 56;
export const SIDEBAR_WIDTH = 310;
export const CUSTOM_URL_OPTION_VALUE = "__custom_url__";

export const DEFAULT_PROXY: ProxyConfig = {
  enabled: false,
  kind: "http",
  host: "",
  port: 0,
  username: "",
  password: "",
  hasPassword: false,
  bypass: "",
};

export const LS_PLATFORMS = "bch_pro_platforms_v1";
export const LS_ACCOUNTS = "bch_pro_accounts_v1";
export const LS_GROUPS = "bch_pro_groups_v1";
export const LS_SETTINGS = "bch_pro_settings_v1";
export const LS_SELECTED = "bch_pro_selected_account_v1";
/** Profile đã bị người dùng xoá hẳn — không tự khôi phục lại từ đĩa. */
export const LS_DELETED = "bch_pro_deleted_profiles_v1";
export const LS_RECENT = "bch_pro_recent_profiles_v1";

export const DEFAULT_PLATFORMS: PlatformItem[] = [
  {
    id: "zalo",
    name: "Zalo Web",
    url: "https://chat.zalo.me",
    color: "#0068FF",
    badge: "ZL",
    isBuiltIn: true,
  },
  {
    id: "messenger",
    name: "Messenger",
    url: "https://www.messenger.com",
    color: "#8B5CF6",
    badge: "MS",
    isBuiltIn: true,
  },
  {
    id: "telegram",
    name: "Telegram",
    url: "https://web.telegram.org/k/",
    color: "#0284C7",
    badge: "TG",
    isBuiltIn: true,
  },
  {
    id: "whatsapp",
    name: "WhatsApp",
    url: "https://web.whatsapp.com",
    color: "#10B981",
    badge: "WA",
    isBuiltIn: true,
  },
];

export const DEFAULT_ACCOUNTS: AccountProfile[] = [
  {
    id: "zalo_cong_viec",
    name: "Zalo Công Việc",
    platformId: "zalo",
    pinned: true,
    createdAt: Date.now() - 120000,
  },
  {
    id: "zalo_ca_nhan",
    name: "Zalo Cá Nhân",
    platformId: "zalo",
    createdAt: Date.now() - 90000,
  },
  {
    id: "messenger_chinh",
    name: "Messenger Chính",
    platformId: "messenger",
    createdAt: Date.now() - 60000,
  },
  {
    id: "tele_main",
    name: "Telegram Chính",
    platformId: "telegram",
    createdAt: Date.now() - 30000,
  },
];
