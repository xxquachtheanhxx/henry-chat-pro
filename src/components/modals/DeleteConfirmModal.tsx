import { AccountProfile } from "../../types";

interface DeleteConfirmModalProps {
  modalInset: { left: number; right: number };
  deleteTarget: AccountProfile;
  deleting: boolean;
  onConfirm: () => Promise<void>;
  onClose: () => void;
}

export default function DeleteConfirmModal({
  modalInset,
  deleteTarget,
  deleting,
  onConfirm,
  onClose,
}: DeleteConfirmModalProps) {
  return (
    <div
      className="bch-modal-overlay"
      style={modalInset}
      onClick={(e) => {
        if (!deleting && e.target === e.currentTarget) onClose();
      }}
    >
      <div className="bch-modal-card" style={{ maxWidth: 460 }}>
        <div className="bch-modal-header">
          <h2 style={{ margin: 0, fontSize: 16, color: "var(--bch-text)" }}>Xóa tài khoản?</h2>
          <button type="button" className="bch-toast-close" disabled={deleting} onClick={onClose}>
            ✕
          </button>
        </div>
        <div className="bch-alert-box bch-alert-warning">
          Tài khoản <strong>{deleteTarget.name}</strong> sẽ bị xóa khỏi workspace và toàn bộ dữ
          liệu đăng nhập (cookie, cache) của profile này trên ổ cứng sẽ bị xóa. Hành động không
          thể hoàn tác.
        </div>
        <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
          <button type="button" className="bch-btn" disabled={deleting} onClick={onClose}>
            Hủy
          </button>
          <button
            type="button"
            className="bch-btn bch-btn-danger"
            disabled={deleting}
            onClick={() => void onConfirm()}
          >
            {deleting ? "⏳ Đang xóa dữ liệu…" : "🗑 Xóa vĩnh viễn"}
          </button>
        </div>
      </div>
    </div>
  );
}
