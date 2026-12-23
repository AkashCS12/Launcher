//! Local release helpers and the offline updater. Nothing here goes online:
//! an update is a VI Launcher ZIP the user picks, installed in place while
//! settings, saves, caches, runtimes and mods stay where they are.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tempfile::NamedTempFile;
use zip::ZipArchive;

pub mod github;
pub mod history;
mod install;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// VI's own revision of this VODKA version; `viRevision` in launcher/package.json matches it.
macro_rules! vi_revision {
    () => {
        "5"
    };
}
pub const VI_REVISION: &str = vi_revision!();
/// The version VI shows and names its packages with, such as 0.9.0-vi2.
pub const DISPLAY_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "-vi", vi_revision!());
/// Lets another launcher read this build's VI version from the executable.
static VERSION_MARK: &str = concat!("VI-VERSION:", env!("CARGO_PKG_VERSION"), "-vi", vi_revision!(), ";");

/// [`DISPLAY_VERSION`], read from the version mark so the linker keeps the mark.
pub fn display_version() -> String {
    let mark = std::hint::black_box(VERSION_MARK);
    mark.strip_prefix("VI-VERSION:").and_then(|v| v.strip_suffix(';')).unwrap_or(DISPLAY_VERSION).to_owned()
}
pub const CORE_EXE: &str = "VI.exe";
pub const LAUNCHER_EXE: &str = "VI-Launcher.exe";

/// VI's own changelog in a package; its top section is that build's changes.
pub const NOTES: &str = "VI-CHANGELOG.md";
const MAX_NOTES: u64 = 1024 * 1024;
const MAX_NOTES_SHOWN: usize = 4000;
const MAX_RUNTIME_SIZE: u64 = 128 * 1024 * 1024;
const MAX_RELEASE_ZIP: u64 = 256 * 1024 * 1024;
const MAX_RELEASE_MEMBER: u64 = 128 * 1024 * 1024;

/// Read the release stamp without executing the configured runtime.
pub(crate) fn installed_build_id(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > MAX_RUNTIME_SIZE {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_RUNTIME_SIZE + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != meta.len() {
        return None;
    }
    let stamp = build_stamp(&bytes).ok()?;
    Some(std::str::from_utf8(stamp).ok()?.trim_end_matches(';').to_owned())
}

fn build_stamp(exe: &[u8]) -> Result<&[u8]> {
    ensure!(exe.starts_with(b"MZ"), "Not a runtime executable");
    let mut stamp = None;
    for (offset, _) in exe.iter().enumerate().filter(|(_, b)| **b == b'V') {
        let Some(id) = exe[offset..]
            .strip_prefix(b"VODKA-BUILD-ID:")
            .and_then(|tail| tail.get(..28))
        else {
            continue;
        };
        if id[..12].iter().all(u8::is_ascii_hexdigit)
            && id[12] == b'-'
            && id[13..27].iter().all(u8::is_ascii_digit)
            && id[27] == b';'
        {
            ensure!(stamp.is_none_or(|prev| prev == id), "Conflicting build IDs");
            stamp = Some(id);
        }
    }
    stamp.context("Missing build ID")
}

fn member_text(archive: &mut ZipArchive<File>, name: &str) -> Option<String> {
    let member = archive.by_name(name).ok()?;
    if member.size() > MAX_NOTES {
        return None;
    }
    let mut text = String::new();
    member.take(MAX_NOTES).read_to_string(&mut text).ok()?;
    Some(text)
}

/// The first `## ` section of a Markdown changelog: its heading and lines.
fn top_section(text: &str) -> Option<(&str, Vec<&str>)> {
    let mut lines = text.lines();
    let heading = lines.by_ref().find_map(|l| l.strip_prefix("## "))?.trim();
    Some((heading, lines.take_while(|l| !l.starts_with("## ")).collect()))
}

/// Plain text for the version picker: drops Markdown emphasis and turns
/// headings into plain lines, capped so a huge release body stays readable.
pub(crate) fn plain_notes(text: &str) -> Option<String> {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim_end();
        let line = line.trim_start_matches('#').trim_start();
        let line = line.replace("**", "").replace('`', "");
        if line.is_empty() && (out.is_empty() || out.ends_with("\n\n")) {
            continue;
        }
        if out.len() + line.len() > MAX_NOTES_SHOWN {
            out.push('…');
            break;
        }
        out.push_str(&line);
        out.push('\n');
    }
    let out = out.trim().to_owned();
    (!out.is_empty()).then_some(out)
}

