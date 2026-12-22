//! Installing VI LMB packages (`VI-LMB-v*-win64.zip`), from a picked ZIP or from the GitHub
//! release of a VI build. Only the files of the package change: lmb.toml, data, logs and
//! game-dir.txt stay. Every file is checked against the package's own bin/SHA256SUMS.txt
//! before anything moves, and a failed install puts the previous files back.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::config::Config;

const ROOT: &str = "VI-LMB/";
const MAX_MEMBER: u64 = 256 * 1024 * 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;
const MAX_FILES: usize = 1000;
pub const MAX_ZIP: u64 = 512 * 1024 * 1024;

pub fn is_package(name: &str) -> bool {
    name.starts_with("VI-LMB-v") && name.ends_with("-win64.zip") && !name.contains(['/', '\\'])
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Package {
    pub version: String,
    /// Source tree of the build (`source_tree=` in bin/BUILD.txt).
    pub tree: String,
    pub installed: Option<String>,
    pub dir: PathBuf,
}

pub fn tree_of(build: &str) -> Option<String> {
    build
        .lines()
        .find_map(|line| line.trim().strip_prefix("source_tree="))
        .map(str::trim)
        .filter(|tree| !tree.is_empty() && tree.len() <= 64 && tree.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase)
}

pub fn installed_tree(dir: &Path) -> Option<String> {
    tree_of(&fs::read_to_string(dir.join("bin/BUILD.txt")).ok()?)
}

/// Where VI LMB lives: the VI LMB folder already in use, else VI-LMB inside the VI folder.
pub fn target(config: &Config) -> Result<PathBuf> {
    if let Some(dir) = super::dir(config).filter(|dir| super::inspect(dir).is_ok_and(|info| info.vi)) {
        return Ok(dir);
    }
    let core = config
        .paths
        .larp_exe
        .parent()
        .filter(|dir| dir.is_absolute() && dir.is_dir())
        .context("Select VI.exe in Settings → Launcher → Folders first")?;
    Ok(core.join("VI-LMB"))
}

fn relative(raw: &str) -> Option<PathBuf> {
    let name = raw.replace('\\', "/");
    let rel = name.strip_prefix(ROOT)?;
    if rel.is_empty() || rel.ends_with('/') || rel.contains(':') {
        return None;
    }
    let path = Path::new(rel);
    path.components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| path.to_owned())
}

fn sha256(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Reads the package's build details without extracting it. None for other ZIPs.
pub fn inspect_zip(zip: &Path, config: &Config) -> Result<Option<Package>> {
    let mut archive = zip::ZipArchive::new(File::open(zip).with_context(|| format!("Opening {}", zip.display()))?)
        .context("This file is not a ZIP archive")?;
    let Some(index) = (0..archive.len()).find(|&i| {
        archive.by_index_raw(i).is_ok_and(|entry| relative(entry.name()).is_some_and(|rel| rel == Path::new("bin/BUILD.txt")))
    }) else {
        return Ok(None);
    };
    let mut build = String::new();
    archive.by_index(index)?.take(64 * 1024).read_to_string(&mut build)?;
    ensure!(build.starts_with("VI LMB"), "This ZIP is not a VI LMB package");
    let version = build
        .lines()
        .find_map(|line| line.strip_prefix("version="))
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty() && v.len() <= 32)
        .context("The VI LMB package has no version")?;
    let tree = tree_of(&build).context("The VI LMB package does not name its source")?;
    let dir = target(config)?;
    Ok(Some(Package { version, tree, installed: installed_tree(&dir), dir }))
}

fn extract(zip: &Path, staging: &Path) -> Result<Vec<PathBuf>> {
    let mut archive = zip::ZipArchive::new(File::open(zip)?).context("This file is not a ZIP archive")?;
    ensure!(archive.len() <= MAX_FILES, "The VI LMB package has too many files");
    let mut files = Vec::new();
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let rel = relative(entry.name()).with_context(|| format!("Unexpected file in the VI LMB package: {}", entry.name()))?;
        ensure!(entry.size() <= MAX_MEMBER, "{} is too large", rel.display());
        total += entry.size();
        ensure!(total <= MAX_TOTAL, "The VI LMB package is too large");
        let dest = staging.join(&rel);
        fs::create_dir_all(dest.parent().unwrap())?;
        let mut out = File::create(&dest).with_context(|| format!("Writing {}", dest.display()))?;
        let copied = std::io::copy(&mut (&mut entry).take(MAX_MEMBER + 1), &mut out)?;
        ensure!(copied == entry.size(), "{} is damaged in the ZIP", rel.display());
        out.sync_all()?;
        files.push(rel);
    }
    Ok(files)
}

