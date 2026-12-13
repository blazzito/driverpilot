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

export type Source = "windowsUpdate" | "catalog";

export interface DriverOffer {
  source: Source;
  updateId: string;
  revision: number;
  title: string;
  model: string | null;
  provider: string | null;
  class: string | null;
  version: string | null;
  /** `AAAA-MM-DD` */
  date: string | null;
  size: number | null;
  optional: boolean;
  hardwareIds: string[];
  deviceIds: string[];
}

export interface WuSearchResult {
  offers: DriverOffer[];
  partial: boolean;
}

export interface CatalogResult {
  offers: DriverOffer[];
  searched: number;
  failed: number;
  truncated: number;
}

export interface CatalogProgress {
  done: number;
  total: number;
  offer: DriverOffer | null;
  /** Segundos que faltan de una pausa pedida por Microsoft. */
  pauseLeft: number | null;
}

export interface Proposal {
  verdict: "recommended" | "olderMoreSpecific";
  offer: DriverOffer;
  sources: Source[];
  matchedId: string;
  exact: boolean;
  deviceIds: string[];
}

export interface WuStatus {
  state: "active" | "paused" | "disabled";
  startType: "automatic" | "manual" | "disabled" | "other";
  running: boolean;
  blockedByPolicy: boolean;
  driversExcluded: boolean;
  wsusServer: string | null;
  /** UTC, `AAAA-MM-DDTHH:MM:SSZ` */
  pausedUntil: string | null;
}

/** Error de un comando de Rust. */
export interface CommandError {
  code: string;
  detail: string;
}

export type ThemeChoice = "system" | "light" | "dark";

export const api = {
  listDevices: () => invoke<Device[]>("list_devices"),
  getWuStatus: () => invoke<WuStatus>("get_wu_status"),
  searchWindowsUpdate: () => invoke<WuSearchResult>("search_windows_update"),
  searchCatalog: () => invoke<CatalogResult>("search_catalog"),
  compareDrivers: (offers: DriverOffer[]) => invoke<Proposal[]>("compare_drivers", { offers }),
  onCatalogProgress: (handler: (progress: CatalogProgress) => void): Promise<UnlistenFn> =>
    listen<CatalogProgress>("catalog-progress", (e) => handler(e.payload)),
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

/** Cualquier fallo de `invoke`, con la forma de `CommandError`. */
export function toCommandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "code" in error && "detail" in error) {
    return { code: String(error.code), detail: String(error.detail) };
  }
  return { code: "internal", detail: String(error) };
}