/// What a package changes: the top section of VI-CHANGELOG.md, then the
/// engine release title and its section headings from CHANGELOG.md.
pub(crate) fn package_notes(file: File) -> Option<String> {
    let mut archive = ZipArchive::new(file).ok()?;
    let mut out = Vec::new();
    if let Some(text) = member_text(&mut archive, NOTES)
        && let Some((heading, body)) = top_section(&text)
    {
        out.push(heading.to_owned());
        out.extend(body.into_iter().filter(|l| !l.trim().is_empty()).map(str::to_owned));
        out.push(String::new());
    }
    if let Some(text) = member_text(&mut archive, "CHANGELOG.md")
        && let Some((heading, body)) = top_section(&text)
    {
        out.push(format!("Engine: VODKA {}", heading.replacen(" - ", " — ", 1)));
        out.extend(body.into_iter().filter_map(|l| l.strip_prefix("### ")).map(|h| format!("- {}", h.trim())));
    }
    plain_notes(&out.join("\n"))
}

/// What a picked ZIP would install, shown before anything changes.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ZipUpdate {
    pub version: Option<String>,
    pub build: String,
    pub current_version: String,
    pub installed_build: Option<String>,
    pub checksum: &'static str,
    pub shaders: usize,
    /// VI.exe differs from the installed one, so the first start re-checks shaders.
    pub runtime_changed: bool,
    pub launcher_changed: bool,
    pub notes: Option<String>,
}

fn differs(bytes: &[u8], installed: &Path) -> bool {
    fs::read(installed).map_or(true, |old| old != bytes)
}

/// The old launcher can still be running when the new one starts. Retry
/// cleanup on the next launch, without treating arbitrary .old files as ours.
pub fn cleanup_old_launcher() {
    if let Ok(exe) = std::env::current_exe() {
        cleanup_backup(&append_suffix(&exe, ".old"));
    }
}

fn cleanup_backup(path: &Path) {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.is_file()
        && meta.len() <= MAX_RELEASE_MEMBER
        && let Ok(bytes) = fs::read(path)
        && launcher_backup(&bytes)
    {
        let _ = fs::remove_file(path);
    }
}

// A suffix alone does not prove this is an update artifact. The runtime
// also carries a build ID, so require the launcher's config filename as well.
fn launcher_backup(bytes: &[u8]) -> bool {
    const CONFIG: &[u8] = b"launcher-config.json";
    build_stamp(bytes).is_ok() && bytes.windows(CONFIG.len()).any(|word| word == CONFIG)
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

/// Product version from the launcher's VS_FIXEDFILEINFO.
fn exe_version(exe: &[u8]) -> Option<String> {
    const MARK: &[u8] = b"VI-VERSION:";
    if let Some(at) = exe.windows(MARK.len()).position(|w| w == MARK) {
        let tail = &exe[at + MARK.len()..];
        if let Some(end) = tail.iter().take(32).position(|&b| b == b';') {
            let version = &tail[..end];
            if !version.is_empty() && version.iter().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')) {
                return std::str::from_utf8(version).ok().map(str::to_owned);
            }
        }
    }
    const SIGNATURE: [u8; 4] = 0xFEEF04BD_u32.to_le_bytes();
    let at = exe.windows(4).position(|w| w == SIGNATURE)?;
    let word = |offset: usize| Some(u32::from_le_bytes(exe.get(at + offset..at + offset + 4)?.try_into().ok()?));
    let (ms, ls) = (word(8)?, word(12)?);
    Some(format!("{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16))
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

// A SHA256SUMS.txt beside the ZIP, as published with every build, must
// agree with it. Without one the archive is still fully validated below.
fn check_sums(zip: &Path) -> Result<&'static str> {
    let Some(sums) = zip.parent().map(|dir| dir.join("SHA256SUMS.txt")).filter(|p| p.is_file()) else {
        return Ok("none");
    };
    let name = zip.file_name().and_then(|n| n.to_str()).context("Invalid ZIP name")?;
    let listed = fs::read_to_string(&sums)?
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, file)| file.trim().trim_start_matches('*') == name)
        .map(|(hash, _)| hash.to_ascii_lowercase());
    let Some(expected) = listed else {
        return Ok("none");
    };
    let actual = sha256_file(zip)?;
    ensure!(
        actual == expected,
        "{name} does not match SHA256SUMS.txt beside it (expected {expected}, got {actual}). Download it again."
    );
    Ok("verified")
}

