// Resultado del último escaneo; vive fuera de la vista para no perderse al
// cambiar de pestaña.
import { api, errorDetail, type Device } from "./api";

class Scan {
  devices = $state.raw<Device[] | null>(null);
  running = $state(false);
  error = $state<string | null>(null);

  async run(): Promise<void> {
    if (this.running) return;
    this.running = true;
    this.error = null;
    try {
      this.devices = await api.listDevices();
    } catch (e) {
      this.error = errorDetail(e);
    } finally {
      this.running = false;
    }
  }
}

export const scan = new Scan();