fn verify(staging: &Path, files: &[PathBuf]) -> Result<()> {
    for required in ["larp-launcher.exe", "bin/larp.exe", "bin/BUILD.txt", "bin/version.json", "bin/SHA256SUMS.txt"] {
        ensure!(files.iter().any(|f| f == Path::new(required)), "The VI LMB package has no {required}");
    }
    let sums = fs::read_to_string(staging.join("bin/SHA256SUMS.txt"))?;
    let listed: BTreeMap<PathBuf, String> = sums
        .lines()
        .filter_map(|line| line.trim().split_once(char::is_whitespace))
        .map(|(hash, name)| (PathBuf::from(name.trim().trim_start_matches('*')), hash.to_ascii_lowercase()))
        .collect();
    for rel in files.iter().filter(|rel| *rel != Path::new("bin/SHA256SUMS.txt")) {
        let expected = listed.get(rel).with_context(|| format!("{} is not listed in bin/SHA256SUMS.txt", rel.display()))?;
        let actual = sha256(&staging.join(rel))?;
        ensure!(&actual == expected, "{} does not match bin/SHA256SUMS.txt", rel.display());
    }
    for rel in listed.keys() {
        ensure!(files.contains(rel), "The VI LMB package is missing {}", rel.display());
    }
    Ok(())
}

fn apply(staging: &Path, files: &[PathBuf], dir: &Path, backup: &Path) -> Result<()> {
    let mut done: Vec<(&PathBuf, bool)> = Vec::new();
    let result = (|| -> Result<()> {
        for rel in files {
            let dest = dir.join(rel);
            fs::create_dir_all(dest.parent().unwrap())?;
            let existed = dest.exists();
            if existed {
                let saved = backup.join(rel);
                fs::create_dir_all(saved.parent().unwrap())?;
                fs::rename(&dest, &saved).with_context(|| format!("{} is in use. Close VI LMB and try again.", dest.display()))?;
            }
            done.push((rel, existed));
            fs::rename(staging.join(rel), &dest).with_context(|| format!("Installing {}", dest.display()))?;
        }
        Ok(())
    })();
    if result.is_err() {
        for (rel, existed) in done.into_iter().rev() {
            let dest = dir.join(rel);
            let _ = fs::remove_file(&dest);
            if existed {
                let _ = fs::rename(backup.join(rel), &dest);
            }
        }
    }
    result
}

