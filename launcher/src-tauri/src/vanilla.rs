//! Remove all mods: back to the vanilla game, and back again.
//!
//! Nothing is deleted. Every mod file beside VI.exe (the `mods` folder, mod loaders, VISE)
//! and the files Leonida Outfitters added to the game folder move into
//! `VI-mod-backups/<time>` beside VI.exe, with a record of where each came from. The core,
//! its runtimes, shaders, settings and saves stay. "Put mods back" moves them home again.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::config::Config;

const BACKUPS: &str = "VI-mod-backups";
const RECORD: &str = "vanilla.json";
const LEONIDA_STATE: &str = "WardrobeStudio-setup-state.json";

/// Loader and VISE files a mod setup leaves beside VI.exe. VI never ships any of them.
const ROOT_FILES: &[&str] = &[
    "xinput1_4.dll",
    "xinput1_4_orig.dll",
    "xinput1_3.dll",
    "xinput9_1_0.dll",
    "dinput8.dll",
    "version.dll",
    "winmm.dll",
    "dsound.dll",
    "winhttp.dll",
    "ViceHook.dll",
    "ViceHook.ini",
    "ViceHook.log",
    "ViceHookLoader.log",
    "vise_core.dll",
    "vise.ini",
    "vise.ini.bak",
    "vise.log",
    "vise-bundle.json",
    ".vise-install-manifest.json",
    ".vise-manage-manifest.json",
    ".vise-stage-manifest.json",
];
const ROOT_DIRS: &[&str] = &["plugins", "mods_disabled_external"];
/// VISE files outside its own folders (its uninstaller's list).
const VISE_FILES: &[&str] = &[
    "bin/ViceHook.dll",
    "bin/ViceHook.ini",
    "bin/xinput1_4.dll",
    "profiles/1.0.2.1.json",
    "profiles/natives.1.0.2.1.json",
    "profiles/natives.example.json",
    "profiles/schema.json",
    "scripts/reminder.luau",
    "scripts/vise_trainer.luau",
    "scripts/lib",
    "scripts/examples",
    "scripts/.data",
    "tools/vise-manage.py",
    "tools/vise-manage.ps1",
    "tools/vise-manage.sh",
];

