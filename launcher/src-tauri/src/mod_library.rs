//! Mod library: audited mods VI installs with one click.
//!
//! Every mod is pinned to one release ZIP by size and SHA-256. Mods whose licence allows
//! redistribution are downloaded from the `mod-library` branch of VI's own repository. The
//! others are read from the ZIP the player downloaded from the author, found in Downloads or
//! picked by hand. Files go beside VI.exe; whatever they replace is backed up first and put
//! back on Remove.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use zip::ZipArchive;

use crate::config::Config;

const LIBRARY_BRANCH: &str = "mod-library";
const MANIFEST: &str = "installed.json";
const MAX_ZIP: u64 = 512 << 20;
const MAX_TOTAL: u64 = 2 << 30;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Files copied into place.
    Files,
    /// The mod builds its files from the game; VI starts its own installer.
    Installer,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    /// ViceHook in `mods` (Kerosene brings it).
    ViceHook,
    /// VISE beside VI.exe.
    Vise,
}

struct Entry {
    id: &'static str,
    name: &'static str,
    version: &'static str,
    author: &'static str,
    license: &'static str,
    summary: &'static str,
    zip: &'static str,
    size: u64,
    sha256: &'static str,
    /// Path on the library branch when the licence allows VI to host it.
    hosted: Option<&'static str>,
    kind: Kind,
    /// ZIP path (a file, or a folder ending in `/`) → path beside VI.exe.
    files: &'static [(&'static str, &'static str)],
    /// ZIP paths never installed: the mod's own online updaters.
    skip: &'static [&'static str],
    needs: &'static [Need],
    /// VISE plugins go to VISE's plugins folder instead of `mods`.
    vise_plugin: bool,
    /// ViceHook mods: with VISE installed they go to its plugins folder, as VISE's own
    /// installer moves them, and VISE's ViceHook replaces the one Kerosene brings.
    vicehook_mod: bool,
}