/// Installs a VI LMB package into its folder. The game must not be running.
pub fn install_zip(zip: &Path, config: &Config) -> Result<Package> {
    let info = inspect_zip(zip, config)?.context("This ZIP is not a VI LMB package")?;
    if super::lmb_game_running() {
        bail!("Close VI LMB before updating it");
    }
    let dir = info.dir.clone();
    let parent = dir.parent().context("Invalid VI LMB folder")?;
    fs::create_dir_all(parent)?;
    let staging = parent.join(".VI-LMB.update");
    let backup = parent.join(".VI-LMB.previous");
    for stale in [&staging, &backup] {
        if stale.exists() {
            fs::remove_dir_all(stale).with_context(|| format!("Removing {}", stale.display()))?;
        }
    }
    let result = (|| {
        let files = extract(zip, &staging)?;
        verify(&staging, &files)?;
        fs::create_dir_all(&dir)?;
        apply(&staging, &files, &dir, &backup)
    })();
    let _ = fs::remove_dir_all(&staging);
    let _ = fs::remove_dir_all(&backup);
    result?;
    Ok(Package { installed: Some(info.tree.clone()), ..info })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn package(path: &Path, files: &[(&str, &[u8])], tamper: bool, tree: &str) {
        let mut all: Vec<(String, Vec<u8>)> = files.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect();
        all.push(("bin/BUILD.txt".into(), format!("VI LMB 0.8.1 for Windows x64\nversion=0.8.1\nsource_tree={tree}\n").into_bytes()));
        let mut sums = String::new();
        for (name, bytes) in &all {
            let hash = format!("{:x}", Sha256::digest(bytes));
            sums.push_str(&format!("{}  {name}\n", if tamper && name == "bin/larp.exe" { "0".repeat(64) } else { hash }));
        }
        all.push(("bin/SHA256SUMS.txt".into(), sums.into_bytes()));
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in all {
            zip.start_file(format!("VI-LMB\\{}", name.replace('/', "\\")), zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(&bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    const FILES: &[(&str, &[u8])] = &[
        ("larp-launcher.exe", b"launcher"),
        ("bin/larp.exe", b"engine"),
        ("bin/version.json", br#"{"version":"0.8.1"}"#),
    ];

    #[test]
    fn a_package_installs_beside_vi_and_keeps_user_files() {
        let temp = tempfile::tempdir().unwrap();
        let vi = temp.path().join("VI");
        fs::create_dir_all(&vi).unwrap();
        fs::write(vi.join("VI.exe"), b"").unwrap();
        let mut config = Config::default();
        config.paths.larp_exe = vi.join("VI.exe");
        let zip = temp.path().join("VI-LMB-v0.8.1-win64.zip");
        package(&zip, FILES, false, "aaaaaaaaaaaa");
        let found = inspect_zip(&zip, &config).unwrap().unwrap();
        assert_eq!((found.version.as_str(), found.tree.as_str(), found.installed.as_deref()), ("0.8.1", "aaaaaaaaaaaa", None));
        assert_eq!(found.dir, vi.join("VI-LMB"));
        install_zip(&zip, &config).unwrap();
        let dir = vi.join("VI-LMB");
        assert_eq!(fs::read(dir.join("bin/larp.exe")).unwrap(), b"engine");
        assert_eq!(installed_tree(&dir).as_deref(), Some("aaaaaaaaaaaa"));
        fs::write(dir.join("lmb.toml"), b"mine").unwrap();
        fs::create_dir_all(dir.join("data/7952987A/saves")).unwrap();
        fs::write(dir.join("data/7952987A/saves/slot"), b"progress").unwrap();
        package(&zip, &[("larp-launcher.exe", b"launcher 2"), ("bin/larp.exe", b"engine 2"), ("bin/version.json", b"{}")], false, "bbbbbbbbbbbb");
        assert_eq!(inspect_zip(&zip, &config).unwrap().unwrap().installed.as_deref(), Some("aaaaaaaaaaaa"));
        install_zip(&zip, &config).unwrap();
        assert_eq!(fs::read(dir.join("bin/larp.exe")).unwrap(), b"engine 2");
        assert_eq!(fs::read(dir.join("lmb.toml")).unwrap(), b"mine");
        assert_eq!(fs::read(dir.join("data/7952987A/saves/slot")).unwrap(), b"progress");
        assert!(!vi.join(".VI-LMB.update").exists() && !vi.join(".VI-LMB.previous").exists());
    }

    #[test]
    fn a_damaged_package_changes_nothing_and_other_zips_are_not_packages() {
        let temp = tempfile::tempdir().unwrap();
        let vi = temp.path().join("VI");
        fs::create_dir_all(vi.join("VI-LMB/bin")).unwrap();
        fs::write(vi.join("VI.exe"), b"").unwrap();
        fs::write(vi.join("VI-LMB/bin/larp.exe"), b"old").unwrap();
        let mut config = Config::default();
        config.paths.larp_exe = vi.join("VI.exe");
        let zip = temp.path().join("VI-LMB-v0.8.1-win64.zip");
        package(&zip, FILES, true, "cccccccccccc");
        assert!(install_zip(&zip, &config).is_err());
        assert_eq!(fs::read(vi.join("VI-LMB/bin/larp.exe")).unwrap(), b"old");
        let other = temp.path().join("other.zip");
        let mut writer = zip::ZipWriter::new(File::create(&other).unwrap());
        writer.start_file("VI.exe", zip::write::SimpleFileOptions::default()).unwrap();
        writer.finish().unwrap();
        assert_eq!(inspect_zip(&other, &config).unwrap(), None);
        assert!(relative("VI-LMB/../evil.exe").is_none() && relative("VI-LMB\\C:\\x").is_none());
        assert!(is_package("VI-LMB-v0.8.1-win64.zip") && !is_package("VI-Launcher-v0.8.1-win64.zip"));
    }
}
