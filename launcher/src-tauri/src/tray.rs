//! Keeps the launcher in the notification area while the game runs. The
//! launcher must stay alive then: it owns the game's output pipes (logs,
//! console, frame rate, crash diagnostics), and quitting it stops the game.
//! Without a tray icon (Linux, or if Windows refuses one) the window minimizes.

use tauri::{AppHandle, Manager, Runtime};

#[cfg(windows)]
const TRAY_ID: &str = "main";

#[cfg(windows)]
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    use tauri::{
        menu::{Menu, MenuItem},
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let show = MenuItem::with_id(app, "show", "Show VI Launcher", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Stop the game and quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("VI Launcher: game running")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => restore(app),
            "quit" => {
                let _ = app.state::<crate::Launcher>().runner.stop();
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => restore(tray.app_handle()),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?.set_visible(false)
}

#[cfg(not(windows))]
pub fn create(_: &AppHandle) -> tauri::Result<()> {
    Ok(())
}

#[cfg(windows)]
fn tray_visible<R: Runtime>(app: &AppHandle<R>, visible: bool) -> bool {
    app.tray_by_id(TRAY_ID)
        .is_some_and(|tray| tray.set_visible(visible).is_ok())
}

#[cfg(not(windows))]
fn tray_visible<R: Runtime>(_: &AppHandle<R>, _: bool) -> bool {
    false
}

// While the game runs the launcher only needs its backend; the hidden page
// can give its memory back. WebView2 restores it when the target is Normal.
#[cfg(windows)]
fn webview_memory<R: Runtime>(window: &tauri::WebviewWindow<R>, low: bool) {
    let _ = window.with_webview(move |webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            ICoreWebView2_19,
        };
        use windows_core::Interface;
        let level = if low {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        // SAFETY: COM calls on the live controller, on the WebView's thread.
        unsafe {
            if let Ok(core) = webview.controller().CoreWebView2()
                && let Ok(core) = core.cast::<ICoreWebView2_19>()
            {
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
fn webview_memory<R: Runtime>(_: &tauri::WebviewWindow<R>, _: bool) {}

/// Hides the window behind the tray icon, or minimizes it without one.
/// `lean` lowers the hidden page's memory until the window comes back.
pub fn hide<R: Runtime>(app: &AppHandle<R>, lean: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    if !tray_visible(app, true) || window.hide().is_err() {
        let _ = window.minimize();
    } else if lean {
        webview_memory(&window, true);
    }
}

/// Brings the window back and removes the tray icon.
pub fn restore<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        webview_memory(&window, false);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    tray_visible(app, false);
}

/// Whether closing the window can hide it in the tray instead.
pub fn available<R: Runtime>(app: &AppHandle<R>) -> bool {
    #[cfg(windows)]
    return app.tray_by_id(TRAY_ID).is_some();
    #[cfg(not(windows))]
    {
        let _ = app;
        false
    }
}