const CATALOG: &[Entry] = &[
    Entry {
        id: "kerosene",
        name: "Kerosene",
        version: "0.14.5-alpha",
        author: "ACDevkit",
        license: "MIT",
        summary: "Story-mode mod menu (F4) with ViceHook, the loader other mods here use.",
        zip: "Kerosene-0.14.5-alpha-larp.zip",
        size: 11_870_655,
        sha256: "499cdbd3e5a0d3d32eba5689a3531c4bdc996dbf641d42320f0de3c4d23463ea",
        hosted: Some("kerosene/Kerosene-0.14.5-alpha-larp.zip"),
        kind: Kind::Files,
        files: &[
            ("bin/xinput1_4.dll", "xinput1_4.dll"),
            ("mods/ViceHook.dll", "mods/ViceHook.dll"),
            ("mods/Kerosene.asi", "mods/Kerosene.asi"),
            ("mods/Kerosene/", "mods/Kerosene/"),
            ("licenses/", "mods/Kerosene/licenses/"),
        ],
        skip: &["mods/Kerosene/update.bat", "mods/Kerosene/update.sh", "mods/Kerosene/updater/"],
        needs: &[],
        vise_plugin: false,
        vicehook_mod: true,
    },
    Entry {
        id: "gorevi-brutal-fistfights",
        name: "GoreVI + Brutal Fistfights",
        version: "Feedback patch",
        author: "GoreVI authors",
        license: "Author's terms",
        summary: "Dismemberment and heavier fistfights, as Kerosene addons.",
        zip: "GoreVIBrutalFistfights-FeedbackPatch.zip",
        size: 60_880,
        sha256: "e505e481bad7273d6dad46f4322429765937bc86e732f4f39aef02cc2c832eb8",
        hosted: None,
        kind: Kind::Files,
        files: &[("GoreVI+BrutalFistfights-FeedbackPatch/", "mods/")],
        skip: &[],
        needs: &[Need::ViceHook],
        vise_plugin: false,
        vicehook_mod: true,
    },
    Entry {
        id: "tamed",
        name: "TAMED",
        version: "0.7.44 beta",
        author: "eyedeuh (Veil Studios)",
        license: "Author's terms: no re-uploads",
        summary: "Adopt and command pets and wild animals.",
        zip: "TAMED-0-7-44-beta.zip",
        size: 1_853_698,
        sha256: "aebdc1912b6c8b80ee585c5be1450e9451361b86d0c0e997eefb10ec5318b93c",
        hosted: None,
        kind: Kind::Files,
        files: &[("TAMED.asi", "mods/TAMED.asi"), ("TAMED/", "mods/TAMED/")],
        skip: &[],
        needs: &[],
        vise_plugin: false,
        vicehook_mod: true,
    },
    Entry {
        id: "homestead",
        name: "Homestead",
        version: "0.3.0",
        author: "seven",
        license: "Author's terms",
        summary: "Buy, furnish and live in homes and garages (H, or both sticks in).",
        zip: "Homestead-0-3-0.zip",
        size: 80_059_869,
        sha256: "08a3ebc6af29665ce96ddb589edecca7ee5920f26d59d7dc57b29962b96c76b1",
        hosted: None,
        kind: Kind::Files,
        files: &[("homestead.dll", "mods/homestead.dll"), ("Homestead/", "mods/Homestead/")],
        skip: &[],
        needs: &[],
        vise_plugin: false,
        vicehook_mod: false,
    },
    Entry {
        id: "leonida-outfitters",
        name: "Leonida Outfitters",
        version: "2.0.0",
        author: "SirReborn",
        license: "Author's terms: no re-uploads",
        summary: "24,000 more clothes, a salon and a tattoo parlor. Its own installer builds them from your game.",
        zip: "leonida-outfitters-2-0-0.zip",
        size: 43_239_112,
        sha256: "84e1ee30fc900410393bd21ae1a1b230973c3c932714350d844a890b9f846e24",
        hosted: None,
        kind: Kind::Installer,
        files: &[],
        skip: &[],
        needs: &[Need::ViceHook],
        vise_plugin: false,
        vicehook_mod: false,
    },
    Entry {
        id: "nativequit",
        name: "NativeQuit",
        version: "0.4.2",
        author: "0xAuro",
        license: "Author's terms",
        summary: "Quit Game in the pause menu, with Save and quit. A VISE plugin.",
        zip: "NativeQuit-v0-4-2.zip",
        size: 234_642,
        sha256: "93f824bfd40ac62a85f7f5f90f7a7b3add2c4756d98fdb4c8cb1026369e07ab6",
        hosted: None,
        kind: Kind::Files,
        files: &[("NativeQuit.asi", "NativeQuit.asi"), ("NativeQuit.ini", "NativeQuit.ini")],
        skip: &[],
        needs: &[Need::Vise],
        vise_plugin: true,
        vicehook_mod: false,
    },
];

fn entry(id: &str) -> Result<&'static Entry> {
    CATALOG.iter().find(|e| e.id == id).with_context(|| format!("{id} is not in the mod library"))
}

#[derive(Default, Serialize, Deserialize)]
struct Installed {
    version: String,
    /// Paths relative to VI's folder, `/`-separated.
    files: Vec<String>,
    /// Paths (as above) whose earlier file is in the backup folder.
    backups: Vec<String>,
    /// Folders this mod created, removed again when empty.
    #[serde(default)]
    dirs: Vec<String>,
    /// For mods with their own installer: where it was unpacked.
    #[serde(default)]
    installer: Option<PathBuf>,
}

fn library_dir(base: &Path) -> PathBuf {
    base.join("mod-library")
}

