import React from "react";
import { normalizeProxy } from "../../lib/storage";
import {
  AccountProfile,
  PlatformItem,
  PrivacyConfig,
  ProxyConfig,
  ProxyTestResult,
  UserGroup,
} from "../../types";

interface EditAccountModalProps {
  modalInset: { left: number; right: number };
  editingAccount: AccountProfile;
  groups: UserGroup[];
  editName: string;
  setEditName: (v: string) => void;
  editCustomUrl: string;
  setEditCustomUrl: (v: string) => void;
  editGroupIds: string[];
  setEditGroupIds: React.Dispatch<React.SetStateAction<string[]>>;
  editNotify: boolean;
  setEditNotify: (v: boolean) => void;
  editAvatar: string | undefined;
  setEditAvatar: (v: string | undefined) => void;
  editTab: "general" | "network";
  setEditTab: (v: "general" | "network") => void;
  editProxy: ProxyConfig;
  setEditProxy: React.Dispatch<React.SetStateAction<ProxyConfig>>;
  editPrivacy: PrivacyConfig;
  setEditPrivacy: React.Dispatch<React.SetStateAction<PrivacyConfig>>;
  proxyTesting: boolean;
  proxyResult: ProxyTestResult | null;
  bridgeStatus: string;
  getPlatform: (id: string) => PlatformItem;
  renderAvatar: (acc: AccountProfile, size: "card" | "preview") => React.ReactNode;
  handleAvatarPick: (
    e: React.ChangeEvent<HTMLInputElement>,
    apply: (dataUrl: string) => void
  ) => Promise<void>;
  onTestProxy: () => Promise<void>;
  onPingBridge: () => Promise<void>;
  onSubmit: (e: React.FormEvent) => Promise<void> | void;
  onRequestDelete: (acc: AccountProfile) => void;
  onClose: () => void;
}

