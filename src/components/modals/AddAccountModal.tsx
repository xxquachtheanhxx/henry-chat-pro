import React from "react";
import { CUSTOM_URL_OPTION_VALUE } from "../../constants";
import { AccountProfile, PlatformItem, UserGroup } from "../../types";

interface AddAccountModalProps {
  modalInset: { left: number; right: number };
  platforms: PlatformItem[];
  groups: UserGroup[];
  newAccName: string;
  setNewAccName: (v: string) => void;
  newAccPlatformId: string;
  setNewAccPlatformId: (v: string) => void;
  newAccCustomUrl: string;
  setNewAccCustomUrl: (v: string) => void;
  newAccNotify: boolean;
  setNewAccNotify: (v: boolean) => void;
  newAccAvatar: string | undefined;
  setNewAccAvatar: (v: string | undefined) => void;
  newAccGroupIds: string[];
  setNewAccGroupIds: React.Dispatch<React.SetStateAction<string[]>>;
  getPlatform: (id: string) => PlatformItem;
  renderAvatar: (acc: AccountProfile, size: "card" | "preview") => React.ReactNode;
  handleAvatarPick: (
    e: React.ChangeEvent<HTMLInputElement>,
    apply: (dataUrl: string) => void
  ) => Promise<void>;
  onSubmit: (e: React.FormEvent) => void;
  onClose: () => void;
}

export default function AddAccountModal({
  modalInset,
  platforms,
  groups,
  newAccName,
  setNewAccName,
  newAccPlatformId,
  setNewAccPlatformId,
  newAccCustomUrl,
  setNewAccCustomUrl,
  newAccNotify,
  setNewAccNotify,
  newAccAvatar,
  setNewAccAvatar,
  newAccGroupIds,
  setNewAccGroupIds,
  getPlatform,
  renderAvatar,
  handleAvatarPick,
  onSubmit,
  onClose,
}: AddAccountModalProps) {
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
            <h2 style={{ margin: 0, fontSize: 16, color: "var(--bch-text)" }}>Thêm tài khoản</h2>
            <p style={{ margin: "4px 0 0", fontSize: 11.5, color: "var(--bch-muted)" }}>
              Tài khoản mới có cookie &amp; localStorage riêng, không ảnh hưởng tài khoản khác.
            </p>
          </div>
          <button type="button" className="bch-toast-close" onClick={onClose}>
            ✕
          </button>
        </div>

        <form onSubmit={onSubmit}>
          <div className="bch-form-group">
            <label className="bch-label">Tên tài khoản</label>
            <input
              className="bch-input"
              value={newAccName}
              onChange={(e) => setNewAccName(e.target.value)}
              placeholder="Ví dụ: Zalo Công Ty, Facebook Cá Nhân..."
              autoFocus
            />
          </div>

          <div className="bch-form-group">
            <label className="bch-label">Nền tảng</label>
            <select
              className="bch-select"
              value={newAccPlatformId}
              onChange={(e) => setNewAccPlatformId(e.target.value)}
            >
              {platforms.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
              <option value={CUSTOM_URL_OPTION_VALUE}>— URL tùy chỉnh —</option>
            </select>
          </div>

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
                      background: newAccGroupIds.includes(g.id) ? g.color : "transparent",
                      color: newAccGroupIds.includes(g.id) ? "#fff" : "var(--bch-text-soft)",
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={newAccGroupIds.includes(g.id)}
                      onChange={() =>
                        setNewAccGroupIds((prev) =>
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

          <div className="bch-form-group">
            <label className="bch-label">
              URL riêng {newAccPlatformId === CUSTOM_URL_OPTION_VALUE ? "" : "(không bắt buộc)"}
            </label>
            <input
              className="bch-input"
              value={newAccCustomUrl}
              onChange={(e) => setNewAccCustomUrl(e.target.value)}
              placeholder={
                newAccPlatformId === CUSTOM_URL_OPTION_VALUE
                  ? "https://example.com"
                  : getPlatform(newAccPlatformId).url
              }
            />
          </div>

          <div className="bch-form-group">
            <label className="bch-label">Ảnh đại diện</label>
            <div className="bch-avatar-picker">
              {renderAvatar(
                {
                  id: "preview",
                  name: newAccName || "?",
                  platformId: newAccPlatformId,
                  avatarDataUrl: newAccAvatar,
                  createdAt: 0,
                },
                "preview"
              )}
              <div style={{ flex: 1 }}>
                <input
                  type="file"
                  accept="image/*"
                  onChange={(e) => void handleAvatarPick(e, (dataUrl) => setNewAccAvatar(dataUrl))}
                  style={{ fontSize: 11, color: "var(--bch-muted)" }}
                />
                {newAccAvatar && (
                  <button
                    type="button"
                    className="bch-link-btn"
                    onClick={() => setNewAccAvatar(undefined)}
                  >
                    Bỏ ảnh
                  </button>
                )}
              </div>
            </div>
          </div>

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
              checked={newAccNotify}
              onChange={(e) => setNewAccNotify(e.target.checked)}
            />
            Bật thông báo tin nhắn cho tài khoản này
          </label>

          <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
            <button type="button" className="bch-btn" onClick={onClose}>
              Hủy
            </button>
            <button type="submit" className="bch-btn bch-btn-primary">
              Thêm &amp; mở tài khoản
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
