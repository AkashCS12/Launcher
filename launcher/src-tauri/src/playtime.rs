//! Time spent in the game, kept beside the launcher's settings.

use std::{
    fs,
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

const FILE: &str = "playtime.json";
/// Shorter runs are failed starts, not play.
const MIN_SESSION: Duration = Duration::from_secs(60);

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct PlayStats {
    pub total_seconds: u64,
    pub sessions: u64,
    pub last_seconds: u64,
    pub longest_seconds: u64,
    /// Seconds since the Unix epoch.
    pub last_ended: Option<u64>,
}

pub(crate) fn read(base: &Path) -> PlayStats {
    fs::read(base.join(FILE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub(crate) fn record(base: &Path, played: Duration) -> Option<PlayStats> {
    if played < MIN_SESSION {
        return None;
    }
    let seconds = played.as_secs();
    let mut stats = read(base);
    stats.total_seconds = stats.total_seconds.saturating_add(seconds);
    stats.sessions += 1;
    stats.last_seconds = seconds;
    stats.longest_seconds = stats.longest_seconds.max(seconds);
    stats.last_ended = SystemTime::now().duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs());
    let staged = base.join(format!("{FILE}.tmp"));
    let bytes = serde_json::to_vec_pretty(&stats).ok()?;
    fs::write(&staged, bytes).ok()?;
    fs::rename(&staged, base.join(FILE)).ok()?;
    Some(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_add_up_and_short_runs_do_not_count() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), PlayStats::default());
        assert!(record(dir.path(), Duration::from_secs(20)).is_none());
        record(dir.path(), Duration::from_secs(3600)).unwrap();
        let stats = record(dir.path(), Duration::from_secs(600)).unwrap();
        assert_eq!((stats.total_seconds, stats.sessions, stats.last_seconds, stats.longest_seconds), (4200, 2, 600, 3600));
        assert_eq!(read(dir.path()), stats);
        fs::write(dir.path().join(FILE), b"not json").unwrap();
        assert_eq!(read(dir.path()), PlayStats::default());
    }
}
