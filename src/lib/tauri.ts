import { invoke } from "@tauri-apps/api/core";

export const TAURI_READY = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Gọi lệnh Tauri an toàn: khi mở bằng trình duyệt thường (vite preview) sẽ bỏ qua thay vì crash. */
export async function callTauri<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T | null> {
  if (!TAURI_READY) return null;
  try {
    return await invoke<T>(cmd, args);
  } catch (err) {
    console.warn(`[bubble-chat] lệnh ${cmd} thất bại:`, err);
    return null;
  }
}

/** Như `callTauri` nhưng trả về lý do thất bại để hiện cho người dùng. */
export async function callTauriResult<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<{ ok: boolean; value?: T; error: string }> {
  if (!TAURI_READY) return { ok: false, error: "Chỉ chạy được trong ứng dụng" };
  try {
    return { ok: true, value: await invoke<T>(cmd, args), error: "" };
  } catch (err) {
    console.warn(`[bubble-chat] lệnh ${cmd} thất bại:`, err);
    return {
      ok: false,
      error: typeof err === "string" ? err : String((err as Error)?.message || err),
    };
  }
}
