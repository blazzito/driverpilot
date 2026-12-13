import type { CommandError } from "./api";
import { tr } from "./prefs.svelte";

/** Mensaje para un error de Rust. */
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
    case "offline":
      return tr("Sin conexión con Windows Update. Revisa tu internet y vuelve a escanear.", "Can't reach Windows Update. Check your internet connection and scan again.");
    case "wuDisabled":
      return tr("Windows Update está deshabilitado.", "Windows Update is disabled.");
    case "wuStatus":
      return tr("No se pudo leer el estado de Windows Update, así que no buscamos ahí.", "Could not read the Windows Update status, so we didn't search there.");
    case "wuSearch":
      return tr("Windows Update no pudo completar la búsqueda.", "Windows Update could not complete the search.");
    case "catalogNetwork":
      return tr("Sin conexión con el Catalog de Microsoft. Revisa tu internet y vuelve a escanear.", "Can't reach the Microsoft Catalog. Check your internet connection and scan again.");
    case "catalogBusy":
      return tr("El Catalog de Microsoft limita las búsquedas y pidió esperar. Vuelve a escanear en unos minutos.", "The Microsoft Catalog limits searches and asked us to wait. Scan again in a few minutes.");
    case "catalogFormat":
      return tr("El Catalog de Microsoft respondió algo que no reconocemos. Puede que Microsoft haya cambiado la página.", "The Microsoft Catalog returned something we don't recognize. Microsoft may have changed the page.");
    case "downloadRejected":
      return tr("La descarga no coincide con la que publica Microsoft. No se usó.", "The download doesn't match the one Microsoft publishes. It wasn't used.");
    case "signature":
      return tr("La firma digital del driver no es válida. No se instaló.", "The driver's digital signature isn't valid. It wasn't installed.");
    case "extract":
      return tr("No se pudo abrir el paquete descargado.", "The downloaded package couldn't be opened.");
    case "noMatchingInf":
      return tr("El paquete no tiene un driver que Windows acepte para este dispositivo.", "The package has no driver that Windows accepts for this device.");
    case "notApplicable":
      return tr("Ya no hace falta: el dispositivo no está conectado o su driver es igual o más nuevo.", "No longer needed: the device isn't connected or its driver is the same or newer.");
    case "sharedWithExcluded":
      return tr("Este driver también llegaría a un dispositivo que tienes excluido, así que no se instaló.", "This driver would also reach a device you've excluded, so it wasn't installed.");
    case "affectsOthers":
      return tr("Este driver también cambiaría otro dispositivo que no marcaste o que no lo necesita, así que no se instaló.", "This driver would also change another device you didn't select or that doesn't need it, so it wasn't installed.");
    case "cancelled":
      return tr("Cancelaste antes de empezar a instalar. Tus drivers siguen igual.", "You cancelled before anything was installed. Your drivers are unchanged.");
    case "skipped":
      return tr("La omitiste. Su driver sigue igual.", "You skipped it. Its driver is unchanged.");
    case "timedOut":
      return tr("Tardó demasiado en comprobarse, así que se saltó. Su driver sigue igual. Puedes intentarlo otra vez.", "Checking it took too long, so it was skipped. Its driver is unchanged. You can try again.");
    case "install":
      return tr("Windows no pudo instalar el driver.", "Windows couldn't install the driver.");
    case "uninstall":
      return tr("Windows no pudo quitar el driver nuevo.", "Windows couldn't remove the new driver.");
    case "changedSince":
      return tr("Este dispositivo cambió de driver después de esa actualización, así que no se tocó nada.", "This device's driver changed after that update, so nothing was touched.");
    case "deviceMissing":
      return tr("El dispositivo no está conectado. Conéctalo y vuelve a intentarlo.", "The device isn't connected. Connect it and try again.");
    case "previousMissing":
      return tr("No queda copia del driver anterior, así que no se quitó el nuevo. Puedes usar el punto de restauración.", "There's no copy of the previous driver left, so the new one wasn't removed. You can use the restore point.");
    case "otherDriver":
      return tr("Se quitó el driver nuevo, pero Windows puso otro distinto del anterior. Puedes usar el punto de restauración.", "The new driver was removed, but Windows picked one that isn't the previous one. You can use the restore point.");
    case "restart":
      return tr("Windows no pudo reiniciar. Hazlo desde el menú Inicio.", "Windows couldn't restart. Do it from the Start menu.");
    case "updateCheck":
      return tr("No se pudo consultar si hay una versión nueva. Revisa tu conexión e inténtalo otra vez.", "Couldn't check for a new version. Check your connection and try again.");
    case "updateInstall":
      return tr("No se pudo descargar o comprobar la versión nueva. Sigues con la actual.", "Couldn't download or verify the new version. You're still on the current one.");
    case "notApplied":
      return tr("Windows prefirió el driver que ya tenías. No cambió nada.", "Windows preferred the driver you already had. Nothing changed.");
    case "wuBusy":
      return tr("Windows Update está instalando otra cosa. Inténtalo cuando termine.", "Windows Update is installing something else. Try again when it's done.");
    case "wuLicense":
      return tr("Este driver pide aceptar una licencia. Instálalo desde Windows Update.", "This driver requires accepting a license. Install it from Windows Update.");
    case "wuService":
      return tr("No se pudo activar Windows Update.", "Windows Update couldn't be turned on.");
    case "wuServiceRestore":
      return tr("Windows Update quedó activado: no se pudo volver a deshabilitar. La app lo intentará de nuevo la próxima vez que la abras.", "Windows Update was left on: it couldn't be disabled again. The app will try again the next time you open it.");
    default:
      return error.detail;
  }
}