// Restrict shader-pack extraction to an explicit allowlist of plain-text
// declaration extensions. shader_inventory also requires a matching DXIL.
fn update_shader_name(name: &str) -> bool {
    let Some(ext) = crate::pcsetup::shaders::shader_extension(name) else {
        return false;
    };
    !name.bytes().any(|b| b.is_ascii_uppercase())
        && matches!(
            ext,
            "dxil" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs" | "uavs" | "samplers"
                | "roots" | "bindings" | "meta" | "manifest" | "json" | "toml" | "txt" | "cfg"
        )
}

/// Relative path allowed to be extracted from a VI Launcher package.
/// Never touches `data/`, `cache/`, runtime DLL folders, `launcher-config.json`, or game files.
fn allowed_release_entry(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./");
    if trimmed.is_empty() || trimmed.ends_with('/') {
        return None;
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    let mut iter = clean.components();
    let first = iter.next()?.as_os_str().to_str()?;
    let second = iter.next();
    match (first, second) {
        (CORE_EXE | LAUNCHER_EXE | "LICENSE" | "README.md" | "CHANGELOG.md" | NOTES, None) => Some(clean),
        ("linux", Some(file))
            if iter.next().is_none()
                && matches!(file.as_os_str().to_str()?, "setup.sh" | "run.sh" | "common.sh" | "README.md") =>
        {
            Some(clean)
        }
        ("scripts", Some(file))
            if iter.next().is_none()
                && matches!(file.as_os_str().to_str()?, "get-runtimes.ps1" | "block-network.ps1") =>
        {
            Some(clean)
        }
        ("licenses", Some(file))
            if iter.next().is_none()
                && matches!(
                    file.as_os_str().to_str()?,
                    "Archivo-OFL.txt"
                        | "D3D12MA-LICENSE.txt"
                        | "D3D12MA-NOTICES.txt"
                        | "NIS-LICENSE.txt"
                        | "VI-Ultrawide-CREDITS.txt"
                ) =>
        {
            Some(clean)
        }
        ("shader-replace", Some(file)) => {
            let name = file.as_os_str().to_str()?;
            if name == "nvidia-od" {
                let nested = iter.next()?.as_os_str().to_str()?;
                if Path::new(crate::pcsetup::SHADOW_OD).file_name()? != nested {
                    return None;
                }
            } else if !update_shader_name(name) {
                return None;
            }
            iter.next().is_none().then_some(clean)
        }
        _ => None,
    }
}

// Inspect the incoming package, never the running launcher's list: older and
// newer builds legitimately ship different shader sets.
fn shader_inventory(file: File) -> Result<BTreeSet<PathBuf>> {
    let mut archive = ZipArchive::new(file)?;
    let mut names = BTreeSet::new();
    for i in 0..archive.len() {
        let member = archive.by_index_raw(i)?;
        let name = member.name().replace('\\', "/");
        let name = name.trim_start_matches("./");
        if member.is_dir() || !name.starts_with("shader-replace/") {
            continue;
        }
        let path = allowed_release_entry(name)
            .with_context(|| format!("Unsupported shader file {name}. Extract the complete package manually."))?;
        let rel = path.strip_prefix("shader-replace")?;
        ensure!(member.size() != 0 && name == name.to_ascii_lowercase(), "Invalid shader file {name}");
        names.insert(rel.to_owned());
    }
    ensure!(!names.is_empty(), "Package is missing shader-replace");
    for name in &names {
        let dxil = Path::new(name.file_name().context("Missing shader name")?).with_extension("dxil");
        ensure!(names.contains(&dxil), "Orphaned shader file {}", name.display());
    }
    Ok(names)
}

// As in install::Journal, restoring must not clobber a file that arrived
// during restart.
fn restore_shader(saved: &Path, dest: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        use windows::{Win32::Storage::FileSystem::MoveFileW, core::HSTRING};
        // SAFETY: both nul-terminated path strings live until the call returns.
        unsafe { MoveFileW(&HSTRING::from(saved.as_os_str()), &HSTRING::from(dest.as_os_str())) }?;
    }
    #[cfg(not(windows))]
    fs::hard_link(saved, dest)?;
    Ok(())
}

