//! Update check against the public releases of the repository VI Launcher is
//! built from. Only runs when the user presses Check. The ZIP and its
//! SHA256SUMS.txt are downloaded side by side, the hash must match, and the
//! result goes through the same validation and confirmation as a picked ZIP.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::config::Config;

pub const REPO: &str = "AkashCS12/Launcher";
/// Commit this launcher was built from, set by the build workflow.
pub const COMMIT: Option<&str> = option_env!("VI_COMMIT");

const SUMS: &str = "SHA256SUMS.txt";
const MAX_SUMS: u64 = 64 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    name: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct GithubUpdate {
    pub available: bool,
    pub tag: String,
    pub title: String,
    pub published: Option<String>,
    pub size: u64,
    pub current: Option<String>,
    pub notes: Option<String>,
    /// VI LMB published with this build, when it differs from the installed one.
    pub lmb: Option<LmbUpdate>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LmbUpdate {
    pub tree: String,
    pub installed: Option<String>,
    pub size: u64,
}

/// What a GitHub update brought: the VI Launcher ZIP to install, VI LMB already installed.
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Downloaded {
    pub zip: Option<PathBuf>,
    pub lmb: Option<crate::lmb::package::Package>,
}

const LMB_BUILD: &str = "VI-LMB-BUILD.txt";

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    stage: &'static str,
    message: String,
    bytes: u64,
    total: Option<u64>,
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .user_agent("VI Launcher")
        .build()?)
}

/// Tags are `vi-<first 12 hex digits of the commit>`.
fn tag_commit(tag: &str) -> Option<&str> {
    tag.strip_prefix("vi-")
        .filter(|c| c.len() == 12 && c.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn current() -> Option<String> {
    COMMIT.filter(|c| c.len() >= 12).map(|c| c[..12].to_ascii_lowercase())
}

fn is_package(name: &str) -> bool {
    name.starts_with("VI-Launcher-v") && name.ends_with("-win64.zip") && !name.contains(['/', '\\'])
}

fn trusted_url(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
}

fn api<T: serde::de::DeserializeOwned>(client: &Client, path: &str) -> Result<T> {
    let response = client
        .get(format!("https://api.github.com/repos/{REPO}/{path}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .context("Could not reach GitHub")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        bail!("No published builds found on GitHub. The {REPO} repository must be public and have a release.");
    }
    let body = response.error_for_status().context("GitHub refused the update check")?.text()?;
    serde_json::from_str(&body).context("GitHub sent an unexpected reply")
}

fn latest(client: &Client) -> Result<Release> {
    api(client, "releases/latest")
}

fn tagged(client: &Client, tag: &str) -> Result<Release> {
    ensure!(tag_commit(tag).is_some(), "{tag} is not a VI Launcher build tag");
    let release: Release = api(client, &format!("releases/tags/{tag}"))?;
    ensure!(release.tag_name == tag, "GitHub returned a different release than {tag}");
    Ok(release)
}

/// Published builds, newest first, for the version picker. `available` is
/// false for the build this launcher came from.
pub fn versions() -> Result<Vec<GithubUpdate>> {
    let releases: Vec<Release> = api(&client()?, "releases?per_page=30")?;
    Ok(releases
        .iter()
        .filter(|r| tag_commit(&r.tag_name).is_some())
        .filter_map(|r| assets(r).ok().map(|(zip, _)| summary(r, zip.size)))
        .collect())
}

fn assets(release: &Release) -> Result<(Asset, Asset)> {
    let zip = release
        .assets
        .iter()
        .find(|a| is_package(&a.name))
        .with_context(|| format!("{} has no VI Launcher ZIP", release.tag_name))?;
    let sums = release
        .assets
        .iter()
        .find(|a| a.name == SUMS)
        .with_context(|| format!("{} has no SHA256SUMS.txt", release.tag_name))?;
    ensure!(
        trusted_url(&zip.browser_download_url) && trusted_url(&sums.browser_download_url),
        "{} points outside {REPO}", release.tag_name
    );
    ensure!(zip.size <= super::MAX_RELEASE_ZIP && sums.size <= MAX_SUMS, "{} is too large", release.tag_name);
    Ok((zip.clone(), sums.clone()))
}

fn summary(release: &Release, size: u64) -> GithubUpdate {
    let current = current();
    let available = match (tag_commit(&release.tag_name), current.as_deref()) {
        (Some(tag), Some(own)) => !tag.eq_ignore_ascii_case(own),
        _ => true,
    };
    GithubUpdate {
        available,
        tag: release.tag_name.clone(),
        title: release.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| release.tag_name.clone()),
        published: release.published_at.clone(),
        size,
        current,
        notes: release.body.as_deref().and_then(super::plain_notes),
        lmb: None,
    }
}

fn lmb_assets(release: &Release) -> Option<(Asset, Asset)> {
    let zip = release.assets.iter().find(|a| crate::lmb::package::is_package(&a.name))?;
    let build = release.assets.iter().find(|a| a.name == LMB_BUILD)?;
    (trusted_url(&zip.browser_download_url)
        && trusted_url(&build.browser_download_url)
        && zip.size <= crate::lmb::package::MAX_ZIP
        && build.size <= MAX_SUMS)
        .then(|| (zip.clone(), build.clone()))
}

/// The VI LMB of `release`, when its source differs from the installed VI LMB.
fn lmb_update(client: &Client, release: &Release, config: &Config) -> Result<Option<(LmbUpdate, Asset)>> {
    let Some((zip, build)) = lmb_assets(release) else {
        return Ok(None);
    };
    let text = client
        .get(&build.browser_download_url)
        .send()
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.text())
        .context("Could not read the VI LMB build details on GitHub")?;
    let tree = crate::lmb::package::tree_of(&text).context("The VI LMB build details on GitHub are invalid")?;
    let installed = crate::lmb::package::installed_tree(&crate::lmb::package::target(config)?);
    Ok((installed.as_deref() != Some(tree.as_str())).then(|| (LmbUpdate { tree, installed, size: zip.size }, zip)))
}

pub fn check(config: &Config) -> Result<GithubUpdate> {
    let client = client()?;
    let release = latest(&client)?;
    let (zip, _) = assets(&release)?;
    let mut update = summary(&release, zip.size);
    update.lmb = lmb_update(&client, &release, config)?.map(|(lmb, _)| lmb);
    Ok(update)
}

fn emit(app: &AppHandle, bytes: u64, total: Option<u64>) {
    emit_as(app, "Downloading update…", bytes, total);
}

fn emit_as(app: &AppHandle, message: &str, bytes: u64, total: Option<u64>) {
    let _ = app.emit(
        "update-progress",
        Progress { stage: "downloading", message: message.into(), bytes, total },
    );
}

fn fetch(client: &Client, url: &str, dest: &Path, limit: u64, mut progress: impl FnMut(u64)) -> Result<String> {
    let mut response = client.get(url).send()?.error_for_status()?;
    let total = response.content_length();
    ensure!(total.is_none_or(|n| n <= limit), "Download exceeds its size limit");
    let mut file = File::create(dest).with_context(|| format!("Creating {}", dest.display()))?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    let mut done = 0u64;
    loop {
        let read = response.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        done += read as u64;
        ensure!(done <= limit, "Download exceeds its size limit");
        digest.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        progress(done);
    }
    file.sync_all()?;
    Ok(format!("{:x}", digest.finalize()))
}

fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, file)| file.trim().trim_start_matches('*') == name)
        .map(|(hash, _)| hash.trim().to_ascii_lowercase())
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Downloads the latest release into `dir`. A newer VI LMB is installed right away, since it
/// needs no restart; the VI Launcher ZIP, when newer, is returned for the usual review.
pub fn download(app: &AppHandle, dir: &Path, config: &Config) -> Result<Downloaded> {
    let client = client()?;
    let release = latest(&client)?;
    let mut lmb = None;
    if let Some((_, asset)) = lmb_update(&client, &release, config)? {
        lmb = Some(fetch_lmb(app, &client, &release, &asset, dir, config)?);
    }
    let vi = summary(&release, 0).available;
    let zip = vi.then(|| fetch_release(app, &client, &release, dir)).transpose()?;
    Ok(Downloaded { zip, lmb })
}

