// Versiones nuevas de la app. Se buscan al abrirla, si no se apaga en Ajustes,
// y al pedirlo. Nada se descarga sin permiso.
import changelogEn from "../../CHANGELOG.en.md?raw";
import changelogEs from "../../CHANGELOG.md?raw";
import { version as current } from "../../package.json";
import { api, toCommandError, type AppUpdate, type CommandError } from "./api";
import { prefs } from "./prefs.svelte";

/** Esperas antes de cada intento al abrir: la red puede no estar lista. */
const START_DELAYS = [2_000, 60_000];

type Step = "checking" | "upToDate" | "available" | "downloading" | "error" | "notes";

class AppUpdates {
  readonly current = current;
  /** Versión nueva encontrada. */
  found = $state.raw<AppUpdate | null>(null);
  /** El usuario cerró el aviso: no vuelve a salir hasta abrir la app de nuevo. */
  dismissed = $state(false);
  /** Lo que muestra la ventana emergente; `null` si está cerrada. */
  step = $state<Step | null>(null);
  /** Porcentaje descargado; `null` si no se conoce. */
  progress = $state<number | null>(null);
  error = $state.raw<CommandError | null>(null);

  readonly busy = $derived(this.step === "checking" || this.step === "downloading");

  /** Solo se nota si hay una versión nueva. */
  async checkOnStart(): Promise<void> {
    for (const delay of START_DELAYS) {
      await new Promise((resolve) => setTimeout(resolve, delay));
      // Pudo apagarse, o buscarse a mano, mientras esperaba.
      if (!prefs.checkUpdates || this.step !== null || this.found) return;
      try {
        const found = await api.checkAppUpdate();
        if (this.step === null) this.found = found;
        return;
      } catch {
        // Queda en el registro; se reintenta una vez.
      }
    }
  }

  async check(): Promise<void> {
    if (this.busy) return;
    this.step = "checking";
    this.error = null;
    try {
      this.found = await api.checkAppUpdate();
      this.step = this.found ? "available" : "upToDate";
    } catch (e) {
      this.error = toCommandError(e);
      this.step = "error";
    }
  }

  /** Si sale bien, la app se cierra y el instalador la vuelve a abrir. */
  async install(): Promise<void> {
    if (this.busy) return;
    this.step = "downloading";
    this.progress = 0;
    this.error = null;
    let stop = (): void => {};
    try {
      stop = await api.onAppUpdateProgress((progress) => (this.progress = progress));
      await api.installAppUpdate();
    } catch (e) {
      this.error = toCommandError(e);
      this.step = "error";
    } finally {
      stop();
    }
  }

  close(): void {
    if (!this.busy) this.step = null;
  }

  /** Novedades de esta versión, la primera vez que se abre. */
  showNotesOnce(): void {
    const last = localStorage.getItem("lastVersion");
    localStorage.setItem("lastVersion", current);
    // En una instalación nueva no hay nada que contar. La 0.1.0 no guardaba su
    // versión, pero sí el tema.
    if (last !== current && (last !== null || prefs.returning)) this.step = "notes";
  }

  /** La sección de esta versión. */
  readonly notes = $derived(section(prefs.language === "en" ? changelogEn : changelogEs, current));
  /** Las de la versión nueva llegan en los dos idiomas. */
  readonly foundNotes = $derived.by(() => {
    const [es, en] = (this.found?.notes ?? "").split(/\r?\n---\r?\n/);
    return ((prefs.language === "en" ? en : null) ?? es ?? "").trim();
  });
}

function section(changelog: string, version: string): string {
  const parts = changelog.split(/^## /m);
  const own = parts.find((p) => p.split(/\r?\n/, 1)[0]?.trim() === version);
  return own?.replace(/^.*\r?\n/, "").trim() ?? "";
}

export const appUpdates = new AppUpdates();
