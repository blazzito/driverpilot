import type { CommandError } from "./api";
import { tr } from "./prefs.svelte";

/** Mensaje para los errores de respaldos, restauración y exclusiones. */
export function errorText(error: CommandError): string {
  switch (error.code) {
    case "needsAdmin":
      return tr("Hace falta abrir la app como administrador.", "The app needs to be opened as administrator.");
    case "busy":
      return tr("Ya hay otra operación en curso. Espera a que termine.", "Another operation is in progress. Wait for it to finish.");
    case "protectionOff":
      return tr("Protección del sistema está desactivada, así que Windows no puede crear puntos de restauración.", "System Protection is off, so Windows can't create restore points.");
    case "restorePoint":
      return tr("Windows no pudo crear o comprobar el punto de restauración.", "Windows couldn't create or verify the restore point.");
    case "nothingToBackUp":
      return tr("No hay drivers de fabricante que respaldar: los que usas vienen con Windows.", "There are no manufacturer drivers to back up: the ones in use come with Windows.");
    case "backup":
      return tr("Windows no pudo exportar los drivers.", "Windows couldn't export the drivers.");
    case "unknownBackup":
      return tr("Ese respaldo ya no existe.", "That backup no longer exists.");
    case "unsafeFolder":
      return tr("La carpeta de respaldos no la creó esta app, o alguien cambió sus permisos. No la usaremos: muévela o bórrala y vuelve a intentarlo.", "The backup folder wasn't created by this app, or someone changed its permissions. We won't use it: move or delete it and try again.");
    default:
      return error.detail;
  }
}