fn fetch_lmb(app: &AppHandle, client: &Client, release: &Release, zip: &Asset, dir: &Path, config: &Config) -> Result<crate::lmb::package::Package> {
    let (_, sums) = assets(release)?;
    fs::create_dir_all(dir)?;
    let sums_path = dir.join(SUMS);
    fetch(client, &sums.browser_download_url, &sums_path, MAX_SUMS, |_| {})?;
    let expected = expected_hash(&fs::read_to_string(&sums_path)?, &zip.name)
        .with_context(|| format!("SHA256SUMS.txt in the release does not list {}", zip.name))?;
    let part = dir.join(format!("{}.part", zip.name));
    emit_as(app, "Downloading VI LMB…", 0, Some(zip.size));
    let mut last = 0;
    let actual = fetch(client, &zip.browser_download_url, &part, crate::lmb::package::MAX_ZIP, |done| {
        if done - last >= 1 << 20 || done == zip.size {
            last = done;
            emit_as(app, "Downloading VI LMB…", done, Some(zip.size));
        }
    })
    .context("Downloading VI LMB")?;
    if actual != expected {
        let _ = fs::remove_file(&part);
        bail!("The downloaded {} does not match SHA256SUMS.txt. Try again.", zip.name);
    }
    let path = dir.join(&zip.name);
    fs::rename(&part, &path)?;
    let _ = app.emit(
        "update-progress",
        Progress { stage: "installing", message: "Installing VI LMB…".into(), bytes: 0, total: None },
    );
    let installed = crate::lmb::package::install_zip(&path, config);
    let _ = fs::remove_file(&path);
    installed
}

/// Downloads the build published under `tag` (`vi-<commit>`) into `dir`.
pub fn download_tag(app: &AppHandle, dir: &Path, tag: &str) -> Result<PathBuf> {
    let client = client()?;
    let release = tagged(&client, tag)?;
    fetch_release(app, &client, &release, dir)
}

