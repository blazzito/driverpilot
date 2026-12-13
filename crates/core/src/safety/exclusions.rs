//! Qué no se debe proponer. Solo filtra: lo que se instala siempre lo confirma
//! el usuario.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{is_elevated, store};
use crate::error::{Error, Result};
use crate::matching::{device_ids, is_firmware, mentions, same_provider};
use crate::model::{Category, Device, DriverOffer, ExclusionReason};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExcludedDevice {
    /// El Hardware ID más específico: no cambia si se conecta en otro puerto.
    pub id: String,
    pub name: String,
}

/// Un archivo de una versión anterior, sin algún campo, usa el valor inicial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Exclusions {
    /// Los drivers gráficos de NVIDIA se actualizan mejor con su programa.
    pub nvidia_display: bool,
    /// El audio HDMI va con el driver gráfico: no conviene separarlos.
    pub nvidia_audio: bool,
    /// Incluye la BIOS. No se puede revertir de forma fiable.
    pub firmware: bool,
    pub providers: Vec<String>,
    pub devices: Vec<ExcludedDevice>,
}

impl Default for Exclusions {
    fn default() -> Self {
        Self {
            nvidia_display: true,
            nvidia_audio: true,
            firmware: true,
            providers: Vec::new(),
            devices: Vec::new(),
        }
    }
}

/// Dónde se guardan. Como administrador, en la carpeta protegida: ni otro
/// programa puede cambiarlas, ni la app escribe en una carpeta del usuario. Sin
/// elevar (solo en desarrollo), en `fallback`.
pub fn file(fallback: &Path) -> Result<PathBuf> {
    let dir = if is_elevated() {
        store::ensure()?
    } else {
        fallback.to_owned()
    };
    Ok(dir.join("exclusions.json"))
}

impl Exclusions {
    /// Sin archivo, las iniciales.
    pub fn load(file: &Path) -> Result<Self> {
        match std::fs::read(file) {
            Ok(json) => serde_json::from_slice(&json)
                .map_err(|e| Error::io("leer las exclusiones", e.into())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io("leer las exclusiones", e)),
        }
    }

    pub fn save(&self, file: &Path) -> Result<()> {
        serde_json::to_vec_pretty(self)
            .map_err(std::io::Error::other)
            .and_then(|json| store::write_atomic(file, &json))
            .map_err(|e| Error::io("guardar las exclusiones", e))
    }

