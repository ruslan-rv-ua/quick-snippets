pub mod autostart;
pub mod autotype;
pub mod commands;
pub mod crypto;
pub mod db;
pub mod error_dialogs;
pub mod keyboard_layouts;
pub mod paste;
pub mod paths;
pub mod search;
pub mod secret_clipboard;
pub mod settings;
pub mod startup;
#[cfg(all(test, target_os = "windows"))]
mod test_window_station;
pub mod window_blur;

// ---------------------------------------------------------------------------
// Tray helper types — public and testable (no Tauri runtime needed)
// ---------------------------------------------------------------------------

pub struct TrayMenuLabels {
    pub show: &'static str,
    pub new_snippet: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
}

pub fn get_tray_menu_labels(lang: &str) -> TrayMenuLabels {
    match lang {
        "uk" => TrayMenuLabels {
            show: "Показати",
            new_snippet: "Новий сніпет",
            settings: "Налаштування",
            quit: "Вихід",
        },
        "de" => TrayMenuLabels {
            show: "Anzeigen",
            new_snippet: "Neues Snippet",
            settings: "Einstellungen",
            quit: "Beenden",
        },
        _ => TrayMenuLabels {
            show: "Show",
            new_snippet: "New Snippet",
            settings: "Settings",
            quit: "Quit",
        },
    }
}

/// Generate a 16×16 RGBA tray icon as a flat `Vec<u8>` (1 024 bytes total).
///
/// The icon is a minimalist document outline (white border + grey text lines)
/// on a fully transparent background.
pub fn generate_tray_icon_rgba() -> Vec<u8> {
    let mut data = vec![0u8; 16 * 16 * 4];

    let mut px = |x: usize, y: usize, r: u8, g: u8, b: u8| {
        let i = (y * 16 + x) * 4;
        data[i] = r;
        data[i + 1] = g;
        data[i + 2] = b;
        data[i + 3] = 255;
    };

    // Document border — white/light grey
    for x in 2..=13usize {
        px(x, 1, 220, 220, 220);
        px(x, 14, 220, 220, 220);
    }
    for y in 2..=13usize {
        px(2, y, 220, 220, 220);
        px(13, y, 220, 220, 220);
    }

    // Horizontal "text" lines — medium grey
    for x in 4..=11usize {
        px(x, 4, 170, 170, 170);
        px(x, 6, 170, 170, 170);
        px(x, 8, 170, 170, 170);
    }
    for x in 4..=8usize {
        px(x, 10, 170, 170, 170);
    }

    data
}

/// Whether the main window opens by itself when the app starts. It is always created hidden
/// and without focus; without "Start in tray" it is shown once the start-up is over (see
/// `startup`), with it only when the user asks for it (Ctrl+Alt+Space, the tray icon, a
/// second launch).
pub fn show_window_at_launch(start_in_tray: bool) -> bool {
    !start_in_tray
}

// ---------------------------------------------------------------------------
// Tauri application entry point
// ---------------------------------------------------------------------------

/// Shows the main window and gives it the keyboard. While the app is still starting the
/// request is remembered and the show happens when the start-up is over (see `startup`).
/// `event` is what the page is told: a plain show, or the tray's "new snippet" and "settings".
/// Every way to show the window goes through here.
#[cfg(not(test))]
fn show_main_window(app: &tauri::AppHandle, event: &'static str) {
    use tauri::Manager;

    if app.state::<startup::StartupGate>().ask(event) {
        show_main_window_now(app, event);
    }
}

#[cfg(not(test))]
fn show_main_window_now(app: &tauri::AppHandle, event: &'static str) {
    use tauri::{Emitter, Manager};

    let Some(win) = app.get_webview_window("main") else {
        return;
    };
    let _ = win.show();
    let _ = win.unminimize();
    // The window was created without focus: showing it does not activate it.
    let _ = win.set_focus();
    let _ = win.emit(event, ());
}

/// The last part of the start-up. It runs once: when the page reports that it has its first
/// list, or when the wait for that is over. With a screen reader running it first waits until
/// the embedded browser has settled; then the show that is due happens (see `startup`).
#[cfg(not(test))]
pub(crate) fn finish_startup(app: tauri::AppHandle) {
    use std::time::Duration;
    use tauri::Manager;

    if !app.state::<startup::StartupGate>().begin() {
        return;
    }
    std::thread::spawn(move || {
        let pause = startup::pause_before_first_show_ms(
            startup::screen_reader_running(),
            app.state::<startup::StartupGate>().age_ms(),
        );
        std::thread::sleep(Duration::from_millis(pause));
        if let Some(event) = app.state::<startup::StartupGate>().open() {
            show_main_window_now(&app, event);
        }
    });
}

