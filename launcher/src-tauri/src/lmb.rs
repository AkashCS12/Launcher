//! LarpMoreBetter as a second engine.
//!
//! VI starts LMB through its own launcher (`larp-launcher.exe --play`), which applies LMB's
//! settings (lmb.toml) and waits for its game. LMB keeps its settings and saves in its own
//! folder and its shader cache under `%LOCALAPPDATA%\larp-more-better`, while VODKA keeps its
//! own in the VI data and cache folders, so switching engines never invalidates either cache.
//!
//! Game saves are the one thing the two share. Both engines write the same save layout
//! (`<data>\7952987A\saves`), so before and after every game VI mirrors the newer saves
//! folder onto the older one with the transactional save import, which backs up what it
//! replaces. Whole folders are copied, never single files, so a save is never mixed.

use std::{
    collections::BTreeMap,
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::config::Config;

pub mod package;

pub const LAUNCHER: &str = "larp-launcher.exe";
const ENGINES: [&str; 2] = ["bin/larp.exe", "bin/larp-znver5.exe"];

/// The folder name of the VI LMB package, looked for beside the VI folder.
const VI_LMB: &str = "VI-LMB";

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub version: String,
    /// LMB has saved its own settings (lmb.toml).
    pub configured: bool,
    /// Built from source for VI Launcher (bin/BUILD.txt names VI LMB).
    pub vi: bool,
    /// The folder in use: the chosen one, or VI-LMB found beside VI.
    pub dir: PathBuf,
}

