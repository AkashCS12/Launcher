//! Copies of installed builds, saved right before an update replaces them so
//! the user can roll back without going online. Each copy is a normal VI
//! Launcher ZIP with its own SHA256SUMS.txt, installed through the same
//! validation as any other ZIP.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tempfile::NamedTempFile;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use super::{CORE_EXE, CURRENT_VERSION, LAUNCHER_EXE, MAX_RELEASE_ZIP, allowed_release_entry, build_stamp, exe_version, sha256_file};

/// Saved builds kept on disk, newest first.
pub const KEEP: usize = 3;
const SUMS: &str = "SHA256SUMS.txt";

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SavedVersion {
    pub version: String,
    pub build: String,
    pub zip: PathBuf,
    pub size: u64,
    /// Seconds since the Unix epoch.
    pub saved: Option<u64>,
    pub installed: bool,
    pub notes: Option<String>,
}

pub fn dir(base: &Path) -> PathBuf {
    base.join("updates").join("versions")
}

fn package_name(version: &str) -> String {
    format!("VI-Launcher-v{version}-win64.zip")
}

/// A saved build's folder: its build ID, plus its VI revision when it has one, so each
/// VI revision of one VODKA core is kept apart.
pub fn folder_name(build: &str, version: &str) -> String {
    match version.rsplit_once("-vi") {
        Some((_, revision)) if !revision.is_empty() && revision.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{build}-vi{revision}")
        }
        _ => build.to_owned(),
    }
}

fn safe_build(build: &str) -> bool {
    !build.is_empty() && build.len() <= 64 && build.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn stamp(bytes: &[u8]) -> Result<String> {
    Ok(std::str::from_utf8(build_stamp(bytes)?)?.trim_end_matches(';').to_owned())
}

fn release_files(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_path_buf(), String::new(), 0)];
    while let Some((path, prefix, depth)) = pending.pop() {
        for entry in fs::read_dir(&path).with_context(|| format!("Reading {}", path.display()))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else { continue };
            let rel = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            if kind.is_dir() && depth < 2 {
                pending.push((entry.path(), rel, depth + 1));
            } else if kind.is_file() && allowed_release_entry(&rel).is_some() {
                found.push((rel, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Saves the installed build (`root` holds VI.exe and VI-Launcher.exe) as a
/// ZIP, unless a copy of that build already exists. Returns the ZIP.
pub fn snapshot(base: &Path, root: &Path) -> Result<PathBuf> {
    let core = fs::read(root.join(CORE_EXE)).context("Reading the installed VI.exe")?;
    let launcher = fs::read(root.join(LAUNCHER_EXE)).context("Reading the installed VI-Launcher.exe")?;
    let build = stamp(&core).context("The installed VI.exe has no build ID")?;
    ensure!(
        stamp(&launcher).ok().as_deref() == Some(build.as_str()),
        "The installed VI.exe and VI-Launcher.exe come from different builds"
    );
    ensure!(safe_build(&build), "Unexpected build ID {build}");
    let version = exe_version(&launcher).unwrap_or_else(|| CURRENT_VERSION.to_owned());
    let folder = dir(base).join(folder_name(&build, &version));
    let zip_path = folder.join(package_name(&version));
    if zip_path.is_file() && folder.join(SUMS).is_file() {
        prune(base, &folder);
        return Ok(zip_path);
    }
    fs::create_dir_all(&folder).with_context(|| format!("Creating {}", folder.display()))?;

    let files = release_files(root)?;
    let staged = NamedTempFile::new_in(&folder)?;
    {
        let mut writer = ZipWriter::new(staged.as_file());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut buffer = Vec::new();
        for (name, path) in &files {
            buffer.clear();
            File::open(path)?.read_to_end(&mut buffer)?;
            writer.start_file(name.as_str(), options)?;
            writer.write_all(&buffer)?;
        }
        writer.finish()?;
    }
    ensure!(staged.as_file().metadata()?.len() <= MAX_RELEASE_ZIP, "The installed build is too large to save");
    staged.persist(&zip_path).map_err(|error| error.error)?;
    let hash = sha256_file(&zip_path)?;
    fs::write(folder.join(SUMS), format!("{hash}  {}\n", package_name(&version)))?;
    prune(base, &folder);
    Ok(zip_path)
}

fn saved_at(path: &Path) -> Option<u64> {
    fs::metadata(path).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn read_folder(folder: &Path) -> Option<(String, PathBuf)> {
    let build = folder.file_name()?.to_str()?.to_owned();
    if !safe_build(&build) || !folder.join(SUMS).is_file() {
        return None;
    }
    let zip = fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("VI-Launcher-v") && n.ends_with("-win64.zip")))?;
    Some((build, zip))
}

/// Saved builds, newest first. `installed` marks the build in use.
pub fn list(base: &Path, installed: Option<&str>) -> Vec<SavedVersion> {
    let Ok(entries) = fs::read_dir(dir(base)) else { return Vec::new() };
    let mut saved: Vec<SavedVersion> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| read_folder(&e.path()))
        .map(|(build, zip)| {
            let name = zip.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            let version = name.trim_start_matches("VI-Launcher-v").trim_end_matches("-win64.zip").to_owned();
            SavedVersion {
                notes: File::open(&zip).ok().and_then(super::package_notes),
                installed: installed == Some(build.as_str()),
                size: fs::metadata(&zip).map_or(0, |m| m.len()),
                saved: saved_at(&zip),
                version,
                build,
                zip,
            }
        })
        .collect();
    saved.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| b.build.cmp(&a.build)));
    saved
}