/// Build the system-tray icon, menu, and event handlers.
#[cfg(not(test))]
fn setup_tray(app: &mut tauri::App, lang: &str) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::{MouseButton, TrayIconBuilder, TrayIconEvent};

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
        .expect("Failed to decode embedded tray icon");

    let labels = get_tray_menu_labels(lang);
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", labels.show, true, None::<&str>)?,
            &MenuItem::with_id(app, "new_snippet", labels.new_snippet, true, None::<&str>)?,
            &MenuItem::with_id(app, "settings_item", labels.settings, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?,
        ],
    )?;

    let _tray = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("QuickSnippets")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app, startup::EVENT_SHOW),
            "new_snippet" => show_main_window(app, "tray:create-snippet"),
            "settings_item" => show_main_window(app, "tray:open-settings"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                ..
            } = event
            {
                show_main_window(tray.app_handle(), startup::EVENT_SHOW);
            }
        })
        .build(app)?;

    Ok(())
}

/// Register the global hotkey Ctrl+Alt+Space that shows the main window.
#[cfg(not(test))]
fn setup_hotkey(app: &mut tauri::App) {
    use commands::AppState;
    use tauri::Manager;
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, ShortcutState};

    let shortcut = tauri_plugin_global_shortcut::Shortcut::new(
        Some(Modifiers::CONTROL | Modifiers::ALT),
        Code::Space,
    );
    let result = app
        .global_shortcut()
        .on_shortcut(shortcut, |app, _s, event| {
            if event.state() == ShortcutState::Pressed {
                show_main_window(app, startup::EVENT_SHOW);
            }
        });
    if result.is_err() {
        let state: tauri::State<AppState> = app.state();
        state.set_pending_notification(
            "Failed to register global hotkey Ctrl+Alt+Space".to_string(),
        );
    }
}

/// Watches the window from the moment its web content loses the keyboard: hides it once the
/// user has left it, and gives the keyboard back while it is still the active window (see
/// `window_blur`). Ends when focus returns or a newer blur starts its own watcher: both
/// change `current`.
#[cfg(not(test))]
fn watch_blur(
    win: tauri::WebviewWindow,
    app_handle: tauri::AppHandle,
    current: std::sync::Arc<std::sync::atomic::AtomicU64>,
    generation: u64,
) {
    use commands::AppState;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    use tauri::{Emitter, Manager};
    use window_blur::{next_blur_step, poll_interval_ms, probe_window, BlurState, BlurStep};

    let hwnd = win.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let blurred_at = Instant::now();
    // Most blurs are the user leaving: the delay then counts from the blur itself.
    let mut inactive_since = Some(blurred_at);
    let mut restore_attempts = 0u32;
    let mut last_restore: Option<Instant> = None;
    let ms = |t: Instant| t.elapsed().as_millis() as u64;

    loop {
        std::thread::sleep(Duration::from_millis(poll_interval_ms(ms(blurred_at))));
        if current.load(Ordering::SeqCst) != generation {
            return;
        }
        let probe = probe_window(hwnd);
        if probe.active {
            inactive_since = None;
        } else if inactive_since.is_none() {
            inactive_since = Some(Instant::now());
        }
        // While the exit-confirmation dialog is showing, the window does not hide.
        let close_pending = app_handle
            .try_state::<AppState>()
            .map(|s| s.is_close_pending())
            .unwrap_or(false);
        let state = BlurState {
            since_blur_ms: ms(blurred_at),
            inactive_ms: inactive_since.map(ms),
            keyboard_elsewhere: probe.keyboard_elsewhere,
            menu_or_move: probe.menu_or_move,
            hide_allowed: !close_pending,
            restore_attempts,
            since_restore_ms: last_restore.map(ms),
        };
        match next_blur_step(state) {
            BlurStep::Wait => {}
            BlurStep::RestoreFocus => {
                restore_attempts += 1;
                last_restore = Some(Instant::now());
                let webview: &tauri::Webview<tauri::Wry> = win.as_ref();
                let _ = webview.set_focus();
            }
            BlurStep::Hide => {
                // The web content clears the search and closes the password dialog only now,
                // not on every blur: the keyboard may only have moved inside the window.
                let _ = win.emit("window:hidden", ());
                let _ = win.hide();
                return;
            }
            BlurStep::Stop => return,
        }
    }
}