pub fn inspect(dir: &Path) -> Result<Info> {
    ensure!(
        dir.is_absolute() && dir.is_dir(),
        "Choose the LarpMoreBetter folder, the one that holds larp-launcher.exe."
    );
    ensure!(
        dir.join(LAUNCHER).is_file(),
        "larp-launcher.exe is not in this folder. Choose the folder you extracted LarpMoreBetter into."
    );
    ensure!(
        ENGINES.iter().any(|engine| dir.join(engine).is_file()),
        "bin\\larp.exe is missing. Extract the full LarpMoreBetter release again."
    );
    let version = fs::read(dir.join("bin/version.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|json| json.get("version")?.as_str().map(str::to_owned))
        .filter(|version| !version.is_empty() && version.len() <= 32)
        .unwrap_or_else(|| "unknown".into());
    let vi = fs::read_to_string(dir.join("bin/BUILD.txt")).is_ok_and(|text| text.starts_with("VI LMB"));
    Ok(Info {
        version,
        configured: dir.join("lmb.toml").is_file(),
        vi,
        dir: dir.to_owned(),
    })
}

/// The LMB folder: the one chosen in Extras, else a VI-LMB folder beside or inside the VI folder.
pub fn dir(config: &Config) -> Option<PathBuf> {
    let chosen = &config.paths.lmb_dir;
    if !chosen.as_os_str().is_empty() {
        return Some(chosen.clone());
    }
    let core = config.paths.larp_exe.parent().filter(|dir| dir.is_absolute())?;
    [core.parent().map(|parent| parent.join(VI_LMB)), Some(core.join(VI_LMB))]
        .into_iter()
        .flatten()
        .find(|candidate| inspect(candidate).is_ok())
}

/// Points LMB at VI's game folder through its `game-dir.txt`, so it needs no setup of its own.
/// LMB's own choice in lmb.toml still comes first.
pub fn point_at_game(dir: &Path, game: &Path) -> Result<()> {
    if game.as_os_str().is_empty() || !game.is_dir() {
        return Ok(());
    }
    let file = dir.join("game-dir.txt");
    let text = format!("{}\r\n", game.display());
    if fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        fs::write(&file, text).context("Telling LarpMoreBetter where the game is")?;
    }
    Ok(())
}

fn same(a: &Path, b: &Path) -> bool {
    match (canonical(a), canonical(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

fn canonical(path: &Path) -> Option<PathBuf> {
    (!path.as_os_str().is_empty()).then(|| fs::canonicalize(path).ok()).flatten()
}

/// Checks the LMB folder and that it shares no folder with VODKA.
pub fn check(config: &Config) -> Result<Info> {
    let Some(dir) = dir(config) else {
        bail!("Put the VI-LMB folder next to your VI Launcher folder, or choose the LarpMoreBetter folder in Settings → Extras → Game engine.");
    };
    let dir = &dir;
    let info = inspect(dir)?;
    let core = config.paths.larp_exe.parent().unwrap_or(Path::new(""));
    ensure!(
        !same(dir, core),
        "LarpMoreBetter is in the same folder as VI.exe. Extract it into a folder of its own so the two engines keep separate files."
    );
    for (vodka, name) in [(&config.paths.data_dir, "data"), (&config.paths.cache_dir, "cache")] {
        ensure!(
            !same(&dir.join("data"), vodka) && !same(dir, vodka),
            "The VI {name} folder is inside the LarpMoreBetter folder. Pick a separate VI {name} folder in Settings → Launcher → Folders so the engines never share files."
        );
    }
    Ok(info)
}

fn clean(command: &mut Command) {
    // LMB reads LARP_* overrides from the environment. Never hand it VI's.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().to_ascii_uppercase().starts_with("LARP_") {
            command.env_remove(key);
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}

pub fn play_command(dir: &Path) -> Command {
    let mut command = crate::platform::command(dir.join(LAUNCHER));
    command.arg("--play").current_dir(dir);
    clean(&mut command);
    command
}

/// Opens LMB's own launcher for its settings (game folder, presets, NVIDIA cache).
pub fn open_settings(config: &Config) -> Result<()> {
    let dir = &check(config)?.dir;
    point_at_game(dir, &config.paths.game_dir)?;
    let mut command = Command::new(dir.join(LAUNCHER));
    command.current_dir(dir);
    clean(&mut command);
    command.spawn().context("Opening the LarpMoreBetter launcher")?;
    Ok(())
}

/// LMB's data folder: `LARP_DATA_DIR` from the `[overrides]` of lmb.toml, else `data`.
pub fn data_dir(dir: &Path) -> PathBuf {
    let text = fs::read_to_string(dir.join("lmb.toml")).unwrap_or_default();
    let mut overrides = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            overrides = line.trim_end_matches(|c: char| c.is_whitespace() || c == '#').eq_ignore_ascii_case("[overrides]");
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let key = key.trim().trim_matches(['"', '\'']);
        if overrides && key.eq_ignore_ascii_case("LARP_DATA_DIR") {
            if let Some(path) = toml_string(value.trim()).filter(|p| Path::new(p).is_absolute()) {
                return PathBuf::from(path);
            }
        }
    }
    dir.join("data")
}

fn toml_string(value: &str) -> Option<String> {
    if let Some(rest) = value.strip_prefix('\'') {
        return rest.split_once('\'').map(|(text, _)| text.to_owned());
    }
    let rest = value.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => out.push(match chars.next()? {
                'n' => '\n',
                't' => '\t',
                other => other,
            }),
            c => out.push(c),
        }
    }
    None
}

/// Every file of a saves folder: its size and a hash of its contents, plus the newest change.
fn fingerprint(saves: &Path) -> (BTreeMap<PathBuf, (u64, u64)>, Option<SystemTime>) {
    let mut files = BTreeMap::new();
    let mut newest = None;
    let mut pending = vec![saves.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                pending.push(path);
            } else if meta.is_file() {
                let Ok(bytes) = fs::read(&path) else { continue };
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                bytes.hash(&mut hasher);
                let rel = path.strip_prefix(saves).unwrap_or(&path).to_owned();
                files.insert(rel, (meta.len(), hasher.finish()));
                newest = newest.max(meta.modified().ok());
            }
        }
    }
    (files, newest)
}

const SHARED: &str = "shared-saves.json";

/// LMB's game is running outside VI, so its saves may be open.
fn lmb_game_running() -> bool {
    #[cfg(windows)]
    {
        ["larp.exe", "larp-znver5.exe"].iter().any(|image| {
            crate::platform::command("tasklist")
                .args(["/NH", "/FI"])
                .arg(format!("IMAGENAME eq {image}"))
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).to_ascii_lowercase().contains(image))
        })
    }
    #[cfg(not(windows))]
    false
}

fn digest(files: &BTreeMap<PathBuf, (u64, u64)>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    files.hash(&mut hasher);
    hasher.finish()
}

/// The saves both engines had after the last share, so a later share can tell which side changed.
fn last_shared(base: &Path) -> Option<u64> {
    let bytes = fs::read(base.join(SHARED)).ok()?;
    serde_json::from_slice::<serde_json::Value>(&bytes).ok()?.get("saves")?.as_u64()
}

