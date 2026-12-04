import React from "react";
import { PlatformItem } from "../../types";

interface AddPlatformModalProps {
  modalInset: { left: number; right: number };
  platforms: PlatformItem[];
  newPlatName: string;
  setNewPlatName: (v: string) => void;
  newPlatUrl: string;
  setNewPlatUrl: (v: string) => void;
  newPlatColor: string;
  setNewPlatColor: (v: string) => void;
  newPlatBadge: string;
  setNewPlatBadge: (v: string) => void;
  onSubmit: (e: React.FormEvent) => void;
  onDeletePlatform: (plat: PlatformItem) => void;
  onClose: () => void;
}

export default function AddPlatformModal({
  modalInset,
  platforms,
  newPlatName,
  setNewPlatName,
  newPlatUrl,
  setNewPlatUrl,
  newPlatColor,
  setNewPlatColor,
  newPlatBadge,
  setNewPlatBadge,
  onSubmit,
  onDeletePlatform,
  onClose,
}: AddPlatformModalProps) {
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
              Thêm nền tảng / trang web
            </h2>
            <p style={{ margin: "4px 0 0", fontSize: 11.5, color: "var(--bch-muted)" }}>
              Bất kỳ website nào cho phép đăng nhập trên trình duyệt.
            </p>
          </div>
          <button type="button" className="bch-toast-close" onClick={onClose}>
            ✕
          </button>
        </div>

        <form onSubmit={onSubmit}>
          <div className="bch-form-group">
            <label className="bch-label">Tên nền tảng</label>
            <input
              className="bch-input"
              value={newPlatName}
              onChange={(e) => setNewPlatName(e.target.value)}
              placeholder="Ví dụ: Facebook, Discord, Shopee..."
              autoFocus
            />
          </div>
          <div className="bch-form-group">
            <label className="bch-label">Địa chỉ website</label>
            <input
              className="bch-input"
              value={newPlatUrl}
              onChange={(e) => setNewPlatUrl(e.target.value)}
              placeholder="https://example.com"
            />
          </div>
          <div style={{ display: "flex", gap: 10 }}>
            <div className="bch-form-group" style={{ flex: 1 }}>
              <label className="bch-label">Màu nhận diện</label>
              <input
                className="bch-input"
                type="color"
                value={newPlatColor}
                onChange={(e) => setNewPlatColor(e.target.value)}
                style={{ padding: 4, height: 36 }}
              />
            </div>
            <div className="bch-form-group" style={{ flex: 1 }}>
              <label className="bch-label">Nhãn (2–3 ký tự)</label>
              <input
                className="bch-input"
                value={newPlatBadge}
                onChange={(e) => setNewPlatBadge(e.target.value)}
                placeholder="FB"
                maxLength={3}
              />
            </div>
          </div>

          {platforms.some((p) => !p.isBuiltIn) && (
            <div className="bch-section-card">
              <div className="bch-section-label" style={{ marginBottom: 8 }}>
                Nền tảng tự thêm
              </div>
              {platforms
                .filter((p) => !p.isBuiltIn)
                .map((p) => (
                  <div
                    key={p.id}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 8,
                      fontSize: 12,
                      color: "var(--bch-text-soft)",
                      padding: "4px 0",
                    }}
                  >
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
                      <span
                        style={{
                          display: "inline-block",
                          width: 8,
                          height: 8,
                          borderRadius: 999,
                          backgroundColor: p.color,
                          marginRight: 6,
                        }}
                      />
                      {p.name} — {p.url}
                    </span>
                    <button
                      type="button"
                      className="bch-link-btn"
                      onClick={() => onDeletePlatform(p)}
                    >
                      Xóa
                    </button>
                  </div>
                ))}
            </div>
          )}

          <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
            <button type="button" className="bch-btn" onClick={onClose}>
              Hủy
            </button>
            <button type="submit" className="bch-btn bch-btn-primary">
              Thêm nền tảng
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