/// Attach window event handlers: close-request, focus/blur hide, move/resize save.
#[cfg(not(test))]
fn setup_window_events(win: tauri::WebviewWindow, app_handle: tauri::AppHandle) {
    use commands::AppState;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use tauri::{Emitter, Manager};

    // Debounce tracker for Moved / Resized saves.
    let last_save: Arc<Mutex<Option<std::time::Instant>>> = Arc::new(Mutex::new(None));
    // Counts focus changes of the web content. A blur starts a watcher that hides the
    // window after a delay; any later focus change makes that watcher stop.
    let blur_generation: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
    let win_ev = win.clone();

    win.on_window_event(move |event| match event {
        tauri::WindowEvent::CloseRequested { api, .. } => {
            let confirm = app_handle
                .try_state::<AppState>()
                .and_then(|s| s.settings.lock().ok().map(|st| st.confirm_on_close))
                .unwrap_or(true);
            if confirm {
                api.prevent_close();
                // Mark that exit-confirmation dialog is visible so
                // the Focused(false) handler does NOT hide the window.
                if let Some(state) = app_handle.try_state::<AppState>() {
                    state.set_close_pending(true);
                }
                let _ = win_ev.emit("window:close-request", ());
            } else {
                app_handle.exit(0);
            }
        }
        tauri::WindowEvent::Focused(focused) => {
            // Focus is back, or lost again: a watcher from an earlier blur stops.
            let generation = blur_generation.fetch_add(1, Ordering::SeqCst) + 1;
            if !*focused {
                let current = blur_generation.clone();
                let w = win_ev.clone();
                let app = app_handle.clone();
                std::thread::spawn(move || watch_blur(w, app, current, generation));
            }
        }
        tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
            // Debounce: save at most once per 500 ms
            let should_save = {
                let mut last = last_save.lock().unwrap_or_else(|e| e.into_inner());
                let now = std::time::Instant::now();
                let save = last.is_none_or(|t| now.duration_since(t).as_millis() >= 500);
                if save {
                    *last = Some(now);
                }
                save
            };
            if should_save {
                if let Some(state) = app_handle.try_state::<AppState>() {
                    if let Ok(mut guard) = state.settings.lock() {
                        if let Ok(pos) = win_ev.outer_position() {
                            guard.window_state.x = pos.x;
                            guard.window_state.y = pos.y;
                        }
                        if let Ok(size) = win_ev.outer_size() {
                            guard.window_state.width = size.width;
                            guard.window_state.height = size.height;
                        }
                        let path = settings::get_settings_path();
                        let _ = settings::save_settings_to_path(&guard, &path);
                    }
                }
            }
        }
        _ => {}
    });
}