// The journal has already retired known release shaders. Move remaining
// pack-shaped files from other versions out of the search path, keeping
// them recoverable. Failure here or in restart rolls back the outer journal.
fn restart_with_clean_pack(root: &Path, incoming: &BTreeSet<PathBuf>, restart: impl FnOnce() -> Result<()>) -> Result<()> {
    let dir = root.join("shader-replace");
    let mut stale = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let rel = PathBuf::from(entry.file_name());
        let lower = rel.to_string_lossy().to_ascii_lowercase();
        if !incoming.contains(Path::new(&lower))
            && (crate::pcsetup::release_shader_name(&lower)
                || rel.to_str().is_some_and(update_shader_name)
                || lower == ".shader-pack-version")
            && entry.file_type()?.is_file()
        {
            stale.push(rel);
        }
    }
    let od = Path::new(crate::pcsetup::SHADOW_OD);
    if !incoming.contains(od) {
        let parent = dir.join("nvidia-od");
        if parent.try_exists()? {
            let meta = fs::symlink_metadata(&parent)?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                ensure!(meta.file_attributes() & 0x400 == 0, "Linked nvidia-od directory");
            }
            ensure!(meta.is_dir(), "Invalid nvidia-od directory");
            if dir.join(od).try_exists()? && fs::symlink_metadata(dir.join(od))?.is_file() {
                stale.push(od.to_owned());
            }
        }
    }
    if stale.is_empty() {
        return restart();
    }
    let backup = tempfile::Builder::new().prefix("vodka-previous-shaders-").tempdir_in(root)?;
    if stale.iter().any(|p| p == od) {
        fs::create_dir(backup.path().join("nvidia-od"))?;
    }
    let mut moved = Vec::new();
    let result = (|| {
        for rel in &stale {
            fs::rename(dir.join(rel), backup.path().join(rel))
                .with_context(|| format!("Moving stale shader {}", rel.display()))?;
            moved.push(rel);
        }
        restart()
    })();
    if let Err(error) = result {
        let mut failed = false;
        for rel in moved.into_iter().rev() {
            if restore_shader(&backup.path().join(rel), &dir.join(rel)).is_err() {
                failed = true;
            }
        }
        if failed {
            bail!("{error:#}. Previous shaders retained in {}", backup.keep().display());
        }
        return Err(error);
    }
    let _ = backup.keep();
    Ok(())
}

fn open_zip(zip: &Path) -> Result<File> {
    ensure!(
        zip.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")),
        "Choose the VI Launcher ZIP (VI-Launcher-v…-win64.zip)"
    );
    let file = File::open(zip).with_context(|| format!("Opening {}", zip.display()))?;
    let meta = file.metadata()?;
    ensure!(meta.is_file() && meta.len() <= MAX_RELEASE_ZIP, "{} is not a VI Launcher package", zip.display());
    Ok(file)
}

