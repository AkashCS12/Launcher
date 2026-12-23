# VI Launcher changes

Each build adds its section at the top. The launcher shows the top section of the build you hover in Other versions, next to the engine changes from CHANGELOG.md.

## VI Launcher 0.9.0-vi5 · Mod list updates without a new build (2026-12-23)
- The mod library's list is now a catalog file. Mods → Check for new mods fetches the newest list from VI's GitHub, only when you click. New mods can then arrive without a new launcher build.
- Every entry is checked before it is used. Each ZIP is pinned by size and SHA-256. Downloads come only from VI's GitHub or the author's own GitHub release. No entry may write .exe files, VI's scripts or the shader pack.
- New in the list: VISE 0.9.1 (one-click install and remove, needs a clean mods folder first) and VI Emotes 1.0.0 (needs VISE, downloads from its author's GitHub release).
- Remove all mods also moves every file the mod library installed, and VISE script data.
- Same VI.exe as 0.9.0-vi4, byte for byte, so your shader cache is used as is.

## VI Launcher 0.9.0-vi4 · Remove all mods (2026-12-23)
- Mods → Vanilla game → Remove all mods: one click takes the game back to vanilla. Everything a mod put in place moves into VI-mod-backups beside VI.exe, nothing is deleted. That covers the whole mods folder, mod loaders such as xinput1_4.dll, VISE and its plugins, and the clothes Leonida Outfitters added to the game folder, and any game file it had replaced comes back. VI.exe, runtimes, shaders, settings and saves stay where they are.
- Put mods back moves the latest backup home again. If you added a newer copy of a file since, your copy stays and the old one stays in the backup.
- The mod library knows VISE. With VISE installed, Kerosene, GoreVI + Brutal Fistfights and TAMED go to VISE's plugins folder, the way VISE's own installer places them. Kerosene's loader DLLs are skipped there because VISE brings its own ViceHook. Mods installed before VISE show "Move to VISE". Install, Remove and Remove all never overwrite or delete VISE's xinput1_4.dll.
- Installing Kerosene turns off its online update check in its settings.ini (update_check=0). Your other Kerosene settings are kept.
- Same VI.exe as 0.9.0-vi3, byte for byte, so your shader cache is used as is.

## VI Launcher 0.9.0-vi3 · Mod library (2026-12-23)
- Mods → Mod library: one-click Install, Update and Remove for mods VI checked, each pinned to one release by SHA-256. Kerosene 0.14.5 (MIT) downloads from VI's GitHub. GoreVI + Brutal Fistfights, TAMED, Homestead, Leonida Outfitters and NativeQuit install from the ZIP you downloaded from their author: VI finds it in Downloads, or you choose it. Their licences do not allow re-uploading them.
- Install backs up every file it replaces and Remove puts it back. Kerosene's own online updater scripts are left out.
- Leonida Outfitters builds its clothes from your game, so Install opens its own installer for VI.exe.
- Mods → Keep the game offline: a Windows Firewall rule (one permission prompt) blocks VI.exe and every mod inside it from the internet. Kerosene and NativeQuit can check for updates online; this stops that.
- Check GitHub for updates now stays on its own VODKA version, and builds for an older VODKA version never become the latest release.

## VI Launcher 0.9.0-vi2 · Official core, VODKA only (2026-12-23)
- VI.exe is now the official VODKA 0.9.0 core, byte for byte (build e71f45ab581e-20261222045308, checked against its SHA-256 on every build). Official releases are built with profile-guided optimization, which VI's own source builds did not have, so the game runs faster on the same code. The first launch runs a one-time shader update for the new VI.exe.
- LarpMoreBetter is removed: no engine switch, no shared saves, no VI LMB in updates. Your VODKA saves, settings and caches are untouched. The VI-LMB folder is no longer used, so you can delete it.
- Builds now carry a VI revision, such as 0.9.0-vi2, so two VI builds of the same VODKA version are told apart in Other versions, in file names and on GitHub.
- Other versions: what a build changes now opens from the ! next to it, in a fixed-size box that scrolls, so the list no longer jumps while you pick a version.
- Driving Texture Cache (Extras) stays on: it keeps the textures already decoded on disk, so the CPU does not decode them again while you drive.

## VI Launcher 0.9.0 · Smoother driving (2026-12-23)
- New in Extras: Driving Texture Cache, on by default. VODKA 0.9.0 stopped keeping decoded textures on disk, so textures had to be decoded again on the CPU while driving. That raised CPU frame preparation and made driving stutter more than on 0.8.1. VI turns the cache back on with up to 8 GB, sized to the free space. It fills once and is then only read. It never rewrites itself during play, which is what caused the freezes upstream fixed.
- Shared saves copy only saves that changed in one engine. If both changed, or the first time the two engines have different stories, VI copies nothing and asks which saves to keep. Every copy backs up what it replaces.

## VI Launcher 0.9.0 (2026-12-22)
- Engine updated to VODKA 0.9.0: smooth frame pacing on by default, native triple buffering, fewer driving freezes (DirectStorage no longer rewrites its zlib cache during play), 16x anisotropic filtering, live DLSS 5 controls, sharper textures with upscaling, and many lighting, water, glass and VRAM fixes. In upstream's RTX 3070 test, CPU-bound FPS rose from 40.0 to 41.3.
- Shader cache: upgrading from 0.8.1 keeps it. VI.exe changes, so the first launch runs a one-time shader update (about 10,900 of 25,900 NVIDIA programs changed).
- Rain Fix is turned on once when you upgrade, then your choice is remembered.
- DLSS model on Auto now follows the mode on RTX 40/50; RTX 20/30 keep model K, and the launcher suggests DLSS INT8 for Ray Reconstruction on those cards.
- New from upstream: System → Benchmark (VIrage). It downloads VIrage once, only when you start a benchmark, only from the official VODKA GitHub release, and checks it against a pinned SHA-256. The upstream mirror is not used.
- Stop now asks the game to close and save before it is ended.
- Ships the official 0.9.0 shader pack (9-bit lighting tiles) and checks it during every build. VI.exe and shader-replace must come from the same build, and PC Setup now says so if they don't.
- Extras, both engines, shared saves, VI LMB and Check GitHub for updates work as before. The upstream online updater and community links stay removed.

## VI Launcher 0.8.1 · One update for both engines (2026-12-22)
- **Check GitHub for updates** now installs and updates VI LMB too: when the release carries a newer VI LMB (or you don't have it yet), it is downloaded, checked against SHA256SUMS.txt and the package's own hashes, and installed into a VI-LMB folder inside the VI folder right away, without a restart. Your LMB settings, saves and shader cache stay.
- **Update from ZIP** accepts a VI LMB package as well.
- A **VODKA | LMB** switch now sits next to the Play button, so changing engines is one click.

## VI Launcher 0.8.1 · VI LMB (2026-12-22)
- New companion package **VI LMB**: LarpMoreBetter 0.8.1 built from source in this repo, like VI is for VODKA. It never checks for updates online, keeps its shader cache and launcher state in its own folders (never touching an official LMB install), and carries VI branding. Its runtimes come from NVIDIA, AMD, Intel and Microsoft and match the official LMB release byte for byte.
- Extract VI-LMB next to the VI Launcher folder and VI finds it on its own. VI also tells it where the game is, so it needs no setup of its own.

## VI Launcher 0.8.1 · LarpMoreBetter switch (2026-12-22)
- New in Settings → Extras → Game engine: **Play with LarpMoreBetter**. Off, Play starts VODKA (VI.exe) as before. On, Play starts LarpMoreBetter through its own launcher with its own settings. VI remembers the choice, and desktop shortcuts follow it.
- Each engine keeps its own shader cache and settings, so switching never compiles pipelines again.
- **Share game saves** (on by default): before and after every game, VI copies the newer saves folder to the other engine with the safe save import. The side that changed wins; whatever it replaces is kept as a backup in Saves. Sharing pauses while LarpMoreBetter runs on its own.
- Game Boost, the tray and play time work with both engines. Play time is now counted per engine so you can compare them.
- VI refuses an LMB folder that shares a folder with VI.exe or the VI data and cache folders.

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
