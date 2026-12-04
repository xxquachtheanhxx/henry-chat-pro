import React from "react";
import { AccountProfile, PlatformItem, ProfileAlertState } from "../types";
import { profileInitials } from "../lib/storage";

interface AccountCardProps {
  acc: AccountProfile;
  plat: PlatformItem;
  index: number;
  isSelected: boolean;
  isFreshMessage: boolean;
  isDragging: boolean;
  isDragOver: boolean;
  alertState?: ProfileAlertState;
  onSelect: (acc: AccountProfile) => void;
  onEdit: (acc: AccountProfile) => void;
  onTogglePin: (acc: AccountProfile) => void;
  onToggleNotifications: (acc: AccountProfile) => void;
  onReload: (acc: AccountProfile) => void;
  onOpenInBrowser: (acc: AccountProfile) => void;
  onRequestDelete: (acc: AccountProfile) => void;
  onDragStart: (id: string) => void;
  onDragOver: (id: string) => void;
  onDrop: (fromId: string, toId: string) => void;
  onDragEnd: () => void;
  draggedProfileId: string | null;
}

const AccountCard = React.memo(function AccountCard({
  acc,
  plat,
  index,
  isSelected,
  isFreshMessage,
  isDragging,
  isDragOver,
  alertState,
  onSelect,
  onEdit,
  onTogglePin,
  onToggleNotifications,
  onReload,
  onOpenInBrowser,
  onRequestDelete,
  onDragStart,
  onDragOver,
  onDrop,
  onDragEnd,
  draggedProfileId,
}: AccountCardProps) {
  const notifyOn = acc.notificationsEnabled !== false;
  const unreadCnt = notifyOn ? alertState?.unreadCount || 0 : 0;
  const snippet = alertState?.lastBody || alertState?.lastTitle;
  const shortcutHint = index < 9 ? `\nCtrl+${index + 1}: mở nhanh` : "";
  const badge = plat.badge.slice(0, 2);
  const fallback = `${badge}${profileInitials(acc.name).charAt(0)}`;

  return (
    <div
      className={`bch-acc-card ${isSelected ? "active" : ""} ${
        notifyOn && isFreshMessage ? "new-message" : ""
      } ${isDragging ? "dragging" : ""} ${isDragOver ? "drag-over" : ""}`}
      draggable
      onDragStart={(e) => {
        onDragStart(acc.id);
        e.dataTransfer.effectAllowed = "move";
      }}
      onDragOver={(e) => {
        e.preventDefault();
        if (draggedProfileId && draggedProfileId !== acc.id) {
          onDragOver(acc.id);
        }
      }}
      onDrop={(e) => {
        e.preventDefault();
        if (draggedProfileId && draggedProfileId !== acc.id) {
          onDrop(draggedProfileId, acc.id);
        }
        onDragEnd();
      }}
      onDragEnd={onDragEnd}
    >
      <div
        className="bch-acc-header"
        onClick={() => onSelect(acc)}
        onContextMenu={(e) => {
          e.preventDefault();
          onEdit(acc);
        }}
        title={`${acc.name} • ${plat.name}\nChuột trái: mở khung chat\nChuột phải: chỉnh sửa${shortcutHint}`}
      >
        <div
          className="bch-acc-avatar"
          style={{ backgroundColor: acc.avatarDataUrl ? "transparent" : plat.color }}
        >
          {acc.avatarDataUrl ? (
            <img src={acc.avatarDataUrl} alt={acc.name} className="bch-acc-avatar-img" />
          ) : (
            fallback
          )}
          <span
            className="bch-acc-dot"
            style={{ backgroundColor: isSelected ? "#10b981" : "#475569" }}
          />
        </div>
        <div className="bch-acc-meta">
          <div className="bch-acc-name">
            <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>
              {acc.pinned ? "📌 " : ""}
              {acc.name}
            </span>
            {!notifyOn ? (
              <span className="bch-badge-muted">🔕</span>
            ) : unreadCnt > 0 ? (
              <span className="bch-badge-unread">{unreadCnt > 99 ? "99+" : unreadCnt}</span>
            ) : null}
          </div>
          <div className="bch-acc-sub">
            {plat.name}
            {unreadCnt > 0 ? ` • ${unreadCnt} tin chưa đọc` : isSelected ? " • Đang mở" : ""}
          </div>
        </div>
      </div>

      {snippet && (
        <div className="bch-acc-alert-snippet" onClick={() => onSelect(acc)} title={snippet}>
          {alertState?.lastTitle ? `${alertState.lastTitle} — ` : ""}
          {snippet}
        </div>
      )}

      <div className="bch-acc-actions compact">
        <button
          type="button"
          className={`bch-action-btn icon-only ${acc.pinned ? "pinned" : ""}`}
          onClick={() => onTogglePin(acc)}
          title="Ghim profile lên thanh điều hướng"
          data-tooltip={acc.pinned ? "Bỏ ghim" : "Ghim"}
        >
          {acc.pinned ? "📍" : "📌"}
        </button>
        <button
          type="button"
          className={`bch-action-btn icon-only ${notifyOn ? "notify-on" : "notify-off"}`}
          onClick={() => onToggleNotifications(acc)}
          title="Bật/tắt thông báo tin nhắn"
          data-tooltip={notifyOn ? "Tắt thông báo" : "Bật thông báo"}
        >
          {notifyOn ? "🔔" : "🔕"}
        </button>
        <button
          type="button"
          className="bch-action-btn icon-only"
          onClick={() => onReload(acc)}
          title="Tải lại trang trong khung chat"
          data-tooltip="Tải lại"
        >
          ↻
        </button>
        <button
          type="button"
          className="bch-action-btn icon-only"
          onClick={() => onEdit(acc)}
          title="Đổi tên, ảnh đại diện, URL riêng"
          data-tooltip="Sửa"
        >
          ✎
        </button>
        <button
          type="button"
          className="bch-action-btn icon-only"
          onClick={() => onOpenInBrowser(acc)}
          title="Mở website bằng trình duyệt hệ thống"
          data-tooltip="Mở web"
        >
          🌐
        </button>
        <button
          type="button"
          className="bch-action-btn icon-only danger"
          onClick={() => onRequestDelete(acc)}
          title="Xóa tài khoản và dữ liệu đăng nhập"
          data-tooltip="Xóa"
        >
          🗑
        </button>
      </div>
    </div>
  );
});

export default AccountCard;
