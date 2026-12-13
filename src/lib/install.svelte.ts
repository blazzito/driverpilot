// Selección e instalación. Fuera de las vistas: sigue aunque se cambie de
// pestaña.
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { APP_NAME } from "./app";
import { api, toCommandError, type CommandError, type InstallProgress, type InstallReport, type Proposal } from "./api";
import { tr } from "./prefs.svelte";
import { safety } from "./safety.svelte";
import { scan } from "./scan.svelte";

/** Lo que se está instalando o se acaba de instalar. */
export interface Job {
  updateId: string;
  name: string;
  version: string | null;
  provider: string | null;
}

class Install {
  /** `updateId` de las propuestas marcadas. Nada viene marcado de entrada. */
  readonly selected = new SvelteSet<string>();

  /** Solo lo que sigue en la lista y se puede ofrecer. */
  readonly offered = $derived(scan.proposals.filter((p) => p.verdict === "recommended" && p.excluded === null));
  readonly chosen = $derived(this.offered.filter((p) => this.selected.has(p.offer.updateId)));

  running = $state(false);
  cancelling = $state(false);
  /** Las que se pidió saltar. */
  readonly skipped = new SvelteSet<string>();
  /** Segundos que lleva el paso actual. */
  waited = $state(0);
  jobs = $state.raw<Job[]>([]);
  /** Lo último que se supo de cada una. */
  readonly steps = new SvelteMap<string, InstallProgress>();
  /** `updateId` del último aviso; `null` si era de todas. */
  current = $state<string | null>(null);
  /** Paso común a todas: punto de restauración o respaldo. */
  common = $state.raw<InstallProgress | null>(null);
  /** Mientras solo se descarga o se comprueba; después ya no se puede. */
  readonly cancellable = $derived(this.running && this.common === null && ![...this.steps.values()].some((s) => s.stage === "installing"));
  report = $state.raw<InstallReport | null>(null);
  error = $state.raw<CommandError | null>(null);

  toggle(updateId: string, on: boolean): void {
    if (on) this.selected.add(updateId);
    else this.selected.delete(updateId);
  }

  toggleAll(on: boolean): void {
    for (const p of this.offered) this.toggle(p.offer.updateId, on);
  }

  async run(restorePoint: boolean): Promise<void> {
    if (this.running || scan.running || safety.busy || this.chosen.length === 0) return;
    const chosen = this.chosen;
    this.running = true;
    this.cancelling = false;
    this.jobs = jobsOf(chosen);
    this.steps.clear();
    this.skipped.clear();
    this.waited = 0;
    let since = Date.now();
    const clock = setInterval(() => (this.waited = Math.round((Date.now() - since) / 1000)), 1000);
    this.common = this.report = this.error = null;
    let stop = (): void => {};
    try {
      stop = await api.onInstallProgress((progress) => {
        const last = progress.updateId === null ? this.common : this.steps.get(progress.updateId);
        if (last?.stage !== progress.stage || this.current !== progress.updateId) {
          since = Date.now();
          this.waited = 0;
        }
        this.current = progress.updateId;
        if (progress.updateId === null) {
          this.common = progress;
        } else {
          this.common = null;
          this.steps.set(progress.updateId, progress);
        }
      });
      this.report = await api.installDrivers(itemsOf(chosen), {
        restorePoint,
        restorePointName: tr(`${APP_NAME}: antes de actualizar drivers`, `${APP_NAME}: before updating drivers`),
        enableWindowsUpdate: scan.allowService,
      });
      // Lo que falló sigue marcado, para poder reintentarlo.
      for (const item of this.report.items) if (item.error === null) this.selected.delete(item.updateId);
    } catch (e) {
      this.error = toCommandError(e);
    } finally {
      stop();
      clearInterval(clock);
      this.common = null;
      this.running = false;
    }
    await Promise.all([scan.refreshDevices(), safety.refresh()]);
  }

  async cancel(): Promise<void> {
    this.cancelling = true;
    await api.cancelInstall().catch(() => (this.cancelling = false));
  }

  /** Deja una sin instalar y sigue con las demás. */
  async skip(updateId: string): Promise<void> {
    this.skipped.add(updateId);
    await api.skipInstall(updateId).catch(() => this.skipped.delete(updateId));
  }

  dismiss(): void {
    this.report = this.error = null;
    this.jobs = [];
  }
}

/** Una misma actualización puede salir varias veces, para dispositivos con
 *  versiones distintas: se instala una sola vez. */
function itemsOf(chosen: Proposal[]): { offer: Proposal["offer"]; deviceIds: string[] }[] {
  const items = new Map<string, { offer: Proposal["offer"]; deviceIds: string[] }>();
  for (const p of chosen) {
    const item = items.get(p.offer.updateId);
    if (item) item.deviceIds.push(...p.deviceIds);
    else items.set(p.offer.updateId, { offer: p.offer, deviceIds: [...p.deviceIds] });
  }
  return [...items.values()];
}

export function jobsOf(chosen: Proposal[]): Job[] {
  return itemsOf(chosen).map(({ offer, deviceIds }) => ({
    updateId: offer.updateId,
    name: scan.devices?.find((d) => deviceIds.includes(d.instanceId))?.name ?? offer.title,
    version: offer.version,
    provider: offer.provider,
  }));
}

export const install = new Install();