#[derive(Default, Serialize, Deserialize)]
struct Moved {
    /// Where it was.
    from: PathBuf,
    /// Where it is now, inside the backup folder.
    to: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Record {
    core: PathBuf,
    #[serde(default)]
    game: Option<PathBuf>,
    moved: Vec<Moved>,
    /// Game files Leonida Outfitters had replaced, put back from its backup: overwritten on restore.
    #[serde(default)]
    originals: Vec<PathBuf>,
    /// The mod library's record of what it installed.
    #[serde(default)]
    library: Option<serde_json::Value>,
    #[serde(default)]
    library_backups: bool,
    /// The extra mods folder that was selected.
    #[serde(default)]
    mods_dir: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Mod files and folders beside VI.exe, by name.
    found: Vec<String>,
    /// The latest backup "Put mods back" restores.
    backup: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    message: String,
    /// Extra mods folder: cleared after Remove all, set again by Put back.
    mods_dir: Option<PathBuf>,
}

fn native(rel: &str) -> PathBuf {
    rel.split('/').collect()
}

/// A relative `/` path with only normal parts.
fn clean(rel: &str) -> Option<String> {
    let parts: Vec<_> = Path::new(&rel.replace('\\', "/"))
        .components()
        .map(|c| match c {
            Component::Normal(p) => p.to_str().filter(|p| !p.contains(':')).map(str::to_owned),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Never moved or written by a mod, whatever a manifest lists: VI itself and its runtimes.
pub(crate) fn protected(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    lower.ends_with(".exe")
        || ["sdl3.dll", "mfgunlocker.dll", "scripts/block-network.ps1", "scripts/get-runtimes.ps1"].contains(&lower.as_str())
        || lower.starts_with(&format!("{}/", BACKUPS.to_ascii_lowercase()))
        || lower.starts_with("shader-replace/")
}

/// Finds a file or folder by name, ignoring case, as Windows does.
fn find(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
    })
}

fn find_rel(core: &Path, rel: &str) -> Option<PathBuf> {
    let mut path = core.to_path_buf();
    for part in rel.split('/') {
        path = find(&path, part)?;
    }
    Some(path)
}

/// Everything beside VI.exe that belongs to a mod; `library` lists what the mod library installed.
fn mod_items(core: &Path, library: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(core.join("mods")) {
        out.extend(entries.flatten().map(|e| e.path()));
    }
    if let Ok(entries) = fs::read_dir(core) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let base = lower.strip_suffix(".off").or_else(|| lower.strip_suffix(".disabled")).unwrap_or(&lower);
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            let mod_file = !is_dir
                && (ROOT_FILES.iter().any(|f| f.eq_ignore_ascii_case(base)) || base.ends_with(".asi"));
            let mod_dir = is_dir && ROOT_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&name));
            if mod_file || mod_dir {
                out.push(entry.path());
            }
        }
    }
    let mut listed: Vec<String> = VISE_FILES.iter().map(|s| (*s).to_owned()).collect();
    listed.extend(vise_manifest_files(core));
    listed.extend(library.iter().cloned());
    for rel in listed {
        if let Some(rel) = clean(&rel).filter(|r| !protected(r))
            && let Some(path) = find_rel(core, &rel)
            && !out.iter().any(|o| path.starts_with(o))
        {
            out.push(path);
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Files VISE's installer and manager recorded beside VI.exe.
fn vise_manifest_files(core: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for name in [".vise-install-manifest.json", ".vise-manage-manifest.json"] {
        let Some(json) = fs::read(core.join(name)).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        else {
            continue;
        };
        if let Some(files) = json["installed_files"].as_array() {
            out.extend(files.iter().filter_map(|f| f.as_str().map(str::to_owned)));
        }
        if let Some(files) = json["files"].as_array() {
            out.extend(files.iter().filter_map(|f| f["path"].as_str().map(str::to_owned)));
        }
    }
    out
}

fn backups_root(core: &Path) -> PathBuf {
    core.join(BACKUPS)
}

/// The newest backup that still has something to put back.
fn latest(core: &Path) -> Option<(PathBuf, Record)> {
    let mut dirs: Vec<_> = fs::read_dir(backups_root(core)).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.into_iter().rev().find_map(|dir| {
        let record: Record = serde_json::from_slice(&fs::read(dir.join(RECORD)).ok()?).ok()?;
        record.moved.iter().any(|m| dir.join(native(&m.to)).exists()).then_some((dir, record))
    })
}

fn display(core: &Path, path: &Path) -> String {
    path.strip_prefix(core).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

pub fn status(base: &Path, config: &Config) -> Result<Status> {
    let core = crate::mods::core_dir(config)?;
    Ok(Status {
        found: mod_items(core, &crate::mod_library::installed_files(base)).iter().map(|p| display(core, p)).collect(),
        backup: latest(core).and_then(|(dir, _)| dir.file_name().map(|n| n.to_string_lossy().into_owned())),
    })
}

/// Moves a file or folder, across drives too.
fn move_path(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).with_context(|| format!("Creating {}", parent.display()))?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_all(from, to).with_context(|| format!("Copying {} to {}", from.display(), to.display()))?;
    if from.is_dir() { fs::remove_dir_all(from) } else { fs::remove_file(from) }
        .with_context(|| format!("Removing {}", from.display()))
}

fn copy_all(from: &Path, to: &Path) -> Result<()> {
    if from.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)?.flatten() {
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        fs::copy(from, to)?;
    }
    Ok(())
}

fn stamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}{month:02}{day:02}-{:02}{:02}{:02}-utc", rest / 3600, rest % 3600 / 60, rest % 60)
}

