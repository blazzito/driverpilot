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
  /** Se activó para buscar y no se pudo volver a deshabilitar. */
  serviceLeftOn: boolean;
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
  /** Regla que la excluye, si la hay. */
  excluded: ExclusionReason | null;
}

export type ExclusionReason = "nvidiaDisplay" | "nvidiaAudio" | "firmware" | "provider" | "device";

export interface Exclusions {
  nvidiaDisplay: boolean;
  nvidiaAudio: boolean;
  firmware: boolean;
  providers: string[];
  /** `id`: el Hardware ID más específico. */
  devices: { id: string; name: string }[];
}

export interface InstallProgress {
  stage: "downloading" | "verifying" | "discarded" | "restorePoint" | "backup" | "installing" | "reverting";
  /** `null` si es de todas. */
  updateId: string | null;
  done: number;
  total: number | null;
}

export interface InstallReport {
  items: {
    updateId: string;
    /** `null` si se instaló. */
    error: CommandError | null;
    reboot: boolean;
    /** Aviso nuevo del dispositivo (código CM_PROB_*). */
    problem: number | null;
  }[];
  restorePoint: number | null;
  backupId: string | null;
  reboot: boolean;
  serviceError: CommandError | null;
}

export interface InstallOptions {
  restorePoint: boolean;
  restorePointName: string;
  enableWindowsUpdate: boolean;
}

export interface DriverVersion {
  provider: string | null;
  version: string | null;
  /** `AAAA-MM-DD` */
  date: string | null;
  infName: string | null;
}

export interface HistoryEntry {
  /** UTC, `AAAA-MM-DDTHH:MM:SSZ` */
  date: string;
  source: Source;
  updateId: string;
  title: string;
  /** `started` y `reverting`: la app se cerró de golpe a mitad. */
  state: "started" | "installed" | "failed" | "reverting" | "reverted";
  reboot: boolean;
  signer: string | null;
  backupId: string | null;
  restorePoint: number | null;
  changes: { instanceId: string; name: string; before: DriverVersion | null; after: DriverVersion | null }[];
  /** UTC */
  reverted: string | null;
}

export interface Reverted {
  reboot: boolean;
  /** Aviso nuevo del dispositivo (código CM_PROB_*). */
  problem: number | null;
}

export interface RestorePoint {
  sequence: number;
  description: string;
  /** UTC, `AAAA-MM-DDTHH:MM:SSZ` */
  created: string | null;
}

export interface RestoreStatus {
  elevated: boolean;
  protection: "on" | "off" | "blockedByPolicy";
  /** Del más reciente al más antiguo; `null` si no se pueden leer. */
  points: RestorePoint[] | null;
}

export interface Backup {
  id: string;
  /** UTC, `AAAA-MM-DDTHH:MM:SSZ` */
  created: string;
  size: number;
  drivers: {
    infName: string;
    originalInf: string;
    provider: string | null;
    version: string | null;
    date: string | null;
    devices: string[];
  }[];
  failed: string[];
}

export interface BackupProgress {
  done: number;
  total: number;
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

export interface AppUpdate {
  version: string;
  /** En español y en inglés, separadas por una línea `---`. */
  notes: string | null;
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
  searchWindowsUpdate: (enableService: boolean) => invoke<WuSearchResult>("search_windows_update", { enableService }),
  searchCatalog: () => invoke<CatalogResult>("search_catalog"),
  compareDrivers: (offers: DriverOffer[]) => invoke<Proposal[]>("compare_drivers", { offers }),
  onCatalogProgress: (handler: (progress: CatalogProgress) => void): Promise<UnlistenFn> =>
    listen<CatalogProgress>("catalog-progress", (e) => handler(e.payload)),
  installDrivers: (items: { offer: DriverOffer; deviceIds: string[] }[], options: InstallOptions) =>
    invoke<InstallReport>("install_drivers", { items, options }),
  listHistory: () => invoke<HistoryEntry[]>("list_history"),
  revertUpdate: (key: { date: string; updateId: string }, options: { restorePoint: boolean; restorePointName: string }) =>
    invoke<Reverted>("revert_update", { key, options }),
  restartWindows: () => invoke<void>("restart_windows"),
  cancelInstall: () => invoke<void>("cancel_install"),
  skipInstall: (updateId: string) => invoke<void>("skip_install", { updateId }),
  onInstallProgress: (handler: (progress: InstallProgress) => void): Promise<UnlistenFn> =>
    listen<InstallProgress>("install-progress", (e) => handler(e.payload)),
  checkAppUpdate: () => invoke<AppUpdate | null>("check_app_update"),
  installAppUpdate: () => invoke<void>("install_app_update"),
  onAppUpdateProgress: (handler: (percent: number | null) => void): Promise<UnlistenFn> =>
    listen<number | null>("app-update-progress", (e) => handler(e.payload)),
  getExclusions: () => invoke<Exclusions>("get_exclusions"),
  setExclusions: (exclusions: Exclusions) => invoke<void>("set_exclusions", { exclusions }),
  getRestoreStatus: () => invoke<RestoreStatus>("get_restore_status"),
  createRestorePoint: (description: string) => invoke<RestorePoint>("create_restore_point", { description }),
  openSystemProtection: () => invoke<void>("open_system_protection"),
  estimateBackup: () => invoke<{ drivers: number; size: number }>("estimate_backup"),
  createBackup: () => invoke<Backup>("create_backup"),
  onBackupProgress: (handler: (progress: BackupProgress) => void): Promise<UnlistenFn> =>
    listen<BackupProgress>("backup-progress", (e) => handler(e.payload)),
  listBackups: () => invoke<Backup[]>("list_backups"),
  deleteBackup: (id: string) => invoke<void>("delete_backup", { id }),
  setTheme: (theme: ThemeChoice) => invoke<void>("set_theme", { theme }),
  windowReady: () => invoke<void>("window_ready"),
  windowMinimize: () => invoke<void>("window_minimize"),
  windowToggleMaximize: () => invoke<void>("window_toggle_maximize"),
  windowIsMaximized: () => invoke<boolean>("window_is_maximized"),
  windowStartDrag: () => invoke<void>("window_start_drag"),
  windowClose: () => invoke<void>("window_close"),
  /** Se intentó cerrar durante un cambio del sistema. */
  onCloseBlocked: (handler: () => void): Promise<UnlistenFn> => listen("close-blocked", handler),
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