fn remember_shared(base: &Path, saves: u64) {
    let staged = base.join(format!("{SHARED}.tmp"));
    if fs::write(&staged, serde_json::json!({ "saves": saves }).to_string()).is_ok() {
        let _ = fs::rename(&staged, base.join(SHARED));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Vodka,
    Lmb,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Vodka => "VODKA",
            Side::Lmb => "LarpMoreBetter",
        }
    }
}

/// What sharing would do now.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    Nothing,
    Copy(Side),
    /// Both engines have story saves that changed apart. Only the player can choose.
    Conflict,
}

/// Copies only a side that alone changed since the last share. A first share between two
/// different sets of story saves, or saves changed on both sides, is never decided by file
/// dates: a fresh game in one engine must not replace a long story in the other.
fn plan(base: &Path, vodka_saves: &Path, lmb_saves: &Path) -> Plan {
    let vodka_slots = crate::save_import::story_slots(vodka_saves).0;
    let lmb_slots = crate::save_import::story_slots(lmb_saves).0;
    match (vodka_slots > 0, lmb_slots > 0) {
        (false, false) => Plan::Nothing,
        (true, false) => Plan::Copy(Side::Vodka),
        (false, true) => Plan::Copy(Side::Lmb),
        (true, true) => {
            let vodka_files = fingerprint(vodka_saves).0;
            let lmb_files = fingerprint(lmb_saves).0;
            if vodka_files == lmb_files {
                remember_shared(base, digest(&vodka_files));
                return Plan::Nothing;
            }
            let Some(last) = last_shared(base) else {
                return Plan::Conflict;
            };
            match (last != digest(&vodka_files), last != digest(&lmb_files)) {
                (true, false) => Plan::Copy(Side::Vodka),
                (false, true) => Plan::Copy(Side::Lmb),
                _ => Plan::Conflict,
            }
        }
    }
}

pub const CONFLICT: &str = "VODKA and LarpMoreBetter have different story saves, so nothing was copied. \
     Choose which saves to keep in Settings → Extras → Game engine.";

struct Engines {
    vodka: PathBuf,
    lmb: PathBuf,
}

impl Engines {
    fn of(config: &Config) -> Option<Self> {
        let vodka = config.paths.data_dir.clone();
        if vodka.as_os_str().is_empty() {
            return None;
        }
        let dir = dir(config).filter(|dir| inspect(dir).is_ok())?;
        Some(Self { vodka, lmb: data_dir(&dir) })
    }

    fn data(&self, side: Side) -> &Path {
        match side {
            Side::Vodka => &self.vodka,
            Side::Lmb => &self.lmb,
        }
    }

    fn saves(&self, side: Side) -> PathBuf {
        self.data(side).join(crate::save_import::TITLE).join("saves")
    }

    /// Copies `from` over the other engine's saves, which are backed up first.
    fn copy(&self, base: &Path, from: Side) -> Result<String> {
        let to = if from == Side::Vodka { Side::Lmb } else { Side::Vodka };
        crate::save_import::import_saves(self.data(from), self.data(to))
            .with_context(|| format!("Sharing saves from {} to {}", from.name(), to.name()))?;
        remember_shared(base, digest(&fingerprint(&self.saves(from)).0));
        Ok(format!(
            "Shared saves: copied the {} saves to {}. The saves they replaced are kept as a backup in Saves.",
            from.name(),
            to.name()
        ))
    }
}