#[derive(Deserialize)]
struct LeonidaState {
    game: PathBuf,
    backup: PathBuf,
    installed: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    backed_up: BTreeMap<String, LeonidaBackup>,
    #[serde(default)]
    created_dirs: Vec<String>,
}

#[derive(Deserialize)]
struct LeonidaBackup {
    file: String,
}

/// Leonida Outfitters adds its clothes to the game folder: those files move into the backup,
/// and any game file it had replaced comes back from its own backup.
fn strip_game(core: &Path, dir: &Path, record: &mut Record) -> Result<()> {
    let Some(state) = find_rel(core, &format!("mods/{LEONIDA_STATE}")) else { return Ok(()) };
    let state: LeonidaState = serde_json::from_slice(&fs::read(&state)?).context("Reading Leonida Outfitters' install record")?;
    ensure!(state.game.is_absolute() && state.game.is_dir(), "Leonida Outfitters' game folder is missing");
    record.game = Some(state.game.clone());
    for lab in state.installed.keys() {
        let Some(rel) = lab.strip_prefix("<game>/").and_then(clean) else { continue };
        let path = state.game.join(native(&rel));
        if path.is_file() {
            let to = format!("game/{rel}");
            move_path(&path, &dir.join(native(&to)))?;
            record.moved.push(Moved { from: path.clone(), to });
        }
        if let Some(saved) = state.backed_up.get(lab) {
            let original = state.backup.join(&saved.file);
            if original.is_file() {
                fs::copy(&original, &path).with_context(|| format!("Putting back {}", path.display()))?;
                record.originals.push(path);
            }
        }
    }
    let mut dirs: Vec<_> = state.created_dirs.iter().filter_map(|d| d.strip_prefix("<game>/").and_then(clean)).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.len()));
    for rel in dirs {
        let _ = fs::remove_dir(state.game.join(native(&rel)));
    }
    Ok(())
}

/// Moves every mod out of the game. Returns what happened, for the player.
pub fn strip(base: &Path, config: &Config) -> Result<Outcome> {
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let items = mod_items(&core, &crate::mod_library::installed_files(base));
    let library_file = base.join("mod-library").join("installed.json");
    let library: Option<serde_json::Value> =
        fs::read(&library_file).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let library_used = library.as_ref().is_some_and(|v| v.as_object().is_some_and(|o| !o.is_empty()));
    if items.is_empty() && !library_used && config.paths.mods_dir.as_os_str().is_empty() {
        bail!("No mods found. The game is already vanilla.");
    }
    let dir = backups_root(&core).join(stamp());
    ensure!(!dir.exists(), "Wait a second and try again.");
    fs::create_dir_all(&dir)?;
    let mut record = Record { core: core.clone(), library, mods_dir: config.paths.mods_dir.clone(), ..Default::default() };
    let result = (|| -> Result<()> {
        // First: Leonida's game files, while its own backup is still in `mods`.
        strip_game(&core, &dir, &mut record)?;
        for path in &items {
            let rel = display(&core, path);
            let to = format!("core/{rel}");
            move_path(path, &dir.join(native(&to)))?;
            record.moved.push(Moved { from: path.clone(), to });
        }
        fs::create_dir_all(core.join("mods"))?;
        let library_backups = base.join("mod-library").join("backups");
        if library_backups.is_dir() {
            move_path(&library_backups, &dir.join("library-backups"))?;
            record.library_backups = true;
        }
        if library_used {
            fs::write(&library_file, b"{}")?;
        }
        Ok(())
    })();
    fs::write(dir.join(RECORD), serde_json::to_vec_pretty(&record)?)?;
    result?;
    let count = record.moved.len();
    Ok(Outcome {
        message: format!(
            "All mods are removed: {count} item(s) moved to {BACKUPS}\\{}. The game runs vanilla. Put mods back brings them home.",
            dir.file_name().unwrap_or_default().to_string_lossy()
        ),
        mods_dir: None,
    })
}

