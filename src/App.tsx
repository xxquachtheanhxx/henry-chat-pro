import React, { useState, useEffect, useMemo, useCallback, useRef } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { listen } from "@tauri-apps/api/event";
import logoUrl from "./assets/logo.png";
import { useAppUpdate } from "./useAppUpdate";
import {
  AccountProfile,
  DownloadDirInfo,
  DownloadEventPayload,
  PlatformItem,
  PrivacyConfig,
  ProfileAlertEvent,
  ProfileAlertState,
  ProxyConfig,
  ProxyTestResult,
  SidebarFilter,
  SnapshotLoadResult,
  UserGroup,
  WorkspaceSettings,
} from "./types";
import {
  DEFAULT_ACCOUNTS,
  DEFAULT_PLATFORMS,
  DEFAULT_PROXY,
  LS_ACCOUNTS,
  LS_DELETED,
  LS_GROUPS,
  LS_PLATFORMS,
  LS_RECENT,
  LS_SELECTED,
  LS_SETTINGS,
  RAIL_WIDTH,
  SIDEBAR_WIDTH,
} from "./constants";
import { TAURI_READY, callTauri, callTauriResult } from "./lib/tauri";
import {
  loadJson,
  makeAccountId,
  makePlatformId,
  normalizeProxy,
  normalizeSettings,
  normalizeUrl,
  playAlertTone,
  profileInitials,
  reconcilePlatforms,
  redactAccountsForStorage,
  resizeImageToDataUrl,
  saveJson,
  storageWarning,
  webConfigJson,
} from "./lib/storage";
import AccountCard from "./components/AccountCard";
import AddAccountModal from "./components/modals/AddAccountModal";
import EditAccountModal from "./components/modals/EditAccountModal";
import AddPlatformModal from "./components/modals/AddPlatformModal";
import SettingsModal from "./components/modals/SettingsModal";
import GroupManagerModal from "./components/modals/GroupManagerModal";
import DeleteConfirmModal from "./components/modals/DeleteConfirmModal";

/* ============================================================================
   Henry Chat Pro — Workspace đa tài khoản web
   Mỗi tài khoản là một WebView2 riêng (do lớp Rust quản lý), giữ phiên đăng nhập
   độc lập. Mật khẩu proxy được bảo vệ bằng Windows DPAPI.
   ============================================================================ */

