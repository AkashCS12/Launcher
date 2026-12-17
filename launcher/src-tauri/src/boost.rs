//! Game Boost: while the game runs, Windows' power mode is raised to Best
//! performance (on mains power only) and the launcher hands its own memory
//! back. The power mode the user had is written down first and put back when
//! the game ends, or on the next launcher start if the launcher was killed.
//! Nothing here touches the game process or its settings.

use std::{
    fs,
    path::{Path, PathBuf},
};

const STATE_FILE: &str = "boost-power-mode.txt";

/// Windows power mode overlays ("Power mode" in Settings → System → Power).
pub(crate) const BALANCED: &str = "00000000-0000-0000-0000-000000000000";
pub(crate) const BEST_PERFORMANCE: &str = "ded574b5-45a0-4f42-8737-46345c09c238";
const KNOWN: &[&str] = &[
    BALANCED,
    BEST_PERFORMANCE,
    "961cc777-2547-4f9d-8174-7d86181b8a7a", // Best power efficiency
    "3af9b8d9-7c97-431d-ad78-34a8bfea439f", // Better battery
];

fn state_path(base: &Path) -> PathBuf {
    base.join(STATE_FILE)
}

fn known(mode: &str) -> Option<&'static str> {
    KNOWN.iter().copied().find(|k| k.eq_ignore_ascii_case(mode.trim()))
}

/// The system calls Game Boost needs, so the decisions below can be tested.
pub(crate) trait Power {
    fn on_mains(&self) -> bool;
    fn mode(&self) -> Option<String>;
    fn set_mode(&self, mode: &str) -> bool;
}

/// Raises the power mode for one game session; returns whether it changed.
pub(crate) fn raise(base: &Path, power: &impl Power) -> bool {
    // A mode left from a session that never ended is the user's real one.
    restore(base, power);
    if !power.on_mains() {
        return false;
    }
    let Some(previous) = power.mode().as_deref().and_then(known) else {
        return false;
    };
    if previous == BEST_PERFORMANCE {
        return false;
    }
    if fs::write(state_path(base), previous).is_err() {
        return false;
    }
    if power.set_mode(BEST_PERFORMANCE) {
        true
    } else {
        let _ = fs::remove_file(state_path(base));
        false
    }
}

/// Puts back the power mode written down by [`raise`], unless the user
/// changed it since. Keeps the note while on battery, where Windows keeps a
/// separate mode, so the plugged-in mode is restored later.
pub(crate) fn restore(base: &Path, power: &impl Power) {
    let path = state_path(base);
    let Ok(saved) = fs::read_to_string(&path) else { return };
    let Some(previous) = known(&saved) else {
        let _ = fs::remove_file(&path);
        return;
    };
    if !power.on_mains() {
        return;
    }
    let current = power.mode();
    let ours = current.as_deref().and_then(known) == Some(BEST_PERFORMANCE);
    if !ours || power.set_mode(previous) {
        let _ = fs::remove_file(&path);
    }
}

#[cfg(windows)]
pub(crate) struct System;

#[cfg(windows)]
impl Power for System {
    fn on_mains(&self) -> bool {
        win::on_mains()
    }
    fn mode(&self) -> Option<String> {
        win::overlay()
    }
    fn set_mode(&self, mode: &str) -> bool {
        win::set_overlay(mode)
    }
}

/// One game session with Game Boost on; dropping it ends the boost.
pub(crate) struct Session {
    #[cfg_attr(not(windows), allow(dead_code))]
    base: PathBuf,
    raised: bool,
}

impl Session {
    /// `power`: Best performance power mode. `lean`: trim the launcher.
    pub(crate) fn begin(base: &Path, power: bool, lean: bool) -> Self {
        #[cfg(windows)]
        {
            let raised = power && raise(base, &System);
            if lean {
                win::trim_launcher();
            }
            Self { base: base.to_path_buf(), raised }
        }
        #[cfg(not(windows))]
        {
            let _ = (power, lean);
            Self { base: base.to_path_buf(), raised: false }
        }
    }

    pub(crate) fn raised(&self) -> bool {
        self.raised
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.raised {
            restore(&self.base, &System);
        }
    }
}

/// At launcher start: undo a boost left behind by a crash or a forced exit.
pub(crate) fn recover(base: &Path) {
    #[cfg(windows)]
    restore(base, &System);
    #[cfg(not(windows))]
    let _ = base;
}

#[cfg(windows)]
mod win {
    use windows::{
        Win32::System::{
            LibraryLoader::{GetProcAddress, LoadLibraryW},
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            ProcessStatus::K32EmptyWorkingSet,
            Threading::GetCurrentProcess,
        },
        core::{GUID, s, w},
    };

    type GetOverlay = unsafe extern "system" fn(*mut GUID) -> u32;
    type SetOverlay = unsafe extern "system" fn(GUID) -> u32;

