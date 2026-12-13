import type { Category } from "./api";
import type { IconName } from "./icons";
import { tr } from "./prefs.svelte";

/** Grupos en el orden en que se muestran, con los acentos de Mixer. */
export const CATEGORIES: readonly { id: Category; icon: IconName; color: string }[] = [
  { id: "chipset", icon: "chip", color: "#6b7cff" },
  { id: "graphics", icon: "monitor", color: "#2dd4a8" },
  { id: "network", icon: "network", color: "#3aa8f5" },
  { id: "audio", icon: "speaker", color: "#f0478f" },
  { id: "storage", icon: "disk", color: "#f5a524" },
  { id: "usb", icon: "usb", color: "#e879f9" },
  { id: "bluetooth", icon: "bluetooth", color: "#38bdf8" },
  { id: "input", icon: "keyboard", color: "#a3e635" },
  { id: "other", icon: "app", color: "#94a3b8" },
];

export function categoryName(id: Category): string {
  switch (id) {
    case "chipset":
      return "Chipset";
    case "graphics":
      return tr("Gráficos", "Graphics");
    case "network":
      return tr("Red", "Network");
    case "audio":
      return "Audio";
    case "storage":
      return tr("Almacenamiento", "Storage");
    case "usb":
      return "USB";
    case "bluetooth":
      return "Bluetooth";
    case "input":
      return tr("Teclado, mouse y mandos", "Keyboard, mouse and controllers");
    case "other":
      return tr("Otros", "Other");
  }
}

/** Códigos CM_PROB_* frecuentes, en lenguaje simple. */
export function problemText(code: number): string {
  switch (code) {
    case 1:
      return tr("Sin configurar", "Not configured");
    case 10:
      return tr("No puede iniciar", "Cannot start");
    case 14:
      return tr("Falta reiniciar el PC", "PC restart needed");
    case 22:
      return tr("Deshabilitado", "Disabled");
    case 28:
      return tr("Sin driver instalado", "No driver installed");
    case 31:
      return tr("No funciona bien", "Not working properly");
    case 43:
      return tr("Se detuvo por un error", "Stopped after an error");
    case 52:
      return tr("Driver sin firma válida", "Driver signature not valid");
    default:
      return tr(`Problema (código ${code})`, `Problem (code ${code})`);
  }
}
