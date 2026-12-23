# VI Launcher changes

Each build adds its section at the top. The launcher shows the top section of the build you hover in Other versions, next to the engine changes from CHANGELOG.md.

## VI Launcher 0.8.1-vi4 · Mod list updates without a new build (2026-12-23)
- The mod library's list is now a catalog file. Mods → Check for new mods fetches the newest list from VI's GitHub, only when you click. New mods can then arrive without a new launcher build.
- Every entry is checked before it is used. Each ZIP is pinned by size and SHA-256. Downloads come only from VI's GitHub or the author's own GitHub release. No entry may write .exe files, VI's scripts or the shader pack.
- New in the list: VISE 0.9.1 (one-click install and remove, needs a clean mods folder first) and VI Emotes 1.0.0 (needs VISE, downloads from its author's GitHub release).
- Remove all mods also moves every file the mod library installed, and VISE script data.
- Same VI.exe as 0.8.1-vi3, byte for byte, so your shader cache is used as is.

## VI Launcher 0.8.1-vi3 · Remove all mods (2026-12-23)
- Mods → Vanilla game → Remove all mods: one click takes the game back to vanilla. Everything a mod put in place moves into VI-mod-backups beside VI.exe, nothing is deleted. That covers the whole mods folder, mod loaders such as xinput1_4.dll, VISE and its plugins, and the clothes Leonida Outfitters added to the game folder, and any game file it had replaced comes back. VI.exe, runtimes, shaders, settings and saves stay where they are.
- Put mods back moves the latest backup home again. If you added a newer copy of a file since, your copy stays and the old one stays in the backup.
- The mod library knows VISE. With VISE installed, Kerosene, GoreVI + Brutal Fistfights and TAMED go to VISE's plugins folder, the way VISE's own installer places them. Kerosene's loader DLLs are skipped there because VISE brings its own ViceHook. Mods installed before VISE show "Move to VISE". Install, Remove and Remove all never overwrite or delete VISE's xinput1_4.dll.
- Installing Kerosene turns off its online update check in its settings.ini (update_check=0). Your other Kerosene settings are kept.
- Same VI.exe as 0.8.1-vi2, byte for byte, so your shader cache is used as is.

## VI Launcher 0.8.1-vi2 · Mod library, VODKA 0.8.1 (2026-12-23)
- Stays on VODKA 0.8.1 with the same VI.exe as before, byte for byte, so your shader cache is used as is.
- LarpMoreBetter is removed: no engine switch, no shared saves, no VI LMB. Your saves, settings and caches are untouched.
- Mods → Mod library: one-click Install, Update and Remove for mods VI checked, each pinned to one release by SHA-256. Kerosene 0.14.5 (MIT) downloads from VI's GitHub. GoreVI + Brutal Fistfights, TAMED, Homestead, Leonida Outfitters and NativeQuit install from the ZIP you downloaded from their author: VI finds it in Downloads, or you choose it. Every file it replaces is backed up, and Remove puts it back.
- Mods → Keep the game offline: a Windows Firewall rule (one permission prompt) blocks VI.exe and every mod inside it from the internet.
- Check GitHub for updates stays on VI 0.8.1 builds, so it never moves you to 0.9.0. Other versions can still install any build.
- Versions carry a VI revision (0.8.1-vi2), and Other versions shows a build's changes from the ! next to it, in a fixed box that scrolls.

## VI Launcher 0.8.1 (2026-12-19)
- Engine updated to VODKA 0.8.1 (0.8.0 plus a launcher hotfix). New from upstream: redesigned launcher with a top navigation bar, F9/F10 in-game overlays, console-quality presets, automatic install of the runtimes your GPU needs, a DXR (ray tracing) check, and a PC Setup review where system changes like the pagefile ask for your admin approval once.
- Shader cache: upgrading from 0.7.7 keeps it. Only some NVIDIA shaders changed, so expect a short shader pass on the first launch.
- All VI options stay in Settings → Extras. Automatic runtime installs never fetch community runtimes; turn those on in Extras if you want them.
- VI themes (Vice Sunset, Ocean Drive, Neon Nights, Leonida Day, Smart) now sit next to the six upstream themes.
- Ships the official 0.8.1 shader pack and checks it during every build. The upstream online updater and community links stay removed.

## VI Launcher 0.7.7 (2026-12-17)
- Engine updated to VODKA 0.7.7: GPU-specific shader caching, shareable settings profiles (export and import as JSON), Photo Mode PNG export, PGO speedups and 8 GB VRAM fixes. Upgrading needs one shader rebuild.
- New Settings → Extras tab: every VI Launcher optimization can be switched on or off there (Game Boost, Lean Launcher While Playing, Keep Disk Space for the Pagefile, Name Memory-Heavy Apps, Check Background Recording, Track Play Time, community runtimes).
- Ships the official 0.7.7 shader pack (one new shader) and checks it during every build.
- The upstream online updater and community links stay removed.

## VI Launcher 0.7.6 · update 4 (2026-12-17)
- Game Boost (Settings → Game, on by default): while you play plugged in, Windows power mode goes to Best performance so the CPU and GPU can boost higher. Your own power mode comes back when the game closes, or on the next launcher start if the launcher was closed by force. The launcher also hands its own memory to the game.
- DirectStorage cache cap now defaults to Auto: the cache stops growing before the drive drops under 25 GB free, so Windows can still grow the pagefile. Nothing already cached is deleted.
- New PC Setup check: Xbox Game Bar background recording ("Record what happened") costs FPS; one click turns it off.
- PC Setup → Memory and disk shows how big the DirectStorage cache is.
- Play time on the Play page: total time played, with your last and longest session on hover.
- Same VI.exe as the previous build, so the shader cache stays warm.

## VI Launcher 0.7.6 · update 3 (2026-12-16)
- While the game runs and the launcher sits in the tray, its window gives its memory back to Windows (WebView2 low-memory mode), and takes it back when you open it again.
- PC Setup → Memory and disk now shows how much RAM + pagefile is free. Under 16 GB it names the apps using the most memory, so you can close them before playing. Nothing is closed for you.
- Same VI.exe as the previous build, so the shader cache stays warm.

## VI Launcher 0.7.6 · update 2 (2026-12-16)
- Choose version: roll back to a build saved on this PC or install any build published on GitHub, with each build's changes shown on hover.
- Before every update, the installed build is saved as a ZIP with its SHA256SUMS.txt (the last 3 are kept), so rolling back works offline.
- The update confirmation shows what the incoming build changes.
- Same VI.exe as the previous build, so the shader cache stays warm.

## VI Launcher 0.7.6 (2026-12-16)
- Engine updated to VODKA 0.7.6 (includes 0.7.4 and 0.7.5): fast-driving freeze and texture pop-in fix, NVIDIA driver cache freeze fix, 8 GB VRAM fix with DLSS Ray Reconstruction, audio kept off E-cores, smoother frame pacing.
- New in the launcher: HDR brightness controls, Perf Alerts, VRAM fit bar with Trim to fit, Rain Fix, Reflex 2 Frame Warp.
- NVIDIA Reflex 2 Frame Warp runtime (NVIDIA-signed, SHA-256 pinned) is included in Install all.
- Japanese translations for all VI text.
- The upstream update mirror stays removed.

## VI Launcher 0.7.3 (2026-12-15)
- First VI Launcher build, based on VODKA 0.7.3.
- No automatic updates or web links. Runtimes download only from official vendors unless community runtimes are switched on, and every file is checked against a pinned SHA-256.
- Install all runtimes in one click.
- Update from ZIP and Check GitHub for updates. An update that keeps VI.exe keeps the shader cache warm.
- Vice Sunset, Ocean Drive, Neon Nights, Leonida Day and Smart themes. System tray while playing. VI logo and branding.
- PC Setup check for stray nvngx_dlssnr.dll copies that DLSS 5 rejects.
- Ships the official shader pack, checked during every build.
