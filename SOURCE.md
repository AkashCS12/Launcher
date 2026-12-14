# Source provenance

VI Launcher is a modified copy of VODKA v0.7.1 from https://github.com/skuza-oss/vodka
(tag `v0.7.1`, commit `0585b4086b34ce767e0e2e16274ddab240ceba9a`), licensed GPL-3.0-or-later.
Modifications by Akash Gupta, 2026, under the same license.

## Changes from upstream

Launcher (`launcher/`):

- Removed the self-updater (`src-tauri/src/updater.rs`, `src-tauri/src/updater/`), its commands, UI and tests.
- Removed in-app runtime downloads and the `reqwest` dependency. Runtimes are imported from local files and verified against their pinned SHA-256. The Runtimes page offers each official download link to copy.
- Removed the `open_link` command (community, donation, releases and driver links).
- Play no longer requests elevation for the NVIDIA shader profile. PC Setup still offers it on request.
- MFG-Unlocker and DLSS INT8 are labelled third-party and unsigned.
- Removed the developer-specific `F:/UserData/larp-launcher` settings location.
- WebView2 starts with background networking, component updates, domain reliability and pings disabled.
- Rebranded as VI Launcher (window title, wordmark, version badge, app identifier `app.akashcs12.vilauncher`).
- While playing, the launcher hides in the system tray (new `src-tauri/src/tray.rs`, Tauri `tray-icon` feature) and closing the window during play hides it instead of stopping the game.
- Added the Vice Sunset, Ocean Drive, Neon Nights and Leonida Day themes, plus Smart, which follows the Windows light or dark mode.
- Fixed the XeSS and DLSS runtime buttons, which pointed at the removed downloader, so they open the Runtimes page.
- Original VI Launcher logo and app icon (`branding/vi-launcher-icon.svg`, `launcher/src-tauri/icons/icon.ico`).
- Launcher text says VI instead of VODKA. Messages that match the runtime's own output keep its wording.
- The packaged executables are `VI.exe` (the runtime, unchanged code) and `VI-Launcher.exe`. The launcher still finds and migrates a `vodka.exe` beside it. The Linux scripts accept either name.
- New README for VI Launcher. The upstream README is kept as `docs/UPSTREAM-README.md`.
- Added translations for new strings in all supported languages.

Scripts and CI:

- `scripts/get-runtimes.ps1` no longer installs MFG-Unlocker by default.
- Added `scripts/block-network.ps1` (optional Windows Firewall rules) and packaged it.
- Upstream GitHub workflows replaced with `build-from-source.yml` (packaging tests, launcher tests, build) and `publish-build.yml`.

Runtime (`crates/`, `apps/`, `shaders/`): unchanged. Its build output is renamed `VI.exe` when packaged.

To compare with upstream:

    git clone https://github.com/skuza-oss/vodka && cd vodka && git checkout v0.7.1
