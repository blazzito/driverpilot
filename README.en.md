# DriverPilot

**English** | [Español](README.md)

A light, account-free driver updater for Windows 10 and 11. It searches Windows Update and the Microsoft Catalog, compares the results with what you have, and installs only what you select.

![DriverPilot, dark theme](docs/screenshots/escaneo-oscuro.png)

![DriverPilot, light theme](docs/screenshots/escaneo-claro.png)

> **Test version.** So far it has been used on a single PC. Keep the restore point on and update a few drivers at a time. If something fails, report it in [Issues](https://github.com/blazzito/driverpilot/issues).

## Features

- **Two official sources**: Windows Update and the Microsoft Catalog, in the same scan.
- **Real improvements only**: it never recommends a driver older than yours, or replaces a manufacturer driver with a generic Microsoft one.
- **You choose**: nothing is preselected. Before installing, it checks that Windows won't change any other device; if it would, it doesn't install.
- **Restore point** before each update (optional) and a **backup** of the current drivers.
- **History** of what was updated, with **Revert** to go back to the previous driver.
- **Exclusions** by type, provider or device. NVIDIA graphics and HDMI audio, firmware and BIOS are excluded by default.
- **Windows Update disabled**: if that's your setup, it searches only the Catalog. If you agree, it turns the service on while needed and leaves it as it was, even if the app crashes.
- **Restart now**, when a driver asks for it.
- **Signed updates**: when it opens, it tells you if there's a new version of the app (turn it off in Settings). It only downloads and installs it if you agree.
- **Dark and light themes**, in Spanish and English.

![History and backups](docs/screenshots/historial.png)

## Installation

1. Download `DriverPilot_<version>_x64-setup.exe` from [GitHub Releases](https://github.com/blazzito/driverpilot/releases/latest).
2. Run it. It asks for administrator permission to install and every time it opens, because Windows doesn't allow changing drivers without it.

The installer isn't signed with a code certificate, so Windows SmartScreen may show a warning. To continue: **More info → Run anyway**.

**Requirements:** 64-bit Windows 10 or 11. To create restore points, System Protection must be on; the app takes you to that Windows setting.

## How to use it

1. Click **Scan**. The first time can take over 10 minutes, because Microsoft limits how often we can search.
2. Select the drivers you want and click **Update**.
3. If something starts failing, go to **History and backups** and click **Revert**.

## Privacy and security

- **No telemetry** and no accounts. Drivers are searched for and downloaded only from Microsoft servers.
- **The one exception is GitHub**, for new versions of the app: when it opens (turn it off in Settings) and when you click “Check for updates”, it reads `latest.json` from the latest release. It sends none of your data; GitHub sees your IP address, as with any visit. The app checks the installer's signature before opening it.
- **Every download is checked**: it comes from a Microsoft domain, matches the SHA-256 published by the Catalog, and is signed and approved by Microsoft.
- **Drivers only**: it never installs other Windows updates.
- **What it stores on your PC:**
  - `%LOCALAPPDATA%\DriverPilot`: logs, exclusions and a search memory.
  - `%ProgramData%\DriverPilot`: backups and history. Only administrators can write there. Uninstalling the app doesn't delete it.

**Limits:** an installation that has already started can't be cancelled. If a device you excluded is disconnected, Windows could give it a driver installed for another identical one when you plug it in.

## Building from source

Requirements: [Node.js](https://nodejs.org/) (LTS) and stable [Rust](https://rustup.rs/) with the MSVC toolchain and the Visual Studio Build Tools (C++).

```powershell
npm ci
npm run tauri dev      # without administrator: shows everything, installs nothing
npm run tauri build -- --no-bundle   # the executable; release.ps1 signs the installer
```

Checks: `npm run check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.

## License

MIT.
