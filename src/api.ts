// The single gateway to sangbook-core. In the desktop app it goes through
// Tauri IPC; in a plain browser (development, e2e tests) it posts to the
// `sangbook bridge` HTTP server through Vite's /api proxy.

import { invoke } from "@tauri-apps/api/core";

export class ApiError extends Error {
  code: string;
  constructor(code: string, message: string) {
    super(message);
    this.code = code;
    this.name = "ApiError";
  }
}

export const isTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Listener = (e: ApiError) => void;
const lockListeners = new Set<Listener>();

/** Notified when the core reports the ledger locked (auto-lock). */
export function onLocked(fn: Listener): () => void {
  lockListeners.add(fn);
  return () => lockListeners.delete(fn);
}

function toApiError(e: unknown): ApiError {
  if (e instanceof ApiError) return e;
  if (e && typeof e === "object" && "code" in e && "message" in e) {
    return new ApiError(String((e as { code: unknown }).code), String((e as { message: unknown }).message));
  }
  return new ApiError("INTERNAL", e instanceof Error ? e.message : String(e));
}

export async function call<T = unknown>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  try {
    if (isTauri()) {
      return await invoke<T>("call", { cmd, args });
    }
    const res = await fetch(`/api/${cmd}`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(args),
    });
    if (!res.ok) throw new ApiError("BRIDGE", `The development bridge answered ${res.status}. Is \`sangbook bridge\` running?`);
    const body = (await res.json()) as { ok?: T; error?: { code: string; message: string } };
    if (body.error) throw new ApiError(body.error.code, body.error.message);
    return body.ok as T;
  } catch (e) {
    const err = toApiError(e);
    if (err.code === "LOCKED") lockListeners.forEach((fn) => fn(err));
    throw err;
  }
}

/** Desktop-only helpers; no-ops in a browser. */
export async function shell(cmd: "open_path" | "reveal_path" | "print_page", args: Record<string, unknown> = {}): Promise<void> {
  if (!isTauri()) {
    if (cmd === "print_page") window.print();
    return;
  }
  await invoke(cmd, args);
}