// Keeps the newest KEEP copies; the one just written always stays.
fn prune(base: &Path, keep: &Path) {
    for old in list(base, None).into_iter().skip(KEEP) {
        if let Some(folder) = old.zip.parent()
            && folder != keep
            && folder.parent() == Some(dir(base).as_path())
        {
            let _ = fs::remove_dir_all(folder);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(build: &str, launcher: bool) -> Vec<u8> {
        let mut bytes = b"MZ".to_vec();
        bytes.extend_from_slice(format!("VODKA-BUILD-ID:{build};").as_bytes());
        if launcher {
            bytes.extend_from_slice(b"launcher-config.json");
        }
        bytes
    }

    fn install(root: &Path, build: &str) {
        fs::create_dir_all(root.join("shader-replace")).unwrap();
        fs::write(root.join(CORE_EXE), exe(build, false)).unwrap();
        fs::write(root.join(LAUNCHER_EXE), exe(build, true)).unwrap();
        fs::write(root.join("README.md"), "readme").unwrap();
        fs::write(root.join(super::super::NOTES), "# VI\n\nintro\n\n## VI Launcher 1.0 (today)\n- **Rollback** added\n\n## VI Launcher 0.9\n- old\n").unwrap();
        fs::write(root.join("CHANGELOG.md"), "# Changelog\n\n## 0.7.6 - Big fixes\n\n**Note**\n### Freeze fix (`#1`)\n- detail\n### HDR\n## 0.7.5 - Older\n### Old\n").unwrap();
        fs::write(root.join("launcher-config.json"), "{}").unwrap();
        fs::write(root.join("shader-replace").join("0123456789abcdef.compute.dxil"), "dxil").unwrap();
    }

    #[test]
    fn snapshot_saves_only_release_files_with_a_checksum() {
        let temp = tempfile::tempdir().unwrap();
        let (base, root) = (temp.path().join("base"), temp.path().join("root"));
        install(&root, "0123456789ab-20261216000000");
        let zip = snapshot(&base, &root).unwrap();
        let sums = fs::read_to_string(zip.parent().unwrap().join(SUMS)).unwrap();
        assert!(sums.starts_with(&sha256_file(&zip).unwrap()), "{sums}");
        let archive = zip::ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        let mut names: Vec<_> = archive.file_names().collect();
        names.sort();
        assert_eq!(
            names,
            ["CHANGELOG.md", "README.md", LAUNCHER_EXE, CORE_EXE, super::super::NOTES, "shader-replace/0123456789abcdef.compute.dxil"]
                .iter()
                .copied()
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert!(super::super::check_sums(&zip).is_ok_and(|s| s == "verified"));
        let listed = list(&base, Some("0123456789ab-20261216000000"));
        assert_eq!(listed.len(), 1);
        assert!(listed[0].installed && listed[0].zip == zip);
        assert_eq!(
            listed[0].notes.as_deref(),
            Some("VI Launcher 1.0 (today)\n- Rollback added\n\nEngine: VODKA 0.7.6 — Big fixes\n- Freeze fix (#1)\n- HDR")
        );
    }

    #[test]
    fn snapshot_refuses_a_mixed_install_and_keeps_three_builds() {
        let temp = tempfile::tempdir().unwrap();
        let (base, root) = (temp.path().join("base"), temp.path().join("root"));
        install(&root, "0123456789ab-20261216000000");
        fs::write(root.join(LAUNCHER_EXE), exe("ba9876543210-20261216000000", true)).unwrap();
        assert!(snapshot(&base, &root).is_err());
        for (i, build) in ["aaaaaaaaaaaa-20261216000001", "bbbbbbbbbbbb-20261216000002", "cccccccccccc-20261216000003", "dddddddddddd-20261216000004"].iter().enumerate() {
            install(&root, build);
            snapshot(&base, &root).unwrap();
            let zip = list(&base, None).into_iter().find(|v| v.build == *build).unwrap().zip;
            let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000 + i as u64);
            File::options().write(true).open(&zip).unwrap().set_modified(when).unwrap();
        }
        let builds: Vec<_> = list(&base, None).into_iter().map(|v| v.build).collect();
        assert_eq!(builds.len(), KEEP, "{builds:?}");
        assert!(builds.contains(&"dddddddddddd-20261216000004".to_owned()));
    }
}
