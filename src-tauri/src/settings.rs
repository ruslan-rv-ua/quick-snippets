// Settings load/save
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

// ------------------------------------------------------------------
// Structs
// ------------------------------------------------------------------

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
pub struct WindowState {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Default for WindowState {
    fn default() -> Self {
        WindowState {
            x: 100,
            y: 100,
            width: 680,
            height: 520,
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub start_in_tray: bool,
    pub autostart: bool,
    pub confirm_on_close: bool,
    pub language: String,
    pub window_state: WindowState,
    /// Inter-character delay in milliseconds for autotype (0 = no delay).
    pub autotype_delay_ms: u64,
    /// "Auto-type method" (TASK-59): `"type"`, character by character (autotype.rs), or
    /// `"paste"`, through the clipboard with Ctrl+V (`crate::paste`). Anything else types, and so
    /// does a settings file without this field (0.3.8 and older).
    pub autotype_method: String,
    pub sort_mode: String,
    pub sort_direction: String,
    /// "Clear the clipboard after copying an encrypted snippet": seconds after the copy, 0 for
    /// never (`crate::secret_clipboard::clear_delay`). A settings file from before 0.4.0 has no
    /// such field and gets the default, 1 minute.
    pub clear_clipboard_after_secs: u64,
    /// "Allow copying encrypted snippets" (TASK-60): whether Enter, or a click, may put the text of
    /// an encrypted snippet into the clipboard (`crate::commands::activate_snippet_inner`). Off by
    /// default, also for a settings file without this field (0.3.8 and older): Shift+Enter types
    /// an encrypted snippet without the clipboard.
    pub allow_encrypted_copy: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "dark".to_string(),
            start_in_tray: false,
            autostart: false,
            confirm_on_close: true,
            language: "".to_string(),
            window_state: WindowState::default(),
            autotype_delay_ms: 1,
            autotype_method: crate::paste::METHOD_TYPE.to_string(),
            sort_mode: "modified".to_string(),
            sort_direction: "desc".to_string(),
            clear_clipboard_after_secs: crate::secret_clipboard::DEFAULT_CLEAR_AFTER_SECS,
            allow_encrypted_copy: false,
        }
    }
}

// ------------------------------------------------------------------
// Path helpers
// ------------------------------------------------------------------

/// Returns the path to `settings.json` in the data directory.
pub fn get_settings_path() -> PathBuf {
    crate::paths::get_data_dir().join("settings.json")
}

// ------------------------------------------------------------------
// Pure (testable) load / save
// ------------------------------------------------------------------

/// Load settings from an explicit path.
///
/// * Path is a directory (e.g. Scoop `persist` stub) → remove it, then treat as absent.
/// * File absent → create it with defaults and return `Ok(Settings::default())`.
/// * File present but invalid JSON → return `Err`.
pub fn load_settings_from_path(path: &Path) -> Result<Settings> {
    if path.is_dir() {
        // Scoop creates a directory stub when the file doesn't exist in the
        // release archive and `persist` is listed in the manifest.
        std::fs::remove_dir_all(path)?;
    }
    if !path.exists() {
        let defaults = Settings::default();
        save_settings_to_path(&defaults, path)?;
        return Ok(defaults);
    }
    let content = std::fs::read_to_string(path)?;
    // Strip UTF-8 BOM (EF BB BF / U+FEFF) that PowerShell 5.x `Set-Content
    // -Encoding UTF8` silently prepends. Without this serde_json rejects the
    // file even though the payload (e.g. `{}`) is otherwise valid JSON.
    let content = content.strip_prefix('\u{FEFF}').unwrap_or(&content);
    let settings: Settings = serde_json::from_str(content)?;
    Ok(settings)
}

/// Serialize `settings` as pretty JSON and write to `path`.
///
/// Every save of the settings goes through here (the settings dialog, the window position, the
/// sort order), and `path` ends up holding either the old file or the complete new one, never
/// a mix: see [`replace_file`].
pub fn save_settings_to_path(settings: &Settings, path: &Path) -> Result<()> {
    let json = serde_json::to_string_pretty(settings)?;
    replace_file(path, json.as_bytes(), |file, bytes| file.write_all(bytes))?;
    Ok(())
}

/// The temporary file a save writes before it replaces `path`: `settings.json.tmp` next to
/// `settings.json`, in the same folder (under Scoop the data folder is a junction, and a
/// rename only replaces a file within one volume). Nothing ever reads it as the settings.
pub fn temp_path_for(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    path.with_file_name(name)
}

/// Saves run one at a time: the settings dialog and the window position may save at once,
/// and both use the same temporary file.
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Replaces `path` with `bytes`, written by `write` (the real save passes `write_all`; tests
/// pass one that fails half-way).
///
/// 1. The old file is opened for writing without changing it: a read-only file, or one another
///    program holds, fails here with the reason Windows gives, before anything is written.
/// 2. The bytes go to [`temp_path_for`], which is created anew (a file left there by an
///    interrupted save is written over) and flushed to disk.
/// 3. The temporary file is renamed over `path` in one step.
///
/// If a step fails, `path` is left as it was, byte for byte, and the temporary file is removed.
fn replace_file(
    path: &Path,
    bytes: &[u8],
    write: impl FnOnce(&mut std::fs::File, &[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let _one_at_a_time = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    match std::fs::OpenOptions::new().write(true).open(path) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }

    let tmp = temp_path_for(path);
    remove_leftover(&tmp);
    let result = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        write(&mut file, bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        remove_leftover(&tmp);
    }
    result
}

/// Removes a temporary file, also a read-only one; a missing file or a failure is ignored (the
/// next step then reports what is wrong).
fn remove_leftover(tmp: &Path) {
    if std::fs::remove_file(tmp).is_ok() {
        return;
    }
    if let Ok(meta) = std::fs::symlink_metadata(tmp) {
        if meta.is_file() && meta.permissions().readonly() {
            let mut perms = meta.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perms.set_readonly(false);
            if std::fs::set_permissions(tmp, perms).is_ok() {
                let _ = std::fs::remove_file(tmp);
            }
        }
    }
}

// ------------------------------------------------------------------
// Validate window state (pure, testable)
// ------------------------------------------------------------------

/// Guard against off-screen positions and sizes below the minimum.
pub fn validate_window_state(state: &WindowState) -> WindowState {
    let mut result = state.clone();

    // Position sanity check
    if state.x < -1000 || state.y < -1000 || state.x > 10000 || state.y > 10000 {
        result.x = 100;
        result.y = 100;
    }

    // Minimum size
    if state.width < 480 || state.height < 320 {
        result.width = 680;
        result.height = 520;
    }

    result
}

// ------------------------------------------------------------------
// Language detection
// ------------------------------------------------------------------

/// Map a locale name such as `"de-AT"` or `"uk_UA.UTF-8"` to a language the
/// app supports: `"uk"`, `"de"` or `"en"`. Anything else becomes `"en"`.
pub fn language_from_locale(locale: &str) -> &'static str {
    let lower = locale.trim().to_lowercase();
    let primary = lower.split(['-', '_', '.', '@']).next().unwrap_or("");
    match primary {
        "uk" => "uk",
        "de" => "de",
        _ => "en",
    }
}

/// Detect the language for "Same as Windows" (an empty language setting):
/// the Windows display language, mapped by [`language_from_locale`].
///
/// The tray menu and the window both use this one function (the window asks
/// for it through the `get_system_language` command), so they always agree.
pub fn detect_language() -> String {
    #[cfg(target_os = "windows")]
    {
        if let Some(locale) = detect_language_windows() {
            return language_from_locale(&locale).to_string();
        }
    }

    // Fallback: LANG / LANGUAGE env vars (Linux / macOS / some Windows setups)
    for var in &["LANG", "LANGUAGE", "LC_ALL"] {
        if let Ok(val) = std::env::var(var) {
            if !val.trim().is_empty() {
                return language_from_locale(&val).to_string();
            }
        }
    }

    "en".to_string()
}

/// The first Windows display language of the user, e.g. `"de-DE"`.
#[cfg(target_os = "windows")]
fn detect_language_windows() -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    const MUI_LANGUAGE_NAME: u32 = 0x8;

    extern "system" {
        fn GetUserPreferredUILanguages(
            dwFlags: u32,
            pulNumLanguages: *mut u32,
            pwszLanguagesBuffer: *mut u16,
            pcchLanguagesBuffer: *mut u32,
        ) -> i32;
    }

    // The buffer holds a list of names, each ended by a null character.
    let mut buf = [0u16; 512];
    let mut count: u32 = 0;
    let mut len: u32 = buf.len() as u32;
    let ok = unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, buf.as_mut_ptr(), &mut len)
    };
    if ok == 0 || count == 0 {
        return None;
    }
    let first_end = buf.iter().position(|&c| c == 0).unwrap_or(0);
    if first_end == 0 {
        return None;
    }
    Some(
        OsString::from_wide(&buf[..first_end])
            .to_string_lossy()
            .to_string(),
    )
}