    // Loaded at run time: these powrprof.dll exports are missing on old
    // Windows 10 builds, where Game Boost then does nothing.
    fn export(name: windows::core::PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
        // SAFETY: powrprof.dll is a system library; the name is NUL-terminated.
        unsafe {
            let module = LoadLibraryW(w!("powrprof.dll")).ok()?;
            GetProcAddress(module, name)
        }
    }

    pub(super) fn on_mains() -> bool {
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: writes one SYSTEM_POWER_STATUS.
        unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.ACLineStatus == 1
    }

    pub(super) fn overlay() -> Option<String> {
        let get = export(s!("PowerGetEffectiveOverlayScheme"))?;
        // SAFETY: the export has this signature on every Windows that has it.
        let get: GetOverlay = unsafe { std::mem::transmute(get) };
        let mut guid = GUID::zeroed();
        // SAFETY: writes one GUID.
        (unsafe { get(&mut guid) } == 0).then(|| format!("{guid:?}").to_ascii_lowercase())
    }

    pub(super) fn set_overlay(mode: &str) -> bool {
        let Ok(guid) = GUID::try_from(mode) else { return false };
        let Some(set) = export(s!("PowerSetActiveOverlayScheme")) else { return false };
        // SAFETY: the export has this signature on every Windows that has it.
        let set: SetOverlay = unsafe { std::mem::transmute(set) };
        // SAFETY: the GUID is passed by value.
        unsafe { set(guid) == 0 }
    }

    /// Moves the launcher's idle pages out of RAM for the game.
    pub(super) fn trim_launcher() {
        // SAFETY: the pseudo handle of this process.
        unsafe {
            let _ = K32EmptyWorkingSet(GetCurrentProcess());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    struct Fake {
        mains: Cell<bool>,
        mode: RefCell<Option<String>>,
        works: bool,
    }

    impl Fake {
        fn new(mode: &str) -> Self {
            Self { mains: Cell::new(true), mode: RefCell::new(Some(mode.into())), works: true }
        }
    }

    impl Power for Fake {
        fn on_mains(&self) -> bool {
            self.mains.get()
        }
        fn mode(&self) -> Option<String> {
            self.mode.borrow().clone()
        }
        fn set_mode(&self, mode: &str) -> bool {
            if self.works {
                *self.mode.borrow_mut() = Some(mode.into());
            }
            self.works
        }
    }

    #[test]
    fn raises_and_restores_the_users_mode() {
        let dir = tempfile::tempdir().unwrap();
        let power = Fake::new(BALANCED);
        assert!(raise(dir.path(), &power));
        assert_eq!(power.mode().as_deref(), Some(BEST_PERFORMANCE));
        restore(dir.path(), &power);
        assert_eq!(power.mode().as_deref(), Some(BALANCED));
        assert!(!state_path(dir.path()).exists());
    }

    #[test]
    fn leaves_battery_best_performance_and_unknown_modes_alone() {
        let dir = tempfile::tempdir().unwrap();
        let power = Fake::new(BALANCED);
        power.mains.set(false);
        assert!(!raise(dir.path(), &power));
        assert_eq!(power.mode().as_deref(), Some(BALANCED));

        let power = Fake::new(BEST_PERFORMANCE);
        assert!(!raise(dir.path(), &power));
        let power = Fake::new("12345678-1234-1234-1234-123456789abc");
        assert!(!raise(dir.path(), &power));
        assert!(!state_path(dir.path()).exists());
    }

    #[test]
    fn a_mode_changed_by_the_user_wins_and_battery_defers_the_restore() {
        let dir = tempfile::tempdir().unwrap();
        let power = Fake::new(BALANCED);
        assert!(raise(dir.path(), &power));
        power.mains.set(false);
        restore(dir.path(), &power);
        assert!(state_path(dir.path()).exists(), "kept until plugged in again");
        power.mains.set(true);
        *power.mode.borrow_mut() = Some("961cc777-2547-4f9d-8174-7d86181b8a7a".into());
        restore(dir.path(), &power);
        assert_eq!(power.mode().as_deref(), Some("961cc777-2547-4f9d-8174-7d86181b8a7a"));
        assert!(!state_path(dir.path()).exists());
    }

    #[test]
    fn a_failed_switch_leaves_no_note_and_a_crash_is_recovered() {
        let dir = tempfile::tempdir().unwrap();
        let mut power = Fake::new(BALANCED);
        power.works = false;
        assert!(!raise(dir.path(), &power));
        assert!(!state_path(dir.path()).exists());

        let power = Fake::new(BALANCED);
        assert!(raise(dir.path(), &power));
        // The launcher died here; the next session starts from the user's mode.
        assert!(raise(dir.path(), &power));
        assert_eq!(fs::read_to_string(state_path(dir.path())).unwrap(), BALANCED);
    }
}
