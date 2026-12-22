# Source provenance

VI Launcher is a modified copy of VODKA v0.9.0 from https://github.com/skuza-oss/vodka
(tag `v0.9.0`, commit `e71f45ab581e2a6e4562e3dd4413ee72a29add5b`), licensed GPL-3.0-or-later.
Modifications by Akash Gupta, 2026, under the same license.

## Changes from upstream

Launcher (`launcher/`):

- Updater: upstream's automatic check, mirror and rollback history are removed. `src-tauri/src/updater.rs` and `updater/install.rs` keep upstream's journaled installer, fed from a VI Launcher ZIP: picked by the user (Update from ZIP…) or downloaded from this repository's latest GitHub Release on request (`updater/github.rs`, Check GitHub for updates). SHA256SUMS.txt check, paired build IDs, VI.exe/VI-Launcher.exe names, official VODKA ZIPs refused; the confirmation says whether VI.exe changes. Other versions rolls back to one of the last 3 installed builds, which are saved as ZIPs before each update (`updater/history.rs`), or installs any build published on GitHub; each build's changes come from `VI-CHANGELOG.md` in its package and from its release notes.
- Runtime downloads: official vendor sources (Microsoft, SDL, NVIDIA, AMD, Intel) always, plus NVIDIA's signed Reflex 2 Frame Warp DLL from the `latewarp-` releases of skuza-oss/vodka-runtimes; community packages only with the Include community runtimes switch; every file pinned by SHA-256. Install all installs every missing runtime and continues past failures.
- Removed the community, website, releases and GitHub issue links. The Linux SDK-license, NVIDIA driver and VIrage project pages remain, opened in your browser.
- Benchmark (VIrage): downloaded only on request from the official skuza-oss/vodka GitHub release, pinned by SHA-256; the git.gtahub.st mirror is removed.
- Play no longer requests elevation for the NVIDIA profile. PC Setup still offers it.
- WebView2 starts with background networking, component updates, domain reliability and pings disabled.
- System tray while the game runs (`src-tauri/src/tray.rs`, Windows `tray-icon` feature).
- Vice Sunset, Ocean Drive, Neon Nights and Leonida Day themes, plus Smart (follows Windows light or dark mode).
- VI Launcher branding: VI logo provided by Akash Gupta (`branding/vi-logo.png`, app icon `branding/vi-launcher-icon.png`) with a theme-tinted glow in the app, titles, app identifier `app.akashcs12.vilauncher`, author credit.
- Launcher text says VI instead of VODKA, with translations in all 13 languages. Messages matched against the runtime's own output keep its wording.

Scripts and packaging:

- The Windows package contains `VI.exe` and `VI-Launcher.exe`. The launcher still finds and migrates a `vodka.exe` beside it. The Linux repackager maps `VI.exe` back to `vodka.exe`.
- `scripts/get-runtimes.ps1` no longer installs MFG-Unlocker by default.
- Added `scripts/block-network.ps1` (optional Windows Firewall rule for `VI.exe`).
- Upstream GitHub workflows replaced with `build-from-source.yml` and `publish-build.yml`. The build ID is derived from the runtime's sources, and a build whose runtime sources are unchanged reuses the previous VI.exe and shader pack byte for byte. Each build is published as a GitHub Release. `.gitattributes` keeps files byte-exact on Windows, and `scripts/tests/shader-fingerprint.py` fails a build whose shader pack differs from SHADER_PACK_SHA256.
- PC Setup check for stray `nvngx_dlssnr.dll` copies NGX would reject (`src-tauri/src/pcsetup/dlssnr.rs`), with a fix that moves them into `_disabled`.
- New README; the upstream README is `docs/UPSTREAM-README.md`.

Runtime (`crates/`, `apps/`, `shaders/`): unchanged.

Shader pack: the package ships the official VODKA 0.9.0 `shader-replace` folder unchanged (`third-party/vodka-shader-pack-0.9.0/`), because the build runner's DXC produces different DXIL and the launcher checks for the exact official pack.

To compare with upstream:

    git clone https://github.com/skuza-oss/vodka && cd vodka && git checkout v0.9.0

## VI.exe

Since 0.9.0-vi2, VI.exe is the official VODKA v0.9.0 `vodka.exe`, unchanged. It is kept on the
`official-core` branch, and every build checks it against the SHA-256 and build ID in `vi-core.txt`
before packaging it. The launcher is built from this branch with the same build ID, so the two pair.
The official release is built with profile-guided optimization from the same v0.9.0 source.
