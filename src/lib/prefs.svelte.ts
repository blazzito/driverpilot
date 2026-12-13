// Tema e idioma, guardados en el propio WebView. Como en Mixer, cada texto se
// escribe en los dos idiomas donde se usa: tr("Escanear", "Scan").
import { api, type ThemeChoice } from "./api";

export type Language = "es" | "en";

function stored<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  const value = localStorage.getItem(key);
  return allowed.find((v) => v === value) ?? fallback;
}

class Prefs {
  theme = $state<ThemeChoice>(stored("theme", ["system", "light", "dark"], "system"));
  language = $state<Language>(stored("language", ["es", "en"], "es"));
  /** Crear un punto de restauración antes de actualizar. */
  restorePoint = $state(stored("restorePoint", ["yes", "no"], "yes") === "yes");
  /** Buscar una versión nueva de la app al abrirla. */
  checkUpdates = $state(stored("checkUpdates", ["yes", "no"], "yes") === "yes");
  /** La app ya se había abierto antes en este PC. */
  readonly returning = localStorage.getItem("theme") !== null;
}

export const prefs = new Prefs();

const systemLight = matchMedia("(prefers-color-scheme: light)");

function paint(): void {
  const light = prefs.theme === "system" ? systemLight.matches : prefs.theme === "light";
  document.documentElement.dataset.theme = light ? "light" : "dark";
}

export function setTheme(theme: ThemeChoice): void {
  prefs.theme = theme;
  localStorage.setItem("theme", theme);
  paint();
  // Al volver a "system", la consulta de arriba avisa con el valor real.
  api.setTheme(theme).then(paint, () => {});
}

export function setLanguage(language: Language): void {
  prefs.language = language;
  localStorage.setItem("language", language);
  document.documentElement.lang = language;
}

export function setRestorePoint(on: boolean): void {
  prefs.restorePoint = on;
  localStorage.setItem("restorePoint", on ? "yes" : "no");
}

export function setCheckUpdates(on: boolean): void {
  prefs.checkUpdates = on;
  localStorage.setItem("checkUpdates", on ? "yes" : "no");
}

export function initPrefs(): void {
  systemLight.addEventListener("change", paint);
  setTheme(prefs.theme);
  setLanguage(prefs.language);
}

/** El texto en el idioma en uso. */
export function tr(es: string, en: string): string {
  return prefs.language === "en" ? en : es;
}

/** Bytes en KB, MB o GB. */
export function formatSize(bytes: number): string {
  const mb = bytes / 1_048_576;
  const [value, unit] = mb >= 1024 ? [mb / 1024, "gigabyte"] : mb >= 1 ? [mb, "megabyte"] : [bytes / 1024, "kilobyte"];
  return new Intl.NumberFormat(prefs.language, { style: "unit", unit, maximumFractionDigits: mb >= 1 ? 1 : 0 }).format(value);
}

/** `AAAA-MM-DD` en formato local, sin que la zona horaria mueva el día. */
export function formatDate(iso: string): string {
  return new Intl.DateTimeFormat(prefs.language, { dateStyle: "medium", timeZone: "UTC" }).format(
    new Date(`${iso}T00:00:00Z`),
  );
}

/** Un instante en UTC, en la hora local. */
export function formatDateTime(iso: string): string {
  return new Intl.DateTimeFormat(prefs.language, { dateStyle: "medium", timeStyle: "short" }).format(new Date(iso));
}