// Official VODKA packages carry the upstream launcher. Installing one would
// replace VI Launcher, so point at the build workflow instead.
fn reject_upstream(file: File) -> Result<()> {
    let archive = ZipArchive::new(file).context("Not a readable ZIP archive")?;
    let names: Vec<String> = archive.file_names().map(|n| n.trim_start_matches("./").to_ascii_lowercase()).collect();
    let has = |name: &str| names.iter().any(|n| n == name);
    if has("vodka-launcher.exe") && !has(&LAUNCHER_EXE.to_ascii_lowercase()) {
        bail!(
            "This is an official VODKA package, not a VI Launcher build. Build VI Launcher from it first (GitHub Actions → Build from source), then pick that ZIP."
        );
    }
    ensure!(
        has(&LAUNCHER_EXE.to_ascii_lowercase()) && has(&CORE_EXE.to_ascii_lowercase()),
        "This ZIP does not contain {LAUNCHER_EXE} and {CORE_EXE}"
    );
    Ok(())
}

fn prepare(zip: &Path, core_exe: &Path) -> Result<(ZipUpdate, install::Package, BTreeSet<PathBuf>)> {
    let checksum = check_sums(zip)?;
    reject_upstream(open_zip(zip)?)?;
    let package = install::unpack(open_zip(zip)?)?;
    let shaders = shader_inventory(open_zip(zip)?)?;
    let launcher = package.launcher();
    let build = build_stamp(package.core())
        .context("The VI.exe in this ZIP has no build ID")?;
    ensure!(
        build == build_stamp(launcher).context("The launcher in this ZIP has no build ID")?,
        "VI.exe and VI-Launcher.exe in this ZIP come from different builds"
    );
    let build = std::str::from_utf8(build)?.trim_end_matches(';').to_owned();
    let info = ZipUpdate {
        version: exe_version(launcher),
        build,
        current_version: display_version(),
        installed_build: installed_build_id(core_exe),
        checksum,
        shaders: shaders.len(),
        runtime_changed: differs(package.core(), core_exe),
        launcher_changed: std::env::current_exe().map_or(true, |exe| differs(launcher, &exe)),
        notes: package_notes(open_zip(zip)?),
    };
    Ok((info, package, shaders))
}

/// Validate a picked ZIP without changing anything.
pub fn inspect_zip(zip: &Path, core_exe: &Path) -> Result<ZipUpdate> {
    Ok(prepare(zip, core_exe)?.0)
}

fn install_root(core_exe: &Path) -> Result<PathBuf> {
    crate::config::validate_path("larpExe", core_exe)?;
    Ok(core_exe
        .parent()
        .filter(|dir| dir.is_absolute() && dir.is_dir())
        .context("Could not determine the VI install folder")?
        .canonicalize()?)
}

/// Install a picked ZIP over the current install and restart. Files are
/// staged and journaled first, so any failure puts the old build back.
pub fn install_zip_and_restart(app: &AppHandle, base: &Path, core_exe: &Path, zip: &Path) -> Result<ZipUpdate> {
    let (info, package, shaders) = prepare(zip, core_exe)?;
    let root = install_root(core_exe)?;
    let current = std::env::current_exe().context("Locating the running launcher")?;
    let transaction = begin_file_transaction()?;
    crate::save_import::before_update(base, info.version.as_deref().unwrap_or(&info.build))
        .context("Backing up saves before installing the update")?;
    // Keep the build being replaced so it can be rolled back offline. A failed
    // copy must not block the update itself.
    if let Err(error) = history::snapshot(base, &root) {
        eprintln!("Could not save the installed build for rollback: {error:#}");
    }
    {
        let _installation = crate::instance::lock_install_pair(&root, &current)?;
        install::apply(package, &root, Some(&current), |exe| {
            restart_with_clean_pack(&root, &shaders, || crate::instance::restart(app, exe))
        })?;
    }
    drop(transaction);
    app.exit(0);
    Ok(info)
}

// Claim either shutdown or a file transaction (save import) under one lock,
// so the launcher never closes halfway through moving saves.
#[derive(Default)]
struct CloseGate(std::sync::Mutex<bool>);

