# What's new in DriverPilot

Each section is a version. `scripts/release.ps1` publishes it as the release
notes, in Spanish and English.

## 0.1.0

First public version, **for testing**. So far it has been used on a single PC,
so keep the restore point on and update a few drivers at a time.

- Searches Windows Update and the Microsoft Catalog for drivers and compares
  them with the installed ones. The first search can take over 10 minutes.
- Installs only what you select, after checking where it comes from, its
  signature, and that Windows won't change any other device.
- Before installing, it creates a restore point and backs up the current
  drivers. You can go back to the previous driver from the history.
- If Windows Update is disabled, it's turned on only with your permission and
  left as it was.
- A button to restart your PC when needed.
- NVIDIA graphics and HDMI audio, firmware and BIOS are excluded by default.

The installer isn't signed: if Windows shows a warning, choose **More info → Run
anyway**.
