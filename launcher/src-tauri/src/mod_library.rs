//! Mod library: audited mods VI installs with one click.
//!
//! The list lives in a catalog file (`catalog/mods.json`), built into VI. "Check for new mods"
//! fetches a newer copy from the `mod-library` branch of VI's own repository, so a mod can be
//! added without a new launcher build. Every mod is pinned to one release ZIP by size and
//! SHA-256. A ZIP comes from VI's repository when its licence allows that, from the author's
//! own GitHub release, or from the copy the player downloaded (found in Downloads or picked by
//! hand). Files go beside VI.exe; whatever they replace is backed up first and put back on
//! Remove.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use zip::ZipArchive;

use crate::config::Config;

const LIBRARY_BRANCH: &str = "mod-library";
const MANIFEST: &str = "installed.json";
const CATALOG_FILE: &str = "catalog.json";
const CATALOG_SCHEMA: &str = "vi.mod-catalog.v1";
const BUILT_IN: &str = include_str!("../catalog/mods.json");
const MAX_ZIP: u64 = 512 << 20;
const MAX_TOTAL: u64 = 2 << 30;
const MAX_CATALOG: u64 = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Files copied into place.
    Files,
    /// The mod ships its own installer; VI unpacks it and starts it.
    Installer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Need {
    /// ViceHook: Kerosene's, or VISE's.
    Vicehook,
    /// VISE beside VI.exe.
    Vise,
    /// No mods installed the plain ViceHook way (VISE replaces that loader).
    Clean,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    name: String,
    version: String,
    author: String,
    license: String,
    summary: String,
    zip: String,
    size: u64,
    sha256: String,
    /// Path on the library branch when the licence allows VI to host it.
    #[serde(default)]
    hosted: Option<String>,
    /// The author's own GitHub release asset.
    #[serde(default)]
    url: Option<String>,
    /// The author's release page, for the player.
    #[serde(default)]
    page: Option<String>,
    kind: Kind,
    /// ZIP path (a file, or a folder ending in `/`) → path beside VI.exe.
    #[serde(default)]
    files: Vec<(String, String)>,
    /// ZIP paths never installed: the mod's own online updaters.
    #[serde(default)]
    skip: Vec<String>,
    #[serde(default)]
    needs: Vec<Need>,
    /// VISE plugins go to VISE's plugins folder instead of `mods`.
    #[serde(default)]
    vise_plugin: bool,
    /// ViceHook mods: with VISE installed they go to its plugins folder, as VISE's own
    /// installer moves them, and VISE's ViceHook replaces the one Kerosene brings.
    #[serde(default)]
    vicehook_mod: bool,
    /// Installer kind: the script inside the ZIP and its arguments. `{core}` is VI's folder,
    /// `{exe}` is VI.exe.
    #[serde(default)]
    install: Vec<String>,
    #[serde(default)]
    uninstall: Vec<String>,
    /// Wait for the installer and report how it ended (for installers that ask nothing).
    #[serde(default)]
    wait: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Catalog {
    schema: String,
    revision: u32,
    mods: Vec<Entry>,
}

fn simple(text: &str, max: usize, extra: &str) -> bool {
    !text.is_empty()
        && text.len() <= max
        && text.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}

fn https_github(url: &str, releases: bool) -> bool {
    url.starts_with("https://github.com/")
        && (!releases || url.contains("/releases/download/"))
        && !url.contains("..")
        && url.chars().all(|c| c.is_ascii_graphic())
}

fn check_args(args: &[String], kind: &str) -> Result<()> {
    let (script, rest) = args.split_first().with_context(|| format!("no {kind} script"))?;
    let script = clean(script).with_context(|| format!("unsafe {kind} script path"))?;
    let lower = script.to_ascii_lowercase();
    ensure!(lower.ends_with(".bat") || lower.ends_with(".cmd"), "the {kind} script must be a .bat or .cmd");
    for arg in rest {
        ensure!(
            arg == "{core}" || arg == "{exe}" || (simple(arg, 40, "/_.=+-") && !arg.contains("..")),
            "unsafe {kind} argument: {arg}"
        );
    }
    Ok(())
}

impl Catalog {
    fn parse(text: &str) -> Result<Self> {
        let catalog: Catalog = serde_json::from_str(text).context("The mod list is not valid")?;
        catalog.check()?;
        Ok(catalog)
    }

    fn check(&self) -> Result<()> {
        ensure!(self.schema == CATALOG_SCHEMA, "Unknown mod list format {}", self.schema);
        let mut ids = BTreeSet::new();
        for e in &self.mods {
            let id = &e.id;
            ensure!(simple(id, 40, "-") && id.chars().all(|c| !c.is_ascii_uppercase()), "bad mod id {id}");
            ensure!(ids.insert(id.clone()), "mod {id} is listed twice");
            ensure!(simple(&e.version, 40, " ._+-"), "{id}: bad version");
            for text in [&e.name, &e.author, &e.license] {
                ensure!(!text.trim().is_empty() && text.len() <= 80, "{id}: bad name, author or licence");
            }
            ensure!(e.summary.len() <= 400, "{id}: summary too long");
            ensure!(simple(&e.zip, 120, " ._+-") && e.zip.to_ascii_lowercase().ends_with(".zip"), "{id}: bad ZIP name");
            ensure!(e.size > 0 && e.size <= MAX_ZIP, "{id}: bad size");
            ensure!(e.sha256.len() == 64 && e.sha256.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{id}: bad SHA-256");
            ensure!(e.hosted.is_none() || e.url.is_none(), "{id}: two download sources");
            if let Some(hosted) = &e.hosted {
                ensure!(clean(hosted).as_deref() == Some(hosted.as_str()), "{id}: bad library path");
            }
            if let Some(url) = &e.url {
                ensure!(https_github(url, true), "{id}: downloads only from GitHub releases");
            }
            if let Some(page) = &e.page {
                ensure!(https_github(page, false), "{id}: bad page");
            }
            match e.kind {
                Kind::Files => {
                    ensure!(!e.files.is_empty() && e.install.is_empty() && e.uninstall.is_empty(), "{id}: bad file list");
                    for (from, to) in &e.files {
                        ensure!(clean(from).is_some(), "{id}: bad source path {from}");
                        let target = clean(to).with_context(|| format!("{id}: bad target {to}"))?;
                        ensure!(from.ends_with('/') == to.ends_with('/'), "{id}: {from} and {to} differ in kind");
                        ensure!(!crate::vanilla::protected(&target), "{id}: may not write {to}");
                    }
                    ensure!(e.skip.iter().all(|s| clean(s).is_some()), "{id}: bad skip path");
                }
                Kind::Installer => {
                    ensure!(e.files.is_empty() && !e.vise_plugin && !e.vicehook_mod, "{id}: an installer lists no files");
                    check_args(&e.install, "install")?;
                    check_args(&e.uninstall, "uninstall")?;
                }
            }
        }
        Ok(())
    }

    fn entry(&self, id: &str) -> Result<&Entry> {
        self.mods.iter().find(|e| e.id == id).with_context(|| format!("{id} is not in the mod library"))
    }
}

fn built_in() -> Catalog {
    Catalog::parse(BUILT_IN).expect("the built-in mod list is checked by tests")
}

/// The newest valid mod list: the one built into VI, or a newer one fetched before.
fn catalog(base: &Path) -> Catalog {
    let built = built_in();
    fs::read_to_string(library_dir(base).join(CATALOG_FILE))
        .ok()
        .and_then(|text| Catalog::parse(&text).ok())
        .filter(|c| c.revision > built.revision)
        .unwrap_or(built)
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

/// Every file the library installed, for Remove all mods.
pub(crate) fn installed_files(base: &Path) -> Vec<String> {
    read_manifest(base).into_values().flat_map(|i| i.files).collect()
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
    id: String,
    name: String,
    version: String,
    author: String,
    license: String,
    summary: String,
    zip: String,
    size: u64,
    /// "github" (VI's repository), "web" (the author's GitHub release) or "zip".
    source: &'static str,
    page: Option<String>,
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

/// Kerosene's own ViceHook in `mods`, the plain (non-VISE) way.
fn plain_vicehook(core: &Path) -> bool {
    core.join("mods").join("ViceHook.dll").is_file()
}

fn has_vicehook(core: &Path, manifest: &BTreeMap<String, Installed>) -> bool {
    manifest.contains_key("kerosene") || plain_vicehook(core) || has_vise(core)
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
    let plain = core.as_deref().is_some_and(plain_vicehook);
    let candidates = downloads.map(zips_in).unwrap_or_default();
    catalog(base)
        .mods
        .into_iter()
        .map(|e| {
            let record = manifest.get(&e.id);
            LibraryMod {
                source: if e.hosted.is_some() {
                    "github"
                } else if e.url.is_some() {
                    "web"
                } else {
                    "zip"
                },
                installer: e.kind == Kind::Installer,
                installed: record.map(|i| i.version.clone()),
                // Installed the plain way before VISE came: Reinstall moves it into VISE's plugins.
                relayout: vise
                    && e.vicehook_mod
                    && record.is_some_and(|i| i.files.iter().any(|f| f.starts_with("mods/"))),
                found: if e.hosted.is_some() || e.url.is_some() { None } else { find_zip(&e, &candidates) },
                missing: e
                    .needs
                    .iter()
                    .filter_map(|need| match need {
                        Need::Vicehook => (!vicehook).then_some("Kerosene (ViceHook)"),
                        Need::Vise => (!vise).then_some("VISE"),
                        Need::Clean => (plain && record.is_none()).then_some("Remove all mods first"),
                    })
                    .collect(),
                id: e.id,
                name: e.name,
                version: e.version,
                author: e.author,
                license: e.license,
                summary: e.summary,
                zip: e.zip,
                size: e.size,
                page: e.page,
            }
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

/// GitHub serves release files from its own download hosts; nothing else is followed.
fn github_client(timeout: Duration) -> Result<reqwest::blocking::Client> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        let ok = attempt.previous().len() < 5
            && attempt.url().scheme() == "https"
            && attempt
                .url()
                .host_str()
                .is_some_and(|h| h == "github.com" || h.ends_with(".githubusercontent.com"));
        if ok { attempt.follow() } else { attempt.stop() }
    });
    Ok(reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(policy)
        .connect_timeout(Duration::from_secs(15))
        .timeout(timeout)
        .user_agent("VI Launcher")
        .build()?)
}

fn library_url(path: &str) -> String {
    format!("https://raw.githubusercontent.com/{}/{LIBRARY_BRANCH}/{path}", crate::updater::github::REPO)
}

fn download(base: &Path, e: &Entry) -> Result<PathBuf> {
    let url = match (&e.hosted, &e.url) {
        (Some(hosted), _) => library_url(hosted),
        (None, Some(url)) => url.clone(),
        (None, None) => bail!("Choose the {} ZIP you downloaded from its author.", e.name),
    };
    let dir = library_dir(base).join("downloads");
    fs::create_dir_all(&dir)?;
    let path = dir.join(&e.zip);
    if path.is_file() && check_zip(e, &path).is_ok() {
        return Ok(path);
    }
    let mut response = github_client(Duration::from_secs(3600))?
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

/// Fetches the newest mod list from VI's repository. Returns what happened, for the player.
pub fn refresh(base: &Path) -> Result<String> {
    let mut response = github_client(Duration::from_secs(60))?
        .get(library_url(CATALOG_FILE))
        .send()
        .context("Could not reach GitHub")?
        .error_for_status()
        .context("GitHub has no mod list")?;
    let mut text = String::new();
    (&mut response).take(MAX_CATALOG + 1).read_to_string(&mut text)?;
    ensure!(text.len() as u64 <= MAX_CATALOG, "The mod list is too large");
    let fetched = Catalog::parse(&text)?;
    let current = catalog(base);
    if fetched.revision <= current.revision {
        return Ok(format!("The mod list is up to date ({} mods).", current.mods.len()));
    }
    let known: BTreeSet<_> = current.mods.iter().map(|e| e.id.clone()).collect();
    let new: Vec<_> = fetched.mods.iter().filter(|e| !known.contains(&e.id)).map(|e| e.name.clone()).collect();
    let dir = library_dir(base);
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!("{CATALOG_FILE}.new"));
    fs::write(&tmp, &text)?;
    fs::rename(&tmp, dir.join(CATALOG_FILE))?;
    Ok(if new.is_empty() {
        format!("The mod list is updated ({} mods).", fetched.mods.len())
    } else {
        format!("New in the mod list: {}.", new.join(", "))
    })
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
    if e.skip.iter().any(|s| if s.ends_with('/') { name.starts_with(s.as_str()) } else { name == s }) {
        return None;
    }
    e.files.iter().find_map(|(from, to)| {
        if from.ends_with('/') {
            name.strip_prefix(from.as_str()).filter(|rest| !rest.is_empty()).map(|rest| format!("{to}{rest}"))
        } else {
            (name == from).then(|| to.clone())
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
        ensure!(!crate::vanilla::protected(&to), "{} would replace {to}", e.zip);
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
    let list = catalog(base);
    let e = list.entry(id)?;
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let mut manifest = read_manifest(base);
    if e.needs.contains(&Need::Clean) && plain_vicehook(&core) && !manifest.contains_key(&e.id) {
        bail!("Remove all mods first: {} replaces Kerosene's own ViceHook. Then install your mods again.", e.name);
    }
    let zip = match zip {
        Some(path) => {
            check_zip(e, path)?;
            path.to_path_buf()
        }
        None => download(base, e)?,
    };
    ensure!(fs::metadata(&zip)?.len() <= MAX_ZIP, "{} is larger than VI allows", e.zip);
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
    let backups = library_dir(base).join("backups").join(&e.id);
    let previous = manifest.remove(&e.id).unwrap_or_default();
    let mut record = Installed {
        version: e.version.clone(),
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
    let mut old_dirs: Vec<_> = previous
        .dirs
        .iter()
        .filter(|d| !record.files.iter().any(|f| f.starts_with(&format!("{d}/"))))
        .cloned()
        .collect();
    old_dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for dir in &old_dirs {
        if fs::remove_dir(core.join(native(dir))).is_ok() || !core.join(native(dir)).exists() {
            record.dirs.retain(|d| d != dir);
        }
    }
    record.dirs.sort();
    record.dirs.dedup();
    manifest.insert(e.id.clone(), record);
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
    let dir = base.join("mod-installers").join(format!("{}-{}", e.id, e.version.replace(' ', "_")));
    let script = clean(&e.install[0]).context("installer script")?;
    if !dir.join(native(&script)).is_file() {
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
    let outcome = run_script(&dir, &e.install, core, e.wait)?;
    if outcome.is_some_and(|code| code != 0) {
        bail!("{}'s installer stopped with code {}. Nothing was recorded; close the game and try again.", e.name, outcome.unwrap_or_default());
    }
    manifest.insert(
        e.id.clone(),
        Installed { version: e.version.clone(), installer: Some(dir), ..Default::default() },
    );
    write_manifest(base, manifest)?;
    Ok(if e.wait {
        format!("{} {} is installed.", e.name, e.version)
    } else {
        format!("{}'s installer is open. Answer its questions in that window.", e.name)
    })
}

#[cfg_attr(not(windows), allow(dead_code))]
fn exe_name(core: &Path) -> &'static str {
    if core.join("VI.exe").is_file() { "VI.exe" } else { "vodka.exe" }
}

/// The installer's arguments with `{core}` and `{exe}` filled in.
#[cfg_attr(not(windows), allow(dead_code))]
fn script_args(args: &[String], core: &Path) -> Vec<std::ffi::OsString> {
    args[1..]
        .iter()
        .map(|a| match a.as_str() {
            "{core}" => core.as_os_str().to_owned(),
            "{exe}" => core.join(exe_name(core)).into_os_string(),
            other => other.into(),
        })
        .collect()
}

/// Starts a mod's own script in a console window. With `wait`, returns its exit code.
#[cfg(windows)]
fn run_script(dir: &Path, args: &[String], core: &Path, wait: bool) -> Result<Option<i32>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let script = dir.join(native(&clean(&args[0]).context("script path")?));
    ensure!(script.is_file(), "{} is missing", script.display());
    let mut child = std::process::Command::new(std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into()))
        .arg("/c")
        .arg(&script)
        .args(script_args(args, core))
        .current_dir(script.parent().unwrap_or(dir))
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .with_context(|| format!("Starting {}", script.display()))?;
    if !wait {
        return Ok(None);
    }
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status.code().unwrap_or(-1)));
        }
        ensure!(started.elapsed() < Duration::from_secs(600), "{} did not finish in 10 minutes", script.display());
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(not(windows))]
fn run_script(dir: &Path, args: &[String], _core: &Path, _wait: bool) -> Result<Option<i32>> {
    bail!("Run {} yourself in Wine", dir.join(&args[0]).display())
}

/// Removes a mod VI installed and puts back what it replaced.
pub fn remove(base: &Path, config: &Config, id: &str) -> Result<String> {
    let list = catalog(base);
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let mut manifest = read_manifest(base);
    let e = list.entry(id).ok();
    let name = e.map_or(id, |e| e.name.as_str()).to_owned();
    let record = manifest.remove(id).with_context(|| format!("VI did not install {name}"))?;
    if let Some(dir) = &record.installer {
        let e = e.context("This mod is no longer in the mod list; run its uninstaller yourself")?;
        let code = run_script(dir, &e.uninstall, &core, e.wait)?;
        if code.is_some_and(|c| c != 0 && !(e.id == "vise" && c == 4)) {
            bail!("{}'s uninstaller stopped with code {}. Close the game and try again.", e.name, code.unwrap_or_default());
        }
        write_manifest(base, &manifest)?;
        return Ok(if e.wait {
            format!("{} is removed.", e.name)
        } else {
            format!("{}'s uninstaller is open. Answer its questions in that window.", e.name)
        });
    }
    let backups = library_dir(base).join("backups").join(id);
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
    Ok(format!("{name} is removed. Files it had replaced are back."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::write::SimpleFileOptions;

    #[test]
    fn built_in_catalog_is_valid() {
        let c = built_in();
        assert!(c.mods.len() >= 8);
        assert!(c.entry("vi-emotes").unwrap().url.is_some());
        assert_eq!(c.entry("vise").unwrap().kind, Kind::Installer);
    }

    #[test]
    fn catalog_rejects_unsafe_entries() {
        let good = built_in();
        let with = |change: &dyn Fn(&mut Entry)| {
            let mut c = good.clone();
            change(&mut c.mods[0]);
            Catalog::parse(&serde_json::to_string(&c).unwrap())
        };
        assert!(with(&|_| {}).is_ok());
        assert!(with(&|e| e.url = Some("https://evil.example/x.zip".into())).is_err());
        assert!(with(&|e| { e.hosted = None; e.url = Some("https://github.com/a/b/raw/x.zip".into()) }).is_err());
        assert!(with(&|e| e.files.push(("a.dll".into(), "VI.exe".into()))).is_err());
        assert!(with(&|e| e.files.push(("a.dll".into(), "../x.dll".into()))).is_err());
        assert!(with(&|e| e.files.push(("a/".into(), "scripts/block-network.ps1".into()))).is_err());
        assert!(with(&|e| e.sha256 = "ABC".into()).is_err());
        assert!(with(&|e| e.id = "Bad Id".into()).is_err());
        let mut c = good.clone();
        let vise = c.mods.iter_mut().find(|e| e.id == "vise").unwrap();
        vise.install.push("& del C:\\".into());
        assert!(Catalog::parse(&serde_json::to_string(&c).unwrap()).is_err());
        let mut c = good.clone();
        c.mods.push(c.mods[0].clone());
        assert!(Catalog::parse(&serde_json::to_string(&c).unwrap()).is_err());
        assert!(Catalog::parse(r#"{"schema":"vi.mod-catalog.v1","revision":2,"mods":[],"extra":1}"#).is_err());
    }

    #[test]
    fn a_newer_fetched_catalog_wins() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path();
        assert_eq!(catalog(base).revision, built_in().revision);
        let mut newer = built_in();
        newer.revision += 1;
        newer.mods.retain(|e| e.id != "tamed");
        fs::create_dir_all(library_dir(base)).unwrap();
        fs::write(library_dir(base).join(CATALOG_FILE), serde_json::to_string(&newer).unwrap()).unwrap();
        assert!(catalog(base).entry("tamed").is_err());
        // An older or broken copy is ignored.
        fs::write(library_dir(base).join(CATALOG_FILE), "{").unwrap();
        assert!(catalog(base).entry("tamed").is_ok());
    }

    #[test]
    fn targets_follow_the_catalog_and_skip_updaters() {
        let c = built_in();
        let k = c.entry("kerosene").unwrap();
        assert_eq!(target(k, "bin/xinput1_4.dll").as_deref(), Some("xinput1_4.dll"));
        assert_eq!(target(k, "mods/Kerosene/items.txt").as_deref(), Some("mods/Kerosene/items.txt"));
        assert_eq!(target(k, "mods/Kerosene/update.bat"), None);
        assert_eq!(target(k, "mods/Kerosene/updater/install.bat"), None);
        assert_eq!(target(k, "install.bat"), None);
        assert_eq!(target(k, "sdl3/SDL3.dll"), None);
        let g = c.entry("gorevi-brutal-fistfights").unwrap();
        assert_eq!(
            target(g, "GoreVI+BrutalFistfights-FeedbackPatch/GoreVI.asi").as_deref(),
            Some("mods/GoreVI.asi")
        );
        let emotes = c.entry("vi-emotes").unwrap();
        assert_eq!(target(emotes, "scripts/lib/vi_emotes_list.luau").as_deref(), Some("scripts/lib/vi_emotes_list.luau"));
        assert_eq!(target(emotes, "README.md"), None);
        assert_eq!(clean("mods/../x"), None);
        assert_eq!(clean("C:/x"), None);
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
        let c = built_in();
        let e = c.entry("tamed").unwrap();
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
        assert_eq!(installed_files(&base), ["mods/TAMED.asi", "mods/TAMED/icons/a.png"]);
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
        let c = built_in();
        let e = c.entry("tamed").unwrap();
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
    fn vise_waits_for_a_clean_mods_folder() {
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("core");
        let base = root.path().join("base");
        fs::create_dir_all(core.join("mods")).unwrap();
        fs::write(core.join("VI.exe"), b"MZ").unwrap();
        fs::write(core.join("mods/ViceHook.dll"), b"MZ").unwrap();
        let mut config = Config::default();
        config.paths.larp_exe = core.join("VI.exe");
        let vise = list(&base, &config, None).into_iter().find(|m| m.id == "vise").unwrap();
        assert_eq!(vise.missing, ["Remove all mods first"]);
        assert!(install(&base, &config, "vise", None).unwrap_err().to_string().contains("Remove all mods first"));
        let emotes = list(&base, &config, None).into_iter().find(|m| m.id == "vi-emotes").unwrap();
        assert_eq!((emotes.source, emotes.missing.as_slice()), ("web", ["VISE"].as_slice()));
    }

    #[test]
    fn installer_arguments_name_vis_folder() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("VI.exe"), b"MZ").unwrap();
        let args: Vec<String> = ["x.cmd", "/install", "{core}", "{exe}"].map(String::from).to_vec();
        assert_eq!(
            script_args(&args, root.path()),
            ["/install".into(), root.path().as_os_str().to_owned(), root.path().join("VI.exe").into_os_string()]
        );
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
        for e in built_in().mods {
            let zip = dir.join(&e.zip);
            if !zip.is_file() {
                println!("{}: no ZIP here", e.id);
                continue;
            }
            check_zip(&e, &zip).unwrap();
            if e.kind == Kind::Files {
                let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
                let plan = plan(&e, &mut archive, false).unwrap();
                let tops: std::collections::BTreeSet<_> =
                    plan.iter().map(|(_, r)| r.split('/').take(2).collect::<Vec<_>>().join("/")).collect();
                println!("{}: {} files -> {:?}", e.id, plan.len(), tops);
            } else {
                let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
                assert!(archive.by_name(&e.install[0]).is_ok(), "{}: no {}", e.id, e.install[0]);
            }
        }
    }
}
