// Puntos de restauración y respaldos. Fuera de la vista: una operación sigue
// aunque se cambie de pestaña.
import { APP_NAME } from "./app";
import { api, toCommandError, type Backup, type BackupProgress, type CommandError, type HistoryEntry, type InstallProgress, type Reverted, type RestorePoint, type RestoreStatus } from "./api";
import { tr } from "./prefs.svelte";
import { scan } from "./scan.svelte";

class Safety {
  restore = $state.raw<RestoreStatus | null>(null);
  restoreError = $state.raw<CommandError | null>(null);
  created = $state.raw<RestorePoint | null>(null);

  backups = $state.raw<Backup[] | null>(null);
  backupError = $state.raw<CommandError | null>(null);
  /** Al leer la lista; los de arriba son de una operación. */
  listError = $state.raw<CommandError | null>(null);
  progress = $state.raw<BackupProgress | null>(null);

  /** Del más reciente al más antiguo. */
  history = $state.raw<HistoryEntry[] | null>(null);
  stage = $state.raw<InstallProgress | null>(null);
  reverted = $state.raw<Reverted | null>(null);
  revertError = $state.raw<CommandError | null>(null);

  /** Solo una a la vez, como en Rust. */
  busy = $state<"restore" | "backup" | "delete" | "revert" | null>(null);

  #refresh = 0;

  /** Solo cuenta la última llamada. */
  async refresh(): Promise<void> {
    const turn = ++this.#refresh;
    try {
      const restore = await api.getRestoreStatus();
      if (turn === this.#refresh) this.restore = restore;
      const backups = await api.listBackups();
      const history = await api.listHistory();
      if (turn === this.#refresh) [this.backups, this.history, this.listError] = [backups, history, null];
    } catch (e) {
      if (turn === this.#refresh) this.listError = toCommandError(e);
    }
  }

  async createRestorePoint(): Promise<void> {
    if (this.busy) return;
    this.busy = "restore";
    this.restoreError = this.created = null;
    try {
      this.created = await api.createRestorePoint(tr(`${APP_NAME}: creado a mano`, `${APP_NAME}: created manually`));
    } catch (e) {
      this.restoreError = toCommandError(e);
    } finally {
      this.busy = null;
    }
    await this.refresh();
  }

  async openSystemProtection(): Promise<void> {
    this.restoreError = null;
    try {
      await api.openSystemProtection();
    } catch (e) {
      this.restoreError = toCommandError(e);
    }
  }

  async createBackup(): Promise<void> {
    if (this.busy) return;
    this.busy = "backup";
    this.backupError = this.progress = null;
    let stop = (): void => {};
    try {
      stop = await api.onBackupProgress((progress) => (this.progress = progress));
      await api.createBackup();
    } catch (e) {
      this.backupError = toCommandError(e);
    } finally {
      stop();
      this.busy = null;
    }
    await this.refresh();
  }

  /** Vuelve al driver anterior a esa actualización. */
  async revert(entry: HistoryEntry, restorePoint: boolean): Promise<void> {
    if (this.busy) return;
    this.busy = "revert";
    this.stage = this.reverted = this.revertError = null;
    let stop = (): void => {};
    try {
      stop = await api.onInstallProgress((progress) => (this.stage = progress));
      this.reverted = await api.revertUpdate(
        { date: entry.date, updateId: entry.updateId },
        { restorePoint, restorePointName: tr(`${APP_NAME}: antes de revertir un driver`, `${APP_NAME}: before reverting a driver`) },
      );
    } catch (e) {
      this.revertError = toCommandError(e);
    } finally {
      stop();
      this.busy = null;
    }
    await Promise.all([this.refresh(), scan.devices && scan.refreshDevices()]);
  }

  async deleteBackup(id: string): Promise<void> {
    if (this.busy) return;
    this.busy = "delete";
    this.backupError = null;
    try {
      await api.deleteBackup(id);
    } catch (e) {
      this.backupError = toCommandError(e);
    } finally {
      this.busy = null;
    }
    await this.refresh();
  }
}

export const safety = new Safety();