/// Puts back the mods of the latest backup. Files that are there again are left in the backup.
pub fn restore(base: &Path, config: &Config) -> Result<Outcome> {
    let core = crate::mods::core_dir(config)?.to_path_buf();
    let (dir, record) = latest(&core).context("There is no backup of removed mods")?;
    let inside = |p: &Path| p.starts_with(&core) || record.game.as_deref().is_some_and(|g| p.starts_with(g));
    let mut back = 0;
    let mut kept = Vec::new();
    for moved in &record.moved {
        let Some(to) = clean(&moved.to) else { continue };
        let saved = dir.join(native(&to));
        if !saved.exists() {
            continue;
        }
        ensure!(inside(&moved.from), "The backup names a path outside the game: {}", moved.from.display());
        if moved.from.exists() {
            if record.originals.contains(&moved.from) && moved.from.is_file() {
                fs::remove_file(&moved.from)?;
            } else {
                kept.push(display(&core, &moved.from));
                continue;
            }
        }
        move_path(&saved, &moved.from)?;
        back += 1;
    }
    let library_backups = base.join("mod-library").join("backups");
    if record.library_backups && dir.join("library-backups").is_dir() && !library_backups.exists() {
        move_path(&dir.join("library-backups"), &library_backups)?;
    }
    if let Some(serde_json::Value::Object(saved)) = &record.library {
        let file = base.join("mod-library").join("installed.json");
        let mut current: serde_json::Map<String, serde_json::Value> =
            fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for (id, entry) in saved {
            current.entry(id.clone()).or_insert_with(|| entry.clone());
        }
        fs::create_dir_all(file.parent().context("library folder")?)?;
        fs::write(&file, serde_json::to_vec_pretty(&current)?)?;
    }
    prune(&dir);
    if kept.is_empty() {
        let _ = fs::remove_file(dir.join(RECORD));
        let _ = fs::remove_dir(&dir);
        let _ = fs::remove_dir(backups_root(&core));
    }
    let mut message = format!("{back} mod item(s) are back.");
    if !kept.is_empty() {
        message.push_str(&format!(
            " {} stayed in {BACKUPS} because newer files are in their place: {}.",
            kept.len(),
            kept.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let mods_dir = (!record.mods_dir.as_os_str().is_empty() && record.mods_dir.is_dir()).then(|| record.mods_dir.clone());
    Ok(Outcome { message, mods_dir })
}

/// Removes empty folders left in a backup.
fn prune(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                prune(&entry.path());
                let _ = fs::remove_dir(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    #[test]
    fn strip_moves_every_mod_and_restore_brings_them_back() {
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("core");
        let game = root.path().join("game");
        let base = root.path().join("base");
        for keep in ["VI.exe", "VI-Launcher.exe", "SDL3.dll", "MFGUnlocker.dll", "scripts/block-network.ps1", "dlss/nvngx_dlss.dll", "shader-replace/a.dxil"] {
            write(&core.join(native(keep)), "vi");
        }
        for modded in [
            "xinput1_4.dll",
            "mods/Kerosene.asi",
            "mods/Kerosene/settings.ini",
            "mods/homestead.dll",
            "plugins/NativeQuit.asi",
            "vise_core.dll",
            "vise.ini",
            "scripts/lib/x.luau",
            "Loose.ASI",
            "dinput8.dll.off",
        ] {
            write(&core.join(native(modded)), "mod");
        }
        write(&game.join("pack/base/original.xml"), "game");
        write(&game.join("pack/wardrobe000/content.xml"), "leonida");
        write(&game.join("pack/base/replaced.xml"), "leonida version");
        write(&core.join("mods/WardrobeStudio-setup-backup/1/0"), "original");
        let state = serde_json::json!({
            "game": game, "backup": core.join("mods/WardrobeStudio-setup-backup/1"),
            "installed": {"<game>/pack/wardrobe000/content.xml": "h", "<game>/pack/base/replaced.xml": "h", "<mods>/rpf/data.rpf": "h"},
            "backed_up": {"<game>/pack/base/replaced.xml": {"file": "0", "sha256": "x"}},
            "created_dirs": ["<game>/pack/wardrobe000"],
        });
        write(&core.join("mods").join(LEONIDA_STATE), &state.to_string());
        write(&base.join("mod-library/installed.json"), r#"{"kerosene":{"version":"1","files":[],"backups":[]}}"#);
        write(&base.join("mod-library/backups/kerosene/xinput1_4.dll"), "old");

        let mut config = Config::default();
        config.paths.larp_exe = core.join("VI.exe");
        let found = status(&base, &config).unwrap().found;
        assert!(found.contains(&"mods/Kerosene.asi".to_owned()) && found.contains(&"Loose.ASI".to_owned()), "{found:?}");
        assert!(!found.iter().any(|f| f.contains("SDL3") || f.contains("block-network") || f.ends_with(".exe")));

        strip(&base, &config).unwrap();
        for gone in ["xinput1_4.dll", "mods/Kerosene.asi", "plugins", "vise_core.dll", "scripts/lib", "Loose.ASI", "dinput8.dll.off"] {
            assert!(!core.join(native(gone)).exists(), "{gone} still there");
        }
        for kept in ["VI.exe", "SDL3.dll", "MFGUnlocker.dll", "scripts/block-network.ps1", "dlss/nvngx_dlss.dll", "shader-replace/a.dxil"] {
            assert!(core.join(native(kept)).exists(), "{kept} was moved");
        }
        assert!(core.join("mods").is_dir() && fs::read_dir(core.join("mods")).unwrap().next().is_none());
        assert!(!game.join("pack/wardrobe000").exists());
        assert_eq!(fs::read_to_string(game.join("pack/base/replaced.xml")).unwrap(), "original");
        assert_eq!(fs::read_to_string(game.join("pack/base/original.xml")).unwrap(), "game");
        assert_eq!(fs::read_to_string(base.join("mod-library/installed.json")).unwrap(), "{}");
        assert!(status(&base, &config).unwrap().found.is_empty());
        assert!(status(&base, &config).unwrap().backup.is_some());
        assert!(strip(&base, &config).is_err());

        restore(&base, &config).unwrap();
        assert_eq!(fs::read_to_string(core.join("mods/Kerosene/settings.ini")).unwrap(), "mod");
        assert_eq!(fs::read_to_string(game.join("pack/base/replaced.xml")).unwrap(), "leonida version");
        assert!(game.join("pack/wardrobe000/content.xml").is_file());
        assert!(core.join("vise_core.dll").is_file() && core.join("scripts/lib/x.luau").is_file());
        assert!(base.join("mod-library/installed.json").is_file());
        assert!(fs::read_to_string(base.join("mod-library/installed.json")).unwrap().contains("kerosene"));
        assert!(base.join("mod-library/backups/kerosene/xinput1_4.dll").is_file());
        assert!(!core.join(BACKUPS).exists());
        assert!(status(&base, &config).unwrap().backup.is_none());
    }

    #[test]
    fn restore_keeps_newer_files_in_the_backup() {
        let root = tempfile::tempdir().unwrap();
        let core = root.path().join("core");
        let base = root.path().join("base");
        write(&core.join("VI.exe"), "vi");
        write(&core.join("mods/TAMED.asi"), "old");
        let mut config = Config::default();
        config.paths.larp_exe = core.join("VI.exe");
        strip(&base, &config).unwrap();
        write(&core.join("mods/TAMED.asi"), "new");
        let out = restore(&base, &config).unwrap();
        assert!(out.message.contains("stayed"));
        assert_eq!(fs::read_to_string(core.join("mods/TAMED.asi")).unwrap(), "new");
        assert!(latest(&core).is_some());
    }
}
