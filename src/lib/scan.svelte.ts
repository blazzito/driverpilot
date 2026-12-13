// Resultado del último escaneo; vive fuera de las vistas para no perderse al
// cambiar de pestaña.
import { api, toCommandError, type CommandError, type Device, type WuSearchResult, type WuStatus } from "./api";

class Scan {
  devices = $state.raw<Device[] | null>(null);
  error = $state.raw<CommandError | null>(null);

  wuStatus = $state.raw<WuStatus | null>(null);
  wuResult = $state.raw<WuSearchResult | null>(null);
  wuError = $state.raw<CommandError | null>(null);

  listing = $state(false);
  searching = $state(false);
  readonly running = $derived(this.listing || this.searching);

  async refreshStatus(): Promise<void> {
    try {
      this.wuStatus = await api.getWuStatus();
    } catch (e) {
      this.wuStatus = null;
      this.wuError = toCommandError(e);
    }
  }

  /** Primero los dispositivos, que son inmediatos; la búsqueda tarda. */
  async run(): Promise<void> {
    if (this.running) return;
    this.listing = true;
    this.error = null;
    this.wuError = null;
    this.wuResult = null;
    try {
      const [devices] = await Promise.all([api.listDevices(), this.refreshStatus()]);
      this.devices = devices;
    } catch (e) {
      this.error = toCommandError(e);
      return;
    } finally {
      this.listing = false;
    }
    await this.searchWindowsUpdate();
  }

  private async searchWindowsUpdate(): Promise<void> {
    if (this.wuStatus === null || this.wuStatus.state === "disabled") return;
    this.searching = true;
    try {
      this.wuResult = await api.searchWindowsUpdate();
    } catch (e) {
      this.wuError = toCommandError(e);
    } finally {
      this.searching = false;
    }
  }
}

export const scan = new Scan();