// ------------------------------------------------------------------
// Tauri-runtime helpers (not compiled during tests)
// ------------------------------------------------------------------

/// Read settings.json; when it cannot be read, ask (in the Windows display
/// language, as the app's own language setting is unknown then) whether to
/// reset it. No quits without changing any file.
#[cfg(not(test))]
pub fn load_settings() -> Settings {
    let path = get_settings_path();
    match load_settings_from_path(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to load settings: {e}");
            let lang = detect_language();
            let reset =
                crate::error_dialogs::ask_yes_no(&crate::error_dialogs::settings_unreadable(&lang));

            if reset {
                let defaults = Settings::default();
                let _ = save_settings_to_path(&defaults, &path);
                defaults
            } else {
                std::process::exit(1);
            }
        }
    }
}

#[cfg(not(test))]
pub fn save_settings(settings: &Settings, window: &tauri::Window) {
    let mut s = settings.clone();

    if let Ok(pos) = window.outer_position() {
        s.window_state.x = pos.x;
        s.window_state.y = pos.y;
    }
    if let Ok(size) = window.outer_size() {
        s.window_state.width = size.width;
        s.window_state.height = size.height;
    }

    let path = get_settings_path();
    if let Err(e) = save_settings_to_path(&s, &path) {
        eprintln!("Failed to save settings: {e}");
    }
}

