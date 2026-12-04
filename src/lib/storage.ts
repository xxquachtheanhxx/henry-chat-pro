import { AccountProfile, PlatformItem, ProxyConfig, WorkspaceSettings } from "../types";

export let storageWarning = "";

export function loadJson<T>(key: string, fallback: T): T {
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(key);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as T;
    return parsed ?? fallback;
  } catch {
    storageWarning =
      "⚠️ Dữ liệu cài đặt bị lỗi định dạng — đã sao lưu bản gốc và khôi phục tài khoản từ đĩa.";
    try {
      if (raw) localStorage.setItem(`${key}__corrupt_backup`, raw);
    } catch {
      /* bỏ qua */
    }
    return fallback;
  }
}

/** Ghi localStorage; nếu vượt hạn mức thì bỏ bớt ảnh đại diện (dữ liệu lớn nhất) rồi thử lại. */
export function saveJson(key: string, value: unknown): boolean {
  try {
    localStorage.setItem(key, JSON.stringify(value));
    return true;
  } catch {
    try {
      const slim = JSON.stringify(value, (k, v) => (k === "avatarDataUrl" ? undefined : v));
      localStorage.setItem(key, slim);
      return false;
    } catch {
      return false;
    }
  }
}

export function normalizeUrl(raw: string): string {
  const t = (raw || "").trim();
  if (!t) return "";
  if (/^https?:\/\//i.test(t)) return t;
  return `https://${t}`;
}

export function normalizeProxy(input?: Partial<ProxyConfig> | null): ProxyConfig {
  const src = input || {};
  const password = String(src.password || "");
  return {
    enabled: !!src.enabled,
    kind: src.kind === "socks5" ? "socks5" : "http",
    host: String(src.host || "").trim(),
    port: Math.max(0, Math.min(65535, Number(src.port) || 0)),
    username: String(src.username || ""),
    password,
    hasPassword: !!src.hasPassword || password.length > 0,
    bypass: String(src.bypass || "").trim(),
  };
}

/** Loại bỏ mật khẩu plaintext trước khi ghi ra localStorage / snapshot JSON. */
export function redactAccountsForStorage(accounts: AccountProfile[]): AccountProfile[] {
  return accounts.map((acc) => {
    if (!acc.web?.proxy) return acc;
    const proxy = normalizeProxy(acc.web.proxy);
    return {
      ...acc,
      web: {
        ...acc.web,
        proxy: {
          ...proxy,
          password: "",
          hasPassword: !!proxy.hasPassword || proxy.password.length > 0,
        },
      },
    };
  });
}

/** Chuỗi JSON gửi xuống Rust để tạo WebView với proxy/privacy của profile. */
export function webConfigJson(acc: AccountProfile | null): string {
  const proxy = normalizeProxy(acc?.web?.proxy);
  return JSON.stringify({
    proxy: {
      ...proxy,
      password: "",
    },
    privacy: acc?.web?.privacy,
  });
}

export function normalizeSettings(saved?: Partial<WorkspaceSettings> | null): WorkspaceSettings {
  const s = saved || {};
  return {
    muteSound: !!s.muteSound,
    messagePopups: s.messagePopups !== false,
    alwaysOnTop: !!s.alwaysOnTop,
    minimizeToTray: typeof s.minimizeToTray === "boolean" ? s.minimizeToTray : true,
    privacyBlockReadReceipts:
      typeof s.privacyBlockReadReceipts === "boolean" ? s.privacyBlockReadReceipts : false,
    privacyBlockTyping:
      typeof s.privacyBlockTyping === "boolean" ? s.privacyBlockTyping : false,
    maxLiveWebviews: typeof s.maxLiveWebviews === "number" ? s.maxLiveWebviews : 3,
    sleepHiddenProfiles: !!s.sleepHiddenProfiles,
    theme: s.theme === "light" || s.theme === "dark" ? s.theme : "system",
    hideAccountPanel: !!s.hideAccountPanel,
    railSide: s.railSide === "right" ? "right" : "left",
  };
}

export function makeAccountId(): string {
  return `acc_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export function makePlatformId(): string {
  return `plat_${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
}

export function profileInitials(name: string): string {
  const words = (name || "").trim().split(/\s+/).filter(Boolean);
  if (words.length === 0) return "?";
  if (words.length === 1) return words[0].slice(0, 2).toUpperCase();
  return (words[0][0] + words[words.length - 1][0]).toUpperCase();
}

/** Bổ sung nền tảng còn thiếu cho các tài khoản cũ. */
export function reconcilePlatforms(
  platforms: PlatformItem[],
  accounts: AccountProfile[]
): PlatformItem[] {
  const known = new Set(platforms.map((p) => p.id));
  const extras: PlatformItem[] = [];

  accounts.forEach((acc) => {
    if (!acc.platformId || known.has(acc.platformId)) return;
    known.add(acc.platformId);

    let host = "";
    try {
      host = new URL(normalizeUrl(acc.customUrl || "")).hostname.replace(/^www\./, "");
    } catch {
      host = "";
    }
    const label = host || acc.platformId;
    extras.push({
      id: acc.platformId,
      name: label,
      url: acc.customUrl ? normalizeUrl(acc.customUrl) : "",
      color: "#64748B",
      badge: label.slice(0, 2).toUpperCase(),
    });
  });

  return extras.length > 0 ? [...platforms, ...extras] : platforms;
}

export function playAlertTone() {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    const ctx = new AudioCtx();
    const playBeep = (freq: number, startOffset: number, dur: number, vol: number) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, ctx.currentTime + startOffset);
      gain.gain.setValueAtTime(0.001, ctx.currentTime + startOffset);
      gain.gain.exponentialRampToValueAtTime(vol, ctx.currentTime + startOffset + 0.02);
      gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + startOffset + dur);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(ctx.currentTime + startOffset);
      osc.stop(ctx.currentTime + startOffset + dur + 0.02);
    };
    playBeep(660, 0, 0.14, 0.09);
    playBeep(880, 0.15, 0.22, 0.08);
    setTimeout(() => {
      ctx.close().catch(() => {});
    }, 1500);
  } catch {
    /* bỏ qua */
  }
}

/** Nén ảnh đại diện về 128×128 để nhẹ localStorage. */
export function resizeImageToDataUrl(file: File, maxSize = 128): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const canvas = document.createElement("canvas");
        canvas.width = maxSize;
        canvas.height = maxSize;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          resolve(String(reader.result || ""));
          return;
        }
        const minSide = Math.min(img.width, img.height);
        const sx = (img.width - minSide) / 2;
        const sy = (img.height - minSide) / 2;
        ctx.clearRect(0, 0, maxSize, maxSize);
        ctx.drawImage(img, sx, sy, minSide, minSide, 0, 0, maxSize, maxSize);
        resolve(canvas.toDataURL("image/png", 0.92));
      };
      img.onerror = () => reject(new Error("Không đọc được định dạng ảnh này"));
      img.src = String(reader.result || "");
    };
    reader.onerror = () => reject(new Error("Lỗi đọc file ảnh"));
    reader.readAsDataURL(file);
  });
}