#[cfg(not(test))]
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use commands::AppState;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;
    use tauri::Manager;

    // Force WebView2/Chromium to always initialise the accessibility
    // (UIA) tree.  Without this flag the renderer delays accessibility
    // activation until a screen reader is detected **while the window
    // is visible**.  When `start_in_tray` is true the window is hidden
    // at launch, so the detection never happens and the UIA provider
    // stays dormant — the screen reader sees nothing even after the
    // window is shown later.
    //
    // The env-var must be set *before* the WebView2 runtime is created.
    // Called before any threads are spawned (single-threaded main).
    std::env::set_var(
        "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
        "--force-renderer-accessibility",
    );

    // Settings first: the dialog for a database that cannot be opened speaks
    // the language chosen in them.
    let app_settings = settings::load_settings();

    let db_path = db::get_db_path();
    let conn = db::open_db_at_startup(
        &db_path,
        &error_dialogs::dialog_language(&app_settings.language),
    );

    let startup_gate = startup::StartupGate::new(show_window_at_launch(app_settings.start_in_tray));

    let secret_copies = secret_clipboard::SecretCopies::new(
        secret_clipboard::SystemClipboard,
        secret_clipboard::Timing::APP,
    );
    let paster = paste::Paster::new(std::sync::Arc::clone(&secret_copies));

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            show_main_window(app, startup::EVENT_SHOW);
        }))
        .manage(AppState {
            conn: Mutex::new(conn),
            settings: Mutex::new(app_settings),
            pending_notification: Mutex::new(None),
            close_confirmation_pending: AtomicBool::new(false),
            keyboard_layouts: Default::default(),
            secret_copies,
            paster,
        })
        .manage(startup_gate)
        .invoke_handler(tauri::generate_handler![
            commands::tauri_commands::search_snippets,
            commands::tauri_commands::get_snippet_by_id,
            commands::tauri_commands::create_snippet,
            commands::tauri_commands::activate_snippet,
            commands::tauri_commands::update_snippet,
            commands::tauri_commands::delete_snippet,
            commands::tauri_commands::get_sorted_snippets,
            commands::tauri_commands::get_settings,
            commands::tauri_commands::get_system_language,
            commands::tauri_commands::save_settings,
            commands::tauri_commands::get_pending_notification,
            commands::tauri_commands::autotype_snippet,
            commands::tauri_commands::autotype_snippet_then_enter,
            commands::tauri_commands::quit_app,
            commands::tauri_commands::cancel_close,
            commands::tauri_commands::frontend_ready,
        ])
        .setup(|app| {
            // ── Create the main window ────────────────────────────────────
            // Tauri does not create it by itself (`"create": false` in tauri.conf.json): it
            // is always created hidden and without focus, and shown later. With "Start in
            // tray" that is when the user asks for it; without it, when the start-up is over
            // (`finish_startup`; `startup` has the reasons).
            // Up to 0.3.3 the window was created visible. With "Start in tray" it was hidden
            // a moment later: at every such start it was on screen for a quarter of a second,
            // took the keyboard from the program the user was in, and a screen reader
            // announced it. Without "Start in tray" the page got the keyboard while it was
            // still loading, which a screen reader read with repeated phrases or, with a new
            // browser profile, the wrong way altogether. A window that is only created hidden
            // still takes the keyboard, invisibly, because the web content focuses itself
            // when it is created; hence also "without focus".
            //
            // The embedded browser (WebView2) gets its own data folder next to the exe
            // (`paths::get_webview_data_dir`). Without it Tauri puts the browser profile in
            // %LOCALAPPDATA%\com.quicksnippets.app: outside the portable folder, and shared
            // by every copy of the app on the computer. Versions up to 0.3.3 did so; that
            // folder is left alone now, for any older copy that still uses it.
            let window_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .expect("main window is not configured")
                .clone();
            let win = tauri::WebviewWindowBuilder::from_config(app.handle(), &window_config)?
                .visible(false)
                .focused(false)
                .data_directory(paths::get_webview_data_dir())
                .build()?;

            // ── Apply saved window state ──────────────────────────────────
            {
                let state: tauri::State<AppState> = app.state();
                let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
                settings::apply_window_state(&win, &s.window_state);
            }

            // ── Resolve display language ──────────────────────────────────
            let lang = {
                let state: tauri::State<AppState> = app.state();
                let configured = state
                    .settings
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .language
                    .clone();
                if configured.is_empty() {
                    settings::detect_language()
                } else {
                    configured
                }
            };

            setup_tray(app, &lang)?;
            setup_hotkey(app);
            setup_window_events(win, app.handle().clone());

            // The page reports when it is ready (`frontend_ready`). If it never does, the
            // start-up goes on without it, so the window still opens.
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(startup::READY_TIMEOUT_MS));
                finish_startup(handle);
            });

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            // Every way to quit ends here (the tray, the window's close button, Alt+F4): a copy
            // of an encrypted snippet whose clearing still waits must not outlive the app in
            // the clipboard (TASK-58).
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<AppState>() {
                    state.secret_copies.clear_now();
                }
            }
        });
}

