//! Windows Firewall rules that keep VI.exe, and every mod running inside it, off the network.
//! `scripts/block-network.ps1` adds and removes them; this runs it elevated.

use anyhow::{Context, Result, bail, ensure};
use std::path::Path;

use crate::config::Config;

const RULE: &str = "VI Launcher: block VI.exe (Outbound)";

fn script(core: &Path) -> Result<std::path::PathBuf> {
    let script = core.join("scripts").join("block-network.ps1");
    ensure!(script.is_file(), "scripts\\block-network.ps1 is missing beside VI.exe. Reinstall VI with Update from ZIP.");
    Ok(script)
}

#[cfg(windows)]
pub fn blocked(config: &Config) -> Result<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = crate::mods::core_dir(config)?;
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "if (Get-NetFirewallRule -DisplayName '{RULE}' -ErrorAction SilentlyContinue) {{ exit 0 }} else {{ exit 1 }}"
        ))
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .context("Could not ask Windows Firewall")?;
    Ok(output.status.success())
}

#[cfg(not(windows))]
pub fn blocked(_: &Config) -> Result<bool> {
    Ok(false)
}

#[cfg(windows)]
pub fn set(config: &Config, block: bool) -> Result<bool> {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, w};

    let core = crate::mods::core_dir(config)?.to_path_buf();
    let script = script(&core)?;
    let quote = |p: &Path| -> Result<String> {
        let text = p.to_string_lossy();
        ensure!(!text.contains('"') && !text.ends_with('\\'), "VI's folder has a character Windows cannot pass on");
        Ok(format!("\"{text}\""))
    };
    let mut parameters = format!(
        "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File {} -Destination {}",
        quote(&script)?,
        quote(&core)?
    );
    if !block {
        parameters.push_str(" -Remove");
    }
    let parameters = HSTRING::from(parameters);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: w!("powershell.exe"),
        lpParameters: PCWSTR(parameters.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // SAFETY: a sized structure whose strings outlive the call.
    if let Err(error) = unsafe { ShellExecuteExW(&mut info) } {
        if (error.code().0 as u32) & 0xFFFF == 1223 {
            bail!("Windows asked for permission and it was declined. Nothing changed.");
        }
        bail!("Could not start PowerShell: {error}");
    }
    ensure!(!info.hProcess.is_invalid(), "Could not start PowerShell");
    // SAFETY: the process handle ShellExecuteExW returned; closed below.
    let code = unsafe {
        let mut code = 1u32;
        if WaitForSingleObject(info.hProcess, 120_000) == WAIT_OBJECT_0 {
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
        }
        let _ = CloseHandle(info.hProcess);
        code
    };
    ensure!(code == 0, "The firewall script stopped with code {code}. Nothing may have changed.");
    blocked(config)
}

#[cfg(not(windows))]
pub fn set(config: &Config, _block: bool) -> Result<bool> {
    let core = crate::mods::core_dir(config)?;
    script(core)?;
    bail!("Windows Firewall rules are only available on Windows")
}