fn fetch_release(app: &AppHandle, client: &Client, release: &Release, dir: &Path) -> Result<PathBuf> {
    let (zip, sums) = assets(release)?;
    fs::create_dir_all(dir).with_context(|| format!("Creating {}", dir.display()))?;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if is_package(&name) || name == SUMS || name.ends_with(".part") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let sums_path = dir.join(SUMS);
    fetch(client, &sums.browser_download_url, &sums_path, MAX_SUMS, |_| {})?;
    let expected = expected_hash(&fs::read_to_string(&sums_path)?, &zip.name)
        .with_context(|| format!("SHA256SUMS.txt in the release does not list {}", zip.name))?;
    let part = dir.join(format!("{}.part", zip.name));
    emit(app, 0, Some(zip.size));
    let mut last = 0;
    let actual = fetch(client, &zip.browser_download_url, &part, super::MAX_RELEASE_ZIP, |done| {
        if done - last >= 1 << 20 || done == zip.size {
            last = done;
            emit(app, done, Some(zip.size));
        }
    })
    .context("Downloading the update")?;
    if actual != expected {
        let _ = fs::remove_file(&part);
        bail!("The downloaded {} does not match SHA256SUMS.txt. Try again.", zip.name);
    }
    let path = dir.join(&zip.name);
    fs::rename(&part, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, assets: &[(&str, &str)]) -> Release {
        Release {
            tag_name: tag.into(),
            name: Some("VI Launcher v0.7.3".into()),
            published_at: None,
            body: None,
            assets: assets
                .iter()
                .map(|(name, url)| Asset { name: (*name).into(), browser_download_url: (*url).into(), size: 10 })
                .collect(),
        }
    }

    const ZIP_URL: &str = "https://github.com/AkashCS12/Launcher/releases/download/vi-0123456789ab/VI-Launcher-v0.7.3-win64.zip";
    const SUMS_URL: &str = "https://github.com/AkashCS12/Launcher/releases/download/vi-0123456789ab/SHA256SUMS.txt";

    #[test]
    fn finds_the_package_and_refuses_foreign_urls() {
        let ok = release("vi-0123456789ab", &[("VI-Launcher-v0.7.3-win64.zip", ZIP_URL), (SUMS, SUMS_URL)]);
        assert_eq!(assets(&ok).unwrap().0.name, "VI-Launcher-v0.7.3-win64.zip");
        let foreign = release("vi-0123456789ab", &[("VI-Launcher-v0.7.3-win64.zip", "https://evil.example/x.zip"), (SUMS, SUMS_URL)]);
        assert!(assets(&foreign).is_err());
        assert!(assets(&release("vi-0123456789ab", &[("vodka-win64.zip", ZIP_URL), (SUMS, SUMS_URL)])).is_err());
        assert!(assets(&release("vi-0123456789ab", &[("VI-Launcher-v0.7.3-win64.zip", ZIP_URL)])).is_err());
    }

    #[test]
    fn compares_release_tags_with_the_build_commit() {
        assert_eq!(tag_commit("vi-0123456789ab"), Some("0123456789ab"));
        assert_eq!(tag_commit("v0.7.3"), None);
        let ok = release("vi-0123456789ab", &[]);
        let update = summary(&ok, 10);
        match current() {
            Some(own) => assert_eq!(update.available, own != "0123456789ab"),
            None => assert!(update.available),
        }
    }

    #[test]
    fn finds_vi_lmb_only_from_this_repository() {
        let url = |name: &str| format!("https://github.com/AkashCS12/Launcher/releases/download/vi-0123456789ab/{name}");
        let zip = url("VI-LMB-v0.8.1-win64.zip");
        let build = url(LMB_BUILD);
        let ok = release("vi-0123456789ab", &[("VI-LMB-v0.8.1-win64.zip", &zip), (LMB_BUILD, &build)]);
        assert_eq!(lmb_assets(&ok).unwrap().0.name, "VI-LMB-v0.8.1-win64.zip");
        let foreign = release("vi-0123456789ab", &[("VI-LMB-v0.8.1-win64.zip", "https://evil.example/x.zip"), (LMB_BUILD, &build)]);
        assert!(lmb_assets(&foreign).is_none());
        assert!(lmb_assets(&release("vi-0123456789ab", &[("VI-LMB-v0.8.1-win64.zip", &zip)])).is_none());
    }

    #[test]
    fn reads_sha256sums() {
        let hash = "a".repeat(64);
        let sums = format!("{hash}  VI-Launcher-v0.7.3-win64.zip\n");
        assert_eq!(expected_hash(&sums, "VI-Launcher-v0.7.3-win64.zip").as_deref(), Some(hash.as_str()));
        assert_eq!(expected_hash(&sums, "other.zip"), None);
        assert_eq!(expected_hash("zz  VI-Launcher-v0.7.3-win64.zip", "VI-Launcher-v0.7.3-win64.zip"), None);
    }
}
