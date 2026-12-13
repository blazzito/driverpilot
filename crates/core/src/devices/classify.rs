//! En qué grupo va cada dispositivo. Lógica pura.

use crate::model::Category;

/// Enumeradores (buses) de hardware real. Quedan fuera ROOT, SWD, SW, STORAGE
/// y HTREE, que son dispositivos virtuales o creados por software.
const PHYSICAL: &[&str] = &[
    "PCI",
    "USB",
    "ACPI",
    "HDAUDIO",
    "HID",
    "SCSI",
    "IDE",
    "DISPLAY",
    "UEFI",
    "BTH",
    "BTHENUM",
    "BTHLE",
    "BTHLEDEVICE",
    "SD",
    "USBSTOR",
    "INTELAUDIO",
    "PCMCIA",
    "1394",
];

pub fn is_physical(enumerator: Option<&str>) -> bool {
    enumerator.is_some_and(|e| PHYSICAL.iter().any(|p| p.eq_ignore_ascii_case(e)))
}

/// `class` es el nombre de clase de instalación ("Net", "MEDIA"…), que
/// Windows no traduce.
pub fn category(class: Option<&str>, physical: bool) -> Category {
    let Some(class) = class else {
        return Category::Other;
    };
    match class.to_ascii_lowercase().as_str() {
        // "System" mezcla el chipset con dispositivos virtuales de Windows.
        "system" if physical => Category::Chipset,
        "processor" => Category::Chipset,
        "display" | "monitor" => Category::Graphics,
        "net" => Category::Network,
        "media" | "audioendpoint" | "audioprocessingobject" => Category::Audio,
        "diskdrive" | "scsiadapter" | "hdc" | "volume" | "volumesnapshot" | "cdrom" | "sdhost"
        | "mtd" => Category::Storage,
        "usb" | "usbdevice" | "ucmclient" | "usbfunctioncontroller" => Category::Usb,
        "bluetooth" => Category::Bluetooth,
        "hidclass" | "keyboard" | "mouse" | "xnacomposite" | "xboxcomposite" => Category::Input,
        _ => Category::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separa_el_chipset_de_lo_virtual() {
        assert_eq!(category(Some("System"), true), Category::Chipset);
        assert_eq!(category(Some("System"), false), Category::Other);
    }

    #[test]
    fn la_clase_no_distingue_mayusculas() {
        assert_eq!(category(Some("SCSIAdapter"), true), Category::Storage);
        assert_eq!(category(Some("SCSIADAPTER"), true), Category::Storage);
        assert_eq!(category(Some("Net"), true), Category::Network);
    }

    #[test]
    fn sin_clase_o_desconocida_va_a_otros() {
        assert_eq!(category(None, true), Category::Other);
        assert_eq!(category(Some("Firmware"), true), Category::Other);
    }

    #[test]
    fn distingue_hardware_de_software() {
        assert!(is_physical(Some("PCI")));
        assert!(is_physical(Some("usb")));
        assert!(!is_physical(Some("SWD")));
        assert!(!is_physical(Some("ROOT")));
        assert!(!is_physical(None));
    }
}