export default function EditAccountModal({
  modalInset,
  editingAccount,
  groups,
  editName,
  setEditName,
  editCustomUrl,
  setEditCustomUrl,
  editGroupIds,
  setEditGroupIds,
  editNotify,
  setEditNotify,
  editAvatar,
  setEditAvatar,
  editTab,
  setEditTab,
  editProxy,
  setEditProxy,
  editPrivacy,
  setEditPrivacy,
  proxyTesting,
  proxyResult,
  bridgeStatus,
  getPlatform,
  renderAvatar,
  handleAvatarPick,
  onTestProxy,
  onPingBridge,
  onSubmit,
  onRequestDelete,
  onClose,
}: EditAccountModalProps) {
  return (
    <div
      className="bch-modal-overlay"
      style={modalInset}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bch-modal-card" style={{ maxWidth: 520 }}>
        <div className="bch-modal-header">
          <div>
            <h2 style={{ margin: 0, fontSize: 16, color: "var(--bch-text)" }}>
              Chỉnh sửa tài khoản
            </h2>
            <p style={{ margin: "4px 0 0", fontSize: 11.5, color: "var(--bch-muted)" }}>
              {getPlatform(editingAccount.platformId).name} • mã profile: {editingAccount.id}
            </p>
          </div>
          <button type="button" className="bch-toast-close" onClick={onClose}>
            ✕
          </button>
        </div>

        <form onSubmit={onSubmit}>
          <div className="bch-tabs">
            <button
              type="button"
              className={`bch-tab ${editTab === "general" ? "is-active" : ""}`}
              onClick={() => setEditTab("general")}
            >
              Chung
            </button>
            <button
              type="button"
              className={`bch-tab ${editTab === "network" ? "is-active" : ""}`}
              onClick={() => setEditTab("network")}
            >
              Mạng &amp; Proxy{normalizeProxy(editProxy).enabled ? " 🌐" : ""}
            </button>
          </div>

          {editTab === "general" && (
            <>
              <div className="bch-form-group">
                <label className="bch-label">Tên tài khoản</label>
                <input
                  className="bch-input"
                  value={editName}
                  onChange={(e) => setEditName(e.target.value)}
                  autoFocus
                />
              </div>

              <div className="bch-form-group">
                <label className="bch-label">
                  URL riêng (để trống sẽ dùng URL của nền tảng)
                </label>
                <input
                  className="bch-input"
                  value={editCustomUrl}
                  onChange={(e) => setEditCustomUrl(e.target.value)}
                  placeholder={getPlatform(editingAccount.platformId).url}
                />
              </div>

              <div className="bch-form-group">
                <label className="bch-label">Ảnh đại diện</label>
                <div className="bch-avatar-picker">
                  {renderAvatar(
                    { ...editingAccount, name: editName, avatarDataUrl: editAvatar },
                    "preview"
                  )}
                  <div style={{ flex: 1 }}>
                    <input
                      type="file"
                      accept="image/*"
                      onChange={(e) => void handleAvatarPick(e, (dataUrl) => setEditAvatar(dataUrl))}
                      style={{ fontSize: 11, color: "var(--bch-muted)" }}
                    />
                    {editAvatar && (
                      <button
                        type="button"
                        className="bch-link-btn"
                        onClick={() => setEditAvatar(undefined)}
                      >
                        Bỏ ảnh
                      </button>
                    )}
                  </div>
                </div>
              </div>

              <div className="bch-form-group">
                <label className="bch-label">Riêng tư riêng cho tài khoản này (thử nghiệm)</label>
                <label className="bch-check-row" style={{ marginBottom: 4 }}>
                  <input
                    type="checkbox"
                    checked={editPrivacy.blockReadReceipts}
                    onChange={(e) =>
                      setEditPrivacy((p) => ({ ...p, blockReadReceipts: e.target.checked }))
                    }
                  />
                  Không gửi "đã đọc"
                </label>
                <label className="bch-check-row">
                  <input
                    type="checkbox"
                    checked={editPrivacy.blockTyping}
                    onChange={(e) =>
                      setEditPrivacy((p) => ({ ...p, blockTyping: e.target.checked }))
                    }
                  />
                  Không gửi "đang gõ"
                </label>
              </div>
            </>
          )}

          {editTab === "network" && (
            <div className="bch-net-panel">
              <label className="bch-check-row">
                <input
                  type="checkbox"
                  checked={editProxy.enabled}
                  onChange={(e) => setEditProxy((p) => ({ ...p, enabled: e.target.checked }))}
                />
                Dùng proxy riêng cho tài khoản này
              </label>

              <div className="bch-net-grid">
                <select
                  className="bch-select"
                  value={editProxy.kind}
                  onChange={(e) =>
                    setEditProxy((p) => ({
                      ...p,
                      kind: e.target.value === "socks5" ? "socks5" : "http",
                    }))
                  }
                >
                  <option value="http">HTTP</option>
                  <option value="socks5">SOCKS5</option>
                </select>
                <input
                  className="bch-input"
                  placeholder="proxy.example.com"
                  value={editProxy.host}
                  onChange={(e) => setEditProxy((p) => ({ ...p, host: e.target.value }))}
                  autoComplete="off"
                  spellCheck={false}
                />
                <input
                  className="bch-input"
                  inputMode="numeric"
                  placeholder="8080"
                  value={editProxy.port || ""}
                  onChange={(e) =>
                    setEditProxy((p) => ({
                      ...p,
                      port: Number(e.target.value.replace(/\D+/g, "")) || 0,
                    }))
                  }
                />
              </div>

              <div className="bch-net-grid-2">
                <input
                  className="bch-input"
                  placeholder="Tên đăng nhập proxy (nếu có)"
                  value={editProxy.username}
                  onChange={(e) => setEditProxy((p) => ({ ...p, username: e.target.value }))}
                  autoComplete="off"
                  spellCheck={false}
                />
                <input
                  className="bch-input"
                  type="password"
                  placeholder={editProxy.hasPassword ? "Đã lưu an toàn (nhập để đổi)" : "Mật khẩu proxy"}
                  value={editProxy.password}
                  onChange={(e) =>
                    setEditProxy((p) => ({
                      ...p,
                      password: e.target.value,
                      hasPassword: e.target.value.length > 0,
                    }))
                  }
                  autoComplete="new-password"
                />
              </div>

              <input
                className="bch-input"
                placeholder="Bỏ qua proxy cho: *.local,192.168.* (không bắt buộc)"
                value={editProxy.bypass}
                onChange={(e) => setEditProxy((p) => ({ ...p, bypass: e.target.value }))}
                spellCheck={false}
              />

              <div className="bch-net-actions">
                <button
                  type="button"
                  className="bch-btn"
                  onClick={() => void onTestProxy()}
                  disabled={proxyTesting}
                >
                  {proxyTesting ? "⏳ Đang kiểm tra…" : "🧪 Kiểm tra proxy"}
                </button>
                <button type="button" className="bch-btn" onClick={() => void onPingBridge()}>
                  🔌 Kiểm tra bridge
                </button>
              </div>

              {proxyResult && (
                <p className={`bch-net-result ${proxyResult.ok ? "is-ok" : "is-err"}`}>
                  {proxyResult.ok ? "✅" : "⛔"} {proxyResult.message}
                  {proxyResult.via && (
                    <span className="bch-net-meta">
                      {proxyResult.via} • {proxyResult.latency_ms} ms
                    </span>
                  )}
                </p>
              )}
              {bridgeStatus && <p className="bch-net-result">{bridgeStatus}</p>}

              <p className="bch-hint">
                Mật khẩu proxy được mã hóa bằng Windows DPAPI thay vì lưu văn bản thô. IP thật
                được chặn rò rỉ qua WebRTC/UDP và QUIC.
              </p>
            </div>
          )}

          {groups.length > 0 && (
            <div className="bch-form-group">
              <label className="bch-label">Nhóm người dùng (có thể chọn nhiều)</label>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                {groups.map((g) => (
                  <label
                    key={g.id}
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 4,
                      fontSize: 12,
                      padding: "4px 8px",
                      borderRadius: 6,
                      border: "1px solid #334155",
                      cursor: "pointer",
                      background: editGroupIds.includes(g.id) ? g.color : "transparent",
                      color: editGroupIds.includes(g.id) ? "#fff" : "var(--bch-text-soft)",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={editGroupIds.includes(g.id)}
                      onChange={() =>
                        setEditGroupIds((prev) =>
                          prev.includes(g.id)
                            ? prev.filter((id) => id !== g.id)
                            : [...prev, g.id]
                        )
                      }
                      style={{ display: "none" }}
                    />
                    {g.name}
                  </label>
                ))}
              </div>
            </div>
          )}

          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--bch-text-soft)",
              marginBottom: 14,
            }}
          >
            <input
              type="checkbox"
              checked={editNotify}
              onChange={(e) => setEditNotify(e.target.checked)}
            />
            Bật thông báo tin nhắn
          </label>

          <div style={{ display: "flex", gap: 8, justifyContent: "space-between" }}>
            <button
              type="button"
              className="bch-btn bch-btn-danger"
              onClick={() => onRequestDelete(editingAccount)}
            >
              🗑 Xóa tài khoản
            </button>
            <div style={{ display: "flex", gap: 8 }}>
              <button type="button" className="bch-btn" onClick={onClose}>
                Hủy
              </button>
              <button type="submit" className="bch-btn bch-btn-primary">
                Lưu thay đổi
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
