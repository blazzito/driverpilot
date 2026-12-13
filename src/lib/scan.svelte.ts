// Resultado del último escaneo; vive fuera de las vistas para no perderse al
// cambiar de pestaña.
import {
  api,
  toCommandError,
  type CatalogProgress,
  type CatalogResult,
  type CommandError,
  type Device,
  type DriverOffer,
  type Proposal,
  type WuSearchResult,
  type WuStatus,
} from "./api";

class Scan {
  devices = $state.raw<Device[] | null>(null);
  error = $state.raw<CommandError | null>(null);

  wuStatus = $state.raw<WuStatus | null>(null);
  wuResult = $state.raw<WuSearchResult | null>(null);
  wuError = $state.raw<CommandError | null>(null);

  catalogProgress = $state.raw<CatalogProgress | null>(null);
  catalogResult = $state.raw<CatalogResult | null>(null);
  catalogError = $state.raw<CommandError | null>(null);

  proposals = $state.raw<Proposal[]>([]);

  /** El usuario aceptó activar Windows Update mientras haga falta. No se
   *  recuerda: se pregunta en cada sesión. */
  allowService = $state(false);

  listing = $state(false);
  searchingWu = $state(false);
  searchingCatalog = $state(false);
  readonly searching = $derived(this.searchingWu || this.searchingCatalog);
  readonly running = $derived(this.listing || this.searching);

  #offers: DriverOffer[] = [];
  #comparison = 0;

  async refreshStatus(): Promise<void> {
    try {
      this.wuStatus = await api.getWuStatus();
    } catch (e) {
      this.wuStatus = null;
      this.wuError = toCommandError(e);
    }
  }

  /** Primero los dispositivos, que son inmediatos; las búsquedas tardan. */
  async run(): Promise<void> {
    if (this.running) return;
    this.listing = true;
    this.error = this.wuError = this.catalogError = null;
    this.wuResult = this.catalogResult = this.catalogProgress = null;
    this.proposals = this.#offers = [];
    this.#comparison++;
    try {
      const [devices] = await Promise.all([api.listDevices(), this.refreshStatus()]);
      this.devices = devices;
    } catch (e) {
      this.error = toCommandError(e);
      return;
    } finally {
      this.listing = false;
    }
    await Promise.all([this.#searchWindowsUpdate(), this.#searchCatalog()]);
  }

  /** Tras aceptar que se active: busca ahora si ya hay un escaneo. */
  async enableWindowsUpdate(): Promise<void> {
    this.allowService = true;
    if (this.devices === null || this.searchingWu || this.listing) return;
    this.wuError = null;
    await this.#searchWindowsUpdate();
    await this.refreshStatus();
  }

  /** Tras instalar: los drivers cambiaron, pero lo encontrado sigue valiendo. */
  async refreshDevices(): Promise<void> {
    try {
      this.devices = await api.listDevices();
      await this.compare();
    } catch (e) {
      this.error = toCommandError(e);
    }
  }

  async #searchWindowsUpdate(): Promise<void> {
    if (this.wuStatus === null) return;
    if (this.wuStatus.state === "disabled" && (!this.allowService || this.wuStatus.blockedByPolicy)) return;
    this.searchingWu = true;
    try {
      this.wuResult = await api.searchWindowsUpdate(this.allowService);
      await this.#add(this.wuResult.offers);
    } catch (e) {
      this.wuError = toCommandError(e);
    } finally {
      this.searchingWu = false;
    }
  }

  async #searchCatalog(): Promise<void> {
    this.searchingCatalog = true;
    let stop = (): void => {};
    try {
      stop = await api.onCatalogProgress((progress) => {
        this.catalogProgress = progress;
        if (progress.offer) void this.#add([progress.offer]).catch(() => {});
      });
      this.catalogResult = await api.searchCatalog();
      await this.#add(this.catalogResult.offers);
    } catch (e) {
      this.catalogError = toCommandError(e);
    } finally {
      stop();
      this.searchingCatalog = false;
    }
  }

  /** Suma lo encontrado y compara todo. */
  async #add(offers: DriverOffer[]): Promise<void> {
    const key = (o: DriverOffer): string => `${o.source}:${o.updateId}`;
    this.#offers = [...new Map([...this.#offers, ...offers].map((o) => [key(o), o])).values()];
    await this.compare();
  }

  /** Solo cuenta la última llamada. Al cambiar las exclusiones basta con esto:
   *  no hace falta volver a buscar. */
  async compare(): Promise<void> {
    const comparison = ++this.#comparison;
    const proposals = await api.compareDrivers(this.#offers);
    if (comparison === this.#comparison) this.proposals = proposals;
  }
}

export const scan = new Scan();
