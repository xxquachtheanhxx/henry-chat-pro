import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import logo from "./assets/logo.png";

interface Popup {
  id: number;
  message: {
    profileName: string;
    platform: string;
    title: string;
    body: string;
    theme: string;
  };
}

export default function MessagePopup() {
  const [popup, setPopup] = useState<Popup | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    let sequence = 0;
    const refresh = async () => {
      const request = ++sequence;
      const current = await invoke<Popup | null>("get_message_popup");
      if (active && request === sequence) setPopup(current);
    };
    const report = (error: unknown) => console.warn("Thông báo tin nhắn:", error);
    void listen("bch-message-popup-changed", () => void refresh().catch(report))
      .then((dispose) => {
        if (!active) {
          dispose();
          return;
        }
        unlisten = dispose;
        return refresh();
      })
      .catch(report);
    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!popup) return;
    document.documentElement.dataset.theme = popup.message.theme === "light" ? "light" : "dark";
    void invoke("reveal_message_popup", { id: popup.id }).catch(console.warn);
    const timer = setTimeout(() => {
      void invoke("dismiss_message_popup", { id: popup.id }).catch(console.warn);
    }, 6500);
    return () => {
      clearTimeout(timer);
    };
  }, [popup]);

  if (!popup) return null;
  const { id, message } = popup;
  return (
    <article className="bch-message-popup" aria-label="Tin nhắn mới">
      <button
        className="bch-message-popup-open"
        type="button"
        onClick={() => void invoke("open_popup_profile", { id }).catch(console.warn)}
        title={`Mở ${message.profileName}`}
      >
        <img src={logo} alt="" />
        <span className="bch-message-popup-copy">
          <span className="bch-message-popup-profile">{message.profileName} · {message.platform}</span>
          <strong>{message.title}</strong>
          {message.body && <span className="bch-message-popup-preview">{message.body}</span>}
        </span>
      </button>
      <button
        className="bch-toast-close"
        type="button"
        aria-label="Đóng popup"
        onClick={() => void invoke("dismiss_message_popup", { id }).catch(console.warn)}
      >
        ×
      </button>
    </article>
  );
}
