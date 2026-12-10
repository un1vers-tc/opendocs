import { invoke, isTauri } from "@tauri-apps/api/core";

export interface AppInfo {
  name: string;
  version: string;
  license: string;
}

/** Build information from the Rust side; a fixed value in the browser (dev, tests). */
export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauri()) return { name: "opendocx", version: "dev", license: "GPL-3.0-or-later" };
  return invoke<AppInfo>("app_info");
}