export default function App() {
  const [appVersion, setAppVersion] = useState("3.1.0");
  useEffect(() => {
    if (!TAURI_READY) return;
    void getVersion()
      .then((v) => {
        if (v) setAppVersion(v);
      })
      .catch(() => {});
  }, []);

  /* ------------------------------- Dữ liệu ------------------------------- */
  const [platforms, setPlatforms] = useState<PlatformItem[]>(() => {
    const saved = loadJson<PlatformItem[]>(LS_PLATFORMS, DEFAULT_PLATFORMS);
    const base = Array.isArray(saved) && saved.length > 0 ? saved : DEFAULT_PLATFORMS;
    return reconcilePlatforms(base, loadJson<AccountProfile[]>(LS_ACCOUNTS, []));
  });

  // localStorage trống lúc mở app => danh sách đang là dữ liệu mẫu, bản sao lưu trên đĩa được ưu tiên.
  const seededDefaultsRef = useRef(!localStorage.getItem(LS_ACCOUNTS));
  const [snapshotRestored, setSnapshotRestored] = useState(!TAURI_READY);
  const blockSnapshotOverwriteRef = useRef(false);
  const appUpdate = useAppUpdate(TAURI_READY && snapshotRestored);

  const [accounts, setAccounts] = useState<AccountProfile[]>(() => {
    if (!localStorage.getItem(LS_ACCOUNTS)) return DEFAULT_ACCOUNTS;
    const saved = loadJson<AccountProfile[] | null>(LS_ACCOUNTS, null);
    if (!Array.isArray(saved)) return [];
    return saved.map((a, i) => ({
      ...a,
      order: typeof a.order === "number" ? a.order : i * 10,
    }));
  });

  const [draggedProfileId, setDraggedProfileId] = useState<string | null>(null);
  const [dragOverProfileId, setDragOverProfileId] = useState<string | null>(null);

  const [groups, setGroups] = useState<UserGroup[]>(() => {
    const saved = loadJson<UserGroup[] | null>(LS_GROUPS, null);
    return Array.isArray(saved) ? saved : [];
  });

  const [selectedAccountId, setSelectedAccountId] = useState<string>(() => {
    const saved = localStorage.getItem(LS_SELECTED);
    if (saved) return saved;
    const first = loadJson<AccountProfile[]>(LS_ACCOUNTS, DEFAULT_ACCOUNTS)[0];
    return first?.id || "";
  });
  const [recentProfileIds, setRecentProfileIds] = useState<string[]>(() =>
    loadJson<string[]>(LS_RECENT, [])
  );
  const [runningProfileIds, setRunningProfileIds] = useState<string[]>([]);

  const [sidebarFilter, setSidebarFilter] = useState<SidebarFilter>({ kind: "all" });
  const [settings, setSettings] = useState<WorkspaceSettings>(() =>
    normalizeSettings(loadJson<Partial<WorkspaceSettings>>(LS_SETTINGS, {}))
  );

  const [profileAlerts, setProfileAlerts] = useState<Record<string, ProfileAlertState>>({});

  /* -------------------------------- Modals -------------------------------- */
  const [showSettings, setShowSettings] = useState(false);
  const [downloadDirInfo, setDownloadDirInfo] = useState<DownloadDirInfo | null>(null);

  const [panelPeek, setPanelPeek] = useState(false);
  const [railGroupMenu, setRailGroupMenu] = useState<{
    kind: "group" | "platform" | "recent";
    id: string;
    top: number;
  } | null>(null);
  const panelVisible = !settings.hideAccountPanel || panelPeek;
  const accountPanelSpan = panelVisible ? RAIL_WIDTH + SIDEBAR_WIDTH : RAIL_WIDTH;
  const leftInset = settings.railSide === "left" ? accountPanelSpan : 0;
  const rightInset = settings.railSide === "right" ? accountPanelSpan : 0;

  const [showAddAccount, setShowAddAccount] = useState(false);
  const [showEditAccount, setShowEditAccount] = useState(false);
  const [showAddPlatform, setShowAddPlatform] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<AccountProfile | null>(null);
  const [deletingAccount, setDeletingAccount] = useState(false);
  const [showGroupManager, setShowGroupManager] = useState(false);
  const [newGroupName, setNewGroupName] = useState("");
  const [newGroupColor, setNewGroupColor] = useState("#6366F1");
  const [editingGroupId, setEditingGroupId] = useState<string | null>(null);

  /* ------------------------------ Form state ------------------------------ */
  const [newAccName, setNewAccName] = useState("");
  const [newAccPlatformId, setNewAccPlatformId] = useState("zalo");
  const [newAccCustomUrl, setNewAccCustomUrl] = useState("");
  const [newAccNotify, setNewAccNotify] = useState(true);
  const [newAccAvatar, setNewAccAvatar] = useState<string | undefined>(undefined);
  const [newAccGroupIds, setNewAccGroupIds] = useState<string[]>([]);

  const [editingAccount, setEditingAccount] = useState<AccountProfile | null>(null);
  const [editName, setEditName] = useState("");
  const [editCustomUrl, setEditCustomUrl] = useState("");
  const [editGroupIds, setEditGroupIds] = useState<string[]>([]);
  const [editNotify, setEditNotify] = useState(true);
  const [editAvatar, setEditAvatar] = useState<string | undefined>(undefined);
  const [editTab, setEditTab] = useState<"general" | "network">("general");
  const [editProxy, setEditProxy] = useState<ProxyConfig>(DEFAULT_PROXY);
  const [editPrivacy, setEditPrivacy] = useState<PrivacyConfig>({
    blockReadReceipts: false,
    blockTyping: false,
  });
  const [proxyTesting, setProxyTesting] = useState(false);
  const [proxyResult, setProxyResult] = useState<ProxyTestResult | null>(null);
  const [bridgeStatus, setBridgeStatus] = useState("");
  const [webConfigVersion, setWebConfigVersion] = useState(0);

  const [newPlatName, setNewPlatName] = useState("");
  const [newPlatUrl, setNewPlatUrl] = useState("");
  const [newPlatColor, setNewPlatColor] = useState("#6366F1");
  const [newPlatBadge, setNewPlatBadge] = useState("");

  const [statusMessage, setStatusMessage] = useState(
    "Sẵn sàng — mỗi tài khoản giữ phiên đăng nhập riêng"
  );

  /* -------------------------------- Helper -------------------------------- */
  const getPlatform = useCallback(
    (id: string): PlatformItem => {
      return (
        platforms.find((p) => p.id === id) || {
          id,
          name: id,
          url: "",
          color: "#475569",
          badge: (id || "?").slice(0, 2).toUpperCase(),
        }
      );
    },
    [platforms]
  );

  const accountUrl = useCallback(
    (acc: AccountProfile): string => {
      const plat = getPlatform(acc.platformId);
      return normalizeUrl((acc.customUrl || "").trim() || plat.url);
    },
    [getPlatform]
  );

  const railFlyoutOverlay = railGroupMenu !== null && !panelVisible;
  const anyModalOpen =
    showSettings ||
    showAddAccount ||
    showEditAccount ||
    showAddPlatform ||
    showGroupManager ||
    railFlyoutOverlay ||
    deleteTarget !== null;

  const closeAllModals = useCallback(() => {
    setFormError("");
    setShowSettings(false);
    setShowAddAccount(false);
    setShowEditAccount(false);
    setShowAddPlatform(false);
    setShowGroupManager(false);
    setDeleteTarget(null);
  }, []);

  const flashStatus = useCallback((msg: string) => {
    setStatusMessage(msg);
  }, []);

  const [formError, setFormError] = useState("");
  const showFormError = useCallback((msg: string) => setFormError(msg), []);
  useEffect(() => {
    if (!formError) return;
    const t = window.setTimeout(() => setFormError(""), 5000);
    return () => window.clearTimeout(t);
  }, [formError]);

  /* ----------------------------- Persistence ------------------------------ */
  useEffect(() => {
    saveJson(LS_PLATFORMS, platforms);
  }, [platforms]);

  useEffect(() => {
    saveJson(LS_GROUPS, groups);
  }, [groups]);

  useEffect(() => {
    const safeAccounts = redactAccountsForStorage(accounts);
    if (!saveJson(LS_ACCOUNTS, safeAccounts)) {
      flashStatus("⚠️ Bộ nhớ lưu trữ đầy: đã lưu danh sách tài khoản không kèm ảnh đại diện.");
    }
  }, [accounts, flashStatus]);

  useEffect(() => {
    let lastSent = "";
    const sendWidth = () => {
      const viewport = document.querySelector(".bch-chat-viewport");
      const rect = viewport ? viewport.getBoundingClientRect() : null;
      const left = rect ? Math.round(rect.left) : leftInset;
      const right = rect ? Math.round(window.innerWidth - rect.right) : rightInset;
      const key = `${left}:${right}`;
      if (key === lastSent) return;
      lastSent = key;
      void callTauri("set_chat_insets", { left, right });
    };
    let frame = 0;
    let stopAt = 0;
    const tick = (ts: number) => {
      sendWidth();
      frame = ts < stopAt ? requestAnimationFrame(tick) : 0;
    };
    const track = (ms = 420) => {
      stopAt = performance.now() + ms;
      if (!frame) frame = requestAnimationFrame(tick);
    };
    sendWidth();
    track();
    const onResize = () => track(260);
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      if (frame) cancelAnimationFrame(frame);
    };
  }, [settings.theme, leftInset, rightInset, panelVisible, settings.railSide, selectedAccountId]);

  useEffect(() => {
    saveJson(LS_SETTINGS, settings);
    void callTauri("set_minimize_to_tray", { enabled: settings.minimizeToTray });
    void callTauri("set_privacy_mode", {
      blockReadReceipts: settings.privacyBlockReadReceipts,
      blockTyping: settings.privacyBlockTyping,
    });
  }, [settings]);

  useEffect(() => {
    if (!settings.hideAccountPanel) setPanelPeek(false);
  }, [settings.hideAccountPanel]);

  useEffect(() => {
    if (!railGroupMenu) return;
    const onDown = (e: MouseEvent) => {
      const el = e.target as HTMLElement | null;
      if (
        el?.closest(".bch-rail-flyout") ||
        el?.closest(".bch-rail-group-btn") ||
        el?.closest(".bch-rail-recent-btn") ||
        el?.closest(".bch-rail-pin")
      )
        return;
      setRailGroupMenu(null);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setRailGroupMenu(null);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [railGroupMenu]);

  /* ------------------------------ Theme ------------------------------ */
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const resolved =
        settings.theme === "system" ? (media.matches ? "dark" : "light") : settings.theme;
      document.documentElement.dataset.theme = resolved;
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings.theme]);

  useEffect(() => {
    try {
      localStorage.setItem(LS_SELECTED, selectedAccountId);
    } catch {
      /* bỏ qua */
    }
  }, [selectedAccountId]);

  useEffect(() => {
    saveJson(LS_RECENT, recentProfileIds.slice(0, 8));
  }, [recentProfileIds]);

  useEffect(() => {
    if (!selectedAccountId) return;
    setRecentProfileIds((prev) =>
      [selectedAccountId, ...prev.filter((id) => id !== selectedAccountId)].slice(0, 8)
    );
  }, [selectedAccountId]);

  useEffect(() => {
    if (!TAURI_READY) return;
    void callTauri("update_tray_profiles", {
      profiles: accounts.map((a) => ({
        id: a.id,
        name: a.name,
        platformName: getPlatform(a.platformId).name,
      })),
    });
  }, [accounts, getPlatform]);

  useEffect(() => {
    if (!TAURI_READY) return;
    void callTauri("show_main_window");
  }, []);

  // Khôi phục từ bản sao lưu trên đĩa + di chuyển mật khẩu proxy plaintext sang Windows DPAPI.
  useEffect(() => {
    if (!TAURI_READY) return;
    let cancelled = false;
    void (async () => {
      try {
        await restoreFromDisk();
      } finally {
        if (!cancelled) setSnapshotRestored(true);
      }
    })();

    async function migratePlaintextPasswords(list: AccountProfile[]): Promise<AccountProfile[]> {
      let changed = false;
      const out: AccountProfile[] = [];
      for (const acc of list) {
        const plain = acc.web?.proxy?.password || "";
        if (!plain) {
          out.push(acc);
          continue;
        }
        const res = await callTauriResult("set_profile_proxy_password", {
          profileId: acc.id,
          password: plain,
        });
        if (res.ok && acc.web) {
          changed = true;
          out.push({
            ...acc,
            web: {
              ...acc.web,
              proxy: { ...acc.web.proxy, password: "", hasPassword: true },
            },
          });
        } else {
          out.push(acc);
        }
      }
      return changed ? out : list;
    }

    async function restoreFromDisk() {
      const [dirs, snapRes] = await Promise.all([
        callTauri<string[]>("list_profile_dirs"),
        callTauriResult<SnapshotLoadResult>("load_workspace_snapshot"),
      ]);
      if (cancelled) return;

      const snap = snapRes.ok ? snapRes.value : undefined;
      if (snap?.status === "corrupt") {
        blockSnapshotOverwriteRef.current = true;
        flashStatus(
          `⚠️ Tệp sao lưu bị hỏng (${snap.error || "lỗi JSON"}) — không tự ghi đè để giữ dữ liệu gốc.`
        );
      }

      let snapAccounts: AccountProfile[] = [];
      let snapPlatforms: PlatformItem[] = [];
      let snapGroups: UserGroup[] = [];
      let snapDeleted: string[] = [];
      let snapRecent: string[] = [];
      let snapSettings: Partial<WorkspaceSettings> | null = null;
      let snapSelectedId = "";

      if (snap?.payload) {
        try {
          const parsed = JSON.parse(snap.payload) as {
            accounts?: AccountProfile[];
            platforms?: PlatformItem[];
            groups?: UserGroup[];
            deleted?: string[];
            recentProfileIds?: string[];
            settings?: Partial<WorkspaceSettings>;
            selectedAccountId?: string;
          };
          if (Array.isArray(parsed.accounts)) snapAccounts = parsed.accounts;
          if (Array.isArray(parsed.platforms)) snapPlatforms = parsed.platforms;
          if (Array.isArray(parsed.groups)) snapGroups = parsed.groups;
          if (Array.isArray(parsed.deleted)) snapDeleted = parsed.deleted;
          if (Array.isArray(parsed.recentProfileIds)) snapRecent = parsed.recentProfileIds;
          if (parsed.settings && typeof parsed.settings === "object") snapSettings = parsed.settings;
          if (typeof parsed.selectedAccountId === "string") snapSelectedId = parsed.selectedAccountId;
        } catch {
          /* bản sao lưu hỏng thì bỏ qua */
        }
      }

      if (!localStorage.getItem(LS_GROUPS) && snapGroups.length > 0) {
        setGroups(snapGroups);
      }
      if (!localStorage.getItem(LS_SETTINGS) && snapSettings) {
        setSettings(normalizeSettings(snapSettings));
      }
      if (!localStorage.getItem(LS_RECENT) && snapRecent.length > 0) {
        setRecentProfileIds(snapRecent);
      }
      const localTombstones = loadJson<string[]>(LS_DELETED, []);
      const tombstones = Array.from(new Set([...localTombstones, ...snapDeleted]));
      if (tombstones.length > localTombstones.length) {
        saveJson(LS_DELETED, tombstones);
      }

      const mergedAccounts = accounts.map((a) => {
        const fromBackup = snapAccounts.find((s) => s.id === a.id);
        if (
          fromBackup &&
          a.name.startsWith("Khôi phục ·") &&
          typeof fromBackup.name === "string" &&
          !fromBackup.name.startsWith("Khôi phục ·")
        ) {
          return { ...a, name: fromBackup.name, customUrl: fromBackup.customUrl };
        }
        return a;
      });
      const mergedPlatforms = platforms.map((p) => {
        const fromBackup = snapPlatforms.find((s) => s.id === p.id);
        if (fromBackup && (!p.url || p.url === "") && fromBackup.url) {
          return { ...p, name: fromBackup.name, url: fromBackup.url, color: fromBackup.color || p.color };
        }
        return p;
      });

      let baseAccounts = mergedAccounts;
      let basePlatforms = mergedPlatforms;
      let restoredFromBackup = false;
      if ((baseAccounts.length === 0 || seededDefaultsRef.current) && snapAccounts.length > 0) {
        baseAccounts = snapAccounts;
        if (snapPlatforms.length > 0) basePlatforms = snapPlatforms;
        restoredFromBackup = true;
      }

      const known = new Set(baseAccounts.map((a) => `${a.platformId}/${a.id}`));
      const diskDirs = Array.isArray(dirs) ? dirs : [];
      const missing = diskDirs.filter((d) => !known.has(d) && !tombstones.includes(d));

      const recovered: AccountProfile[] = missing.map((entry) => {
        const [platformId, profileId] = entry.split("/");
        const fromBackup = snapAccounts.find((a) => a.id === profileId);
        if (fromBackup) {
          return { ...fromBackup, platformId: fromBackup.platformId || platformId };
        }
        return {
          id: profileId,
          name: `Khôi phục · ${profileId}`,
          platformId,
          notificationsEnabled: true,
          createdAt: Date.now(),
        };
      });

      const finalAccounts = await migratePlaintextPasswords([...baseAccounts, ...recovered]);
      if (cancelled) return;

      if (snapSelectedId && finalAccounts.some((a) => a.id === snapSelectedId)) {
        setSelectedAccountId(snapSelectedId);
      }

      const namesChanged = mergedAccounts.some((a, i) => a.name !== accounts[i]?.name);
      const migratedPasswords = finalAccounts.some(
        (a, i) => (a.web?.proxy?.password || "") !== (accounts[i]?.web?.proxy?.password || "")
      );
      if (
        recovered.length === 0 &&
        !restoredFromBackup &&
        !namesChanged &&
        !migratedPasswords &&
        snap?.status !== "recovered_bak"
      ) {
        return;
      }

      const knownPlatforms = new Set(basePlatforms.map((p) => p.id));
      const newPlatforms: PlatformItem[] = Array.from(new Set(recovered.map((a) => a.platformId)))
        .filter((id) => !knownPlatforms.has(id))
        .map((id) => ({
          id,
          name: id === "custom" ? "Trang web khôi phục" : id,
          url: "",
          color: "#64748B",
          badge: id.slice(0, 2).toUpperCase(),
        }));

      setAccounts(finalAccounts);
      setPlatforms([...basePlatforms, ...newPlatforms]);
      if (snap?.status === "recovered_bak") {
        flashStatus("♻️ Đã tự khôi phục cấu hình từ bản sao lưu dự phòng (.bak).");
      } else if (recovered.length > 0 || restoredFromBackup) {
        flashStatus(
          recovered.length > 0
            ? `♻️ Đã khôi phục ${recovered.length} tài khoản từ dữ liệu trên đĩa — bấm ✎ Sửa để đặt lại tên/URL.`
            : "♻️ Đã khôi phục danh sách tài khoản từ bản sao lưu trên đĩa."
        );
      }
    }
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Ghi bản sao lưu cấu hình ra file JSON trên đĩa (debounce 250ms để tránh ghi chồng).
  useEffect(() => {
    if (!TAURI_READY || !snapshotRestored) return;
    if (blockSnapshotOverwriteRef.current) return;
    const timer = window.setTimeout(() => {
      const deleted = loadJson<string[]>(LS_DELETED, []);
      void callTauri("save_workspace_snapshot", {
        payload: JSON.stringify({
          version: 2,
          accounts: redactAccountsForStorage(accounts),
          platforms,
          groups,
          settings,
          deleted,
          recentProfileIds: recentProfileIds.slice(0, 8),
          selectedAccountId,
          savedAt: Date.now(),
        }),
      });
    }, 250);
    return () => window.clearTimeout(timer);
  }, [accounts, platforms, groups, settings, recentProfileIds, selectedAccountId, snapshotRestored]);

  useEffect(() => {
    if (storageWarning) flashStatus(storageWarning);
  }, [flashStatus]);

  useEffect(() => {
    if (!TAURI_READY) return;
    void callTauri("set_workspace_always_on_top", { alwaysOnTop: settings.alwaysOnTop });
  }, [settings.alwaysOnTop]);

  useEffect(() => {
    if (!TAURI_READY) return;
    void callTauri("set_max_live_webviews", { maxLive: settings.maxLiveWebviews });
  }, [settings.maxLiveWebviews]);

  useEffect(() => {
    void callTauri("set_sleep_hidden_profiles", { enabled: settings.sleepHiddenProfiles });
  }, [settings.sleepHiddenProfiles]);

  const notifySyncKey = accounts
    .map((a) => `${a.platformId}\u0000${a.id}\u0000${a.notificationsEnabled !== false ? 1 : 0}`)
    .join("\u0001");
  useEffect(() => {
    if (!TAURI_READY || !notifySyncKey) return;
    for (const entry of notifySyncKey.split("\u0001")) {
      const [platform, profileId, on] = entry.split("\u0000");
      void callTauri("set_profile_notifications_enabled", {
        platform,
        profileId,
        enabled: on === "1",
      });
    }
  }, [notifySyncKey]);

  /* ----------------------- Đồng bộ danh sách & lựa chọn -------------------- */
  const filteredAccounts = useMemo(() => {
    let list = accounts;
    if (sidebarFilter.kind === "platform") {
      list = accounts.filter((a) => a.platformId === sidebarFilter.id);
    } else if (sidebarFilter.kind === "group") {
      list = accounts.filter((a) => (a.groupIds || []).includes(sidebarFilter.id));
    }
    return [...list].sort((a, b) => {
      if (!!a.pinned !== !!b.pinned) return a.pinned ? -1 : 1;
      const oa = typeof a.order === "number" ? a.order : a.createdAt;
      const ob = typeof b.order === "number" ? b.order : b.createdAt;
      if (oa !== ob) return oa - ob;
      return a.createdAt - b.createdAt;
    });
  }, [accounts, sidebarFilter]);

  const pinnedAccounts = useMemo(() => accounts.filter((a) => a.pinned), [accounts]);
  const pinnedPlatforms = useMemo(() => platforms.filter((p) => p.pinned), [platforms]);
  const pinnedGroups = useMemo(() => groups.filter((g) => g.pinned), [groups]);
  const recentProfiles = useMemo(
    () =>
      recentProfileIds
        .map((id) => accounts.find((acc) => acc.id === id))
        .filter((acc): acc is AccountProfile => !!acc)
        .slice(0, 6),
    [accounts, recentProfileIds]
  );
  const runningProfiles = useMemo(
    () =>
      runningProfileIds
        .map((id) => accounts.find((acc) => acc.id === id))
        .filter((acc): acc is AccountProfile => !!acc),
    [accounts, runningProfileIds]
  );
  const runningBackgroundCount = useMemo(
    () =>
      runningProfileIds.filter(
        (id) => id !== selectedAccountId && accounts.some((acc) => acc.id === id)
      ).length,
    [accounts, runningProfileIds, selectedAccountId]
  );

  const selectedAccount = useMemo(
    () => accounts.find((a) => a.id === selectedAccountId) || null,
    [accounts, selectedAccountId]
  );

  useEffect(() => {
    if (accounts.some((a) => a.id === selectedAccountId)) return;
    const fallback = filteredAccounts[0]?.id || accounts[0]?.id || "";
    if (fallback !== selectedAccountId) setSelectedAccountId(fallback);
  }, [accounts, filteredAccounts, selectedAccountId]);

  const refreshRunningProfiles = useCallback(async () => {
    const ids = await callTauri<string[]>("list_running_chat_profiles");
    if (Array.isArray(ids)) setRunningProfileIds(ids);
  }, []);

  useEffect(() => {
    if (!TAURI_READY) return;
    void refreshRunningProfiles();
    const timer = window.setInterval(() => {
      void refreshRunningProfiles();
    }, 15000);
    return () => window.clearInterval(timer);
  }, [refreshRunningProfiles]);

  /* --------------------------- WebView theo tài khoản --------------------- */
  useEffect(() => {
    void callTauri("set_modal_overlay_mode", { open: anyModalOpen });
  }, [anyModalOpen]);

  const leftInsetRef = useRef(leftInset);
  leftInsetRef.current = leftInset;
  const startupRevealPendingRef = useRef(true);
  const switchPayloadKey = useMemo(() => {
    if (!selectedAccount) return "";
    return JSON.stringify({
      platform: selectedAccount.platformId,
      url: accountUrl(selectedAccount),
      profileId: selectedAccount.id,
      profileName: selectedAccount.name,
      webConfig: webConfigJson(selectedAccount),
    });
  }, [selectedAccount, accountUrl]);

  useEffect(() => {
    if (!snapshotRestored || anyModalOpen || !switchPayloadKey) return;
    const payload = JSON.parse(switchPayloadKey) as {
      platform: string;
      url: string;
      profileId: string;
      profileName: string;
      webConfig: string;
    };
    if (!payload.url) {
      flashStatus(`⚠️ "${payload.profileName}" chưa có địa chỉ website — bấm ✎ Sửa để thêm URL`);
      return;
    }
    const revealAfterSwitch = startupRevealPendingRef.current;
    startupRevealPendingRef.current = false;
    void callTauri("switch_active_chat_account", {
      ...payload,
      sidebarWidth: leftInsetRef.current,
    }).then(() => {
      void refreshRunningProfiles();
      if (revealAfterSwitch) void callTauri("show_main_window");
    });
  }, [snapshotRestored, anyModalOpen, switchPayloadKey, flashStatus, webConfigVersion, refreshRunningProfiles]);

  /* --------------------- Lắng nghe sự kiện từ WebView --------------------- */
  const accountsRef = useRef(accounts);
  accountsRef.current = accounts;
  const muteRef = useRef(settings.muteSound);
  muteRef.current = settings.muteSound;
  const popupsRef = useRef(settings.messagePopups);
  popupsRef.current = settings.messagePopups;
  useEffect(() => {
    void callTauri("set_message_popups", { enabled: settings.messagePopups });
  }, [settings.messagePopups]);
  const [freshMessages, setFreshMessages] = useState<Record<string, number>>({});
  const markFreshMessage = useCallback((profileId: string) => {
    const stamp = Date.now();
    setFreshMessages((prev) => ({ ...prev, [profileId]: stamp }));
    window.setTimeout(() => {
      setFreshMessages((prev) => {
        if (prev[profileId] !== stamp) return prev;
        const next = { ...prev };
        delete next[profileId];
        return next;
      });
    }, 8000);
  }, []);
  const lastSoundAtRef = useRef(0);

  const handleAlert = useCallback(
    (evt: ProfileAlertEvent) => {
      const profileId = evt.profile_id;
      const acc = accountsRef.current.find((account) => account.id === profileId);
      if (!acc) return;
      if (evt.kind === "switch_profile") {
        setSelectedAccountId(profileId);
        return;
      }
      if (evt.kind !== "message" && evt.kind !== "unread") return;

      const unread = Math.max(0, Math.min(999, evt.unread_count || 0));
      const isMessage = evt.kind === "message";
      setProfileAlerts((prev) => {
        const current = prev[profileId] || { unreadCount: 0 };
        return {
          ...prev,
          [profileId]: isMessage
            ? {
                unreadCount: Math.max(unread, Math.min(999, current.unreadCount + 1)),
                lastTitle: evt.title || current.lastTitle,
                lastBody: evt.body || current.lastBody,
              }
            : { ...current, unreadCount: unread },
        };
      });

      if (!isMessage || acc.notificationsEnabled === false) return;
      markFreshMessage(profileId);
      if (popupsRef.current) {
        void callTauri("show_message_popup", {
          message: {
            profileId,
            profileName: acc.name,
            platform: getPlatform(acc.platformId).name,
            title: evt.title || "Tin nhắn mới",
            body: evt.body || "",
            theme: document.documentElement.dataset.theme || "dark",
          },
        });
      }
      const now = Date.now();
      if (!muteRef.current && now - lastSoundAtRef.current > 2500) {
        lastSoundAtRef.current = now;
        playAlertTone();
      }
    },
    [getPlatform, markFreshMessage]
  );

  const alertHandlerRef = useRef(handleAlert);
  alertHandlerRef.current = handleAlert;

  useEffect(() => {
    if (!TAURI_READY) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    listen<ProfileAlertEvent>("bch-profile-event", (event) => {
      alertHandlerRef.current(event.payload);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (!TAURI_READY) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    listen<DownloadEventPayload>("bch-download-event", (event) => {
      const payload = event.payload;
      if (!payload) return;
      if (payload.status === "error") {
        flashStatus(
          `⚠️ Không lưu được tệp "${payload.fileName || "tệp"}": ${payload.error || "lỗi thư mục đích"}`
        );
      } else if (payload.status === "interrupted") {
        flashStatus(`⚠️ Tải tệp "${payload.fileName || "tệp"}" bị gián đoạn.`);
      }
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, [flashStatus]);

  /* ------------------------------- Actions -------------------------------- */
  const selectAccount = useCallback(
    (acc: AccountProfile) => {
      setSidebarFilter((prev) => {
        if (prev.kind === "all") return prev;
        const inFilter =
          prev.kind === "platform"
            ? acc.platformId === prev.id
            : (acc.groupIds || []).includes(prev.id);
        return inFilter ? prev : { kind: "all" };
      });
      closeAllModals();
      setPanelPeek(false);
      setSelectedAccountId(acc.id);
      setFreshMessages((prev) => {
        if (!(acc.id in prev)) return prev;
        const next = { ...prev };
        delete next[acc.id];
        return next;
      });
    },
    [closeAllModals]
  );

  useEffect(() => {
    if (!TAURI_READY) return;
    let unlistenSelect: (() => void) | undefined;
    let cancelled = false;

    listen<string>("bch-tray-select-profile", (event) => {
      const pid = event.payload;
      const acc = accounts.find((a) => a.id === pid);
      if (acc) selectAccount(acc);
    })
      .then((fn) => {
        if (cancelled) fn();
        else unlistenSelect = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlistenSelect) unlistenSelect();
    };
  }, [accounts, selectAccount]);

  useEffect(() => {
    if (!TAURI_READY) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    listen<{ profile_id: string; platform: string; op: string; ok: boolean }>(
      "bch-bridge-message",
      (event) => {
        const payload = event.payload;
        if (payload?.op !== "ping") return;
        setBridgeStatus(
          payload.ok
            ? `✅ Bridge v2 hoạt động — ${payload.platform} • ${payload.profile_id}`
            : "⚠️ Bridge có phản hồi nhưng báo lỗi."
        );
      }
    )
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && anyModalOpen) {
        e.preventDefault();
        closeAllModals();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [anyModalOpen, closeAllModals]);

  const switchOpenProfile = useCallback(
    (action: string): boolean => {
      if (action === "next" || action === "prev") {
        if (runningProfiles.length < 2) return false;
        const current = runningProfiles.findIndex((a) => a.id === selectedAccountId);
        const step = action === "next" ? 1 : -1;
        const next =
          runningProfiles[(current + step + runningProfiles.length) % runningProfiles.length];
        if (!next) return false;
        selectAccount(next);
        return true;
      }
      if (action.startsWith("open:")) {
        const index = Number(action.slice(5));
        const acc = runningProfiles[index - 1];
        if (!acc) return false;
        selectAccount(acc);
        return true;
      }
      return false;
    },
    [runningProfiles, selectedAccountId, selectAccount]
  );

  useEffect(() => {
    if (!TAURI_READY) return;

    const onKeyDown = (event: KeyboardEvent) => {
      const el = event.target as HTMLElement | null;
      const typing =
        !!el &&
        (el.tagName === "INPUT" ||
          el.tagName === "TEXTAREA" ||
          el.tagName === "SELECT" ||
          el.isContentEditable);
      if (typing) return;

      const codeDigit = /^Digit([1-9])$/.exec(event.code)?.[1] || "";
      const keyDigit = /^[1-9]$/.test(event.key) ? event.key : "";
      const digit = codeDigit || keyDigit;

      if (event.altKey && !event.ctrlKey && !event.metaKey && digit) {
        if (switchOpenProfile(`open:${digit}`)) event.preventDefault();
        return;
      }
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;

      if (event.key === "Tab" || event.key === "PageDown" || event.key === "PageUp") {
        const action =
          event.key === "PageUp" || (event.key === "Tab" && event.shiftKey) ? "prev" : "next";
        if (switchOpenProfile(action)) event.preventDefault();
        return;
      }

      if (event.shiftKey || !keyDigit) return;
      const acc = filteredAccounts[Number(keyDigit) - 1];
      if (!acc) return;
      event.preventDefault();
      selectAccount(acc);
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [filteredAccounts, selectAccount, switchOpenProfile]);

  useEffect(() => {
    if (!TAURI_READY) return;
    let unlisten: (() => void) | undefined;
    void listen<{ action?: string }>("bch-profile-shortcut", (event) => {
      const action = event.payload?.action || "";
      if (action) switchOpenProfile(action);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      if (unlisten) unlisten();
    };
  }, [switchOpenProfile]);

  const openAddAccount = useCallback(
    (platformId?: string) => {
      setNewAccName("");
      setNewAccPlatformId(
        platformId || (sidebarFilter.kind === "platform" ? sidebarFilter.id : "zalo")
      );
      setNewAccCustomUrl("");
      setNewAccNotify(true);
      setNewAccAvatar(undefined);
      setNewAccGroupIds([]);
      closeAllModals();
      setShowAddAccount(true);
    },
    [closeAllModals, sidebarFilter]
  );

  const openEditAccount = useCallback(
    (acc: AccountProfile) => {
      setEditingAccount(acc);
      setEditName(acc.name);
      setEditCustomUrl(acc.customUrl || "");
      setEditNotify(acc.notificationsEnabled !== false);
      setEditAvatar(acc.avatarDataUrl);
      setEditGroupIds(acc.groupIds || []);
      const proxy = normalizeProxy(acc.web?.proxy);
      setEditProxy(proxy);
      setEditPrivacy({
        blockReadReceipts: !!acc.web?.privacy?.blockReadReceipts,
        blockTyping: !!acc.web?.privacy?.blockTyping,
      });
      setEditTab("general");
      setProxyResult(null);
      setBridgeStatus("");
      closeAllModals();
      setShowEditAccount(true);
      if (TAURI_READY && proxy.hasPassword) {
        void callTauriResult<string>("get_profile_proxy_password", {
          profileId: acc.id,
        }).then((res) => {
          if (res.ok && res.value) {
            setEditProxy((prev) =>
              prev.password === "" ? { ...prev, password: res.value || "", hasPassword: true } : prev
            );
          }
        });
      }
    },
    [closeAllModals]
  );

  const testProfileProxy = async () => {
    if (!TAURI_READY || !editingAccount) {
      setProxyResult({
        ok: false,
        ip: "",
        latency_ms: 0,
        via: "",
        message: "Chỉ kiểm tra được khi chạy app Tauri (không phải trình duyệt).",
      });
      return;
    }
    setProxyTesting(true);
    setProxyResult(null);
    const res = await callTauri<ProxyTestResult>("test_profile_proxy", {
      webConfig: JSON.stringify({ proxy: normalizeProxy(editProxy) }),
      profileId: editingAccount.id,
    });
    setProxyTesting(false);
    if (!res) {
      setProxyResult({
        ok: false,
        ip: "",
        latency_ms: 0,
        via: "",
        message: "Không kiểm tra được — xem log ứng dụng để biết lỗi.",
      });
      return;
    }
    setProxyResult(res);
  };

  const pingBridge = async () => {
    if (!editingAccount) return;
    if (!TAURI_READY) {
      setBridgeStatus("Chỉ kiểm tra được khi chạy app Tauri.");
      return;
    }
    setBridgeStatus("⏳ Đang chờ khung chat phản hồi…");
    const res = await callTauri("bch_bridge_ping", {
      platform: editingAccount.platformId,
      profileId: editingAccount.id,
    });
    if (res === null) {
      setBridgeStatus(
        "⚠️ Chưa kiểm tra được: hãy mở tài khoản này (bấm vào tài khoản ở cột trái) rồi thử lại."
      );
      return;
    }
    window.setTimeout(() => {
      setBridgeStatus((cur) =>
        cur === "⏳ Đang chờ khung chat phản hồi…"
          ? "⚠️ Không có phản hồi: khung chat chưa mở hoặc trang chưa tải xong (bản bridge v2 cần WebView2 khởi động lại một lần)."
          : cur
      );
    }, 4500);
  };

  const createAccount = (e: React.FormEvent) => {
    e.preventDefault();
    const name = newAccName.trim();
    if (!name) {
      showFormError("Vui lòng nhập tên tài khoản.");
      return;
    }
    const plat = getPlatform(newAccPlatformId);
    const custom = newAccCustomUrl.trim();
    if (!custom && !plat.url) {
      showFormError("Nền tảng này chưa có URL. Hãy nhập URL riêng cho tài khoản.");
      return;
    }

    blockSnapshotOverwriteRef.current = false;
    const acc: AccountProfile = {
      id: makeAccountId(),
      name,
      platformId: plat.id,
      customUrl: custom ? normalizeUrl(custom) : undefined,
      avatarDataUrl: newAccAvatar,
      notificationsEnabled: newAccNotify,
      pinned: false,
      groupIds: newAccGroupIds,
      createdAt: Date.now(),
    };

    setAccounts((prev) => [...prev, acc]);
    if (custom || plat.url) {
      setSidebarFilter({ kind: "all" });
      setSelectedAccountId(acc.id);
    }
    setShowAddAccount(false);
    flashStatus(`Đã thêm tài khoản "${name}" — đang mở phiên đăng nhập riêng`);
  };

  const saveEditAccount = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingAccount) return;
    const name = editName.trim();
    if (!name) {
      showFormError("Vui lòng nhập tên tài khoản.");
      return;
    }
    const custom = editCustomUrl.trim();
    const nextProxy = normalizeProxy(editProxy);
    if (nextProxy.enabled && (!nextProxy.host || !nextProxy.port)) {
      showFormError("Proxy đang bật nhưng thiếu địa chỉ hoặc cổng.");
      return;
    }

    if (TAURI_READY) {
      const secretRes = await callTauriResult("set_profile_proxy_password", {
        profileId: editingAccount.id,
        password: nextProxy.password,
      });
      if (!secretRes.ok) {
        showFormError(`Không lưu được mật khẩu proxy an toàn: ${secretRes.error}`);
        return;
      }
    }

    const storedProxy: ProxyConfig = {
      ...nextProxy,
      password: "",
      hasPassword: nextProxy.password.length > 0,
    };

    const wasSelected = selectedAccountId === editingAccount.id;
    const oldProxy = normalizeProxy(editingAccount.web?.proxy);
    const oldPrivacy = editingAccount.web?.privacy || {
      blockReadReceipts: false,
      blockTyping: false,
    };
    const proxyChanged =
      wasSelected &&
      (oldProxy.enabled !== storedProxy.enabled ||
        oldProxy.kind !== storedProxy.kind ||
        oldProxy.host !== storedProxy.host ||
        oldProxy.port !== storedProxy.port ||
        oldProxy.username !== storedProxy.username ||
        oldProxy.bypass !== storedProxy.bypass ||
        nextProxy.password !== "");
    const privacyChanged =
      wasSelected &&
      (!!oldPrivacy.blockReadReceipts !== editPrivacy.blockReadReceipts ||
        !!oldPrivacy.blockTyping !== editPrivacy.blockTyping);

    blockSnapshotOverwriteRef.current = false;
    setAccounts((prev) =>
      prev.map((a) =>
        a.id === editingAccount.id
          ? {
              ...a,
              name,
              customUrl: custom ? normalizeUrl(custom) : undefined,
              notificationsEnabled: editNotify,
              avatarDataUrl: editAvatar,
              groupIds: editGroupIds,
              web: {
                proxy: storedProxy,
                privacy: { ...editPrivacy },
              },
            }
          : a
      )
    );
    void callTauri("set_profile_notifications_enabled", {
      platform: editingAccount.platformId,
      profileId: editingAccount.id,
      enabled: editNotify,
    });
    setShowEditAccount(false);

    if (proxyChanged || privacyChanged) {
      void (async () => {
        await callTauri("close_chat_window", {
          platform: editingAccount.platformId,
          profileId: editingAccount.id,
        });
        setWebConfigVersion((v) => v + 1);
      })();
      flashStatus(`🌐 Đã cập nhật cấu hình mạng/riêng tư cho "${name}" — đang mở lại khung chat`);
      return;
    }
    flashStatus(`Đã cập nhật tài khoản "${name}"`);
  };

  const togglePin = useCallback((acc: AccountProfile) => {
    blockSnapshotOverwriteRef.current = false;
    setAccounts((prev) =>
      prev.map((a) => (a.id === acc.id ? { ...a, pinned: !a.pinned } : a))
    );
  }, []);

  const togglePlatformPin = useCallback((plat: PlatformItem) => {
    blockSnapshotOverwriteRef.current = false;
    setPlatforms((prev) =>
      prev.map((p) => (p.id === plat.id ? { ...p, pinned: !p.pinned } : p))
    );
  }, []);

  const toggleGroupPin = useCallback((group: UserGroup) => {
    blockSnapshotOverwriteRef.current = false;
    setGroups((prev) =>
      prev.map((g) => (g.id === group.id ? { ...g, pinned: !g.pinned } : g))
    );
  }, []);

  const reorderProfiles = useCallback(
    (fromId: string, toId: string) => {
      if (fromId === toId) return;
      const list = filteredAccounts;
      const fromIndex = list.findIndex((a) => a.id === fromId);
      const toIndex = list.findIndex((a) => a.id === toId);
      if (fromIndex < 0 || toIndex < 0) return;
      const reordered = [...list];
      const [moved] = reordered.splice(fromIndex, 1);
      reordered.splice(toIndex, 0, moved);
      const orderMap = new Map<string, number>();
      reordered.forEach((a, i) => orderMap.set(a.id, i * 10));
      blockSnapshotOverwriteRef.current = false;
      setAccounts((prev) =>
        prev.map((a) => {
          const o = orderMap.get(a.id);
          return o !== undefined ? { ...a, order: o } : a;
        })
      );
    },
    [filteredAccounts]
  );

  const toggleNotifications = useCallback(
    (acc: AccountProfile) => {
      const enabled = acc.notificationsEnabled === false;
      blockSnapshotOverwriteRef.current = false;
      setAccounts((prev) =>
        prev.map((a) => (a.id === acc.id ? { ...a, notificationsEnabled: enabled } : a))
      );
      void callTauri("set_profile_notifications_enabled", {
        platform: acc.platformId,
        profileId: acc.id,
        enabled,
      });
      flashStatus(
        enabled ? `🔔 Đã bật thông báo cho "${acc.name}"` : `🔕 Đã tắt thông báo cho "${acc.name}"`
      );
    },
    [flashStatus]
  );

  const reloadAccount = useCallback(
    (acc: AccountProfile) => {
      void callTauriResult("reload_chat_account", {
        platform: acc.platformId,
        profileId: acc.id,
      }).then((res) =>
        flashStatus(
          res.ok ? `🔄 Đã tải lại "${acc.name}"` : `⚠️ Không tải lại được "${acc.name}": ${res.error}`
        )
      );
    },
    [flashStatus]
  );

  const openInBrowser = useCallback(
    (acc: AccountProfile) => {
      const url = accountUrl(acc);
      if (!url) return;
      void callTauriResult("open_system_browser", { url }).then((res) =>
        flashStatus(
          res.ok
            ? `🌐 Đã mở "${acc.name}" bằng trình duyệt hệ thống`
            : `⚠️ Không mở được "${acc.name}" bằng trình duyệt: ${res.error}`
        )
      );
    },
    [accountUrl, flashStatus]
  );

  const requestDeleteAccount = useCallback(
    (acc: AccountProfile) => {
      closeAllModals();
      setDeleteTarget(acc);
    },
    [closeAllModals]
  );

  const confirmDeleteAccount = async () => {
    if (!deleteTarget || deletingAccount) return;
    const target = deleteTarget;
    setDeletingAccount(true);
    try {
      const res = await callTauriResult("delete_chat_profile_completely", {
        platform: target.platformId,
        profileId: target.id,
      });
      void refreshRunningProfiles();

      if (!res.ok) {
        showFormError(res.error || `Không xóa được dữ liệu "${target.name}".`);
        flashStatus(`⚠️ Chưa xóa được "${target.name}": ${res.error}`);
        return;
      }

      blockSnapshotOverwriteRef.current = false;
      const remaining = accounts.filter((a) => a.id !== target.id);
      const deletedKey = `${target.platformId}/${target.id}`;
      const tombstones = loadJson<string[]>(LS_DELETED, []);
      if (!tombstones.includes(deletedKey)) {
        saveJson(LS_DELETED, [...tombstones, deletedKey]);
      }
      setAccounts(remaining);
      setProfileAlerts((prev) => {
        const next = { ...prev };
        delete next[target.id];
        return next;
      });
      setRecentProfileIds((prev) => prev.filter((id) => id !== target.id));
      setDeleteTarget(null);

      if (selectedAccountId === target.id) {
        setSelectedAccountId(remaining[0]?.id || "");
      }
      flashStatus(`Đã xóa tài khoản "${target.name}" cùng dữ liệu đăng nhập của nó`);
    } finally {
      setDeletingAccount(false);
    }
  };

  const createPlatform = (e: React.FormEvent) => {
    e.preventDefault();
    const name = newPlatName.trim();
    const url = normalizeUrl(newPlatUrl);
    if (!name) {
      showFormError("Vui lòng nhập tên nền tảng.");
      return;
    }
    if (!url) {
      showFormError("Vui lòng nhập địa chỉ website.");
      return;
    }
    try {
      new URL(url);
    } catch {
      showFormError("Địa chỉ website không hợp lệ.");
      return;
    }
    const badge = (newPlatBadge.trim() || name.slice(0, 2)).toUpperCase().slice(0, 3);
    const plat: PlatformItem = {
      id: makePlatformId(),
      name,
      url,
      color: newPlatColor || "#6366F1",
      badge,
    };
    blockSnapshotOverwriteRef.current = false;
    setPlatforms((prev) => [...prev, plat]);
    setSidebarFilter({ kind: "platform", id: plat.id });
    setShowAddPlatform(false);
    setNewPlatName("");
    setNewPlatUrl("");
    setNewPlatBadge("");
    flashStatus(`Đã thêm nền tảng "${name}"`);
  };

  const deletePlatform = (plat: PlatformItem) => {
    const used = accounts.filter((a) => a.platformId === plat.id).length;
    if (used > 0) {
      showFormError(
        `Nền tảng "${plat.name}" đang có ${used} tài khoản. Hãy xóa các tài khoản đó trước.`
      );
      return;
    }
    if (!window.confirm(`Xóa nền tảng "${plat.name}"?`)) return;
    blockSnapshotOverwriteRef.current = false;
    setPlatforms((prev) => prev.filter((p) => p.id !== plat.id));
    if (sidebarFilter.kind === "platform" && sidebarFilter.id === plat.id)
      setSidebarFilter({ kind: "all" });
    flashStatus(`Đã xóa nền tảng "${plat.name}"`);
  };

  const createGroup = () => {
    const name = newGroupName.trim();
    if (!name) {
      showFormError("Vui lòng nhập tên nhóm.");
      return;
    }
    blockSnapshotOverwriteRef.current = false;
    if (editingGroupId) {
      setGroups((prev) =>
        prev.map((g) => (g.id === editingGroupId ? { ...g, name, color: newGroupColor } : g))
      );
      flashStatus(`Đã cập nhật nhóm "${name}"`);
    } else {
      const g: UserGroup = {
        id: `g_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`,
        name,
        color: newGroupColor,
        createdAt: Date.now(),
      };
      setGroups((prev) => [...prev, g]);
      flashStatus(`Đã tạo nhóm "${name}"`);
    }
    setNewGroupName("");
    setEditingGroupId(null);
  };

  const deleteGroup = (g: UserGroup) => {
    if (!window.confirm(`Xóa nhóm "${g.name}"? (Tài khoản sẽ không bị xóa)`)) return;
    blockSnapshotOverwriteRef.current = false;
    setGroups((prev) => prev.filter((x) => x.id !== g.id));
    setAccounts((prev) =>
      prev.map((a) =>
        a.groupIds ? { ...a, groupIds: a.groupIds.filter((id) => id !== g.id) } : a
      )
    );
    if (sidebarFilter.kind === "group" && sidebarFilter.id === g.id) {
      setSidebarFilter({ kind: "all" });
    }
    flashStatus(`Đã xóa nhóm "${g.name}"`);
  };

  const handleAvatarPick = async (
    e: React.ChangeEvent<HTMLInputElement>,
    apply: (dataUrl: string) => void
  ) => {
    const file = e.target.files?.[0];
    e.target.value = "";
    if (!file) return;
    try {
      apply(await resizeImageToDataUrl(file));
    } catch (err) {
      showFormError(String(err));
    }
  };

  const exitApp = async () => {
    if (
      !window.confirm(
        "Thoát Henry Chat Pro? Các phiên đăng nhập vẫn được giữ lại cho lần mở sau."
      )
    ) {
      return;
    }
    await callTauri("confirm_and_exit_app");
  };

  const refreshDownloadDir = useCallback(async () => {
    const info = await callTauri<DownloadDirInfo>("get_download_dir");
    if (info) setDownloadDirInfo(info);
  }, []);

  useEffect(() => {
    if (!TAURI_READY) return;
    void refreshDownloadDir();
  }, [refreshDownloadDir]);

  const chooseDownloadDir = async () => {
    const res = await callTauriResult<DownloadDirInfo | null>("pick_download_dir");
    if (!res.ok) {
      flashStatus(res.error || "Không chọn được thư mục tải");
      return;
    }
    if (res.value) {
      setDownloadDirInfo(res.value);
      flashStatus(`📥 File tải sẽ lưu vào ${res.value.effective}`);
    }
  };

  const resetDownloadDir = async () => {
    const res = await callTauriResult<DownloadDirInfo>("reset_download_dir");
    if (res.ok && res.value) {
      setDownloadDirInfo(res.value);
      flashStatus(`📥 Đã đặt lại thư mục tải: ${res.value.effective}`);
    } else {
      flashStatus(res.error || "Không đặt lại được thư mục tải");
    }
  };

  const openDownloadDir = async () => {
    const dir = await callTauri<string>("open_download_dir");
    flashStatus(dir ? `📂 Đã mở ${dir}` : "Không mở được thư mục tải");
  };

  const openAppDataFolder = async () => {
    const dir = await callTauri<string>("open_app_data_folder");
    flashStatus(dir ? `📂 Đã mở ${dir}` : "Không mở được thư mục dữ liệu");
  };

  const enableAllNotifications = () => {
    blockSnapshotOverwriteRef.current = false;
    setAccounts((prev) => prev.map((a) => ({ ...a, notificationsEnabled: true })));
    accounts.forEach((acc) => {
      void callTauri("set_profile_notifications_enabled", {
        platform: acc.platformId,
        profileId: acc.id,
        enabled: true,
      });
    });
    flashStatus("🔔 Đã bật thông báo cho tất cả tài khoản");
  };

  /* ------------------------------- Derived -------------------------------- */
  const totalUnread = useMemo(
    () =>
      accounts.reduce((sum, acc) => {
        if (acc.notificationsEnabled === false) return sum;
        return sum + (profileAlerts[acc.id]?.unreadCount || 0);
      }, 0),
    [accounts, profileAlerts]
  );

  const modalInset = { left: leftInset, right: rightInset };

  const renderAvatar = useCallback(
    (acc: AccountProfile, size: "card" | "preview") => {
      const plat = getPlatform(acc.platformId);
      const style = {
        backgroundColor: acc.avatarDataUrl ? "transparent" : plat.color,
      };
      const badge = plat.badge.slice(0, 2);
      const fallback = `${badge}${profileInitials(acc.name).charAt(0)}`;
      if (size === "preview") {
        return (
          <div className="bch-avatar-preview" style={style}>
            {acc.avatarDataUrl ? (
              <img src={acc.avatarDataUrl} alt={acc.name} className="bch-acc-avatar-img" />
            ) : (
              fallback
            )}
          </div>
        );
      }
      return (
        <div className="bch-acc-avatar" style={style}>
          {acc.avatarDataUrl ? (
            <img src={acc.avatarDataUrl} alt={acc.name} className="bch-acc-avatar-img" />
          ) : (
            fallback
          )}
          <span
            className="bch-acc-dot"
            style={{ backgroundColor: selectedAccountId === acc.id ? "#10b981" : "#475569" }}
          />
        </div>
      );
    },
    [getPlatform, selectedAccountId]
  );

  const handleDragEnd = useCallback(() => {
    setDraggedProfileId(null);
    setDragOverProfileId(null);
  }, []);

  /* -------------------------------- Render -------------------------------- */
  return (
    <div
      className={`bch-shell ${settings.railSide === "right" ? "bch-rail-right" : ""} ${
        panelVisible ? "" : "bch-panel-hidden"
      }`}
    >
      <nav className="bch-rail" aria-label="Điều hướng chính">
        <div className="bch-rail-brand" title="Henry Chat Pro">
          <img src={logoUrl} alt="Henry Chat Pro" />
        </div>
        <div className="bch-rail-group">
          <button
            type="button"
            className={`bch-rail-btn ${sidebarFilter.kind === "all" ? "active" : ""}`}
            title={
              settings.hideAccountPanel
                ? `${panelVisible ? "Ẩn" : "Hiện"} danh sách tài khoản`
                : "Tất cả tài khoản"
            }
            onClick={() => {
              if (settings.hideAccountPanel) {
                setPanelPeek((prev) => !prev);
                return;
              }
              closeAllModals();
              setSidebarFilter({ kind: "all" });
            }}
          >
            💬
          </button>
          {(pinnedAccounts.length > 0 ||
            pinnedPlatforms.length > 0 ||
            pinnedGroups.length > 0) && (
            <div className="bch-rail-pinned" aria-label="Mục đã ghim">
              {pinnedAccounts.map((acc) => {
                const plat = getPlatform(acc.platformId);
                const unread = profileAlerts[acc.id]?.unreadCount || 0;
                const pinNotifyOn = acc.notificationsEnabled !== false;
                const pinAlertClass = pinNotifyOn && freshMessages[acc.id] ? "new-message" : "";
                return (
                  <button
                    key={acc.id}
                    type="button"
                    className={`bch-rail-pin ${selectedAccountId === acc.id ? "active" : ""} ${pinAlertClass}`}
                    title={`${acc.name} • ${plat.name}\nChuột phải: chỉnh sửa`}
                    onClick={(e) => {
                      const siblings = accounts.filter((a) => a.platformId === acc.platformId);
                      if (siblings.length <= 1) {
                        setRailGroupMenu(null);
                        setPanelPeek(false);
                        selectAccount(acc);
                        return;
                      }
                      closeAllModals();
                      const rect = e.currentTarget.getBoundingClientRect();
                      const maxTop = Math.max(10, window.innerHeight - 130 - siblings.length * 38);
                      setRailGroupMenu({
                        kind: "platform",
                        id: acc.platformId,
                        top: Math.max(10, Math.min(rect.top - 8, maxTop)),
                      });
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      openEditAccount(acc);
                    }}
                  >
                    {acc.avatarDataUrl ? (
                      <img src={acc.avatarDataUrl} alt={acc.name} />
                    ) : (
                      <span style={{ backgroundColor: plat.color }}>
                        {profileInitials(acc.name)}
                      </span>
                    )}
                    {unread > 0 && (
                      <span className="bch-rail-pin-badge">
                        {unread > 99 ? "99+" : unread}
                      </span>
                    )}
                  </button>
                );
              })}
              {pinnedPlatforms.map((plat) => {
                const members = accounts.filter((a) => a.platformId === plat.id);
                const active =
                  (sidebarFilter.kind === "platform" && sidebarFilter.id === plat.id) ||
                  (railGroupMenu?.kind === "platform" && railGroupMenu.id === plat.id);
                return (
                  <button
                    key={plat.id}
                    type="button"
                    className={`bch-rail-pin bch-rail-entity ${active ? "active" : ""}`}
                    title={`${plat.name} (${members.length})\nBấm: chọn profile • Chuột phải: bỏ ghim`}
                    onClick={(e) => {
                      const alreadyOpen =
                        railGroupMenu?.kind === "platform" && railGroupMenu.id === plat.id;
                      closeAllModals();
                      setSidebarFilter({ kind: "platform", id: plat.id });
                      if (alreadyOpen || members.length === 0) return;
                      const rect = e.currentTarget.getBoundingClientRect();
                      const maxTop = Math.max(10, window.innerHeight - 130 - members.length * 38);
                      setRailGroupMenu({
                        kind: "platform",
                        id: plat.id,
                        top: Math.max(10, Math.min(rect.top - 8, maxTop)),
                      });
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      togglePlatformPin(plat);
                    }}
                  >
                    <span style={{ backgroundColor: plat.color }}>{plat.badge}</span>
                    <span className="bch-rail-entity-count">{members.length}</span>
                  </button>
                );
              })}
              {pinnedGroups.map((g) => {
                const members = accounts.filter((a) => (a.groupIds || []).includes(g.id));
                const active =
                  (sidebarFilter.kind === "group" && sidebarFilter.id === g.id) ||
                  (railGroupMenu?.kind === "group" && railGroupMenu.id === g.id);
                return (
                  <button
                    key={g.id}
                    type="button"
                    className={`bch-rail-pin bch-rail-entity ${active ? "active" : ""}`}
                    title={`Nhóm ${g.name} (${members.length})\nBấm: chọn profile • Chuột phải: bỏ ghim`}
                    onClick={(e) => {
                      const alreadyOpen =
                        railGroupMenu?.kind === "group" && railGroupMenu.id === g.id;
                      closeAllModals();
                      setSidebarFilter({ kind: "group", id: g.id });
                      if (alreadyOpen || members.length === 0) return;
                      const rect = e.currentTarget.getBoundingClientRect();
                      const maxTop = Math.max(10, window.innerHeight - 130 - members.length * 38);
                      setRailGroupMenu({
                        kind: "group",
                        id: g.id,
                        top: Math.max(10, Math.min(rect.top - 8, maxTop)),
                      });
                    }}
                    onContextMenu={(e) => {
                      e.preventDefault();
                      toggleGroupPin(g);
                    }}
                  >
                    <span style={{ backgroundColor: g.color }}>
                      {g.name.charAt(0).toUpperCase()}
                    </span>
                    <span className="bch-rail-entity-count">{members.length}</span>
                  </button>
                );
              })}
            </div>
          )}
          <button
            type="button"
            className={`bch-rail-btn bch-rail-recent-btn ${
              railGroupMenu?.kind === "recent" ? "active" : ""
            }`}
            title={`Dùng gần đây (${recentProfiles.length})${
              runningBackgroundCount > 0 ? ` • ${runningBackgroundCount} đang chạy nền` : ""
            }\nCtrl+Tab: chuyển profile đang mở • Alt+1…9: mở nhanh`}
            onClick={(e) => {
              const alreadyOpen = railGroupMenu?.kind === "recent";
              closeAllModals();
              if (alreadyOpen || recentProfiles.length === 0) return;
              const rect = e.currentTarget.getBoundingClientRect();
              const maxTop = Math.max(10, window.innerHeight - 120 - recentProfiles.length * 42);
              setRailGroupMenu({
                kind: "recent",
                id: "recent",
                top: Math.max(10, Math.min(rect.top - 8, maxTop)),
              });
            }}
          >
            🕘
            {runningBackgroundCount > 0 && (
              <span className="bch-rail-badge">{runningBackgroundCount}</span>
            )}
          </button>
          {railGroupMenu &&
            (() => {
              const isRecentMenu = railGroupMenu.kind === "recent";
              const isPlatformMenu = railGroupMenu.kind === "platform";
              const group = isRecentMenu
                ? { id: "recent", name: "Dùng gần đây", color: "#2563eb", pinned: false }
                : isPlatformMenu
                  ? platforms.find((p) => p.id === railGroupMenu.id)
                  : groups.find((g) => g.id === railGroupMenu.id);
              if (!group) return null;
              const members = isRecentMenu
                ? recentProfiles
                : accounts.filter((a) =>
                    isPlatformMenu
                      ? a.platformId === group.id
                      : (a.groupIds || []).includes(group.id)
                  );
              return (
                <div
                  className={`bch-rail-flyout ${
                    settings.railSide === "right" ? "side-right" : ""
                  }`}
                  style={{ top: railGroupMenu.top }}
                >
                  <div className="bch-rail-flyout-head">
                    <span
                      className="bch-rail-flyout-dot"
                      style={{ backgroundColor: group.color }}
                    />
                    <span className="bch-rail-flyout-title">{group.name}</span>
                    <span className="bch-rail-flyout-count">{members.length}</span>
                    {!isRecentMenu && (
                      <button
                        type="button"
                        className="bch-rail-flyout-pin-btn"
                        title={
                          group.pinned
                            ? "Bỏ ghim khỏi thanh điều hướng"
                            : "Ghim lên thanh điều hướng"
                        }
                        onClick={() =>
                          isPlatformMenu
                            ? togglePlatformPin(group as PlatformItem)
                            : toggleGroupPin(group as UserGroup)
                        }
                      >
                        {group.pinned ? "📍" : "📌"}
                      </button>
                    )}
                    <button
                      type="button"
                      className="bch-toast-close"
                      onClick={() => setRailGroupMenu(null)}
                    >
                      ✕
                    </button>
                  </div>
                  <div className="bch-rail-flyout-list">
                    {members.length === 0 && (
                      <div className="bch-rail-flyout-empty">
                        {isRecentMenu
                          ? "Chưa có profile nào được dùng gần đây."
                          : isPlatformMenu
                            ? "Nền tảng chưa có profile."
                            : "Nhóm chưa có profile. Bấm ✎ Sửa trên thẻ tài khoản để thêm vào nhóm."}
                      </div>
                    )}
                    {members.map((acc) => {
                      const plat = getPlatform(acc.platformId);
                      const unread = profileAlerts[acc.id]?.unreadCount || 0;
                      const isRunning = runningProfileIds.includes(acc.id);
                      return (
                        <button
                          key={acc.id}
                          type="button"
                          className={`bch-rail-flyout-item ${
                            selectedAccountId === acc.id ? "active" : ""
                          }`}
                          onClick={() => {
                            setRailGroupMenu(null);
                            setPanelPeek(false);
                            selectAccount(acc);
                          }}
                        >
                          <span
                            className="bch-rail-flyout-avatar"
                            style={{
                              backgroundColor: acc.avatarDataUrl ? "transparent" : plat.color,
                            }}
                          >
                            {acc.avatarDataUrl ? (
                              <img src={acc.avatarDataUrl} alt={acc.name} />
                            ) : (
                              profileInitials(acc.name)
                            )}
                          </span>
                          <span className="bch-rail-flyout-name">{acc.name}</span>
                          <span className="bch-rail-flyout-status">
                            {selectedAccountId === acc.id ? "Đang mở" : isRunning ? "Nền" : ""}
                          </span>
                          {acc.pinned ? <span className="bch-rail-flyout-pin">📌</span> : null}
                          {unread > 0 && (
                            <span className="bch-rail-flyout-badge">
                              {unread > 99 ? "99+" : unread}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </div>
                </div>
              );
            })()}
          <button
            type="button"
            className="bch-rail-btn"
            title="Quản lý nhóm người dùng"
            onClick={() => {
              closeAllModals();
              setNewGroupName("");
              setNewGroupColor("#6366F1");
              setEditingGroupId(null);
              setShowGroupManager(true);
            }}
          >
            ⋯
          </button>
        </div>
        <div className="bch-rail-bottom">
          <button
            type="button"
            className="bch-rail-btn bch-rail-add"
            title="Tạo profile mới"
            onClick={() => openAddAccount()}
          >
            ＋
          </button>
          <button
            type="button"
            className="bch-rail-btn"
            title={`Giao diện: ${
              settings.theme === "light"
                ? "Sáng"
                : settings.theme === "dark"
                  ? "Tối"
                  : "Theo hệ thống"
            }`}
            onClick={() =>
              setSettings((prev) => ({
                ...prev,
                theme:
                  prev.theme === "light" ? "dark" : prev.theme === "dark" ? "system" : "light",
              }))
            }
          >
            {settings.theme === "light" ? "☀️" : settings.theme === "dark" ? "🌙" : "🖥"}
          </button>
          <button
            type="button"
            className="bch-rail-btn"
            title="Cài đặt"
            onClick={() => {
              closeAllModals();
              setShowSettings(true);
            }}
          >
            ⚙️
          </button>
          <button
            type="button"
            className="bch-rail-btn danger"
            title="Thoát ứng dụng"
            onClick={() => void exitApp()}
          >
            ⏻
          </button>
        </div>
      </nav>

      <aside className="bch-sidebar">
        <div className="bch-brand-header">
          <div className="bch-brand-info">
            <img src={logoUrl} alt="Henry Chat Pro" className="bch-brand-logo" />
            <div className="bch-brand-text">
              <h1 className="bch-brand-title">
                <span className="bch-brand-name">Tài khoản</span>
                {totalUnread > 0 && (
                  <span
                    className="bch-total-unread-pill"
                    title={`Tổng ${totalUnread} tin chưa đọc`}
                  >
                    {totalUnread > 99 ? "99+" : totalUnread}
                  </span>
                )}
              </h1>
              <div className="bch-brand-sub">
                {accounts.length} tài khoản • {platforms.length} nền tảng
              </div>
            </div>
          </div>
        </div>

        <div className="bch-plat-section">
          <div className="bch-section-top">
            <span className="bch-section-label">Nền tảng / Trang web ({platforms.length})</span>
            <button
              type="button"
              className="bch-link-btn"
              onClick={() => {
                closeAllModals();
                setShowAddPlatform(true);
              }}
            >
              + Thêm trang web
            </button>
          </div>

          <div className="bch-plat-chips">
            <button
              type="button"
              className={`bch-chip ${sidebarFilter.kind === "all" ? "active" : ""}`}
              onClick={() => setSidebarFilter({ kind: "all" })}
            >
              Tất cả ({accounts.length})
            </button>
            {platforms.map((plat) => (
              <span className="bch-chip-wrap" key={plat.id}>
                <button
                  type="button"
                  className={`bch-chip ${
                    sidebarFilter.kind === "platform" && sidebarFilter.id === plat.id
                      ? "active"
                      : ""
                  }`}
                  onClick={() => setSidebarFilter({ kind: "platform", id: plat.id })}
                  title={`${plat.name} — ${plat.url}`}
                >
                  <span
                    style={{
                      width: 8,
                      height: 8,
                      borderRadius: 999,
                      backgroundColor: plat.color,
                      display: "inline-block",
                    }}
                  />
                  {plat.name} ({accounts.filter((a) => a.platformId === plat.id).length})
                </button>
                <button
                  type="button"
                  className={`bch-chip-pin ${plat.pinned ? "active" : ""}`}
                  title={plat.pinned ? "Bỏ ghim nền tảng" : "Ghim nền tảng lên thanh điều hướng"}
                  onClick={() => togglePlatformPin(plat)}
                >
                  {plat.pinned ? "📍" : "📌"}
                </button>
              </span>
            ))}
          </div>
        </div>

        <div className="bch-accounts-container">
          {filteredAccounts.length === 0 && (
            <div className="bch-alert-box bch-alert-info">
              Chưa có tài khoản nào trong mục này. Bấm <strong>＋ Tài khoản</strong> để thêm.
            </div>
          )}

          {filteredAccounts.map((acc, index) => (
            <AccountCard
              key={acc.id}
              acc={acc}
              plat={getPlatform(acc.platformId)}
              index={index}
              isSelected={selectedAccount?.id === acc.id}
              isFreshMessage={!!freshMessages[acc.id]}
              isDragging={draggedProfileId === acc.id}
              isDragOver={dragOverProfileId === acc.id}
              alertState={profileAlerts[acc.id]}
              onSelect={selectAccount}
              onEdit={openEditAccount}
              onTogglePin={togglePin}
              onToggleNotifications={toggleNotifications}
              onReload={reloadAccount}
              onOpenInBrowser={openInBrowser}
              onRequestDelete={requestDeleteAccount}
              onDragStart={setDraggedProfileId}
              onDragOver={setDragOverProfileId}
              onDrop={reorderProfiles}
              onDragEnd={handleDragEnd}
              draggedProfileId={draggedProfileId}
            />
          ))}
        </div>

        <div className="bch-sidebar-footer">
          <div className="bch-status-banner">{statusMessage}</div>
        </div>
      </aside>

      <main className="bch-chat-viewport">
        {!selectedAccount ? (
          <div className="bch-stage-card">
            <div style={{ fontSize: 34, marginBottom: 8 }}>🗂️</div>
            <h2 style={{ margin: "0 0 8px", fontSize: 17, color: "var(--bch-text)" }}>
              Workspace đa tài khoản
            </h2>
            <p
              style={{
                margin: "0 0 14px",
                fontSize: 12.5,
                color: "var(--bch-muted)",
                lineHeight: 1.6,
              }}
            >
              Mỗi tài khoản chạy trong một phiên WebView riêng, giữ đăng nhập độc lập.
              {accounts.length === 0
                ? " Hãy thêm tài khoản đầu tiên để bắt đầu."
                : " Chọn một tài khoản ở cột bên trái để mở khung chat."}
            </p>
            <button
              type="button"
              className="bch-btn bch-btn-primary"
              onClick={() => openAddAccount()}
            >
              ＋ Thêm tài khoản
            </button>
          </div>
        ) : (
          <div style={{ fontSize: 11.5, color: "var(--bch-muted)", textAlign: "center" }}>
            Khung chat của “{selectedAccount.name}” đang chạy trong cửa sổ WebView2 phía trên.
            <br />
            {TAURI_READY
              ? "Nếu khung chat không hiện, hãy bấm ↻ Tải lại hoặc chọn lại tài khoản."
              : "Bản xem trước trên trình duyệt không mở được WebView2."}
          </div>
        )}
      </main>

      {/* ------------------------------ MODALS ------------------------------ */}
      {formError && (
        <div
          className="bch-form-error"
          role="alert"
          style={{ left: modalInset.left, right: modalInset.right }}
          onClick={() => setFormError("")}
        >
          <span>⚠️ {formError}</span>
        </div>
      )}

      {showAddAccount && (
        <AddAccountModal
          modalInset={modalInset}
          platforms={platforms}
          groups={groups}
          newAccName={newAccName}
          setNewAccName={setNewAccName}
          newAccPlatformId={newAccPlatformId}
          setNewAccPlatformId={setNewAccPlatformId}
          newAccCustomUrl={newAccCustomUrl}
          setNewAccCustomUrl={setNewAccCustomUrl}
          newAccNotify={newAccNotify}
          setNewAccNotify={setNewAccNotify}
          newAccAvatar={newAccAvatar}
          setNewAccAvatar={setNewAccAvatar}
          newAccGroupIds={newAccGroupIds}
          setNewAccGroupIds={setNewAccGroupIds}
          getPlatform={getPlatform}
          renderAvatar={renderAvatar}
          handleAvatarPick={handleAvatarPick}
          onSubmit={createAccount}
          onClose={() => setShowAddAccount(false)}
        />
      )}

      {showEditAccount && editingAccount && (
        <EditAccountModal
          modalInset={modalInset}
          editingAccount={editingAccount}
          groups={groups}
          editName={editName}
          setEditName={setEditName}
          editCustomUrl={editCustomUrl}
          setEditCustomUrl={setEditCustomUrl}
          editGroupIds={editGroupIds}
          setEditGroupIds={setEditGroupIds}
          editNotify={editNotify}
          setEditNotify={setEditNotify}
          editAvatar={editAvatar}
          setEditAvatar={setEditAvatar}
          editTab={editTab}
          setEditTab={setEditTab}
          editProxy={editProxy}
          setEditProxy={setEditProxy}
          editPrivacy={editPrivacy}
          setEditPrivacy={setEditPrivacy}
          proxyTesting={proxyTesting}
          proxyResult={proxyResult}
          bridgeStatus={bridgeStatus}
          getPlatform={getPlatform}
          renderAvatar={renderAvatar}
          handleAvatarPick={handleAvatarPick}
          onTestProxy={testProfileProxy}
          onPingBridge={pingBridge}
          onSubmit={(e) => void saveEditAccount(e)}
          onRequestDelete={(acc) => {
            setShowEditAccount(false);
            setDeleteTarget(acc);
          }}
          onClose={() => setShowEditAccount(false)}
        />
      )}

      {showAddPlatform && (
        <AddPlatformModal
          modalInset={modalInset}
          platforms={platforms}
          newPlatName={newPlatName}
          setNewPlatName={setNewPlatName}
          newPlatUrl={newPlatUrl}
          setNewPlatUrl={setNewPlatUrl}
          newPlatColor={newPlatColor}
          setNewPlatColor={setNewPlatColor}
          newPlatBadge={newPlatBadge}
          setNewPlatBadge={setNewPlatBadge}
          onSubmit={createPlatform}
          onDeletePlatform={deletePlatform}
          onClose={() => setShowAddPlatform(false)}
        />
      )}

      {showSettings && (
        <SettingsModal
          modalInset={modalInset}
          appVersion={appVersion}
          accountCount={accounts.length}
          platformCount={platforms.length}
          settings={settings}
          setSettings={setSettings}
          downloadDirInfo={downloadDirInfo}
          tauriReady={TAURI_READY}
          snapshotRestored={snapshotRestored}
          appUpdate={appUpdate}
          onChooseDownloadDir={chooseDownloadDir}
          onResetDownloadDir={resetDownloadDir}
          onOpenDownloadDir={openDownloadDir}
          onOpenAppDataFolder={openAppDataFolder}
          onEnableAllNotifications={enableAllNotifications}
          onExitApp={exitApp}
          onClose={() => setShowSettings(false)}
        />
      )}

      {showGroupManager && (
        <GroupManagerModal
          modalInset={modalInset}
          groups={groups}
          accounts={accounts}
          newGroupName={newGroupName}
          setNewGroupName={setNewGroupName}
          newGroupColor={newGroupColor}
          setNewGroupColor={setNewGroupColor}
          editingGroupId={editingGroupId}
          setEditingGroupId={setEditingGroupId}
          onSaveGroup={createGroup}
          onToggleGroupPin={toggleGroupPin}
          onDeleteGroup={deleteGroup}
          onClose={() => setShowGroupManager(false)}
        />
      )}

      {deleteTarget && (
        <DeleteConfirmModal
          modalInset={modalInset}
          deleteTarget={deleteTarget}
          deleting={deletingAccount}
          onConfirm={confirmDeleteAccount}
          onClose={() => setDeleteTarget(null)}
        />
      )}
    </div>
  );
}
