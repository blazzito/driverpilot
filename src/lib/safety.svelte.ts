// Puntos de restauración y respaldos. Fuera de la vista: una operación sigue
// aunque se cambie de pestaña.
import { APP_NAME } from "./app";
import { api, toCommandError, type Backup, type BackupProgress, type CommandError, type RestorePoint, type RestoreStatus } from "./api";
import { tr } from "./prefs.svelte";

class Safety {
  restore = $state.raw<RestoreStatus | null>(null);
  restoreError = $state.raw<CommandError | null>(null);
  created = $state.raw<RestorePoint | null>(null);

  backups = $state.raw<Backup[] | null>(null);
  backupError = $state.raw<CommandError | null>(null);
  /** Al leer la lista; los de arriba son de una operación. */
  listError = $state.raw<CommandError | null>(null);
  progress = $state.raw<BackupProgress | null>(null);

  /** Solo una a la vez, como en Rust. */
  busy = $state<"restore" | "backup" | "delete" | null>(null);

  #refresh = 0;

  /** Solo cuenta la última llamada. */
  async refresh(): Promise<void> {
    const turn = ++this.#refresh;
    try {
      const restore = await api.getRestoreStatus();
      if (turn === this.#refresh) this.restore = restore;
      const backups = await api.listBackups();
      if (turn === this.#refresh) [this.backups, this.listError] = [backups, null];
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
