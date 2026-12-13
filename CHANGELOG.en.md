# What's new in DriverPilot

Each section is a version. The app shows its own when it opens after an update,
and `scripts/release.ps1` publishes it as the release notes, in both languages.

## 0.2.1

- Checking a driver is much faster, especially Realtek audio drivers, which
  could stay on that step for minutes.
- If checking a driver takes over 3 minutes, it's skipped and the rest continue.
- A Skip button to leave one driver out and carry on with the rest.
- Cancel now also works while a driver is being checked.
- If Windows takes a long time to install, the app tells you.

## 0.2.0

- When it opens, DriverPilot tells you if there's a new version. It only looks
  on GitHub; nothing is downloaded without your permission. Turn it off in
  Settings.
- Update from the app itself: it downloads the new version, checks its
  signature, installs it and opens again.
- In Settings you can check for updates and see what's new.

If you have 0.1.0, install this one by hand. The next ones will come to you.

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