fn read_manifest(base: &Path) -> BTreeMap<String, Installed> {
    fs::read(library_dir(base).join(MANIFEST))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_manifest(base: &Path, manifest: &BTreeMap<String, Installed>) -> Result<()> {
    let dir = library_dir(base);
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{MANIFEST}.new"));
    fs::write(&tmp, serde_json::to_vec_pretty(manifest)?)?;
    fs::rename(&tmp, dir.join(MANIFEST))?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryMod {
    id: &'static str,
    name: &'static str,
    version: &'static str,
    author: &'static str,
    license: &'static str,
    summary: &'static str,
    zip: &'static str,
    size: u64,
    /// "github" or "zip".
    source: &'static str,
    installer: bool,
    installed: Option<String>,
    relayout: bool,
    /// A ZIP of this exact release found in Downloads.
    found: Option<PathBuf>,
    /// What is missing before it can work, as words for the player.
    missing: Vec<&'static str>,
}

fn has_vise(core: &Path) -> bool {
    core.join("vise_core.dll").is_file()
}

fn has_vicehook(core: &Path, manifest: &BTreeMap<String, Installed>) -> bool {
    manifest.contains_key("kerosene") || core.join("mods").join("ViceHook.dll").is_file() || has_vise(core)
}

/// Files beside VI.exe that belong to VISE once it is installed: never removed or replaced here.
fn vise_owned(core: &Path, rel: &str) -> bool {
    has_vise(core) && ["xinput1_4.dll", "ViceHook.dll", "ViceHook.ini"].iter().any(|n| rel.eq_ignore_ascii_case(n))
}

/// With VISE, a ViceHook mod goes to VISE's plugins folder without its own loader.
fn vise_target(rel: &str) -> Option<String> {
    if rel.eq_ignore_ascii_case("xinput1_4.dll") || rel.eq_ignore_ascii_case("mods/ViceHook.dll") {
        return None;
    }
    rel.strip_prefix("mods/").map(str::to_owned)
}

pub fn list(base: &Path, config: &Config, downloads: Option<&Path>) -> Vec<LibraryMod> {
    let manifest = read_manifest(base);
    let core = crate::mods::core_dir(config).ok();
    let vise = core.as_deref().is_some_and(has_vise);
    let vicehook = core.as_deref().is_some_and(|c| has_vicehook(c, &manifest));
    let candidates = downloads.map(zips_in).unwrap_or_default();
    CATALOG
        .iter()
        .map(|e| LibraryMod {
            id: e.id,
            name: e.name,
            version: e.version,
            author: e.author,
            license: e.license,
            summary: e.summary,
            zip: e.zip,
            size: e.size,
            source: if e.hosted.is_some() { "github" } else { "zip" },
            installer: e.kind == Kind::Installer,
            installed: manifest.get(e.id).map(|i| i.version.clone()),
            // Installed the plain way before VISE came: Reinstall moves it into VISE's plugins.
            relayout: vise
                && e.vicehook_mod
                && manifest.get(e.id).is_some_and(|i| i.files.iter().any(|f| f.starts_with("mods/"))),
            found: if e.hosted.is_some() { None } else { find_zip(e, &candidates) },
            missing: e
                .needs
                .iter()
                .filter(|need| match need {
                    Need::ViceHook => !vicehook,
                    Need::Vise => !vise,
                })
                .map(|need| match need {
                    Need::ViceHook => "Kerosene (ViceHook)",
                    Need::Vise => "VISE",
                })
                .collect(),
        })
        .collect()
}

fn zips_in(dir: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".zip"))
        .filter_map(|e| Some((e.path(), e.metadata().ok().filter(|m| m.is_file())?.len())))
        .collect()
}

