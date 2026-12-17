// Saving and opening generated files on the desktop or in a browser.

import { call, isTauri, shell } from "./api";
import type { FileResult } from "./types";

function filterFor(name: string) {
  const ext = name.split(".").pop() ?? "";
  const labels: Record<string, string> = { pdf: "PDF document", csv: "CSV spreadsheet", "sangbook-backup": "Sangbook backup" };
  return [{ name: labels[ext] ?? ext.toUpperCase(), extensions: [ext] }];
}

function download(res: FileResult) {
  const bin = atob(res.data_base64 ?? "");
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const url = URL.createObjectURL(new Blob([bytes], { type: res.mime }));
  const a = document.createElement("a");
  a.href = url;
  a.download = res.file_name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

/**
 * Runs an export command. On the desktop the user picks where to save and the
 * core writes the file; in a browser the file is downloaded.
 * Returns the saved path (desktop) or file name (browser), or null if cancelled.
 */
export async function exportFile(cmd: string, args: Record<string, unknown>, suggestedName: string, open = false): Promise<string | null> {
  if (isTauri()) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({ defaultPath: suggestedName, filters: filterFor(suggestedName) });
    if (!path) return null;
    const res = await call<FileResult>(cmd, { ...args, path });
    if (open && res.path) await shell("open_path", { path: res.path });
    return res.path ?? path;
  }
  const res = await call<FileResult>(cmd, args);
  download(res);
  return res.file_name;
}

/** Lets the user pick a file and returns its name and base64 contents. */
export async function pickFile(accept: string): Promise<{ name: string; mime: string; data_base64: string; text: string } | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = async () => {
      const f = input.files?.[0];
      if (!f) return resolve(null);
      const buf = new Uint8Array(await f.arrayBuffer());
      let bin = "";
      for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
      resolve({ name: f.name, mime: f.type || "application/octet-stream", data_base64: btoa(bin), text: new TextDecoder().decode(buf) });
    };
    input.click();
  });
}

export async function printReceipt(): Promise<void> {
  document.body.classList.add("printing-receipt");
  try {
    await shell("print_page");
  } finally {
    setTimeout(() => document.body.classList.remove("printing-receipt"), 500);
  }
}
