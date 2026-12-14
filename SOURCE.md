# Source provenance

VI Launcher is a modified copy of VODKA v0.7.3 from https://github.com/skuza-oss/vodka
(tag `v0.7.3`, commit `8ae22b02f19c15bf0da60a8f0d4fb076004e88f7`), licensed GPL-3.0-or-later.
Modifications by Akash Gupta, 2026, under the same license.

## Changes from upstream

Launcher (`launcher/`):

- No self-updater: `src-tauri/src/updater.rs` keeps only local helpers (build ID, close gate); `updater/` and the update commands are removed. The UI runs in its manual-update mode.
- Runtime downloads are limited to official vendor sources (Microsoft, SDL, NVIDIA, AMD, Intel) and pinned SHA-256. Third-party packages are import-only, labelled, with a copyable link.
- Removed the community, releases, driver and GitHub issue links. Only the Linux SDK-license link remains.
- Play no longer requests elevation for the NVIDIA profile. PC Setup still offers it.
- WebView2 starts with background networking, component updates, domain reliability and pings disabled.
- System tray while the game runs (`src-tauri/src/tray.rs`, Windows `tray-icon` feature).
- Vice Sunset, Ocean Drive, Neon Nights and Leonida Day themes, plus Smart (follows Windows light or dark mode).
- VI Launcher branding: theme-tinted logo mark, app icon (`branding/vi-launcher-icon.svg`), titles, app identifier `app.akashcs12.vilauncher`, author credit.
- Launcher text says VI instead of VODKA, with translations. Messages matched against the runtime's own output keep its wording.

Scripts and packaging:

- The Windows package contains `VI.exe` and `VI-Launcher.exe`. The launcher still finds and migrates a `vodka.exe` beside it. The Linux repackager maps `VI.exe` back to `vodka.exe`.
- `scripts/get-runtimes.ps1` no longer installs MFG-Unlocker by default.
- Added `scripts/block-network.ps1` (optional Windows Firewall rule for `VI.exe`).
- Upstream GitHub workflows replaced with `build-from-source.yml` and `publish-build.yml`.
- New README; the upstream README is `docs/UPSTREAM-README.md`.

Runtime (`crates/`, `apps/`, `shaders/`): unchanged.

To compare with upstream:

    git clone https://github.com/skuza-oss/vodka && cd vodka && git checkout v0.7.3