/// A ZIP of the same size counts as found; installing checks its SHA-256.
fn find_zip(e: &Entry, candidates: &[(PathBuf, u64)]) -> Option<PathBuf> {
    candidates.iter().find(|(_, size)| *size == e.size).map(|(path, _)| path.clone())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Opening {}", path.display()))?;
    let mut digest = Sha256::new();
    io::copy(&mut file, &mut digest)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn check_zip(e: &Entry, path: &Path) -> Result<()> {
    let size = fs::metadata(path)?.len();
    ensure!(
        size == e.size && sha256_file(path)? == e.sha256,
        "{} is not the {} {} release VI checked. Use the original ZIP from the author.",
        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        e.name,
        e.version
    );
    Ok(())
}

fn download(base: &Path, e: &Entry, hosted: &str) -> Result<PathBuf> {
    let dir = library_dir(base).join("downloads");
    fs::create_dir_all(&dir)?;
    let path = dir.join(e.zip);
    if path.is_file() && check_zip(e, &path).is_ok() {
        return Ok(path);
    }
    let url = format!(
        "https://raw.githubusercontent.com/{}/{LIBRARY_BRANCH}/{hosted}",
        crate::updater::github::REPO
    );
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .user_agent("VI Launcher")
        .build()?;
    let mut response = client
        .get(url)
        .send()
        .context("Could not reach GitHub")?
        .error_for_status()
        .context("GitHub refused the download")?;
    ensure!(response.content_length().is_none_or(|n| n == e.size), "GitHub sent a file of another size");
    let part = dir.join(format!("{}.part", e.zip));
    let mut file = File::create(&part)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    let mut done = 0u64;
    loop {
        let read = response.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        done += read as u64;
        ensure!(done <= e.size, "GitHub sent a file of another size");
        digest.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
    }
    file.sync_all()?;
    drop(file);
    if done != e.size || format!("{:x}", digest.finalize()) != e.sha256 {
        let _ = fs::remove_file(&part);
        bail!("The downloaded {} does not match the release VI checked. Try again.", e.zip);
    }
    fs::rename(&part, &path)?;
    Ok(path)
}

/// A relative path with only normal parts, `/`-separated.
fn clean(rel: &str) -> Option<String> {
    let path = Path::new(rel);
    let parts: Vec<_> = path
        .components()
        .map(|c| match c {
            Component::Normal(p) => p.to_str().filter(|p| !p.contains(':')).map(str::to_owned),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Where a ZIP entry goes, or `None` when the mod does not install it.
fn target(e: &Entry, name: &str) -> Option<String> {
    if e.skip.iter().any(|s| if s.ends_with('/') { name.starts_with(s) } else { name == *s }) {
        return None;
    }
    e.files.iter().find_map(|(from, to)| {
        if from.ends_with('/') {
            name.strip_prefix(from).filter(|rest| !rest.is_empty()).map(|rest| format!("{to}{rest}"))
        } else {
            (name == *from).then(|| (*to).to_owned())
        }
    })
}

fn plan(e: &Entry, archive: &mut ZipArchive<File>, vise: bool) -> Result<Vec<(usize, String)>> {
    let mut out = Vec::new();
    let mut total = 0u64;
    for index in 0..archive.len() {
        let file = archive.by_index(index)?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().replace('\\', "/");
        let Some(to) = target(e, &name) else { continue };
        let Some(to) = (if vise && e.vicehook_mod { vise_target(&to) } else { Some(to) }) else { continue };
        let to = clean(&to).with_context(|| format!("{} holds an unsafe path: {name}", e.zip))?;
        total += file.size();
        ensure!(total <= MAX_TOTAL, "{} unpacks to more than VI allows", e.zip);
        out.push((index, to));
    }
    ensure!(!out.is_empty(), "{} has none of the files VI expects", e.zip);
    Ok(out)
}

fn native(rel: &str) -> PathBuf {
    rel.split('/').collect()
}

/// Installs a mod, or updates the copy VI installed. Returns what happened, for the player.
pub fn install(base: &Path, config: &Config, id: &str, zip: Option<&Path>) -> Result<String> {
    let e = entry(id)?;
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let zip = match (zip, e.hosted) {
        (Some(path), _) => {
            check_zip(e, path)?;
            path.to_path_buf()
        }
        (None, Some(hosted)) => download(base, e, hosted)?,
        (None, None) => bail!("Choose the {} ZIP you downloaded from its author.", e.name),
    };
    ensure!(fs::metadata(&zip)?.len() <= MAX_ZIP, "{} is larger than VI allows", e.zip);
    let mut manifest = read_manifest(base);
    if e.kind == Kind::Installer {
        return run_installer(base, &core, e, &zip, &mut manifest);
    }
    let vise = e.vicehook_mod && has_vise(&core);
    let prefix = if e.vise_plugin || vise {
        let plugins = crate::mods::open_target(config, "plugins").context("Install VISE beside VI.exe first")?;
        relative_to(&core, &plugins).context("VISE's plugins folder must be inside VI's folder")?
    } else {
        String::new()
    };
    install_files(base, &core, e, &zip, &prefix, vise, &mut manifest)
}

fn install_files(
    base: &Path,
    core: &Path,
    e: &Entry,
    zip: &Path,
    prefix: &str,
    vise: bool,
    manifest: &mut BTreeMap<String, Installed>,
) -> Result<String> {
    let mut archive = ZipArchive::new(File::open(zip)?).with_context(|| format!("Opening {}", e.zip))?;
    let plan = plan(e, &mut archive, vise)?;
    let backups = library_dir(base).join("backups").join(e.id);
    let previous = manifest.remove(e.id).unwrap_or_default();
    let mut record = Installed {
        version: e.version.into(),
        backups: previous.backups.clone(),
        dirs: previous.dirs.clone(),
        ..Default::default()
    };
    for (index, rel) in &plan {
        let rel = if prefix.is_empty() { rel.clone() } else { format!("{prefix}/{rel}") };
        let dest = core.join(native(&rel));
        if let Some(parent) = dest.parent() {
            record.dirs.extend(missing_dirs(core, parent));
            fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
        }
        let ours = previous.files.contains(&rel);
        if dest.is_file() && !ours && !record.backups.contains(&rel) {
            let backup = backups.join(native(&rel));
            fs::create_dir_all(backup.parent().context("backup path")?)?;
            fs::copy(&dest, &backup).with_context(|| format!("Backing up {}", dest.display()))?;
            record.backups.push(rel.clone());
        }
        let mut file = archive.by_index(*index)?;
        let tmp = dest.with_file_name(format!(
            "{}.vi-new",
            dest.file_name().unwrap_or_default().to_string_lossy()
        ));
        {
            let mut out = File::create(&tmp).with_context(|| format!("Writing {}", tmp.display()))?;
            io::copy(&mut file, &mut out)?;
            out.sync_all()?;
        }
        fs::rename(&tmp, &dest).with_context(|| format!("Replacing {}", dest.display()))?;
        record.files.push(rel);
    }
    if e.id == "kerosene" {
        let settings = format!("{}Kerosene/settings.ini", if prefix.is_empty() { "mods/".into() } else { format!("{prefix}/") });
        let new = quiet_kerosene(&core.join(native(&settings)))?;
        if (new || previous.files.contains(&settings)) && !record.files.contains(&settings) {
            record.files.push(settings);
        }
    }
    // Files of the previous version (or layout) that this one no longer has.
    for old in previous.files.iter().filter(|f| !record.files.contains(f) && !vise_owned(core, f)) {
        let _ = fs::remove_file(core.join(native(old)));
    }
    let mut old_dirs: Vec<_> = previous.dirs.iter().filter(|d| !record.files.iter().any(|f| f.starts_with(&format!("{d}/")))).cloned().collect();
    old_dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for dir in &old_dirs {
        if fs::remove_dir(core.join(native(dir))).is_ok() || !core.join(native(dir)).exists() {
            record.dirs.retain(|d| d != dir);
        }
    }
    record.dirs.sort();
    record.dirs.dedup();
    manifest.insert(e.id.into(), record);
    write_manifest(base, manifest)?;
    Ok(if vise {
        format!("{} {} is installed in VISE's plugins folder.", e.name, e.version)
    } else {
        format!("{} {} is installed.", e.name, e.version)
    })
}

/// Turns off Kerosene's online update check, keeping its other settings. Returns true when
/// the file is new, so Remove deletes it again.
fn quiet_kerosene(path: &Path) -> Result<bool> {
    let existing = fs::read_to_string(path).ok();
    let mut lines: Vec<String> = existing.as_deref().unwrap_or("").lines().map(str::to_owned).collect();
    let mut found = false;
    for line in &mut lines {
        let key = line.split('=').next().unwrap_or("").trim();
        if key.eq_ignore_ascii_case("update_check") {
            *line = "update_check=0".into();
            found = true;
        }
    }
    if !found {
        lines.push("update_check=0".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, lines.join("\r\n") + "\r\n").with_context(|| format!("Writing {}", path.display()))?;
    Ok(existing.is_none())
}

fn relative_to(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root).ok().and_then(|p| clean(&p.to_string_lossy().replace('\\', "/")).or(Some(String::new())))
}

/// Folders between `core` and `dir` that do not exist yet, outermost first.
fn missing_dirs(core: &Path, dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = dir;
    while current != core && !current.exists() {
        if let Some(rel) = relative_to(core, current).filter(|r| !r.is_empty()) {
            out.push(rel);
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    out.reverse();
    out
}

fn run_installer(
    base: &Path,
    core: &Path,
    e: &Entry,
    zip: &Path,
    manifest: &mut BTreeMap<String, Installed>,
) -> Result<String> {
    let dir = base.join("mod-installers").join(format!("{}-{}", e.id, e.version));
    if !dir.join("Install.bat").is_file() {
        let staging = dir.with_extension("new");
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging)?;
        let mut archive = ZipArchive::new(File::open(zip)?)?;
        let mut total = 0u64;
        for index in 0..archive.len() {
            let mut file = archive.by_index(index)?;
            let Some(rel) = file.enclosed_name() else { bail!("{} holds an unsafe path", e.zip) };
            let out = staging.join(rel);
            if file.is_dir() {
                fs::create_dir_all(&out)?;
                continue;
            }
            total += file.size();
            ensure!(total <= MAX_TOTAL, "{} unpacks to more than VI allows", e.zip);
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            io::copy(&mut file, &mut File::create(&out)?)?;
        }
        let _ = fs::remove_dir_all(&dir);
        fs::rename(&staging, &dir)?;
    }
    start_script(&dir, "Install.bat", &core.join(exe_name(core)))?;
    manifest.insert(
        e.id.into(),
        Installed { version: e.version.into(), installer: Some(dir), ..Default::default() },
    );
    write_manifest(base, manifest)?;
    Ok(format!("{}'s installer is open. Answer its questions in that window.", e.name))
}

fn exe_name(core: &Path) -> &'static str {
    if core.join("VI.exe").is_file() { "VI.exe" } else { "vodka.exe" }
}

#[cfg(windows)]
fn start_script(dir: &Path, script: &str, game: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let script = dir.join(script);
    ensure!(script.is_file(), "{} is missing", script.display());
    std::process::Command::new(std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into()))
        .arg("/c")
        .arg(&script)
        .arg(game)
        .current_dir(dir)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .with_context(|| format!("Starting {}", script.display()))?;
    Ok(())
}

#[cfg(not(windows))]
fn start_script(dir: &Path, script: &str, _game: &Path) -> Result<()> {
    bail!("Run {} yourself in Wine", dir.join(script).display())
}

/// Removes a mod VI installed and puts back what it replaced.
pub fn remove(base: &Path, config: &Config, id: &str) -> Result<String> {
    let e = entry(id)?;
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let mut manifest = read_manifest(base);
    let record = manifest.remove(e.id).with_context(|| format!("VI did not install {}", e.name))?;
    if let Some(dir) = &record.installer {
        start_script(dir, "Uninstall.bat", &core.join(exe_name(&core)))?;
        write_manifest(base, &manifest)?;
        return Ok(format!("{}'s uninstaller is open. Answer its questions in that window.", e.name));
    }
    let backups = library_dir(base).join("backups").join(e.id);
    for rel in record.files.iter().filter(|f| !vise_owned(&core, f)) {
        let path = core.join(native(rel));
        if path.is_file() {
            fs::remove_file(&path).with_context(|| format!("Removing {}", path.display()))?;
        }
    }
    for rel in record.backups.iter().filter(|f| !vise_owned(&core, f)) {
        let saved = backups.join(native(rel));
        if saved.is_file() {
            let path = core.join(native(rel));
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&saved, &path).with_context(|| format!("Restoring {}", path.display()))?;
        }
    }
    let mut dirs = record.dirs.clone();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for dir in dirs {
        let _ = fs::remove_dir(core.join(native(&dir)));
    }
    let _ = fs::remove_dir_all(&backups);
    write_manifest(base, &manifest)?;
    Ok(format!("{} is removed. Files it had replaced are back.", e.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn targets_follow_the_catalog_and_skip_updaters() {
        let k = entry("kerosene").unwrap();
        assert_eq!(target(k, "bin/xinput1_4.dll").as_deref(), Some("xinput1_4.dll"));
        assert_eq!(target(k, "mods/Kerosene/items.txt").as_deref(), Some("mods/Kerosene/items.txt"));
        assert_eq!(target(k, "mods/Kerosene/update.bat"), None);
        assert_eq!(target(k, "mods/Kerosene/updater/install.bat"), None);
        assert_eq!(target(k, "install.bat"), None);
        assert_eq!(target(k, "sdl3/SDL3.dll"), None);
        let g = entry("gorevi-brutal-fistfights").unwrap();
        assert_eq!(
            target(g, "GoreVI+BrutalFistfights-FeedbackPatch/GoreVI.asi").as_deref(),
            Some("mods/GoreVI.asi")
        );
        assert_eq!(clean("mods/../x"), None);
        assert_eq!(clean("C:/x"), None);
        assert!(CATALOG.iter().all(|e| e.sha256.len() == 64));
    }

    fn fake_zip(path: &Path) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        let opts = SimpleFileOptions::default();
        for (name, body) in [("TAMED.asi", "new asi"), ("TAMED/icons/a.png", "png"), ("readme.txt", "x")] {
            zip.start_file(name, opts).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn install_backs_up_and_remove_restores() {
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("core");
        fs::create_dir_all(core.join("mods")).unwrap();
        fs::write(core.join("VI.exe"), b"MZ").unwrap();
        fs::write(core.join("mods/TAMED.asi"), b"old asi").unwrap();
        let base = root.path().join("base");
        let zip = root.path().join("t.zip");
        fake_zip(&zip);
        let e = entry("tamed").unwrap();
        let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        let plan = plan(e, &mut archive, false).unwrap();
        assert_eq!(plan.iter().map(|(_, r)| r.as_str()).collect::<Vec<_>>(), ["mods/TAMED.asi", "mods/TAMED/icons/a.png"]);
        // The hash check refuses a ZIP that is not the audited release.
        let mut config = Config::default();
        config.paths.larp_exe = core.join("VI.exe");
        assert!(install(&base, &config, "tamed", Some(&zip)).is_err());

        let mut manifest = read_manifest(&base);
        install_files(&base, &core, e, &zip, "", false, &mut manifest).unwrap();
        assert_eq!(fs::read(core.join("mods/TAMED.asi")).unwrap(), b"new asi");
        assert!(core.join("mods/TAMED/icons/a.png").is_file());
        assert!(!core.join("readme.txt").exists());
        // Installing again keeps the first backup of the player's own file.
        let mut manifest = read_manifest(&base);
        install_files(&base, &core, e, &zip, "", false, &mut manifest).unwrap();
        assert_eq!(read_manifest(&base)["tamed"].backups, ["mods/TAMED.asi"]);
        remove(&base, &config, "tamed").unwrap();
        assert_eq!(fs::read(core.join("mods/TAMED.asi")).unwrap(), b"old asi");
        assert!(!core.join("mods/TAMED").exists());
        assert!(read_manifest(&base).is_empty());
    }

    #[test]
    fn with_vise_vicehook_mods_move_to_plugins() {
        assert_eq!(vise_target("xinput1_4.dll"), None);
        assert_eq!(vise_target("mods/ViceHook.dll"), None);
        assert_eq!(vise_target("mods/Kerosene/a.txt").as_deref(), Some("Kerosene/a.txt"));
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("core");
        let base = root.path().join("base");
        fs::create_dir_all(core.join("mods")).unwrap();
        fs::write(core.join("VI.exe"), b"MZ").unwrap();
        let zip = root.path().join("t.zip");
        fake_zip(&zip);
        let e = entry("tamed").unwrap();
        let mut manifest = read_manifest(&base);
        install_files(&base, &core, e, &zip, "", false, &mut manifest).unwrap();
        assert!(core.join("mods/TAMED.asi").is_file());
        // VISE arrives: Reinstall moves the mod into its plugins folder and clears the old copy.
        fs::write(core.join("vise_core.dll"), b"MZ").unwrap();
        fs::write(core.join("xinput1_4.dll"), b"vise proxy").unwrap();
        let mut manifest = read_manifest(&base);
        install_files(&base, &core, e, &zip, "plugins", true, &mut manifest).unwrap();
        assert!(core.join("plugins/TAMED.asi").is_file() && core.join("plugins/TAMED/icons/a.png").is_file());
        assert!(!core.join("mods/TAMED.asi").exists() && !core.join("mods/TAMED").exists());
        assert!(vise_owned(&core, "xinput1_4.dll") && !vise_owned(&core, "mods/ViceHook.dll"));
        let mut config = Config::default();
        config.paths.larp_exe = core.join("VI.exe");
        remove(&base, &config, "tamed").unwrap();
        assert!(!core.join("plugins/TAMED.asi").exists());
        assert_eq!(fs::read(core.join("xinput1_4.dll")).unwrap(), b"vise proxy");
    }

    #[test]
    fn kerosene_update_check_is_turned_off() {
        let root = tempfile::tempdir().unwrap();
        let ini = root.path().join("Kerosene/settings.ini");
        assert!(quiet_kerosene(&ini).unwrap());
        assert_eq!(fs::read_to_string(&ini).unwrap(), "update_check=0\r\n");
        fs::write(&ini, "menu_key=auto\nUpdate_Check = 1\n").unwrap();
        assert!(!quiet_kerosene(&ini).unwrap());
        assert_eq!(fs::read_to_string(&ini).unwrap(), "menu_key=auto\r\nupdate_check=0\r\n");
    }

    #[test]
    #[ignore = "needs the real mod ZIPs in MOD_ZIPS"]
    fn real_zips_match_the_catalog() {
        let dir = PathBuf::from(std::env::var("MOD_ZIPS").unwrap());
        for e in CATALOG {
            let zip = dir.join(e.zip);
            check_zip(e, &zip).unwrap();
            if e.kind == Kind::Files {
                let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
                let plan = plan(e, &mut archive, false).unwrap();
                let tops: std::collections::BTreeSet<_> =
                    plan.iter().map(|(_, r)| r.split('/').take(2).collect::<Vec<_>>().join("/")).collect();
                println!("{}: {} files -> {:?}", e.id, plan.len(), tops);
            }
        }
    }
}
