// Lo que no se debe proponer. Rust lo guarda y lo aplica al comparar.
import { api, toCommandError, type CommandError, type Device, type ExclusionReason, type Exclusions } from "./api";
import { tr } from "./prefs.svelte";
import { scan } from "./scan.svelte";

class ExclusionList {
  current = $state.raw<Exclusions | null>(null);
  error = $state.raw<CommandError | null>(null);
  saving = $state(false);

  async load(): Promise<void> {
    try {
      this.current = await api.getExclusions();
    } catch (e) {
      this.error = toCommandError(e);
    }
  }

  /** Guarda los cambios y vuelve a comparar lo que ya se encontró. */
  async change(edit: (current: Exclusions) => Partial<Exclusions>): Promise<void> {
    if (this.saving) return;
    this.saving = true;
    this.error = null;
    try {
      const before = this.current ?? (await api.getExclusions());
      const after = { ...before, ...edit(before) };
      await api.setExclusions(after);
      this.current = after;
      await scan.compare();
    } catch (e) {
      this.error = toCommandError(e);
    } finally {
      this.saving = false;
    }
  }

  addDevice(device: Device): Promise<void> {
    // Sin Hardware ID no hay nada estable con qué reconocerlo.
    const id = device.hardwareIds[0] ?? device.compatibleIds[0];
    if (id === undefined) return Promise.resolve();
    return this.change(({ devices }) => ({
      devices: [...devices.filter((d) => d.id !== id), { id, name: device.name }],
    }));
  }
}

export const exclusions = new ExclusionList();

export function reasonText(reason: ExclusionReason): string {
  switch (reason) {
    case "nvidiaDisplay":
      return tr("Gráficos NVIDIA", "NVIDIA graphics");
    case "nvidiaAudio":
      return tr("Audio HDMI de NVIDIA", "NVIDIA HDMI audio");
    case "firmware":
      return tr("Firmware y BIOS", "Firmware and BIOS");
    case "provider":
      return tr("Proveedor excluido", "Excluded provider");
    case "device":
      return tr("Dispositivo excluido", "Excluded device");
  }
}
