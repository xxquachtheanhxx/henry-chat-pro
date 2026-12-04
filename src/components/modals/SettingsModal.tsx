import React from "react";
import { DownloadDirInfo, WorkspaceSettings } from "../../types";

interface SettingsModalProps {
  modalInset: { left: number; right: number };
  appVersion: string;
  accountCount: number;
  platformCount: number;
  settings: WorkspaceSettings;
  setSettings: React.Dispatch<React.SetStateAction<WorkspaceSettings>>;
  downloadDirInfo: DownloadDirInfo | null;
  tauriReady: boolean;
  snapshotRestored: boolean;
  appUpdate: {
    busy: boolean;
    status: string;
    check: (manual?: boolean) => Promise<void>;
  };
  onChooseDownloadDir: () => Promise<void>;
  onResetDownloadDir: () => Promise<void>;
  onOpenDownloadDir: () => Promise<void>;
  onOpenAppDataFolder: () => Promise<void>;
  onEnableAllNotifications: () => void;
  onExitApp: () => Promise<void>;
  onClose: () => void;
}

export default function SettingsModal({
  modalInset,
  appVersion,
  accountCount,
  platformCount,
  settings,
  setSettings,
  downloadDirInfo,
  tauriReady,
  snapshotRestored,
  appUpdate,
  onChooseDownloadDir,
  onResetDownloadDir,
  onOpenDownloadDir,
  onOpenAppDataFolder,
  onEnableAllNotifications,
  onExitApp,
  onClose,
}: SettingsModalProps) {
  return (
    <div
      className="bch-modal-overlay"
      style={modalInset}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bch-modal-card" style={{ maxWidth: 560 }}>
        <div className="bch-modal-header">
          <div>
            <h2 style={{ margin: 0, fontSize: 16, color: "var(--bch-text)" }}>Cài đặt</h2>
            <p style={{ margin: "4px 0 0", fontSize: 11.5, color: "var(--bch-muted)" }}>
              Henry Chat Pro v{appVersion} • {accountCount} tài khoản • {platformCount} nền tảng
            </p>
          </div>
          <button type="button" className="bch-toast-close" onClick={onClose}>
            ✕
          </button>
        </div>

        <div className="bch-section-card">
          <div className="bch-section-label" style={{ marginBottom: 9 }}>
            Giao diện
          </div>
          <div className="bch-footer-row" style={{ gridTemplateColumns: "1fr 1fr 1fr", marginBottom: 10 }}>
            <button
              type="button"
              className={`bch-btn ${settings.theme === "light" ? "bch-btn-primary" : ""}`}
              onClick={() => setSettings((prev) => ({ ...prev, theme: "light" }))}
            >
              ☀️ Sáng
            </button>
            <button
              type="button"
              className={`bch-btn ${settings.theme === "dark" ? "bch-btn-primary" : ""}`}
              onClick={() => setSettings((prev) => ({ ...prev, theme: "dark" }))}
            >
              🌙 Tối
            </button>
            <button
              type="button"
              className={`bch-btn ${settings.theme === "system" ? "bch-btn-primary" : ""}`}
              onClick={() => setSettings((prev) => ({ ...prev, theme: "system" }))}
            >
              🖥 Hệ thống
            </button>
          </div>
          <div style={{ marginTop: 12, borderTop: "1px solid #334155", paddingTop: 10 }}>
            <div style={{ fontSize: 12.5, color: "var(--bch-text-soft)", marginBottom: 8, fontWeight: 600 }}>
              Khu tài khoản
            </div>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5, color: "var(--bch-text-soft)" }}>
              <input
                type="checkbox"
                checked={settings.hideAccountPanel}
                onChange={(e) =>
                  setSettings((prev) => ({ ...prev, hideAccountPanel: e.target.checked }))
                }
              />
              Ẩn toàn bộ khung tài khoản (chỉ còn thanh điều hướng)
            </label>
            <div style={{ fontSize: 11.5, color: "var(--bch-muted)", margin: "10px 0 6px" }}>
              Hướng hiển thị khu tài khoản
            </div>
            <div className="bch-footer-row" style={{ gridTemplateColumns: "1fr 1fr" }}>
              <button
                type="button"
                className={`bch-btn ${settings.railSide === "left" ? "bch-btn-primary" : ""}`}
                onClick={() => setSettings((prev) => ({ ...prev, railSide: "left" }))}
              >
                ⬅️ Bên trái
              </button>
              <button
                type="button"
                className={`bch-btn ${settings.railSide === "right" ? "bch-btn-primary" : ""}`}
                onClick={() => setSettings((prev) => ({ ...prev, railSide: "right" }))}
              >
                Bên phải ➡️
              </button>
            </div>
            <p style={{ margin: "6px 0 0", fontSize: 11, color: "var(--bch-muted)", lineHeight: 1.45 }}>
              Khi ẩn khung tài khoản, bấm 💬 trên thanh điều hướng để mở tạm danh sách tài khoản.
            </p>
          </div>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--bch-text-soft)",
              marginTop: 12,
            }}
          >
            <input
              type="checkbox"
              checked={settings.alwaysOnTop}
              onChange={(e) =>
                setSettings((prev) => ({ ...prev, alwaysOnTop: e.target.checked }))
              }
            />
            Luôn hiển thị trên cùng (ghim cửa sổ)
          </label>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--bch-text-soft)",
              marginTop: 8,
            }}
          >
            <input
              type="checkbox"
              checked={settings.minimizeToTray}
              onChange={(e) =>
                setSettings((prev) => ({ ...prev, minimizeToTray: e.target.checked }))
              }
            />
            Thu xuống khay hệ thống khi bấm đóng (thoát thật qua menu khay)
          </label>
          <div style={{ marginTop: 12, borderTop: "1px solid #334155", paddingTop: 10 }}>
            <div style={{ fontSize: 12.5, color: "var(--bch-text-soft)", marginBottom: 6, fontWeight: 600 }}>
              Riêng tư — thử nghiệm (chặn tín hiệu đã đọc / đang gõ)
            </div>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5, color: "var(--bch-text-soft)", marginTop: 4 }}>
              <input
                type="checkbox"
                checked={settings.privacyBlockReadReceipts}
                onChange={(e) =>
                  setSettings((prev) => ({ ...prev, privacyBlockReadReceipts: e.target.checked }))
                }
              />
              Không gửi "đã đọc" (read receipt)
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5, color: "var(--bch-text-soft)", marginTop: 4 }}>
              <input
                type="checkbox"
                checked={settings.privacyBlockTyping}
                onChange={(e) =>
                  setSettings((prev) => ({ ...prev, privacyBlockTyping: e.target.checked }))
                }
              />
              Không gửi "đang gõ" (typing indicator)
            </label>
            <p style={{ margin: "6px 0 0", fontSize: 11, color: "var(--bch-muted)" }}>
              Áp dụng cho mọi profile. Không đảm bảo: Telegram, WhatsApp và một phần Zalo/Messenger gửi tín hiệu này qua kênh mã hoá mà app không chặn được.
            </p>
          </div>
          <p style={{ margin: "10px 0 0", fontSize: 11, color: "var(--bch-muted)", lineHeight: 1.5 }}>
            ⌨️ Phím tắt: <strong>Ctrl + 1…9</strong> chọn theo danh sách đang lọc •{" "}
            <strong>Ctrl + Tab</strong> / <strong>Ctrl + Shift + Tab</strong> chuyển giữa profile đang mở •{" "}
            <strong>Ctrl + PageUp/PageDown</strong> hoặc <strong>Alt + 1…9</strong> chọn nhanh profile đang chạy.
          </p>
        </div>

        <div className="bch-section-card">
          <div className="bch-section-label" style={{ marginBottom: 9 }}>
            Thông báo
          </div>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              fontSize: 12.5,
              color: "var(--bch-text-soft)",
            }}
          >
            <input
              type="checkbox"
              checked={settings.muteSound}
              onChange={(e) => setSettings((prev) => ({ ...prev, muteSound: e.target.checked }))}
            />
            Tắt âm thanh thông báo của ứng dụng
          </label>
          <label className="bch-popup-setting">
            <input
              type="checkbox"
              checked={settings.messagePopups}
              onChange={(e) => setSettings((prev) => ({ ...prev, messagePopups: e.target.checked }))}
            />
            Hiện popup tin nhắn ở góc dưới bên phải
          </label>
          <p className="bch-popup-setting-note">
            Popup áp dụng cho tài khoản đã bật thông báo, kể cả khi ứng dụng ở khay.
          </p>
          <button type="button" className="bch-btn bch-btn-success" onClick={onEnableAllNotifications}>
            🔔 Bật thông báo cho tất cả tài khoản
          </button>
        </div>

        <div className="bch-section-card">
          <div className="bch-section-label" style={{ marginBottom: 9 }}>
            Hiệu năng &amp; dữ liệu
          </div>
          <p style={{ margin: "0 0 10px", fontSize: 11.5, color: "var(--bch-muted)", lineHeight: 1.5 }}>
            Phiên đăng nhập của từng tài khoản nằm trong thư mục{" "}
            <code>chat_profiles/&lt;nền tảng&gt;/&lt;mã tài khoản&gt;</code>.
          </p>
          <div style={{ margin: "0 0 12px", padding: "10px", border: "1px solid #334155", borderRadius: 8 }}>
            <div style={{ fontSize: 12.5, color: "var(--bch-text-soft)", fontWeight: 600, marginBottom: 6 }}>
              📥 Thư mục tải file
            </div>
            <div style={{ fontSize: 11.5, color: "var(--bch-muted)", lineHeight: 1.45, marginBottom: 8, wordBreak: "break-all" }}>
              {downloadDirInfo?.effective || "Đang đọc thư mục tải..."}
            </div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <button type="button" className="bch-btn" onClick={() => void onChooseDownloadDir()}>
                Chọn thư mục…
              </button>
              <button type="button" className="bch-btn" onClick={() => void onResetDownloadDir()}>
                Dùng thư mục mặc định
              </button>
              <button type="button" className="bch-btn" onClick={() => void onOpenDownloadDir()}>
                Mở thư mục
              </button>
            </div>
            <p style={{ margin: "7px 0 0", fontSize: 11, color: "var(--bch-muted)", lineHeight: 1.45 }}>
              Dù chọn thư mục nào, file vẫn được gom trong thư mục con{" "}
              <code>Henry Chat Pro/&lt;nền tảng&gt;/&lt;tài khoản&gt;</code> và tự đổi tên khi bị trùng.
            </p>
          </div>
          <div className="bch-form-group">
            <label className="bch-label">Số khung chat giữ chạy đồng thời</label>
            <select
              className="bch-select"
              value={settings.maxLiveWebviews}
              onChange={(e) =>
                setSettings((prev) => ({
                  ...prev,
                  maxLiveWebviews: Number(e.target.value),
                }))
              }
            >
              <option value={1}>1 — tiết kiệm RAM tối đa</option>
              <option value={2}>2</option>
              <option value={3}>3 — cân bằng (mặc định)</option>
              <option value={4}>4</option>
              <option value={5}>5</option>
              <option value={0}>Không giới hạn (tốn RAM nhất)</option>
            </select>
            <p style={{ margin: "6px 0 0", fontSize: 11, color: "var(--bch-muted)", lineHeight: 1.45 }}>
              Khi mở nhiều tài khoản hơn mức này, khung chat của tài khoản ít dùng nhất sẽ
              tự đóng để giải phóng RAM. Phiên đăng nhập vẫn được giữ trên ổ đĩa nên mở
              lại không phải đăng nhập lại; đổi lại, tài khoản đã đóng sẽ không báo tin
              nhắn mới cho tới khi bạn mở lại.
            </p>
            <label style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5, color: "var(--bch-text-soft)", marginTop: 8 }}>
              <input
                type="checkbox"
                checked={settings.sleepHiddenProfiles}
                onChange={(e) =>
                  setSettings((prev) => ({ ...prev, sleepHiddenProfiles: e.target.checked }))
                }
              />
              Cho tài khoản đang ẩn "ngủ" (nhẹ máy nhất)
            </label>
            <p style={{ margin: "6px 0 0", fontSize: 11, color: "var(--bch-muted)", lineHeight: 1.45 }}>
              Tài khoản đang ngủ không báo tin nhắn mới cho tới khi bạn mở lại. Tài khoản đã
              tắt thông báo luôn được cho ngủ khi ẩn.
            </p>
          </div>
          <div className="bch-footer-row">
            <button type="button" className="bch-btn" onClick={() => void onOpenAppDataFolder()}>
              📂 Mở thư mục dữ liệu
            </button>
          </div>
        </div>

        <section className="bch-section-card" aria-label="Cập nhật ứng dụng">
          <div className="bch-section-label">Cập nhật ứng dụng</div>
          <p className="bch-popup-setting-note">
            Ứng dụng tự kiểm tra, tải và cài bản cập nhật khi có phiên bản mới.
          </p>
          <button
            type="button"
            className="bch-btn"
            disabled={!tauriReady || !snapshotRestored || appUpdate.busy}
            onClick={() => void appUpdate.check(true)}
          >
            Kiểm tra cập nhật
          </button>
          {appUpdate.status && (
            <p className="bch-popup-setting-note" role="status">
              {appUpdate.status}
            </p>
          )}
        </section>

        <div style={{ display: "flex", justifyContent: "space-between", gap: 8 }}>
          <button type="button" className="bch-btn bch-btn-danger" onClick={() => void onExitApp()}>
            ⏻ Thoát ứng dụng
          </button>
          <button type="button" className="bch-btn bch-btn-primary" onClick={onClose}>
            Đóng
          </button>
        </div>
      </div>
    </div>
  );
}