    /// Por qué no se debe proponer ese driver para ese dispositivo.
    pub fn reason(&self, device: &Device, offer: &DriverOffer) -> Option<ExclusionReason> {
        let installed = device.driver.as_ref().and_then(|d| d.provider.as_deref());
        if device_ids(device).any(|own| {
            self.devices
                .iter()
                .any(|excluded| excluded.id.eq_ignore_ascii_case(own))
        }) {
            return Some(ExclusionReason::Device);
        }
        if self.providers.iter().any(|p| {
            same_provider(Some(p), installed) || same_provider(Some(p), offer.provider.as_deref())
        }) {
            return Some(ExclusionReason::Provider);
        }
        if self.firmware && is_firmware(device, offer) {
            return Some(ExclusionReason::Firmware);
        }
        let nvidia = same_provider(Some("NVIDIA"), installed)
            || device_ids(device).any(|id| id.to_ascii_uppercase().contains("VEN_10DE"));
        if !nvidia {
            return None;
        }
        // Sin driver, el dispositivo aún no tiene categoría: se mira la oferta.
        let is = |category, words: &[&str]| {
            device.category == category
                || (device.category == Category::Other && words.iter().any(|w| mentions(offer, w)))
        };
        if self.nvidia_display && is(Category::Graphics, &["display", "video", "graphics"]) {
            return Some(ExclusionReason::NvidiaDisplay);
        }
        (self.nvidia_audio && is(Category::Audio, &["audio", "media", "sound"]))
            .then_some(ExclusionReason::NvidiaAudio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{InstalledDriver, Source};

    fn device(category: Category, provider: &str, id: &str) -> Device {
        Device {
            instance_id: "dev".into(),
            name: "Prueba".into(),
            class: None,
            manufacturer: None,
            enumerator: None,
            category,
            physical: true,
            hardware_ids: vec![format!("{id}&REV_01"), id.into()],
            compatible_ids: vec![],
            driver: Some(InstalledDriver {
                provider: Some(provider.into()),
                version: None,
                date: None,
                inf_name: None,
                matching_id: None,
                rank: None,
            }),
            problem: None,
        }
    }

    fn offer(provider: &str, title: &str) -> DriverOffer {
        DriverOffer {
            source: Source::WindowsUpdate,
            update_id: "1".into(),
            revision: 0,
            title: title.into(),
            model: None,
            provider: Some(provider.into()),
            class: None,
            version: None,
            date: None,
            size: None,
            optional: false,
            hardware_ids: vec![],
            device_ids: vec![],
        }
    }

    #[test]
    fn de_entrada_excluye_nvidia_y_firmware() {
        let exclusions = Exclusions::default();
        let nvidia = offer("NVIDIA", "NVIDIA Display Driver");
        let gpu = device(Category::Graphics, "NVIDIA", r"PCI\VEN_10DE&DEV_2786");
        let hdmi = device(
            Category::Audio,
            "Microsoft",
            r"HDAUDIO\FUNC_01&VEN_10DE&DEV_00A6",
        );
        let wifi = device(
            Category::Network,
            "MediaTek, Inc.",
            r"PCI\VEN_14C3&DEV_7925",
        );
        assert_eq!(
            exclusions.reason(&gpu, &nvidia),
            Some(ExclusionReason::NvidiaDisplay)
        );
        assert_eq!(
            exclusions.reason(&hdmi, &nvidia),
            Some(ExclusionReason::NvidiaAudio)
        );
        assert_eq!(
            exclusions.reason(&wifi, &offer("MSI", "MSI - Firmware - 1.0.0.0")),
            Some(ExclusionReason::Firmware)
        );
        assert_eq!(exclusions.reason(&wifi, &offer("MediaTek", "Net")), None);

        // Tarjeta recién puesta, todavía sin driver.
        let mut bare = device(Category::Other, "", r"PCI\VEN_10DE&DEV_2786");
        bare.driver = None;
        assert_eq!(
            exclusions.reason(&bare, &nvidia),
            Some(ExclusionReason::NvidiaDisplay)
        );

        let none = Exclusions {
            nvidia_display: false,
            ..exclusions
        };
        assert_eq!(none.reason(&gpu, &nvidia), None);
    }

    #[test]
    fn por_proveedor_y_por_dispositivo() {
        let wifi = device(
            Category::Network,
            "MediaTek, Inc.",
            r"PCI\VEN_14C3&DEV_7925",
        );
        let by_provider = Exclusions {
            providers: vec!["Mediatek Inc.".into()],
            ..Exclusions::default()
        };
        assert_eq!(
            by_provider.reason(&wifi, &offer("Otro", "Net")),
            Some(ExclusionReason::Provider)
        );
        let by_device = Exclusions {
            devices: vec![ExcludedDevice {
                id: r"pci\ven_14c3&dev_7925&rev_01".into(),
                name: "Wi-Fi".into(),
            }],
            ..Exclusions::default()
        };
        assert_eq!(
            by_device.reason(&wifi, &offer("MediaTek", "Net")),
            Some(ExclusionReason::Device)
        );
    }

    #[test]
    fn guarda_y_recupera() {
        let dir = std::env::temp_dir().join(format!("driverpilot-excl-{}", std::process::id()));
        let file = dir.join("exclusions.json");
        assert_eq!(Exclusions::load(&file).unwrap(), Exclusions::default());

        let changed = Exclusions {
            firmware: false,
            providers: vec!["Realtek".into()],
            ..Exclusions::default()
        };
        changed.save(&file).unwrap();
        assert_eq!(Exclusions::load(&file).unwrap(), changed);

        // Lo que falta en el archivo queda como al principio: excluido.
        std::fs::write(&file, r#"{"providers":["AMD"]}"#).unwrap();
        assert!(Exclusions::load(&file).unwrap().nvidia_display);
        std::fs::write(&file, "{").unwrap();
        assert!(Exclusions::load(&file).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