/// Shares saves before or after a game. Returns what changed, if anything.
pub fn sync_saves(base: &Path, config: &Config) -> Result<Option<String>> {
    if !config.launch.share_saves {
        return Ok(None);
    }
    let Some(engines) = Engines::of(config) else {
        return Ok(None);
    };
    if lmb_game_running() {
        bail!("LarpMoreBetter is running, so saves were not shared this time");
    }
    match plan(base, &engines.saves(Side::Vodka), &engines.saves(Side::Lmb)) {
        Plan::Nothing => Ok(None),
        Plan::Copy(from) => engines.copy(base, from).map(Some),
        Plan::Conflict => bail!(CONFLICT),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavesStatus {
    /// "none", "same", "pending" or "conflict".
    pub state: &'static str,
    pub vodka_slots: usize,
    pub lmb_slots: usize,
}

/// How the two engines' saves compare, for Settings → Extras.
pub fn saves_status(base: &Path, config: &Config) -> Option<SavesStatus> {
    let engines = Engines::of(config)?;
    let (vodka, lmb) = (engines.saves(Side::Vodka), engines.saves(Side::Lmb));
    let state = match plan(base, &vodka, &lmb) {
        Plan::Nothing if crate::save_import::story_slots(&vodka).0 == 0 => "none",
        Plan::Nothing => "same",
        Plan::Copy(_) => "pending",
        Plan::Conflict => "conflict",
    };
    Some(SavesStatus {
        state,
        vodka_slots: crate::save_import::story_slots(&vodka).0,
        lmb_slots: crate::save_import::story_slots(&lmb).0,
    })
}

/// The player's choice: these saves for both engines.
pub fn keep_saves(base: &Path, config: &Config, side: Side) -> Result<String> {
    let engines = Engines::of(config).context("LarpMoreBetter is not set up")?;
    ensure!(!lmb_game_running(), "Close LarpMoreBetter first");
    ensure!(
        crate::save_import::story_slots(&engines.saves(side)).0 > 0,
        "{} has no story saves to keep",
        side.name()
    );
    engines.copy(base, side)
}

/// Ends LMB's launcher and the game it started.
pub fn stop(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let _ = crate::platform::command("taskkill")
            .args(["/T", "/F", "/PID"])
            .arg(child.id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(dir: &Path) {
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::write(dir.join(LAUNCHER), b"").unwrap();
        fs::write(dir.join("bin/larp.exe"), b"").unwrap();
    }

    #[test]
    fn a_release_folder_reports_its_version_and_setup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        assert!(inspect(dir).is_err());
        release(dir);
        let info = |version: &str, configured, vi| Info { version: version.into(), configured, vi, dir: dir.to_owned() };
        assert_eq!(inspect(dir).unwrap(), info("unknown", false, false));
        fs::write(dir.join("bin/version.json"), br#"{"version":"0.8.1"}"#).unwrap();
        fs::write(dir.join("lmb.toml"), b"").unwrap();
        fs::write(dir.join("bin/BUILD.txt"), b"VI LMB 0.8.1 for Windows x64\n").unwrap();
        assert_eq!(inspect(dir).unwrap(), info("0.8.1", true, true));
        fs::remove_file(dir.join(LAUNCHER)).unwrap();
        assert!(inspect(dir).is_err());
    }

    #[test]
    fn the_data_folder_follows_an_lmb_override() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        assert_eq!(data_dir(dir), dir.join("data"));
        let custom = dir.join("saves here");
        let text = format!("[game]\nLARP_DATA_DIR = \"/elsewhere\"\n[overrides]\nLARP_DATA_DIR = '{}'\n", custom.display());
        fs::write(dir.join("lmb.toml"), text).unwrap();
        assert_eq!(data_dir(dir), custom);
        assert_eq!(toml_string(r#""C:\\Saves\\lmb" # note"#).as_deref(), Some(r"C:\Saves\lmb"));
    }

    fn story(data: &Path, bytes: &str) {
        let dir = data.join(crate::save_import::TITLE).join("saves/profile/game/SARC0001");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("save"), bytes).unwrap();
    }

    fn read_story(data: &Path) -> String {
        fs::read_to_string(data.join(crate::save_import::TITLE).join("saves/profile/game/SARC0001/save")).unwrap()
    }

    #[test]
    fn saves_changed_in_one_engine_reach_the_other_and_equal_saves_stay_put() {
        let temp = tempfile::tempdir().unwrap();
        let lmb = temp.path().join("lmb");
        let vi = temp.path().join("vi");
        release(&lmb);
        let mut config = Config::default();
        config.paths.lmb_dir = lmb.clone();
        config.paths.data_dir = vi.join("data");
        fs::create_dir_all(&config.paths.data_dir).unwrap();
        let base = temp.path();
        assert_eq!(sync_saves(base, &config).unwrap(), None);
        story(&config.paths.data_dir, "mission 1");
        assert!(sync_saves(base, &config).unwrap().unwrap().contains("VODKA saves to LarpMoreBetter"));
        assert_eq!(read_story(&lmb.join("data")), "mission 1");
        assert_eq!(sync_saves(base, &config).unwrap(), None);
        std::thread::sleep(std::time::Duration::from_millis(1100));
        story(&lmb.join("data"), "mission 2");
        assert!(sync_saves(base, &config).unwrap().unwrap().contains("LarpMoreBetter saves to VODKA"));
        assert_eq!(read_story(&config.paths.data_dir), "mission 2");
        // A side that did not change since the last share never wins, even when its files look newer.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        story(&config.paths.data_dir, "mission 3");
        let lmb_story = lmb.join("data").join(crate::save_import::TITLE).join("saves/profile/game/SARC0001/save");
        let later = SystemTime::now() + std::time::Duration::from_secs(3600);
        fs::File::options().write(true).open(&lmb_story).unwrap().set_modified(later).unwrap();
        assert!(sync_saves(base, &config).unwrap().unwrap().contains("VODKA saves to LarpMoreBetter"));
        assert_eq!(read_story(&lmb.join("data")), "mission 3");
        config.launch.share_saves = false;
        std::thread::sleep(std::time::Duration::from_millis(1100));
        story(&lmb.join("data"), "mission 4");
        assert_eq!(sync_saves(base, &config).unwrap(), None);
    }

    #[test]
    fn a_fresh_game_in_one_engine_never_replaces_the_story_in_the_other() {
        let temp = tempfile::tempdir().unwrap();
        let lmb = temp.path().join("lmb");
        release(&lmb);
        let mut config = Config::default();
        config.paths.lmb_dir = lmb.clone();
        config.paths.data_dir = temp.path().join("vi");
        let base = temp.path();
        story(&config.paths.data_dir, "long story");
        // LMB was played on its own before the first share: its files are newer.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        story(&lmb.join("data"), "new game");
        for _ in 0..2 {
            let error = sync_saves(base, &config).unwrap_err().to_string();
            assert!(error.contains("different story saves"), "{error}");
            assert_eq!(read_story(&config.paths.data_dir), "long story");
            assert_eq!(read_story(&lmb.join("data")), "new game");
        }
        assert_eq!(saves_status(base, &config).unwrap().state, "conflict");
        assert!(keep_saves(base, &config, Side::Vodka).unwrap().contains("VODKA saves to LarpMoreBetter"));
        assert_eq!(read_story(&lmb.join("data")), "long story");
        assert_eq!(saves_status(base, &config).unwrap().state, "same");
        assert_eq!(sync_saves(base, &config).unwrap(), None);
        // Played in both engines since the last share: ask again instead of guessing.
        story(&config.paths.data_dir, "vodka progress");
        story(&lmb.join("data"), "lmb progress");
        assert!(sync_saves(base, &config).is_err());
        assert_eq!(read_story(&config.paths.data_dir), "vodka progress");
        assert_eq!(read_story(&lmb.join("data")), "lmb progress");
        assert!(keep_saves(base, &config, Side::Lmb).is_ok());
        assert_eq!(read_story(&config.paths.data_dir), "lmb progress");
    }

    #[test]
    fn a_vi_lmb_folder_beside_vi_is_found_and_told_where_the_game_is() {
        let temp = tempfile::tempdir().unwrap();
        let vi = temp.path().join("VI-Launcher");
        fs::create_dir_all(&vi).unwrap();
        let mut config = Config::default();
        config.paths.larp_exe = vi.join("VI.exe");
        assert_eq!(dir(&config), None);
        release(&temp.path().join(VI_LMB));
        assert_eq!(dir(&config), Some(temp.path().join(VI_LMB)));
        config.paths.lmb_dir = temp.path().join("chosen");
        assert_eq!(dir(&config), Some(temp.path().join("chosen")));
        let game = temp.path().join("game");
        fs::create_dir_all(&game).unwrap();
        point_at_game(&temp.path().join(VI_LMB), &game).unwrap();
        let text = fs::read_to_string(temp.path().join(VI_LMB).join("game-dir.txt")).unwrap();
        assert_eq!(text.trim_end(), game.display().to_string());
    }

    #[test]
    fn lmb_never_shares_a_folder_with_vodka() {
        let temp = tempfile::tempdir().unwrap();
        let lmb = temp.path().join("lmb");
        let vi = temp.path().join("vi");
        release(&lmb);
        fs::create_dir_all(vi.join("data")).unwrap();
        fs::create_dir_all(lmb.join("data")).unwrap();
        let mut config = Config::default();
        assert!(check(&config).is_err());
        config.paths.lmb_dir = lmb.clone();
        config.paths.larp_exe = vi.join("VI.exe");
        config.paths.data_dir = vi.join("data");
        config.paths.cache_dir = vi.join("cache");
        check(&config).unwrap();
        config.paths.data_dir = lmb.join("data");
        assert!(check(&config).is_err());
        config.paths.data_dir = vi.join("data");
        config.paths.larp_exe = lmb.join("VI.exe");
        assert!(check(&config).is_err());
    }
}
