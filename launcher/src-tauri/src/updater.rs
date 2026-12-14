//! Local release helpers. VI Launcher has no self-updater: nothing here
//! downloads, checks for or installs a release. Updates come from a rebuild.

use std::{fs::File, io::Read, path::Path};

use anyhow::{Context, Result, anyhow, ensure};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

const MAX_RUNTIME_SIZE: u64 = 128 * 1024 * 1024;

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

// Claim either shutdown or a file transaction (save import) under one lock,
// so the launcher never closes halfway through moving saves.
#[derive(Default)]
struct CloseGate(std::sync::Mutex<bool>);

impl CloseGate {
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
}
