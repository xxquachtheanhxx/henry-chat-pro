import { AccountProfile, UserGroup } from "../../types";

interface GroupManagerModalProps {
  modalInset: { left: number; right: number };
  groups: UserGroup[];
  accounts: AccountProfile[];
  newGroupName: string;
  setNewGroupName: (v: string) => void;
  newGroupColor: string;
  setNewGroupColor: (v: string) => void;
  editingGroupId: string | null;
  setEditingGroupId: (v: string | null) => void;
  onSaveGroup: () => void;
  onToggleGroupPin: (g: UserGroup) => void;
  onDeleteGroup: (g: UserGroup) => void;
  onClose: () => void;
}

export default function GroupManagerModal({
  modalInset,
  groups,
  accounts,
  newGroupName,
  setNewGroupName,
  newGroupColor,
  setNewGroupColor,
  editingGroupId,
  setEditingGroupId,
  onSaveGroup,
  onToggleGroupPin,
  onDeleteGroup,
  onClose,
}: GroupManagerModalProps) {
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
              Quản lý nhóm người dùng
            </h2>
            <p style={{ margin: "4px 0 0", fontSize: 11.5, color: "var(--bch-muted)" }}>
              Tạo nhóm riêng để gom tài khoản theo ý bạn (không phụ thuộc trang web).
            </p>
          </div>
          <button type="button" className="bch-toast-close" onClick={onClose}>
            ✕
          </button>
        </div>

        <div className="bch-form-group">
          <label className="bch-label">{editingGroupId ? "Sửa nhóm" : "Tạo nhóm mới"}</label>
          <div style={{ display: "flex", gap: 8 }}>
            <input
              className="bch-input"
              value={newGroupName}
              onChange={(e) => setNewGroupName(e.target.value)}
              placeholder="Tên nhóm, ví dụ: Công việc, Cá nhân..."
              autoFocus
              style={{ flex: 1 }}
            />
            <input
              className="bch-input"
              type="color"
              value={newGroupColor}
              onChange={(e) => setNewGroupColor(e.target.value)}
              style={{ width: 56, padding: 4 }}
            />
            <button type="button" className="bch-btn bch-btn-primary" onClick={onSaveGroup}>
              {editingGroupId ? "Lưu" : "Thêm"}
            </button>
            {editingGroupId && (
              <button
                type="button"
                className="bch-btn"
                onClick={() => {
                  setEditingGroupId(null);
                  setNewGroupName("");
                  setNewGroupColor("#6366F1");
                }}
              >
                Hủy
              </button>
            )}
          </div>
        </div>

        <div className="bch-accounts-container" style={{ maxHeight: 260 }}>
          {groups.length === 0 && (
            <div className="bch-empty-note">Chưa có nhóm nào. Nhập tên ở trên rồi bấm Thêm.</div>
          )}
          {groups.map((g) => (
            <div
              key={g.id}
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 8,
                padding: "6px 8px",
                borderBottom: "1px solid #1e293b",
              }}
            >
              <span
                style={{
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 8,
                  color: "var(--bch-text-soft)",
                  fontSize: 12.5,
                }}
              >
                <span
                  style={{
                    width: 10,
                    height: 10,
                    borderRadius: 999,
                    backgroundColor: g.color,
                    display: "inline-block",
                  }}
                />
                {g.name}
                <span style={{ color: "var(--bch-muted)", fontSize: 11 }}>
                  ({accounts.filter((a) => (a.groupIds || []).includes(g.id)).length} tài khoản)
                </span>
              </span>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className={`bch-btn ${g.pinned ? "bch-btn-primary" : ""}`}
                  style={{ padding: "2px 8px", fontSize: 11 }}
                  title={g.pinned ? "Bỏ ghim nhóm" : "Ghim nhóm lên thanh điều hướng"}
                  onClick={() => onToggleGroupPin(g)}
                >
                  {g.pinned ? "📍" : "📌"}
                </button>
                <button
                  type="button"
                  className="bch-btn"
                  style={{ padding: "2px 8px", fontSize: 11 }}
                  onClick={() => {
                    setEditingGroupId(g.id);
                    setNewGroupName(g.name);
                    setNewGroupColor(g.color);
                  }}
                >
                  ✎
                </button>
                <button
                  type="button"
                  className="bch-btn bch-btn-danger"
                  style={{ padding: "2px 8px", fontSize: 11 }}
                  onClick={() => onDeleteGroup(g)}
                >
                  🗑
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
