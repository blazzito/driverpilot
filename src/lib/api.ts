// Comandos de Rust (src-tauri/src/commands.rs) y sus tipos
// (crates/core/src/model.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Category =
  | "chipset"
  | "graphics"
  | "network"
  | "audio"
  | "storage"
  | "usb"
  | "bluetooth"
  | "input"
  | "other";

export interface InstalledDriver {
  provider: string | null;
  version: string | null;
  /** `AAAA-MM-DD` */
  date: string | null;
  infName: string | null;
  matchingId: string | null;
  rank: number | null;
}

export interface Device {
  instanceId: string;
  name: string;
  class: string | null;
  manufacturer: string | null;
  enumerator: string | null;
  category: Category;
  physical: boolean;
  hardwareIds: string[];
  compatibleIds: string[];
  driver: InstalledDriver | null;
  problem: number | null;
}

export type ThemeChoice = "system" | "light" | "dark";

export const api = {
  listDevices: () => invoke<Device[]>("list_devices"),
  setTheme: (theme: ThemeChoice) => invoke<void>("set_theme", { theme }),
  windowReady: () => invoke<void>("window_ready"),
  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<void>("window_toggle_maximize"),
  windowIsMaximized: () => invoke<boolean>("window_is_maximized"),
  windowStartDrag: () => invoke<void>("window_start_drag"),
  windowClose: () => invoke<void>("window_close"),
  onMaximized: (handler: (maximized: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>("window-maximized", (e) => handler(e.payload)),
};

/** Mensaje técnico de un error de Rust (`CommandError`) o de otro tipo. */
export function errorDetail(error: unknown): string {
  if (typeof error === "object" && error !== null && "detail" in error) {
    return String(error.detail);
  }
  return String(error);
}