#[cfg(not(test))]
pub fn apply_window_state(window: &tauri::WebviewWindow, state: &WindowState) {
    use tauri::PhysicalPosition;
    use tauri::PhysicalSize;

    let validated = validate_window_state(state);
    let _ = window.set_position(PhysicalPosition::new(validated.x, validated.y));
    let _ = window.set_size(PhysicalSize::new(validated.width, validated.height));
}

// ------------------------------------------------------------------
// Tests
// ------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    // === Settings::default ===

    #[test]
    fn test_default_settings() {
        let s = Settings::default();
        assert_eq!(s.theme, "dark");
        assert!(!s.start_in_tray);
        assert!(!s.autostart);
        assert!(s.confirm_on_close);
        assert_eq!(s.language, "");
        assert_eq!(s.window_state.x, 100);
        assert_eq!(s.window_state.y, 100);
        assert_eq!(s.window_state.width, 680);
        assert_eq!(s.window_state.height, 520);
    }

    // === Serialisation / deserialisation ===

    #[test]
    fn test_settings_serialize_deserialize_roundtrip() {
        let original = Settings::default();
        let json = serde_json::to_string_pretty(&original).unwrap();
        let deserialized: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(original, deserialized);
    }

    #[test]
    fn test_settings_serialize_contains_all_fields() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains("theme"));
        assert!(json.contains("start_in_tray"));
        assert!(json.contains("autostart"));
        assert!(json.contains("confirm_on_close"));
        assert!(json.contains("language"));
        assert!(json.contains("window_state"));
    }

    #[test]
    fn test_settings_partial_json_uses_defaults_for_missing() {
        let json = r#"{"theme": "light"}"#;
        let result: Result<Settings, _> = serde_json::from_str(json);
        assert!(result.is_ok());
        let s = result.unwrap();
        assert_eq!(s.theme, "light");
        assert!(!s.start_in_tray);
    }

    // === File operations (via tempfile) ===

    #[test]
    fn test_load_settings_file_not_exists_creates_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let settings = load_settings_from_path(&path).unwrap();
        assert_eq!(settings, Settings::default());
        assert!(path.exists());
    }

    #[test]
    fn test_load_settings_file_not_exists_creates_valid_json() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        load_settings_from_path(&path).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        let parsed: Settings = serde_json::from_str(&content).unwrap();
        assert_eq!(parsed, Settings::default());
    }

    #[test]
    fn test_load_settings_with_utf8_bom() {
        // PowerShell 5.x `Set-Content -Encoding UTF8` writes a UTF-8 BOM
        // (U+FEFF) before the JSON payload.  The loader must strip it.
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let bom_json = "\u{FEFF}{}";
        std::fs::write(&path, bom_json.as_bytes()).unwrap();
        let result = load_settings_from_path(&path).unwrap();
        assert_eq!(result, Settings::default());
    }

    #[test]
    fn test_load_settings_when_path_is_directory() {
        // Scoop creates a directory stub for persisted files that don't exist
        // in the release archive.  The app must delete it and return defaults.
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::create_dir_all(&path).unwrap();
        assert!(path.is_dir(), "precondition: path is a directory");

        let result = load_settings_from_path(&path).unwrap();
        assert_eq!(result, Settings::default());
        assert!(
            path.is_file(),
            "directory should have been replaced by a JSON file"
        );
    }

    #[test]
    fn test_load_settings_valid_json() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            theme: "light".to_string(),
            ..Default::default()
        };
        std::fs::write(&path, serde_json::to_string_pretty(&s).unwrap()).unwrap();
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded.theme, "light");
    }

    #[test]
    fn test_load_settings_invalid_json_returns_error() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "not json at all {{{").unwrap();
        let result = load_settings_from_path(&path);
        assert!(result.is_err());
    }

    #[test]
    fn test_save_settings_creates_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        save_settings_to_path(&Settings::default(), &path).unwrap();
        assert!(path.exists());
    }

    #[test]
    fn test_save_settings_produces_pretty_json() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        save_settings_to_path(&Settings::default(), &path).unwrap();
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.contains('\n'));
    }

    #[test]
    fn test_save_settings_overwrites_existing() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        save_settings_to_path(&Settings::default(), &path).unwrap();
        let s = Settings {
            theme: "light".to_string(),
            ..Default::default()
        };
        save_settings_to_path(&s, &path).unwrap();
        let loaded = load_settings_from_path(&path).unwrap();
        assert_eq!(loaded.theme, "light");
    }

    // === A save that fails never damages settings.json ===

    /// Writes `s` to `path` directly, as an older version would have left it.
    fn write_plain(path: &Path, s: &Settings) -> Vec<u8> {
        let bytes = serde_json::to_string_pretty(s).unwrap().into_bytes();
        std::fs::write(path, &bytes).unwrap();
        bytes
    }

    fn light() -> Settings {
        Settings {
            theme: "light".to_string(),
            language: "uk".to_string(),
            ..Settings::default()
        }
    }

    fn set_readonly(path: &Path, readonly: bool) {
        let mut perms = std::fs::metadata(path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(readonly);
        std::fs::set_permissions(path, perms).unwrap();
    }

    #[test]
    fn test_temp_path_is_next_to_the_settings() {
        let path = Path::new(r"C:\app\quick-snippets-data\settings.json");
        assert_eq!(
            temp_path_for(path),
            Path::new(r"C:\app\quick-snippets-data\settings.json.tmp")
        );
    }

    #[test]
    fn test_save_leaves_no_temporary_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        write_plain(&path, &Settings::default());
        save_settings_to_path(&light(), &path).unwrap();
        assert_eq!(load_settings_from_path(&path).unwrap(), light());
        assert!(!temp_path_for(&path).exists());
        let count = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(count, 1, "only settings.json is left in the folder");
    }

    #[test]
    fn test_write_failing_half_way_keeps_the_old_file_byte_for_byte() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let old = write_plain(&path, &Settings::default());
        let new = serde_json::to_string_pretty(&light()).unwrap();

        let result = replace_file(&path, new.as_bytes(), |file, bytes| {
            file.write_all(&bytes[..bytes.len() / 2])?;
            Err(std::io::Error::other("disk full"))
        });

        assert_eq!(result.unwrap_err().to_string(), "disk full");
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(
            !temp_path_for(&path).exists(),
            "the temporary file is removed"
        );
        assert_eq!(load_settings_from_path(&path).unwrap(), Settings::default());
    }

    #[test]
    fn test_write_failing_before_any_byte_keeps_the_old_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let old = write_plain(&path, &Settings::default());

        let result = replace_file(&path, b"{}", |_, _| Err(std::io::Error::other("I/O error")));

        assert!(result.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(!temp_path_for(&path).exists());
    }

    #[test]
    fn test_write_failing_when_there_is_no_settings_file_creates_none() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");

        let result = replace_file(&path, b"{}", |_, _| Err(std::io::Error::other("I/O error")));

        assert!(result.is_err());
        assert!(!path.exists());
        assert!(!temp_path_for(&path).exists());
    }

    #[test]
    fn test_read_only_settings_fail_with_the_windows_reason_and_change_nothing() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let old = write_plain(&path, &Settings::default());
        set_readonly(&path, true);

        let result = save_settings_to_path(&light(), &path);

        set_readonly(&path, false);
        let message = result.unwrap_err().to_string();
        assert!(
            message.contains("os error 5"),
            "the reason from Windows: {message}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(
            !temp_path_for(&path).exists(),
            "no temporary file is created"
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn test_settings_held_by_another_program_fail_and_change_nothing() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let old = write_plain(&path, &Settings::default());
        // Another program that opened the file and shares it with nobody.
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();

        let result = save_settings_to_path(&light(), &path);

        drop(held);
        let message = result.unwrap_err().to_string();
        assert!(
            message.contains("os error 32"),
            "the reason from Windows: {message}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), old);
        assert!(!temp_path_for(&path).exists());
    }

    #[test]
    fn test_leftover_temporary_file_is_not_read_and_does_not_stop_a_save() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        write_plain(&path, &Settings::default());
        // What an interrupted save may leave: a cut-short copy of the new settings.
        let tmp = temp_path_for(&path);
        std::fs::write(&tmp, "{\n  \"theme\": \"li").unwrap();

        assert_eq!(load_settings_from_path(&path).unwrap(), Settings::default());

        save_settings_to_path(&light(), &path).unwrap();
        assert_eq!(load_settings_from_path(&path).unwrap(), light());
        assert!(!tmp.exists());
    }

    #[test]
    fn test_read_only_leftover_temporary_file_does_not_stop_a_save() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        write_plain(&path, &Settings::default());
        let tmp = temp_path_for(&path);
        std::fs::write(&tmp, "garbage").unwrap();
        set_readonly(&tmp, true);

        save_settings_to_path(&light(), &path).unwrap();

        assert_eq!(load_settings_from_path(&path).unwrap(), light());
        assert!(!tmp.exists());
    }

    #[test]
    fn test_saves_at_the_same_time_always_leave_a_complete_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        write_plain(&path, &Settings::default());
        let threads: Vec<_> = (0..4)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for n in 0..20 {
                        let mut s = light();
                        s.window_state.x = i * 100 + n;
                        save_settings_to_path(&s, &path).unwrap();
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        assert_eq!(load_settings_from_path(&path).unwrap().theme, "light");
        assert!(!temp_path_for(&path).exists());
    }

    // === validate_window_state (pure function) ===

    #[test]
    fn test_validate_window_state_normal() {
        let state = WindowState {
            x: 200,
            y: 150,
            width: 700,
            height: 550,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 200);
        assert_eq!(result.y, 150);
        assert_eq!(result.width, 700);
        assert_eq!(result.height, 550);
    }

    #[test]
    fn test_validate_window_state_x_too_low() {
        let state = WindowState {
            x: -1001,
            y: 100,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 100);
        assert_eq!(result.y, 100);
    }

    #[test]
    fn test_validate_window_state_y_too_low() {
        let state = WindowState {
            x: 100,
            y: -1001,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 100);
        assert_eq!(result.y, 100);
    }

    #[test]
    fn test_validate_window_state_x_too_high() {
        let state = WindowState {
            x: 10001,
            y: 100,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 100);
        assert_eq!(result.y, 100);
    }

    #[test]
    fn test_validate_window_state_y_too_high() {
        let state = WindowState {
            x: 100,
            y: 10001,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 100);
        assert_eq!(result.y, 100);
    }

    #[test]
    fn test_validate_window_state_boundary_minus_1000_ok() {
        let state = WindowState {
            x: -1000,
            y: -1000,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, -1000);
    }

    #[test]
    fn test_validate_window_state_boundary_10000_ok() {
        let state = WindowState {
            x: 10000,
            y: 10000,
            width: 680,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.x, 10000);
    }

    #[test]
    fn test_validate_window_state_width_too_small() {
        let state = WindowState {
            x: 100,
            y: 100,
            width: 479,
            height: 520,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.width, 680);
        assert_eq!(result.height, 520);
    }

    #[test]
    fn test_validate_window_state_height_too_small() {
        let state = WindowState {
            x: 100,
            y: 100,
            width: 680,
            height: 319,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.width, 680);
        assert_eq!(result.height, 520);
    }

    #[test]
    fn test_validate_window_state_min_size_boundary_ok() {
        let state = WindowState {
            x: 100,
            y: 100,
            width: 480,
            height: 320,
        };
        let result = validate_window_state(&state);
        assert_eq!(result.width, 480);
        assert_eq!(result.height, 320);
    }

    // === detect_language ===

    #[test]
    fn test_detect_language_returns_valid_code() {
        let lang = detect_language();
        assert!(lang == "en" || lang == "uk" || lang == "de");
    }

    #[test]
    fn test_language_from_locale_german() {
        assert_eq!(language_from_locale("de-DE"), "de");
        assert_eq!(language_from_locale("de-AT"), "de");
        assert_eq!(language_from_locale("de-CH"), "de");
        assert_eq!(language_from_locale("de"), "de");
        assert_eq!(language_from_locale("de_DE.UTF-8"), "de");
    }

    #[test]
    fn test_language_from_locale_ukrainian() {
        assert_eq!(language_from_locale("uk-UA"), "uk");
        assert_eq!(language_from_locale("UK-ua"), "uk");
        assert_eq!(language_from_locale("uk_UA.UTF-8"), "uk");
    }

    #[test]
    fn test_language_from_locale_english() {
        assert_eq!(language_from_locale("en-US"), "en");
        assert_eq!(language_from_locale("en-GB"), "en");
    }

    #[test]
    fn test_language_from_locale_unsupported_is_english() {
        assert_eq!(language_from_locale("fr-FR"), "en");
        assert_eq!(language_from_locale("pl-PL"), "en");
        // Only the language part counts, not the region: German in Ukraine
        // is German, Ukrainian in Germany is Ukrainian.
        assert_eq!(language_from_locale("de-UA"), "de");
        assert_eq!(language_from_locale("uk-DE"), "uk");
        // "ukr" or "deu" are not the two-letter codes Windows uses.
        assert_eq!(language_from_locale("ukr"), "en");
        assert_eq!(language_from_locale(""), "en");
    }

    #[test]
    fn test_default_settings_sort_fields() {
        let s = Settings::default();
        assert_eq!(s.sort_mode, "modified");
        assert_eq!(s.sort_direction, "desc");
    }

    #[test]
    fn test_settings_missing_sort_fields_uses_defaults() {
        let json = r#"{"theme": "dark"}"#;
        let s: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(s.sort_mode, "modified");
        assert_eq!(s.sort_direction, "desc");
    }

    #[test]
    fn test_settings_roundtrip_with_sort_fields() {
        let s = Settings {
            sort_mode: "alphabetical".to_string(),
            sort_direction: "asc".to_string(),
            ..Default::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.sort_mode, "alphabetical");
        assert_eq!(loaded.sort_direction, "asc");
    }

    // === Clearing the clipboard after copying an encrypted snippet (TASK-58) ===

    #[test]
    fn test_default_clear_clipboard_after_is_one_minute() {
        assert_eq!(Settings::default().clear_clipboard_after_secs, 60);
    }

    /// A settings file of 0.3.8 or older: the clipboard is cleared after 1 minute too.
    #[test]
    fn test_settings_file_without_clear_clipboard_after_gets_one_minute() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(
            &path,
            r#"{"theme": "light", "autotype_delay_ms": 5, "sort_mode": "alphabetical"}"#,
        )
        .unwrap();
        let s = load_settings_from_path(&path).unwrap();
        assert_eq!(s.clear_clipboard_after_secs, 60);
        assert_eq!(s.theme, "light");
    }

    #[test]
    fn test_settings_roundtrip_with_clear_clipboard_never() {
        let s = Settings {
            clear_clipboard_after_secs: 0,
            ..Default::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains(r#""clear_clipboard_after_secs":0"#), "{json}");
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(loaded.clear_clipboard_after_secs, 0);
    }

    // === Copying encrypted snippets with Enter: off by default (TASK-60) ===

    #[test]
    fn test_default_allow_encrypted_copy_is_off() {
        assert!(!Settings::default().allow_encrypted_copy);
    }

    /// Settings files written before this setting existed: one of 0.3.8, and one with the
    /// clearing time of TASK-58 only. Copying encrypted snippets is off in both, and the other
    /// settings are read as they are.
    #[test]
    fn test_settings_file_without_allow_encrypted_copy_has_it_off() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        for json in [
            r#"{"theme": "light", "autotype_delay_ms": 5, "sort_mode": "alphabetical"}"#,
            r#"{"theme": "light", "clear_clipboard_after_secs": 300}"#,
        ] {
            std::fs::write(&path, json).unwrap();
            let s = load_settings_from_path(&path).unwrap();
            assert!(!s.allow_encrypted_copy, "{json}");
            assert_eq!(s.theme, "light", "{json}");
        }
        assert_eq!(
            load_settings_from_path(&path)
                .unwrap()
                .clear_clipboard_after_secs,
            300
        );
    }

    #[test]
    fn test_settings_roundtrip_with_encrypted_copy_allowed() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            allow_encrypted_copy: true,
            ..Default::default()
        };
        save_settings_to_path(&s, &path).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""allow_encrypted_copy": true"#), "{json}");
        assert_eq!(load_settings_from_path(&path).unwrap(), s);
    }

    // === Auto-type method: typed by default, pasted on choice (TASK-59) ===

    #[test]
    fn test_default_autotype_method_types() {
        assert_eq!(Settings::default().autotype_method, "type");
    }

    /// Settings files written before this setting existed (0.3.8, and with the settings of
    /// TASK-58 and TASK-60): auto-type types, and the other settings are read as they are.
    #[test]
    fn test_settings_file_without_autotype_method_types() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        for json in [
            r#"{"theme": "light", "autotype_delay_ms": 5, "sort_mode": "alphabetical"}"#,
            r#"{"theme":"light","clear_clipboard_after_secs":300,"allow_encrypted_copy":true}"#,
        ] {
            std::fs::write(&path, json).unwrap();
            let s = load_settings_from_path(&path).unwrap();
            assert_eq!(s.autotype_method, "type", "{json}");
            assert_eq!(s.theme, "light", "{json}");
        }
        assert!(load_settings_from_path(&path).unwrap().allow_encrypted_copy);
    }

    #[test]
    fn test_settings_roundtrip_with_autotype_by_pasting() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.json");
        let s = Settings {
            autotype_method: "paste".to_string(),
            ..Default::default()
        };
        save_settings_to_path(&s, &path).unwrap();
        let json = std::fs::read_to_string(&path).unwrap();
        assert!(json.contains(r#""autotype_method": "paste""#), "{json}");
        assert_eq!(load_settings_from_path(&path).unwrap(), s);
    }
}
