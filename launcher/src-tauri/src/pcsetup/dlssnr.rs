//! DLSS 5 neural rendering refuses to start while any nvngx_dlssnr.dll that
//! NGX can find lacks NVIDIA's signature, and that also blocks the openNR
//! route. Those folders may hold only the pinned NVIDIA-signed build; the
//! unsigned openNR copy belongs in dlss-nr-compat, which NGX never searches.

use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

use super::{Check, Status};

const DLL: &str = "nvngx_dlssnr.dll";
const SIGNED_SIZE: u64 = 266_424_944;
const SEARCHED: [&str; 3] = ["", "dlss", "streamline"];
const ASIDE: &str = "_disabled";

type Seen = HashMap<PathBuf, (u64, Option<SystemTime>, bool)>;
static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

fn signed(path: &Path, len: u64) -> bool {
    if len != SIGNED_SIZE {
        return false;
    }
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    if let Some(&(l, m, ok)) = seen.get(path)
        && l == len
        && m == modified
    {
        return ok;
    }
    let ok = hash(path).is_some_and(|h| h == crate::runtimes::NR_SIGNED_SHA256);
    seen.insert(path.to_owned(), (len, modified, ok));
    ok
}

fn hash(path: &Path) -> Option<String> {
    let mut file = fs::File::open(path).ok()?;
    let mut digest = Sha256::new();
    std::io::copy(&mut file.by_ref().take(SIGNED_SIZE + 1), &mut digest).ok()?;
    Some(format!("{:x}", digest.finalize()))
}

fn folders(root: &Path, program: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = SEARCHED.iter().map(|d| root.join(d)).collect();
    if let Some(program) = program
        && !dirs.iter().any(|d| d == program)
    {
        dirs.push(program.to_owned());
    }
    dirs
}

/// Copies NGX would refuse: anything but the pinned NVIDIA-signed build.
pub(crate) fn strays(root: &Path, program: Option<&Path>) -> Vec<PathBuf> {
    folders(root, program)
        .into_iter()
        .map(|dir| dir.join(DLL))
        .filter(|path| {
            fs::symlink_metadata(path).is_ok_and(|m| !m.is_file() || !signed(path, m.len()))
        })
        .collect()
}

fn shown(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}

pub(crate) fn check(root: &Path, program: Option<&Path>) -> Option<Check> {
    let found = strays(root, program);
    let first = found.first()?;
    let detail = format!(
        "{} is not NVIDIA's signed build, so DLSS 5 Neural Rendering reports an invalid NVIDIA signature and stays off.{} The unsigned openNR copy belongs only in dlss-nr-compat.",
        shown(root, first),
        if found.len() > 1 { format!(" {} more copies were found.", found.len() - 1) } else { String::new() },
    );
    Some(Check::new("dlssnr", "DLSS 5 Neural Rendering files", Status::Bad, detail).fix("Move it aside", false, false))
}

fn free_name(dir: &Path, stem: &str) -> PathBuf {
    let first = dir.join(format!("{stem}-{DLL}"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{stem}-{n}-{DLL}")))
        .find(|p| !p.exists())
        .expect("an unused name")
}

/// Moves every stray copy into `_disabled`, where NGX never looks.
pub(crate) fn move_aside(root: &Path, program: Option<&Path>) -> Result<String> {
    let found = strays(root, program);
    if found.is_empty() {
        return Ok("No stray nvngx_dlssnr.dll found.".into());
    }
    let aside = root.join(ASIDE);
    fs::create_dir_all(&aside).context("Creating the _disabled folder")?;
    for path in &found {
        let stem = path
            .parent()
            .and_then(|d| d.strip_prefix(root).ok())
            .map(|d| d.to_string_lossy().replace(['\\', '/'], "-"))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "main".into());
        let dest = free_name(&aside, &stem);
        fs::rename(path, &dest).with_context(|| format!("Moving {} aside. Close the game and try again.", shown(root, path)))?;
    }
    Ok(format!(
        "Moved {} stray nvngx_dlssnr.dll into {ASIDE}. Restart the game to use DLSS 5 Neural Rendering.",
        found.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_unsigned_copies_where_ngx_looks_and_moves_them_aside() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path();
        for dir in ["dlss", "dlss-nr-compat", "streamline"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        fs::write(root.join("dlss-nr-compat").join(DLL), b"openNR").unwrap();
        assert!(check(root, None).is_none());

        fs::write(root.join(DLL), b"openNR copy").unwrap();
        fs::write(root.join("dlss").join(DLL), b"not signed").unwrap();
        let found = check(root, Some(root)).unwrap();
        assert_eq!((found.id, found.status, found.fix), ("dlssnr", Status::Bad, Some("Move it aside")));
        assert!(found.detail.contains("1 more"), "{}", found.detail);

        let message = move_aside(root, Some(root)).unwrap();
        assert!(message.contains("Moved 2"), "{message}");
        assert!(root.join(ASIDE).join(format!("main-{DLL}")).is_file());
        assert!(root.join(ASIDE).join(format!("dlss-{DLL}")).is_file());
        assert!(root.join("dlss-nr-compat").join(DLL).is_file());
        assert!(check(root, Some(root)).is_none());

        fs::write(root.join(DLL), b"again").unwrap();
        move_aside(root, None).unwrap();
        assert!(root.join(ASIDE).join(format!("main-2-{DLL}")).is_file());
    }
}
