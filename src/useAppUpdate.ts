import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

interface DownloadProgress {
  version: string;
  downloaded: number;
  total: number | null;
}

export function useAppUpdate(ready: boolean) {
  const checking = useRef(false);
  const downloading = useRef(false);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [installing, setInstalling] = useState(false);

  const check = useCallback(async (manual = false) => {
    if (!ready || checking.current) return;
    checking.current = true;
    downloading.current = false;
    setBusy(true);
    if (manual) {
      setStatus("Đang kiểm tra bản cập nhật…");
    }
    try {
      const result = await invoke<"busy" | "current" | "installing">("install_available_update");
      if (result === "installing") {
        setInstalling(true);
        setStatus("Đã xác thực bản cập nhật. Ứng dụng đang khởi động lại…");
      } else if (result === "current" && manual) {
        setStatus("Bạn đang dùng phiên bản mới nhất.");
      }
    } catch (error) {
      if (manual || downloading.current) setStatus(`Cập nhật chưa hoàn tất. ${String(error)}`);
      else console.info("Cập nhật Henry Chat Pro:", error);
    } finally {
      setBusy(false);
      checking.current = false;
    }
  }, [ready]);

  useEffect(() => {
    if (!ready) return;
    let active = true;
    let unlisten: (() => void) | undefined;
    void listen<DownloadProgress>("bch-update-progress", ({ payload }) => {
      downloading.current = true;
      const percent = payload.total ? Math.min(100, Math.floor(payload.downloaded * 100 / payload.total)) : null;
      setBusy(true);
      setStatus(`Đang tải bản ${payload.version}${percent === null ? "…" : ` · ${percent}%`}`);
    }).then((dispose) => {
      if (active) unlisten = dispose;
      else dispose();
    }).catch(console.warn);
    const timer = setTimeout(() => void check(), 3500);
    const routine = setInterval(() => void check(), 6 * 60 * 60 * 1000);
    return () => {
      active = false;
      unlisten?.();
      clearTimeout(timer);
      clearInterval(routine);
    };
  }, [check, ready]);

  return { busy: busy || installing, status, check };
}