// ---------------------------------------------------------------------------
// Tests — tray helpers and AppState
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::AppState;

    // === Window at launch ===

    #[test]
    fn test_window_opens_at_launch_by_default() {
        assert!(show_window_at_launch(false));
    }

    #[test]
    fn test_window_stays_hidden_at_launch_with_start_in_tray() {
        assert!(!show_window_at_launch(true));
    }

    // === Tray icon ===

    /// Index of the first byte (red) of pixel (x, y) in the icon: rows of 16 pixels from the
    /// top, 4 bytes (RGBA) each.
    fn pixel(x: usize, y: usize) -> usize {
        (y * 16 + x) * 4
    }

    #[test]
    fn test_generate_tray_icon_is_16x16() {
        let icon_data = generate_tray_icon_rgba();
        assert_eq!(icon_data.len(), 16 * 16 * 4);
    }

    #[test]
    fn test_generate_tray_icon_not_all_transparent() {
        let icon_data = generate_tray_icon_rgba();
        let has_visible = icon_data.chunks(4).any(|pixel| pixel[3] > 0);
        assert!(has_visible);
    }

    // === Tray menu labels ===

    #[test]
    fn test_tray_menu_labels_en() {
        let labels = get_tray_menu_labels("en");
        assert_eq!(labels.show, "Show");
        assert_eq!(labels.new_snippet, "New Snippet");
        assert_eq!(labels.settings, "Settings");
        assert_eq!(labels.quit, "Quit");
    }

    #[test]
    fn test_tray_menu_labels_uk() {
        let labels = get_tray_menu_labels("uk");
        assert_eq!(labels.show, "Показати");
        assert_eq!(labels.new_snippet, "Новий сніпет");
        assert_eq!(labels.settings, "Налаштування");
        assert_eq!(labels.quit, "Вихід");
    }

    #[test]
    fn test_tray_menu_labels_de() {
        // "de" is explicitly supported — must return German labels, not English fallback
        let labels = get_tray_menu_labels("de");
        assert_eq!(labels.show, "Anzeigen");
        assert_eq!(labels.new_snippet, "Neues Snippet");
        assert_eq!(labels.settings, "Einstellungen");
        assert_eq!(labels.quit, "Beenden");
    }

    #[test]
    fn test_tray_menu_labels_unknown_defaults_to_en() {
        let labels = get_tray_menu_labels("xx");
        assert_eq!(labels.show, "Show");
    }

    #[test]
    fn test_generate_tray_icon_border_pixels_opaque() {
        // Pixels on the document border (e.g. top edge y=1, x=2..13) must be fully opaque
        let data = generate_tray_icon_rgba();
        for x in 2usize..=13 {
            // top border row
            let i = pixel(x, 1);
            assert_eq!(
                data[i + 3],
                255,
                "top border pixel ({x},1) should be opaque"
            );
            // bottom border row
            let i = pixel(x, 14);
            assert_eq!(
                data[i + 3],
                255,
                "bottom border pixel ({x},14) should be opaque"
            );
        }
        for y in 2usize..=13 {
            // left border column
            let i = pixel(2, y);
            assert_eq!(
                data[i + 3],
                255,
                "left border pixel (2,{y}) should be opaque"
            );
            // right border column
            let i = pixel(13, y);
            assert_eq!(
                data[i + 3],
                255,
                "right border pixel (13,{y}) should be opaque"
            );
        }
    }

    #[test]
    fn test_generate_tray_icon_border_pixels_color() {
        // Border pixels should be light grey (220, 220, 220)
        let data = generate_tray_icon_rgba();
        let i = pixel(2, 1); // top-left corner of border
        assert_eq!(data[i], 220, "R should be 220");
        assert_eq!(data[i + 1], 220, "G should be 220");
        assert_eq!(data[i + 2], 220, "B should be 220");
    }

    #[test]
    fn test_generate_tray_icon_text_line_pixels() {
        // "Text" line pixels (y=4,6,8, x=4..11) should be medium grey (170, 170, 170) and opaque
        let data = generate_tray_icon_rgba();
        for y in [4usize, 6, 8] {
            for x in 4usize..=11 {
                let i = pixel(x, y);
                assert_eq!(data[i], 170, "R at ({x},{y}) should be 170");
                assert_eq!(data[i + 1], 170, "G at ({x},{y}) should be 170");
                assert_eq!(data[i + 2], 170, "B at ({x},{y}) should be 170");
                assert_eq!(data[i + 3], 255, "A at ({x},{y}) should be 255");
            }
        }
        // Shorter line at y=10, x=4..8
        for x in 4usize..=8 {
            let i = pixel(x, 10);
            assert_eq!(data[i], 170, "R at ({x},10) should be 170");
            assert_eq!(data[i + 3], 255, "A at ({x},10) should be 255");
        }
    }

    #[test]
    fn test_generate_tray_icon_corner_transparent() {
        // Corners of the 16x16 grid (outside the document border) should be fully transparent
        let data = generate_tray_icon_rgba();
        // Top-left absolute corner
        let i = pixel(0, 0);
        assert_eq!(data[i + 3], 0, "pixel (0,0) should be transparent");
        // Top-right absolute corner
        let i = pixel(15, 0);
        assert_eq!(data[i + 3], 0, "pixel (15,0) should be transparent");
    }

    // === AppState pending notification ===

    #[test]
    fn test_pending_notification_set_and_clear() {
        let state = AppState::new_for_test();
        state.set_pending_notification("Warning message".to_string());
        assert_eq!(
            state.take_pending_notification(),
            Some("Warning message".to_string())
        );
        assert_eq!(state.take_pending_notification(), None); // one-shot
    }

    // === Close confirmation pending flag ===

    #[test]
    fn test_close_pending_default_false() {
        let state = AppState::new_for_test();
        assert!(!state.is_close_pending());
    }

    #[test]
    fn test_close_pending_set_and_cancel() {
        let state = AppState::new_for_test();
        state.set_close_pending(true);
        assert!(state.is_close_pending());
        state.set_close_pending(false);
        assert!(!state.is_close_pending());
    }
}
