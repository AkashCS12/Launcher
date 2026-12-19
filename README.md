# VI Launcher

VI Launcher is Akash Gupta's build of [VODKA](https://github.com/skuza-oss/vodka) v0.8.1 by skuza, built from source in [AkashCS12/Launcher](https://github.com/AkashCS12/Launcher). It runs an Xbox Series title natively on Windows. The game runtime is the unmodified VODKA runtime, renamed `VI.exe`. The launcher is `VI-Launcher.exe`.

## What is different

- **Two ways to update.** Open the version menu (bottom left) or **Settings → VI Launcher**. **Check GitHub for updates** looks at the latest release of [AkashCS12/Launcher](https://github.com/AkashCS12/Launcher/releases), only when you press it, downloads the ZIP with its `SHA256SUMS.txt` and checks the hash. **Update from ZIP…** installs a ZIP you pick. Either way the launcher checks the ZIP against `SHA256SUMS.txt` when that file sits beside it, makes sure both executables come from the same build, and replaces only the program files and shader pack. Builds that don't change the game runtime ship the identical `VI.exe`, so your shader cache stays warm and the first start after the update is as fast as before. Settings, saves (backed up first), shader cache, runtimes and mods stay. If anything fails, the previous version is put back.
- **Extras tab.** Settings → Extras turns each VI optimization on or off.
- **Game Boost.** While you play plugged in, Windows power mode goes to Best performance and comes back afterwards. The DirectStorage cache stops growing before the drive drops under 25 GB free, and PC Setup flags Xbox Game Bar background recording.
- **Roll back or pick a version.** **Other versions** lists the last 3 builds you had installed (saved as ZIPs before each update, so this works offline) and, when you press Load builds from GitHub, every published build. Point at a build to see what it changed; installing one goes through the same checks as an update.
- **One-click runtimes.** **Install all** on the Runtimes page installs every missing runtime and keeps going if one download fails. Microsoft, SDL, NVIDIA, AMD and Intel files always come from the vendor over HTTPS, and every file must match its pinned SHA-256. Community runtimes (MFG-Unlocker, DLSS INT8, dlss-unlocked) are unsigned, so they download only after you turn on **Include community runtimes**; they are pinned by SHA-256 too. With it off they show a **Copy** link and **Import file**.
- **No community, release, driver or issue links**, and no automatic administrator prompt on Play. Apply the NVIDIA shader profile from **PC Setup** when you want it.
- **DLSS 5 file check.** PC Setup flags any `nvngx_dlssnr.dll` that NVIDIA's loader would reject (next to `VI.exe`, in `dlss` or `streamline`) and moves it into `_disabled` with one click.
- **System tray while playing.** With **Minimize Launcher While Playing** on, the launcher hides in the tray while the game runs and comes back when you quit. Closing the window during play also sends it to the tray. Right-click the tray icon for **Show VI Launcher** or **Stop the game and quit**.
- **Themes.** Vice Sunset, Ocean Drive, Neon Nights, Leonida Day, and **Smart**, which follows Windows dark and light mode. The logo's glow takes each theme's colour.

## Requirements

- Windows 10 or 11 x64 with an x86-64-v3 CPU (AVX2).
- A Direct3D 12 GPU and driver with enhanced barriers, Shader Model 6.6, Resource Binding Tier 3 and 32-lane waves. NVIDIA GeForce RTX is the tested configuration. AMD Radeon RDNA 2 and newer is experimental.
- Microsoft Edge WebView2 Runtime (included with Windows 11).

## Quick start

1. Check the download against `SHA256SUMS.txt`: `Get-FileHash -Algorithm SHA256 .\VI-Launcher-v0.8.1-win64.zip`.
2. Extract the ZIP to a writable folder outside your game directory. Keep `VI-Launcher.exe` beside `VI.exe`.
3. Start `VI-Launcher.exe`, choose your game folder, and press **Install all** on the Runtimes page.
4. Review **PC Setup**, then press **Play**.

To keep settings beside the executable, create an empty file named `vodka-portable.txt` next to `VI-Launcher.exe` before the first launch.

Optional: from an administrator PowerShell, `scripts\block-network.ps1` adds a Windows Firewall rule that blocks `VI.exe`. Add `-IncludeLauncher` to block the launcher too (then import runtimes instead of installing them), or `-Remove` to undo.

## Updating

Run **Build from source** in the repository's GitHub Actions. Each finished build is published as a GitHub Release (and on the `build-output` branch) with its ZIP and `SHA256SUMS.txt`. In the launcher press **Check GitHub for updates**, or download both files into one folder and use **Update from ZIP…**. Official VODKA ZIPs are refused, because installing one would replace VI Launcher with the upstream launcher.

The full VODKA documentation (mods, ultrawide, keyboard and mouse, performance notes, Linux) is in [docs/UPSTREAM-README.md](docs/UPSTREAM-README.md). File names there refer to `vodka.exe` and `vodka-launcher.exe`, now `VI.exe` and `VI-Launcher.exe`.

## License and credits

VI Launcher, like VODKA, is licensed under **GPL-3.0-or-later**. Third-party source retains its upstream notices. Publish each binary release alongside equivalent access to the complete corresponding source for that exact build at no additional charge, including its build scripts, shader sources, and launcher sources when applicable. See [LICENSE](LICENSE) and [GPLv3 section 6](https://www.gnu.org/licenses/gpl-3.0.html#section6).

- **VIctory**, by Marvisak and contributors, provides the original Xbox Series compatibility layer. [VIctory](https://github.com/Marvisak/VIctory).
- **XCL**, by ivall and contributors, served as a reference for title behavior. The resulting fixes were written in VIctory's code. [XCL](https://github.com/ivall/xcl).
- **[@frizzynero](https://github.com/nerofrizzy)** (GitHub nerofrizzy) contributed the ideas and implementation behind the shader cache write fallback and opt-in sun-shadow tile packing adapted from [Whiskey v0.1.1](https://github.com/nerofrizzy/Whiskey/releases/tag/v0.1.1).
- **[oVolkra](https://github.com/skuza-oss/vodka/pull/991)** corrected the layout of 3D texture mip levels across depth blocks in VODKA and [LarpCity](https://github.com/larpcity/larp/pull/4123).
- **[wh0am-i](https://github.com/skuza-oss/vodka/pull/1314)** contributed the design for retaining warm pipeline lists across configurations.
- **[borxR](https://github.com/skuza-oss/vodka/pull/1324)** contributed save read size checks.
- **[YCX81](https://github.com/skuza-oss/vodka/pull/1327)** contributed launcher diagnostics for fatal missing imports.
- **[CreativeNa](https://github.com/skuza-oss/vodka/issues/1323)** reported a compiler compatibility problem in two replacement shaders.
- **[VGLALALA](https://github.com/VGLALALA/vodka-rdna/pull/63)** identified five pixel shaders for the optional Radeon discard workaround.
- **[joshdude/PengVIn](https://git.gtahub.st/joshdude/PengVIn)** (GPL-3.0-or-later) provided the basis for Linux PCIe and Resizable BAR diagnostics, log search that ignores ANSI escape sequences, and the sharded texture layout cache.
- **[larp-more-better](https://github.com/larp-more-better/larp-more-better)** (GPL-3.0-or-later): **EmanuelErnesto** provided single-pass mip-0 detiling and direct plain-file DirectStorage reads (larp-more-better PR #219).
- **[geektechniquestudios](https://github.com/larpcity/larp/pull/2998)** developed the fog tile bounds fix, ported to VODKA by **[rinsrevenge](https://github.com/skuza-oss/vodka/pull/404)**.
- **Darner**, by TrustNo1 and contributors, provided mouse and keyboard bindings, 1:1 mouse look, map and menu hooks, and post-processing shader/hook strips (`depth_of_field`, `vignette`, `aim_vignette`, `dark_edges`, originally by way of VIda and ZiZc3's VI-Patch) ported from `v2026.12.04.01`. Darner also provided the benchmark baseline. [Darner](https://git.gtahub.st/TrustNo1/Darner).
- **larp (CNF build)** and its contributors provided the direct source base for this fork. [CNF-larp-GTA-6](https://github.com/roystonfernz21/CNF-larp-GTA-6).
- **Community Enhanced larp** (`gamingwithhomie/larp`) and its contributors provided several ported correctness, stability, performance, and screen-effect toggles (save recovery, indirect-record validation, BC7 dictionary decoding, GPU buffer sync/readback, `Wait32BitValueX` mask, Chapter 1 hang fix, upload deduplication, VRAM/RT/query optimizations, and PR #591 screen-effect wiring). [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp).
- **VI-Ultrawide**, by outcome, provides ultrawide and any-resolution support with a scaled HUD (v0.1.9, built in as `crates/larp-ultrawide`). [outcome/VI-Ultrawide](https://github.com/outcome/VI-Ultrawide).
- **Universal MFG-Unlocker** (`dashdogy/MFG-Unlocker`), downloaded on demand with pinned SHA-256 verification by the launcher and `scripts/get-runtimes.ps1`, unlocks native Streamline DLSS Frame Generation on RTX 20/30/40 GPUs. [dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker).
- **OceanDrive**, by SpaYco and contributors (GPL-3.0), provided async depth-tested geometry / depth-only / shadow / quad-mask PSO compilation, slow PSO stall diagnostics, Series S native TAAU upscaler fallback, and automatic NVIDIA shader-heap profile setup. [OceanDrive](https://oceanport.site/SpaYco/OceanDrive).
- **Upstream `larpcity/larp`** contributors (GPL-3.0-or-later) provided dozens of ported CPU/GPU/DXR/shader/correctness improvements integrated across `v0.3.0`–`v0.4.0` (including `#930`, `#1017`, `#1092`, `#1127`, `#1140`, `#1400`, `#1403`, `#1418`, `#1432`, `#1436`, `#1437`, `#1444`, `#1447`, `#1459`, `#1465`, `#1477`, `#1526`, `#1549`, `#1585`, `#1640`, `#1679`, `#1684`, `#1700`, `#1712`, `#1713`, `#1716`, `#1717`, `#1719`, `#1735`, `#1755`, `#1769`, `#1774`, `#1818`, `#1820`, `#1837`, `#1860`, `#1864`, `#1874`, `#1965`, `#2458`, `#3096`, `#3121`, `#3145`, `#3251`, `#3531`). [larpcity/larp](https://github.com/larpcity/larp).
- **GIMZZY** (`GimzzyLarpSrcV3.0.0`, GPL-3.0-or-later) provided the audio crackling fix suite (MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL`, x86_64 MXCSR FTZ+DAZ denormal flushing, 60 ms XMA decoded-ahead lead buffer, pooled XMA/Opus buffers, non-blocking refill, 50 ms dry-hold), RAM/VRAM leak & settle-hitch cures (`drivercache` NVIDIA DXCache working-set trimmer, `sweepfree`, `cardwait`, placed-view shape ring & descriptor normalization), GPU overlap/RT improvements (`sendprep`, `placeline`, `cullfirst`, `LARP_RT_FAST_TRACE`), and `larp-shader` passes (`meshexact`, `interphigh`, `f16native`).
- **DropItLikeItsHot** (`RicerBoy/DropItLikeItsHot`, GPL-3.0-or-later), **MiniXS** (`Androtim/MiniXS`, GPL-3.0-or-later), and **Boxon** (`CaullenOmdahl/Boxon`, GPL-3.0-or-later) provided `LARP_FILLED_LEVELS` (`#764`), the `descriptor::remake` / `with_host_or_pending` fixes (`#469`/`#471`), 64-way address-striped `watch.rs` + 4 KiB dirty tracking + 2 MiB `cold_skip` + hybrid `frame.rs` spin-sleep + dynamic MMCSS `"Games"` worker boost (`MiniXS #482`).