impl CloseGate {
    fn busy(&self) -> bool {
        matches!(self.0.try_lock(), Err(std::sync::TryLockError::WouldBlock))
    }

    fn begin_close(&self) -> bool {
        match self.0.try_lock() {
            Ok(mut closing) => {
                *closing = true;
                true
            }
            Err(std::sync::TryLockError::WouldBlock) => false,
            Err(std::sync::TryLockError::Poisoned(_)) => true,
        }
    }

    fn begin_transaction(&self) -> Result<std::sync::MutexGuard<'_, bool>> {
        let closing = self.0.try_lock().map_err(|_| anyhow!("Another file operation is in progress"))?;
        ensure!(!*closing, "VI Launcher is closing");
        Ok(closing)
    }
}

static CLOSE_GATE: CloseGate = CloseGate(std::sync::Mutex::new(false));

pub(crate) fn begin_file_transaction() -> Result<std::sync::MutexGuard<'static, bool>> {
    CLOSE_GATE.begin_transaction()
}

pub fn busy() -> bool {
    CLOSE_GATE.busy()
}

pub fn begin_close() -> bool {
    CLOSE_GATE.begin_close()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_blocks_new_file_transactions() {
        let gate = CloseGate::default();
        assert!(gate.begin_close());
        assert!(gate.begin_transaction().is_err());
    }

    #[test]
    fn close_waits_for_a_running_transaction() {
        let gate = CloseGate::default();
        {
            let _guard = gate.begin_transaction().unwrap();
            assert!(!gate.begin_close());
        }
        assert!(gate.begin_close());
    }

    #[test]
    fn build_stamp_needs_one_consistent_id() {
        let one = b"MZ..VODKA-BUILD-ID:123456789abc-20261212000000;..";
        assert_eq!(build_stamp(one).unwrap(), b"123456789abc-20261212000000;");
        assert!(build_stamp(b"MZ no stamp").is_err());
        assert!(build_stamp(b"ZM..VODKA-BUILD-ID:123456789abc-20261212000000;").is_err());
        let two = b"MZ VODKA-BUILD-ID:123456789abc-20261212000000; VODKA-BUILD-ID:223456789abc-20261212000000;";
        assert!(build_stamp(two).is_err());
    }

    fn exe(build: &str, version: (u16, u16, u16)) -> Vec<u8> {
        let mut bytes = b"MZ ".to_vec();
        bytes.extend_from_slice(format!("VODKA-BUILD-ID:{build};").as_bytes());
        bytes.extend_from_slice(&0xFEEF04BD_u32.to_le_bytes());
        bytes.extend_from_slice(&0x0001_0000_u32.to_le_bytes());
        bytes.extend_from_slice(&(u32::from(version.0) << 16 | u32::from(version.1)).to_le_bytes());
        bytes.extend_from_slice(&(u32::from(version.2) << 16).to_le_bytes());
        bytes.extend_from_slice(b" launcher-config.json");
        bytes
    }

    fn write_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    const BUILD: &str = "0123456789ab-20261215000000";

    #[test]
    fn release_entries_never_touch_user_state() {
        for ok in ["VI.exe", "VI-Launcher.exe", "README.md", "scripts/get-runtimes.ps1", "scripts/block-network.ps1",
            "linux/run.sh", "shader-replace/0123456789abcdef.compute.dxil", "./LICENSE"] {
            assert!(allowed_release_entry(ok).is_some(), "{ok}");
        }
        for bad in ["launcher-config.json", "data/settings.ini", "cache/x", "dlss/nvngx_dlss.dll", "mods/a.dll",
            "../VI.exe", "scripts/evil.ps1", "shader-replace/a.exe", "shader-replace/0123456789ABCDEF.compute.dxil",
            "vodka-launcher.exe", "C:/VI.exe"] {
            assert!(allowed_release_entry(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn reads_the_launcher_version() {
        assert_eq!(exe_version(&exe(BUILD, (0, 7, 3))).as_deref(), Some("0.7.3"));
        assert_eq!(exe_version(b"MZ none"), None);
        assert_eq!(exe_version(b"MZ VI-VERSION:0.9.0-vi2; ...").as_deref(), Some("0.9.0-vi2"));
        assert!(VERSION_MARK.starts_with("VI-VERSION:") && DISPLAY_VERSION.ends_with(&format!("-vi{VI_REVISION}")));
        let package: serde_json::Value = serde_json::from_str(include_str!("../../package.json")).unwrap();
        assert_eq!(package["viRevision"].to_string(), VI_REVISION, "package.json viRevision");
    }

    #[test]
    fn inspects_a_vi_package_and_checks_sums_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("VI-Launcher-v0.7.4-win64.zip");
        let core = exe(BUILD, (0, 7, 4));
        let launcher = exe(BUILD, (0, 7, 4));
        let files: &[(&str, &[u8])] = &[
            ("VI.exe", &core),
            ("VI-Launcher.exe", &launcher),
            ("shader-replace/0123456789abcdef.compute.dxil", b"dxil"),
            ("shader-replace/0123456789abcdef.compute.views", b"views"),
        ];
        write_zip(&zip, files);
        let installed = dir.path().join("VI.exe");
        fs::write(&installed, exe("ba9876543210-20261214000000", (0, 7, 3))).unwrap();
        let info = inspect_zip(&zip, &installed).unwrap();
        assert_eq!(info.version.as_deref(), Some("0.7.4"));
        assert_eq!(info.build, BUILD);
        assert_eq!(info.installed_build.as_deref(), Some("ba9876543210-20261214000000"));
        assert_eq!((info.checksum, info.shaders), ("none", 2));

        let hash = sha256_file(&zip).unwrap();
        fs::write(dir.path().join("SHA256SUMS.txt"), format!("{hash}  VI-Launcher-v0.7.4-win64.zip\n")).unwrap();
        assert_eq!(inspect_zip(&zip, &installed).unwrap().checksum, "verified");
        fs::write(dir.path().join("SHA256SUMS.txt"), format!("{}  VI-Launcher-v0.7.4-win64.zip\n", "0".repeat(64))).unwrap();
        assert!(inspect_zip(&zip, &installed).unwrap_err().to_string().contains("SHA256SUMS"));
    }

    #[test]
    fn refuses_upstream_mismatched_or_incomplete_packages() {
        let dir = tempfile::tempdir().unwrap();
        let installed = dir.path().join("VI.exe");
        let zip = dir.path().join("pkg.zip");
        let core = exe(BUILD, (0, 7, 4));
        let other = exe("ffffffffffff-20261215000000", (0, 7, 4));
        let shader: &[(&str, &[u8])] = &[("shader-replace/0123456789abcdef.compute.dxil", b"dxil")];

        write_zip(&zip, &[("vodka.exe", &core), ("vodka-launcher.exe", &core), shader[0]]);
        assert!(inspect_zip(&zip, &installed).unwrap_err().to_string().contains("official VODKA"));

        write_zip(&zip, &[("VI.exe", &core), ("VI-Launcher.exe", &other), shader[0]]);
        assert!(inspect_zip(&zip, &installed).unwrap_err().to_string().contains("different builds"));

        write_zip(&zip, &[("VI.exe", &core), ("VI-Launcher.exe", &core)]);
        assert!(inspect_zip(&zip, &installed).is_err());

        let renamed = dir.path().join("pkg.txt");
        fs::copy(&zip, &renamed).unwrap();
        assert!(inspect_zip(&renamed, &installed).is_err());
    }

    #[test]
    fn startup_cleanup_only_removes_our_launcher_backups() {
        let dir = tempfile::tempdir().unwrap();
        let ours = dir.path().join("VI-Launcher.exe.old");
        let other = dir.path().join("notes.old");
        fs::write(&ours, exe(BUILD, (0, 7, 3))).unwrap();
        fs::write(&other, b"MZ unrelated").unwrap();
        cleanup_backup(&ours);
        cleanup_backup(&other);
        assert!(!ours.exists());
        assert!(other.exists());
    }
}
