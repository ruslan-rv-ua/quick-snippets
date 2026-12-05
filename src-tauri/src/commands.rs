// IPC command handlers

use crate::keyboard_layouts::LayoutConverter;
use crate::secret_clipboard::{SecretCopies, SystemClipboard};
use crate::{crypto, db, search};
use rusqlite::Connection;
use zeroize::Zeroizing;

// Constants for validation

/// Most content a plain snippet may hold, in bytes of UTF-8: the limit of the content
/// column (`CHECK (length(content) <= 65536)` in db.rs).
const MAX_CONTENT_LENGTH: usize = 65536;

/// Most content an encrypted snippet may hold, in bytes of UTF-8.
///
/// The snippet is stored as its v2 blob: `v2:` and the base64 of salt (16 bytes), nonce
/// (12 bytes), ciphertext and tag (16 bytes). For this much content the blob is 65,535 bytes,
/// the last size that fits the content column; one byte more makes it 65,539 bytes.
const MAX_ENCRYPTED_CONTENT_LENGTH: usize = 49_105;

/// Shortest and longest title, in characters (Unicode code points): the limits of the title
/// column (`CHECK (length(title) >= 3 AND length(title) <= 50)` in db.rs), where SQLite's
/// `length()` counts characters, not bytes. The dialogs count the same way
/// (src/utils/title.ts): change them together.
const TITLE_MIN_CHARS: usize = 3;
const TITLE_MAX_CHARS: usize = 50;

// ---------------------------------------------------------------------------
// AppState — defined at module level so it is accessible in tests
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub struct AppState {
    pub conn: Mutex<rusqlite::Connection>,
    pub settings: Mutex<crate::settings::Settings>,
    pub pending_notification: Mutex<Option<String>>,
    /// When `true`, the exit-confirmation dialog is visible — blur must NOT
    /// hide the window, otherwise the user cannot click Cancel.
    pub close_confirmation_pending: AtomicBool,
    /// The keyboard layouts installed in Windows, for a query typed in the wrong layout.
    pub keyboard_layouts: crate::keyboard_layouts::InstalledLayouts,
    /// The clipboard copies of encrypted snippets and their clearing (TASK-58).
    pub secret_copies: std::sync::Arc<SecretCopies<SystemClipboard>>,
    /// Auto-type by pasting through the clipboard (TASK-59).
    pub paster: crate::paste::Paster,
}

impl AppState {
    /// Store a one-shot notification (e.g., hotkey registration failure).
    pub fn set_pending_notification(&self, msg: String) {
        if let Ok(mut n) = self.pending_notification.lock() {
            *n = Some(msg);
        }
    }

    /// Consume and return the pending notification (returns `None` on second call).
    pub fn take_pending_notification(&self) -> Option<String> {
        self.pending_notification
            .lock()
            .ok()
            .and_then(|mut n| n.take())
    }

    /// Mark that exit-confirmation dialog is visible (blur must not hide).
    pub fn set_close_pending(&self, pending: bool) {
        self.close_confirmation_pending
            .store(pending, Ordering::SeqCst);
    }

    /// Check whether exit-confirmation dialog is visible.
    pub fn is_close_pending(&self) -> bool {
        self.close_confirmation_pending.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
impl AppState {
    pub fn new_for_test() -> Self {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        db::init_db(&conn).unwrap();
        // Never used by a test: copying goes through `activate_snippet_inner`, auto-type through
        // `autotype_snippet_inner`. The paster starts no thread until its first paste.
        let secret_copies =
            SecretCopies::new(SystemClipboard, crate::secret_clipboard::Timing::APP);
        AppState {
            conn: Mutex::new(conn),
            settings: Mutex::new(crate::settings::Settings::default()),
            pending_notification: Mutex::new(None),
            close_confirmation_pending: AtomicBool::new(false),
            keyboard_layouts: Default::default(),
            paster: crate::paste::Paster::new(std::sync::Arc::clone(&secret_copies)),
            secret_copies,
        }
    }
}

// ---------------------------------------------------------------------------
// Shared view type
// ---------------------------------------------------------------------------

#[derive(serde::Serialize, Clone)]
pub struct SnippetView {
    pub id: i64,
    pub title: String,
    /// Empty string for encrypted snippets — plaintext is NEVER sent to frontend.
    pub content: String,
    pub is_encrypted: bool,
    pub created_at: String,
    pub updated_at: String,
}

// ---------------------------------------------------------------------------
// Inner (testable) functions — accept &Connection, no Tauri runtime needed
// ---------------------------------------------------------------------------

/// A list for the main window, and whether damage of the database cut it short (the window then
/// says so instead of claiming that there are no more snippets).
#[derive(serde::Serialize, Clone, Debug, Default)]
pub struct SnippetListView {
    pub items: Vec<search::SearchResult>,
    pub damaged: bool,
}

/// The snippets `query` finds; `layouts` converts a query typed in another keyboard layout
/// (`search::search`).
pub fn search_snippets_inner(
    conn: &Connection,
    query: &str,
    layouts: &LayoutConverter,
) -> Result<SnippetListView, String> {
    let listing = db::list_snippets_for_search(conn);
    Ok(SnippetListView {
        items: search::search(query, &listing.rows, layouts),
        damaged: listing.damaged,
    })
}

/// The error for content over its size limit; `size` and `max` are bytes of UTF-8.
///
/// The create and edit dialogs recognise this text and show a translated message with both
/// numbers instead (`parseContentTooLong` in src/utils/errors.ts): change the two together.
fn content_too_long(size: usize, max: usize, encrypted: bool) -> String {
    let kind = if encrypted {
        " for an encrypted snippet"
    } else {
        ""
    };
    format!("Content too long{kind} ({size} bytes, max {max} bytes)")
}

/// Refuses a title the database would refuse, before anything is stored.
///
/// Counts characters (Unicode code points) as SQLite's `length()` does on the TEXT column:
/// neither bytes of UTF-8 nor UTF-16 units. The dialogs recognise the error text and show a
/// translated message with the count instead (`parseTitleLength` in src/utils/errors.ts):
/// change the two together.
fn check_title(title: &str) -> Result<(), String> {
    let count = title.chars().count();
    if (TITLE_MIN_CHARS..=TITLE_MAX_CHARS).contains(&count) {
        Ok(())
    } else {
        Err(format!(
            "Title must be {TITLE_MIN_CHARS} to {TITLE_MAX_CHARS} characters ({count} characters)"
        ))
    }
}

/// Maps a rusqlite error to the text the frontend gets. Damage becomes one of the fixed texts the
/// frontend recognises and says in the language of the app (`db::DATABASE_DAMAGED`,
/// `db::SNIPPET_DAMAGED`); a duplicate title becomes "Title already exists"; anything else is
/// SQLite's own message.
fn db_err(e: rusqlite::Error) -> String {
    match db::damage_of(&e) {
        Some(db::Damage::Database) => db::DATABASE_DAMAGED.to_string(),
        Some(db::Damage::Snippet) => db::SNIPPET_DAMAGED.to_string(),
        None if e.to_string().contains("UNIQUE constraint failed") => {
            "Title already exists".to_string()
        }
        None => e.to_string(),
    }
}

pub fn get_snippet_by_id_inner(conn: &Connection, id: i64) -> Result<SnippetView, String> {
    let row = db::get_snippet_by_id(conn, id).map_err(db_err)?;
    let content = if row.is_encrypted {
        String::new() // SECURITY: never expose encrypted content to frontend
    } else {
        // The app stores the text of a plain snippet as UTF-8: anything else is damage.
        String::from_utf8(row.content).map_err(|_| db::SNIPPET_DAMAGED.to_string())?
    };
    Ok(SnippetView {
        id: row.id,
        title: row.title,
        content,
        is_encrypted: row.is_encrypted,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub fn create_snippet_inner(
    conn: &Connection,
    title: &str,
    content: &str,
    password: &str,
) -> Result<i64, String> {
    check_title(title)?;

    // Checked before anything is stored: the database would refuse a longer blob with a raw
    // CHECK error.
    let content_bytes = content.as_bytes();
    let encrypted = !password.is_empty();
    let max = if encrypted {
        MAX_ENCRYPTED_CONTENT_LENGTH
    } else {
        MAX_CONTENT_LENGTH
    };
    if content_bytes.len() > max {
        return Err(content_too_long(content_bytes.len(), max, encrypted));
    }

    if password.is_empty() {
        let blob = content_bytes.to_vec();
        db::create_snippet(conn, title, blob, false).map_err(db_err)
    } else {
        let blob = crypto::encrypt(content_bytes, password).map_err(|e| e.to_string())?;
        db::create_snippet(conn, title, blob, true).map_err(db_err)
    }
}

/// Returns the plaintext bytes for clipboard use, wrapped in Zeroizing for secure memory erasure.
/// SECURITY: this function is not exposed to the frontend — only used internally.
///
/// A snippet still stored in the legacy encryption format is re-encrypted in the current
/// one here, because this is the only moment the password is known.
pub fn activate_snippet_get_content(
    conn: &Connection,
    id: i64,
    password: &str,
) -> Result<Zeroizing<Vec<u8>>, String> {
    snippet_plaintext(conn, id, password).map(|(plaintext, _)| plaintext)
}

/// The text of a snippet as `activate_snippet_get_content` gives it, and whether the snippet is
/// encrypted.
fn snippet_plaintext(
    conn: &Connection,
    id: i64,
    password: &str,
) -> Result<(Zeroizing<Vec<u8>>, bool), String> {
    let row = db::get_snippet_by_id(conn, id).map_err(db_err)?;
    row_plaintext(conn, id, row, password)
}

/// The same for the row of snippet `id`, already read.
fn row_plaintext(
    conn: &Connection,
    id: i64,
    row: db::SnippetRow,
    password: &str,
) -> Result<(Zeroizing<Vec<u8>>, bool), String> {
    if !row.is_encrypted {
        return Ok((Zeroizing::new(row.content), false));
    }

    let plaintext =
        Zeroizing::new(crypto::decrypt(&row.content, password).map_err(|e| e.to_string())?);
    if !crypto::is_current_format(&row.content) {
        // Best effort: the snippet is already decrypted, and the old blob stays valid.
        upgrade_encrypted_blob(conn, id, &row.content, &plaintext, password);
    }
    Ok((plaintext, true))
}

/// Re-encrypts a snippet from the legacy format in the current one and stores it.
///
/// On any failure the old blob stays in place and `false` is returned; the snippet then
/// keeps working as before.
fn upgrade_encrypted_blob(
    conn: &Connection,
    id: i64,
    old_blob: &[u8],
    plaintext: &[u8],
    password: &str,
) -> bool {
    match crypto::encrypt(plaintext, password) {
        Ok(new_blob) => {
            replace_blob_if_it_decrypts(conn, id, old_blob, &new_blob, plaintext, password)
        }
        Err(_) => false,
    }
}

/// Stores `new_blob` in place of `old_blob`, but only if `new_blob` decrypts with
/// `password` to exactly `plaintext`.
///
/// The stored blob is the only copy of the user's data, so nothing is written before the
/// replacement has been proven readable. Returns whether the row was changed.
fn replace_blob_if_it_decrypts(
    conn: &Connection,
    id: i64,
    old_blob: &[u8],
    new_blob: &[u8],
    plaintext: &[u8],
    password: &str,
) -> bool {
    let verified = match crypto::decrypt(new_blob, password) {
        Ok(check) => Zeroizing::new(check).as_slice() == plaintext,
        Err(_) => false,
    };
    verified && db::replace_encrypted_blob(conn, id, old_blob, new_blob).unwrap_or(false)
}

pub fn update_snippet_inner(
    conn: &Connection,
    id: i64,
    title: &str,
    content: &str,
) -> Result<(), String> {
    check_title(title)?;

    let content_bytes = content.as_bytes();
    if content_bytes.len() > MAX_CONTENT_LENGTH {
        return Err(content_too_long(
            content_bytes.len(),
            MAX_CONTENT_LENGTH,
            false,
        ));
    }

    let blob = content_bytes.to_vec();
    db::update_snippet(conn, id, title, blob).map_err(db_err)
}

pub fn delete_snippet_inner(conn: &Connection, id: i64) -> Result<(), String> {
    db::delete_snippet(conn, id).map_err(db_err)
}

pub fn get_sorted_snippets_inner(
    conn: &Connection,
    sort_mode: &str,
    sort_direction: &str,
) -> Result<SnippetListView, String> {
    let listing = db::list_snippets_sorted(conn, sort_mode, sort_direction);
    Ok(SnippetListView {
        items: listing
            .rows
            .into_iter()
            .map(|(id, title, is_encrypted)| search::SearchResult {
                id,
                title,
                score: 0,
                matched_positions: vec![],
                is_encrypted,
            })
            .collect(),
        damaged: listing.damaged,
    })
}

pub fn touch_last_used_inner(conn: &Connection, id: i64) -> Result<(), String> {
    db::touch_last_used(conn, id).map_err(db_err)
}

/// The text of a snippet as the clipboard or auto-type gets it. The app stores text as UTF-8,
/// so anything else is damage (`db::SNIPPET_DAMAGED`); the bytes are erased either way, and the
/// error never holds any of them.
fn plaintext_to_string(plaintext: &[u8]) -> Result<Zeroizing<String>, String> {
    use zeroize::Zeroize;
    match String::from_utf8(plaintext.to_vec()) {
        Ok(s) => Ok(Zeroizing::new(s)),
        Err(e) => {
            let mut bytes = e.into_bytes();
            bytes.zeroize();
            Err(db::SNIPPET_DAMAGED.to_string())
        }
    }
}

/// What `activate_snippet` answers for an encrypted snippet while copying encrypted snippets is
/// turned off (TASK-60). `ENCRYPTED_COPY_OFF` in src/utils/errors.ts is the same text: change
/// the two together.
pub const ENCRYPTED_COPY_OFF: &str = "Copying encrypted snippets is turned off";

/// Whether "Allow copying encrypted snippets" is on (TASK-60). Settings that cannot be read (a
/// poisoned lock) count as off: nothing encrypted is copied then.
pub fn encrypted_copy_allowed(settings: &Mutex<crate::settings::Settings>) -> bool {
    settings
        .lock()
        .map(|s| s.allow_encrypted_copy)
        .unwrap_or(false)
}

/// The copy of one snippet to the clipboard (Enter), apart from the Tauri command so that it can
/// be tested. Reads the snippet (`password` decrypts an encrypted one); a plain snippet goes to
/// `copy_plain`, the way of every copy before TASK-58, and an encrypted one to `copy_secret`,
/// which keeps it out of clipboard history and clears it later (`crate::secret_clipboard`).
///
/// An encrypted snippet is copied only if `encrypted_copy_allowed` (the setting "Allow copying
/// encrypted snippets", TASK-60). Otherwise the answer is `ENCRYPTED_COPY_OFF`, given before the
/// password is tried: nothing is decrypted, stored, marked as used or copied.
///
/// Errors of the copy are returned as they are. The text is erased from memory before
/// returning, and no error holds any of it.
pub fn activate_snippet_inner(
    conn: &Mutex<Connection>,
    id: i64,
    password: &str,
    encrypted_copy_allowed: bool,
    copy_plain: impl FnOnce(&str) -> Result<(), String>,
    copy_secret: impl FnOnce(&str) -> Result<(), String>,
) -> Result<(), String> {
    let (plaintext, encrypted) = {
        let conn = conn.lock().map_err(|e| e.to_string())?;
        let row = db::get_snippet_by_id(&conn, id).map_err(db_err)?;
        if row.is_encrypted && !encrypted_copy_allowed {
            return Err(ENCRYPTED_COPY_OFF.to_string());
        }
        let content = row_plaintext(&conn, id, row, password)?;
        db::touch_last_used(&conn, id).ok();
        content
    };
    // Both are Zeroizing: erased when they drop at the end.
    let text = plaintext_to_string(&plaintext)?;
    if encrypted {
        copy_secret(&text)
    } else {
        copy_plain(&text)
    }
}

/// What Ctrl+Shift+Enter (auto-type, then Enter; TASK-62) answers for a snippet with a line
/// break inside, before the window hides: the window shows the notice. `MULTI_LINE` in
/// src/utils/errors.ts is the same text: change the two together.
pub const MULTI_LINE: &str = "The snippet has more than one line";

/// The length in bytes of the text of a snippet for Ctrl+Shift+Enter (TASK-62): without the
/// line breaks at its end, as the Enter follows anyway; `None` when a line break is left inside.
/// Only CR and LF count, the line breaks a snippet holds. Their bytes are never part of another
/// character in UTF-8, so the check needs no decoding.
fn single_line_length(text: &[u8]) -> Option<usize> {
    let is_break = |byte: &u8| *byte == b'\r' || *byte == b'\n';
    let length = text.len() - text.iter().rev().take_while(|byte| is_break(byte)).count();
    (!text[..length].iter().any(is_break)).then_some(length)
}

/// The steps of auto-type outside the app: in Windows for the Tauri command, written down by the
/// tests.
pub trait AutotypeSteps {
    /// The app window hides, and the program to type into gets the keyboard back.
    fn hide(&mut self);
    /// Types `text` character by character (autotype.rs); says where the characters went.
    fn type_text(&mut self, text: &str) -> Result<crate::autotype::TypedInto, String>;
    /// Pastes `text` through the clipboard (`crate::paste`); `secret`: the text of an encrypted
    /// snippet; `then_enter`: Enter after the paste (TASK-62).
    fn paste_text(
        &mut self,
        text: &str,
        secret: bool,
        then_enter: bool,
    ) -> crate::paste::PasteOutcome;
    /// Waits until Shift, Ctrl, Alt and Windows are up, at most
    /// `crate::autotype::KEYS_RELEASE_LIMIT`; `false` if one is still down (TASK-62).
    fn wait_for_released_keys(&mut self) -> bool;
    /// The foreground window and its focus window now (TASK-62).
    fn keyboard(&mut self) -> crate::autotype::KeyboardTarget;
    /// The pause between typed text and its Enter (`crate::autotype::ENTER_PAUSE`, TASK-62).
    fn pause_before_enter(&mut self);
    /// Presses Enter the way the text was typed (TASK-62).
    fn press_enter(&mut self, into: crate::autotype::TypedInto) -> Result<(), String>;
    /// The Windows error sound.
    fn alert(&mut self);
}

/// The settings of one auto-type: how it puts the snippet in (`crate::paste::AutotypeChoice`),
/// and the pause between typed characters. Settings that cannot be read (a poisoned lock) type,
/// without a pause.
pub fn autotype_settings(
    settings: &Mutex<crate::settings::Settings>,
) -> (crate::paste::AutotypeChoice, u64) {
    use crate::paste::{AutotypeChoice, Method};
    settings
        .lock()
        .map(|s| {
            let choice = AutotypeChoice {
                method: Method::from_setting(&s.autotype_method),
                encrypted_copy_allowed: s.allow_encrypted_copy,
            };
            (choice, s.autotype_delay_ms)
        })
        .unwrap_or((AutotypeChoice::TYPE, 0))
}

/// Auto-type of one snippet, apart from the Tauri command so that it can be tested. Reads the
/// snippet (`password` decrypts an encrypted one), then the window hides (`steps.hide`), then
/// the text is typed, or pasted when `choice` says so (TASK-59): in paste mode, an encrypted
/// snippet only while copying encrypted snippets is allowed. A paste that cannot borrow the
/// clipboard as it is (`PasteOutcome::TypeInstead`) types the text instead.
///
/// A failure before the window hides (the database, a wrong password, damage) is shown in the
/// window, which is still on screen. A failure of the typing or the paste comes after the window
/// has hidden, where a message is neither seen nor read by a screen reader: `steps.alert` (the
/// Windows error sound) then tells the user (TASK-42). The error is returned as it is either
/// way. The text is erased from memory before returning, and no error holds any of it.
///
/// `then_enter`: Ctrl+Shift+Enter (TASK-62), Enter after the text (`autotype_then_enter`). Only
/// for a snippet of one line, checked here after decryption, before the window hides: line
/// breaks at the end are left out, one inside gives `MULTI_LINE`, and the snippet is not marked
/// as used.
pub fn autotype_snippet_inner(
    conn: &Mutex<Connection>,
    id: i64,
    password: &str,
    choice: crate::paste::AutotypeChoice,
    then_enter: bool,
    steps: &mut impl AutotypeSteps,
) -> Result<(), String> {
    use crate::paste::PasteOutcome;
    use zeroize::Zeroize;

    let (plaintext, encrypted, length) = {
        let conn = conn.lock().map_err(|e| e.to_string())?;
        let (plaintext, encrypted) = snippet_plaintext(&conn, id, password)?;
        let length = if then_enter {
            single_line_length(&plaintext).ok_or_else(|| MULTI_LINE.to_string())?
        } else {
            plaintext.len()
        };
        db::touch_last_used(&conn, id).ok();
        (plaintext, encrypted, length)
    };
    // Plaintext (Zeroizing<Vec<u8>>) is erased when it drops at the end.
    let mut text = plaintext_to_string(&plaintext[..length])?;

    steps.hide();
    let result = if then_enter {
        autotype_then_enter(&text, encrypted, choice, steps)
    } else if choice.pastes(encrypted) {
        match steps.paste_text(&text, encrypted, false) {
            PasteOutcome::Pasted => Ok(()),
            PasteOutcome::TypeInstead(_) => steps.type_text(&text).map(|_| ()),
            PasteOutcome::Failed(e) => Err(e),
        }
    } else {
        steps.type_text(&text).map(|_| ())
    };
    // Erased before returning; dropping it would erase it too, but be explicit.
    text.zeroize();
    if result.is_err() {
        steps.alert();
    }
    result
}

/// Ctrl+Shift+Enter after the window has hidden (TASK-62): the text goes in as with Shift+Enter,
/// pasted or typed, then comes Enter, only when everything is certain (`paste::paste_session`,
/// `type_then_enter`). Otherwise the error is returned, and the caller plays the error sound.
fn autotype_then_enter(
    text: &str,
    encrypted: bool,
    choice: crate::paste::AutotypeChoice,
    steps: &mut impl AutotypeSteps,
) -> Result<(), String> {
    use crate::paste::{PasteOutcome, TypeReason};
    if choice.pastes(encrypted) {
        match steps.paste_text(text, encrypted, true) {
            PasteOutcome::Pasted => return Ok(()),
            // Typing would wait for the same keys again, as long.
            PasteOutcome::TypeInstead(TypeReason::ModifiersHeld) => {
                return Err(crate::autotype::KEYS_HELD.to_string())
            }
            PasteOutcome::TypeInstead(_) => {}
            PasteOutcome::Failed(e) => return Err(e),
        }
    }
    type_then_enter(text, steps)
}

/// Types `text`, then presses Enter where it went (TASK-62). Nothing is typed while Shift, Ctrl,
/// Alt or Windows is still down (Ctrl+Shift+Enter has only just been pressed), and Enter follows
/// only a typing that went through, after a pause, once those keys are up again, and while the
/// keyboard is still in the window and field where the text went.
fn type_then_enter(text: &str, steps: &mut impl AutotypeSteps) -> Result<(), String> {
    use crate::autotype::{KEYS_HELD, TARGET_CHANGED};
    if !steps.wait_for_released_keys() {
        return Err(KEYS_HELD.to_string());
    }
    let start = steps.keyboard();
    let into = steps.type_text(text)?;
    steps.pause_before_enter();
    if !steps.wait_for_released_keys() {
        return Err(KEYS_HELD.to_string());
    }
    if !steps.keyboard().is_still(&start) {
        return Err(TARGET_CHANGED.to_string());
    }
    steps.press_enter(into)
}

/// Which change of "Start with Windows" Windows refused.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AutostartError {
    /// Turning it on failed: Windows does not start the app.
    CannotTurnOn,
    /// Turning it off failed: Windows still starts the app.
    CannotTurnOff,
}

/// What a save of the settings could not do. The settings dialog tells the user.
#[derive(serde::Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SaveSettingsOutcome {
    /// Set when "Start with Windows" could not be changed. The setting then keeps its previous
    /// value; the other settings are saved.
    pub autostart_error: Option<AutostartError>,
}

/// Saves `new_settings` to `path` and in `current`, then applies a change of "Start with
/// Windows" through `registry`, for the values called `name` and the exe at `exe`: only after
/// the file is written, and only if that setting itself changed (other copies of the app write
/// values of the same name, see `crate::autostart`).
///
/// When Windows refuses the change, the setting keeps its previous value, in the file and in
/// memory, so that it shows what Windows does; the other settings stay saved, and the result
/// says which change failed. An error means that the settings file could not be written.
pub fn save_settings_inner(
    new_settings: crate::settings::Settings,
    current: &Mutex<crate::settings::Settings>,
    path: &std::path::Path,
    registry: &impl crate::autostart::AutostartRegistry,
    name: &str,
    exe: &std::path::Path,
) -> Result<SaveSettingsOutcome, String> {
    use crate::settings::save_settings_to_path;

    save_settings_to_path(&new_settings, path).map_err(|e| e.to_string())?;
    let was_on = {
        let mut s = current.lock().map_err(|e| e.to_string())?;
        std::mem::replace(&mut *s, new_settings.clone()).autostart
    };
    let now_on = new_settings.autostart;
    if crate::autostart::apply_change(registry, name, exe, was_on, now_on).is_ok() {
        return Ok(SaveSettingsOutcome::default());
    }

    let kept = crate::settings::Settings {
        autostart: was_on,
        ..new_settings
    };
    save_settings_to_path(&kept, path).map_err(|e| e.to_string())?;
    current.lock().map_err(|e| e.to_string())?.autostart = was_on;
    Ok(SaveSettingsOutcome {
        autostart_error: Some(if now_on {
            AutostartError::CannotTurnOn
        } else {
            AutostartError::CannotTurnOff
        }),
    })
}

// ---------------------------------------------------------------------------
// Tauri AppState + commands — compiled only outside test mode
// ---------------------------------------------------------------------------

#[cfg(not(test))]
pub use tauri_commands::*;

#[cfg(not(test))]
pub mod tauri_commands {
    use super::*;
    use crate::settings::Settings;
    use tauri::{AppHandle, Manager, State, Window};
    use tauri_plugin_clipboard_manager::ClipboardExt;

    pub use super::AppState;

    #[tauri::command]
    pub fn search_snippets(
        query: String,
        state: State<AppState>,
    ) -> Result<SnippetListView, String> {
        let layouts = state.keyboard_layouts.converter();
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        search_snippets_inner(&conn, &query, &layouts)
    }

    #[tauri::command]
    pub fn get_snippet_by_id(id: i64, state: State<AppState>) -> Result<SnippetView, String> {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        get_snippet_by_id_inner(&conn, id)
    }

    #[tauri::command]
    pub fn create_snippet(
        title: String,
        content: String,
        password: String,
        state: State<AppState>,
    ) -> Result<(), String> {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        create_snippet_inner(&conn, &title, &content, &password)?;
        Ok(())
    }

    #[tauri::command]
    pub fn activate_snippet(
        id: i64,
        password: String,
        app: AppHandle,
        state: State<AppState>,
    ) -> Result<(), String> {
        // SECURITY: the text goes only to the clipboard; the IPC response is Ok(()) or an
        // error, never the text.
        activate_snippet_inner(
            &state.conn,
            id,
            &password,
            encrypted_copy_allowed(&state.settings),
            |text| app.clipboard().write_text(text).map_err(|e| e.to_string()),
            |text| {
                let secs = state
                    .settings
                    .lock()
                    .map(|s| s.clear_clipboard_after_secs)
                    .unwrap_or(crate::secret_clipboard::DEFAULT_CLEAR_AFTER_SECS);
                state
                    .secret_copies
                    .copy(text, crate::secret_clipboard::clear_delay(secs))
            },
        )
    }

    #[tauri::command]
    pub fn update_snippet(
        id: i64,
        title: String,
        content: String,
        state: State<AppState>,
    ) -> Result<(), String> {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        update_snippet_inner(&conn, id, &title, &content)
    }

    #[tauri::command]
    pub fn delete_snippet(id: i64, state: State<AppState>) -> Result<(), String> {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        delete_snippet_inner(&conn, id)
    }

    #[tauri::command]
    pub fn get_sorted_snippets(
        sort_mode: String,
        sort_direction: String,
        state: State<AppState>,
    ) -> Result<SnippetListView, String> {
        let conn = state.conn.lock().map_err(|e| e.to_string())?;
        get_sorted_snippets_inner(&conn, &sort_mode, &sort_direction)
    }

    #[tauri::command]
    pub fn get_settings(state: State<AppState>) -> Result<Settings, String> {
        let s = state.settings.lock().map_err(|e| e.to_string())?;
        Ok(s.clone())
    }

    /// The language "Same as Windows" stands for (`"en"`, `"uk"` or `"de"`).
    /// The window uses it so that it matches the tray menu.
    #[tauri::command]
    pub fn get_system_language() -> String {
        crate::settings::detect_language()
    }

    /// Rebuild the tray context menu with labels matching `lang`.
    fn rebuild_tray_menu(app: &AppHandle, lang: &str) -> Result<(), String> {
        use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
        let labels = crate::get_tray_menu_labels(lang);
        if let Some(tray) = app.tray_by_id("main") {
            let show = MenuItem::with_id(app, "show", labels.show, true, None::<&str>)
                .map_err(|e| e.to_string())?;
            let new_snippet =
                MenuItem::with_id(app, "new_snippet", labels.new_snippet, true, None::<&str>)
                    .map_err(|e| e.to_string())?;
            let settings_item =
                MenuItem::with_id(app, "settings_item", labels.settings, true, None::<&str>)
                    .map_err(|e| e.to_string())?;
            let sep = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
            let quit = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)
                .map_err(|e| e.to_string())?;
            if let Ok(menu) =
                Menu::with_items(app, &[&show, &new_snippet, &settings_item, &sep, &quit])
            {
                let _ = tray.set_menu(Some(menu));
            }
        }
        Ok(())
    }

    /// Saves the settings and applies a change of "Start with Windows"; the result says when
    /// Windows refused that change (see `save_settings_inner`).
    #[tauri::command]
    pub fn save_settings(
        settings: Settings,
        state: State<AppState>,
        window: Window,
    ) -> Result<SaveSettingsOutcome, String> {
        let mut new_settings = settings;
        if let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) {
            new_settings.window_state = crate::settings::WindowState {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            };
        }

        let app = window.app_handle();
        let effective_lang = if new_settings.language.is_empty() {
            crate::settings::detect_language()
        } else {
            new_settings.language.clone()
        };

        let path = crate::settings::get_settings_path();
        // The value name of the autostart values: the product name, "QuickSnippets", the one
        // tauri-plugin-autostart used up to 0.3.4.
        let name = &app.package_info().name;
        // An unknown path makes turning on fail instead of writing a wrong entry
        // (`crate::autostart::command_line`).
        let exe = std::env::current_exe().unwrap_or_default();
        let outcome = if crate::autostart::test_refusal_requested() {
            let registry = crate::autostart::RefusingRegistry;
            save_settings_inner(new_settings, &state.settings, &path, &registry, name, &exe)?
        } else {
            let registry = crate::autostart::WindowsRegistry;
            save_settings_inner(new_settings, &state.settings, &path, &registry, name, &exe)?
        };

        rebuild_tray_menu(app, &effective_lang)?;

        Ok(outcome)
    }

    #[tauri::command]
    pub fn get_pending_notification(state: State<AppState>) -> Option<String> {
        state
            .pending_notification
            .lock()
            .ok()
            .and_then(|mut n| n.take())
    }

    /// Delay before typing to let the target app regain focus after window.hide().
    const FOCUS_DELAY_MS: u64 = 150;

    /// The steps of auto-type in Windows.
    #[cfg(target_os = "windows")]
    struct WindowsSteps<'a> {
        window: &'a Window,
        paster: &'a crate::paste::Paster,
        /// The user-configured inter-character delay.
        delay_ms: u64,
    }

    #[cfg(target_os = "windows")]
    impl AutotypeSteps for WindowsSteps<'_> {
        fn hide(&mut self) {
            // Hide window so the target app receives focus.
            let _ = self.window.hide();
            std::thread::sleep(std::time::Duration::from_millis(FOCUS_DELAY_MS));
        }

        fn type_text(&mut self, text: &str) -> Result<crate::autotype::TypedInto, String> {
            // Type the text via PostMessage (primary) or SendInput (fallback).
            crate::autotype::win::send_unicode_text(text, self.delay_ms)
        }

        fn paste_text(
            &mut self,
            text: &str,
            secret: bool,
            then_enter: bool,
        ) -> crate::paste::PasteOutcome {
            self.paster.paste(text, secret, then_enter)
        }

        fn wait_for_released_keys(&mut self) -> bool {
            crate::autotype::win::wait_for_released_modifiers(crate::autotype::KEYS_RELEASE_LIMIT)
        }

        fn keyboard(&mut self) -> crate::autotype::KeyboardTarget {
            crate::autotype::win::keyboard_target()
        }

        fn pause_before_enter(&mut self) {
            std::thread::sleep(crate::autotype::ENTER_PAUSE);
        }

        fn press_enter(&mut self, into: crate::autotype::TypedInto) -> Result<(), String> {
            crate::autotype::win::press_enter(into)
        }

        fn alert(&mut self) {
            crate::autotype::win::error_sound();
        }
    }

    /// Auto-type of the snippet `id` (Shift+Enter), or with `then_enter` Enter after it
    /// (Ctrl+Shift+Enter, TASK-62).
    #[cfg(target_os = "windows")]
    fn autotype(
        id: i64,
        password: &str,
        then_enter: bool,
        window: &Window,
        state: &AppState,
    ) -> Result<(), String> {
        let (choice, delay_ms) = autotype_settings(&state.settings);
        let mut steps = WindowsSteps {
            window,
            paster: &state.paster,
            delay_ms,
        };
        autotype_snippet_inner(&state.conn, id, password, choice, then_enter, &mut steps)
        // IPC response: Ok(()) or Err(...) — plaintext NEVER in the response.
    }

    #[cfg(target_os = "windows")]
    #[tauri::command]
    pub fn autotype_snippet(
        id: i64,
        password: String,
        window: Window,
        state: State<AppState>,
    ) -> Result<(), String> {
        autotype(id, &password, false, &window, &state)
    }

    /// Ctrl+Shift+Enter: auto-type a snippet of one line, then press Enter (TASK-62).
    #[cfg(target_os = "windows")]
    #[tauri::command]
    pub fn autotype_snippet_then_enter(
        id: i64,
        password: String,
        window: Window,
        state: State<AppState>,
    ) -> Result<(), String> {
        autotype(id, &password, true, &window, &state)
    }

    #[tauri::command]
    pub fn quit_app(app: AppHandle) {
        app.exit(0);
    }

    #[tauri::command]
    pub fn cancel_close(state: State<AppState>) {
        state.set_close_pending(false);
    }

    /// The page has its first list on screen. The start-up goes on from here: with "Start in
    /// tray" off, this is when the window opens (see `startup`).
    #[tauri::command]
    pub fn frontend_ready(app: AppHandle) {
        crate::finish_startup(app);
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::test_vectors::{
        LEGACY_BLOB, LEGACY_PASSWORD, LEGACY_PLAINTEXT, V2_BLOB, V2_PASSWORD, V2_PLAINTEXT,
    };
    use crate::{crypto, db};
    use rusqlite::Connection;

    fn setup() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        db::init_db(&conn).unwrap();
        conn
    }

    // === search_snippets ===

    #[test]
    fn test_search_snippets_empty_query_returns_all() {
        let conn = setup();
        db::create_snippet(&conn, "alpha", b"content1".to_vec(), false).unwrap();
        db::create_snippet(&conn, "beta test", b"content2".to_vec(), false).unwrap();
        let results = search_snippets_inner(&conn, "", &LayoutConverter::default())
            .unwrap()
            .items;
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_search_snippets_filters_by_query() {
        let conn = setup();
        db::create_snippet(&conn, "alpha", b"c1".to_vec(), false).unwrap();
        db::create_snippet(&conn, "beta", b"c2".to_vec(), false).unwrap();
        let results = search_snippets_inner(&conn, "alp", &LayoutConverter::default())
            .unwrap()
            .items;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "alpha");
    }

    #[test]
    fn test_search_snippets_finds_query_typed_in_another_layout() {
        use crate::keyboard_layouts::test_tables::{en_us, uk};

        let conn = setup();
        db::create_snippet(&conn, "Search engines", b"c1".to_vec(), false).unwrap();
        db::create_snippet(&conn, "Привіт", b"c2".to_vec(), true).unwrap();
        let layouts = LayoutConverter::new(&[en_us(), uk()]);
        let found = search_snippets_inner(&conn, "іуфкср", &layouts)
            .unwrap()
            .items;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Search engines");
        let found = search_snippets_inner(&conn, "ghbdsn", &layouts)
            .unwrap()
            .items;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Привіт");
        assert!(found[0].is_encrypted);
    }

    // === get_snippet_by_id ===

    #[test]
    fn test_get_snippet_unencrypted_includes_content() {
        let conn = setup();
        let id =
            db::create_snippet(&conn, "test title", b"secret content".to_vec(), false).unwrap();
        let view = get_snippet_by_id_inner(&conn, id).unwrap();
        assert_eq!(view.content, "secret content");
    }

    #[test]
    fn test_get_snippet_encrypted_excludes_content() {
        // CRITICAL SECURITY CHECK
        let conn = setup();
        let encrypted = crypto::encrypt(b"secret", "pass").unwrap();
        let id = db::create_snippet(&conn, "encrypted one", encrypted, true).unwrap();
        let view = get_snippet_by_id_inner(&conn, id).unwrap();
        assert_eq!(view.content, ""); // Content NOT transmitted!
    }

    #[test]
    fn test_get_snippet_not_found() {
        let conn = setup();
        let result = get_snippet_by_id_inner(&conn, 99999);
        assert!(result.is_err());
    }

    // === create_snippet ===

    #[test]
    fn test_create_unencrypted_snippet() {
        let conn = setup();
        let result = create_snippet_inner(&conn, "my title", "my content", "");
        assert!(result.is_ok());
    }

    #[test]
    fn test_create_encrypted_snippet() {
        let conn = setup();
        let result = create_snippet_inner(&conn, "my secret", "secret data", "password123");
        assert!(result.is_ok());
        let id = result.unwrap();
        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(row.is_encrypted);
    }

    #[test]
    fn test_create_snippet_validation_title_too_short() {
        let conn = setup();
        let result = create_snippet_inner(&conn, "ab", "content", "");
        assert!(result.is_err());
    }

    #[test]
    fn test_create_snippet_duplicate_title_returns_friendly_error() {
        let conn = setup();
        create_snippet_inner(&conn, "my snippet", "content1", "").unwrap();
        let result = create_snippet_inner(&conn, "my snippet", "content2", "");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Title already exists");
    }

    #[test]
    fn test_update_snippet_duplicate_title_returns_friendly_error() {
        let conn = setup();
        let id_a = create_snippet_inner(&conn, "snippet A", "content A", "").unwrap();
        create_snippet_inner(&conn, "snippet B", "content B", "").unwrap();
        // Try to rename A to the name already used by B
        let result = update_snippet_inner(&conn, id_a, "snippet B", "content A");
        assert!(result.is_err());
        assert_eq!(result.unwrap_err(), "Title already exists");
    }

    // === activate_snippet: extract content for clipboard ===

    #[test]
    fn test_activate_unencrypted_returns_content_bytes() {
        let conn = setup();
        let id = db::create_snippet(&conn, "test snip", b"clipboard text".to_vec(), false).unwrap();
        let content = activate_snippet_get_content(&conn, id, "").unwrap();
        assert_eq!(*content, b"clipboard text");
    }

    #[test]
    fn test_activate_encrypted_correct_password() {
        let conn = setup();
        let encrypted = crypto::encrypt(b"secret data", "mypass").unwrap();
        let id = db::create_snippet(&conn, "encrypted", encrypted, true).unwrap();
        let content = activate_snippet_get_content(&conn, id, "mypass").unwrap();
        assert_eq!(*content, b"secret data");
    }

    #[test]
    fn test_activate_encrypted_wrong_password() {
        let conn = setup();
        let encrypted = crypto::encrypt(b"secret data", "mypass").unwrap();
        let id = db::create_snippet(&conn, "encrypted", encrypted, true).unwrap();
        let result = activate_snippet_get_content(&conn, id, "wrongpass");
        // Exactly this text: the password dialog says "wrong password" only for it.
        assert_eq!(result.unwrap_err(), crypto::WRONG_PASSWORD);
    }

    #[test]
    fn test_activate_damaged_encrypted_content_is_not_a_wrong_password() {
        let conn = setup();
        let id =
            db::create_snippet(&conn, "damaged", b"v2:not base64 at all".to_vec(), true).unwrap();
        let err = activate_snippet_get_content(&conn, id, "mypass").unwrap_err();
        assert_eq!(err, "Invalid data");
        assert_ne!(err, crypto::WRONG_PASSWORD);
    }

    #[test]
    fn test_activate_missing_snippet_is_not_a_wrong_password() {
        let conn = setup();
        let err = activate_snippet_get_content(&conn, 99999, "mypass").unwrap_err();
        assert_ne!(err, crypto::WRONG_PASSWORD);
    }

    /// A database file locked by another connection, as when another program holds it: every
    /// change and every read fails with SQLite's "database is locked". The app's connection
    /// gives up at once here instead of after its busy timeout of 5 s.
    fn locked_database() -> (tempfile::TempDir, Connection, Connection, i64, i64) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snippets.db");
        let conn = db::open_and_init_db(&path).unwrap();
        let plain = db::create_snippet(&conn, "plain", b"plain text".to_vec(), false).unwrap();
        let secret = crypto::encrypt(b"secret data", "mypass").unwrap();
        let encrypted = db::create_snippet(&conn, "encrypted", secret, true).unwrap();
        conn.busy_timeout(std::time::Duration::ZERO).unwrap();
        let other = Connection::open(&path).unwrap();
        other.execute_batch("BEGIN EXCLUSIVE;").unwrap();
        (dir, conn, other, plain, encrypted)
    }

    #[test]
    fn test_locked_database_fails_delete_create_and_update_with_the_reason() {
        let (_dir, conn, _other, plain, _) = locked_database();
        assert_eq!(
            delete_snippet_inner(&conn, plain).unwrap_err(),
            "database is locked"
        );
        assert_eq!(
            create_snippet_inner(&conn, "new one", "text", "").unwrap_err(),
            "database is locked"
        );
        assert_eq!(
            update_snippet_inner(&conn, plain, "renamed", "text").unwrap_err(),
            "database is locked"
        );
    }

    #[test]
    fn test_locked_database_with_the_right_password_is_not_a_wrong_password() {
        let (_dir, conn, _other, _, encrypted) = locked_database();
        let err = activate_snippet_get_content(&conn, encrypted, "mypass").unwrap_err();
        assert_eq!(err, "database is locked");
        assert_ne!(err, crypto::WRONG_PASSWORD);
    }

    /// The error goes to the frontend: it never holds the password or the decrypted text.
    #[test]
    fn test_activate_errors_never_hold_the_password_or_the_content() {
        let conn = setup();
        let secret = crypto::encrypt(b"secret data", "mypass").unwrap();
        let id = db::create_snippet(&conn, "encrypted", secret, true).unwrap();
        let damaged = db::create_snippet(&conn, "damaged", b"v2:@@@".to_vec(), true).unwrap();
        let errors = [
            activate_snippet_get_content(&conn, id, "wrong mypass").unwrap_err(),
            activate_snippet_get_content(&conn, damaged, "mypass").unwrap_err(),
            activate_snippet_get_content(&conn, 99999, "mypass").unwrap_err(),
        ];
        for err in errors {
            assert!(!err.contains("mypass"), "{err}");
            assert!(!err.contains("secret data"), "{err}");
        }
    }

    // === activate_snippet: snippets in the legacy encryption format (0.1.0 to 0.2.1) ===

    #[test]
    fn test_activate_legacy_blob_made_by_v0_2_1_returns_content() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();
        let content = activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
        assert_eq!(*content, LEGACY_PLAINTEXT.as_bytes());
    }

    #[test]
    fn test_activate_legacy_blob_reencrypts_in_current_format() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();

        activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();

        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(row.is_encrypted);
        assert_ne!(
            row.content, LEGACY_BLOB,
            "the stored blob must have been replaced"
        );
        assert!(crypto::is_current_format(&row.content));
        let decrypted = crypto::decrypt(&row.content, LEGACY_PASSWORD).unwrap();
        assert_eq!(decrypted, LEGACY_PLAINTEXT.as_bytes());
    }

    #[test]
    fn test_activate_reencrypted_snippet_again_keeps_blob_and_content() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();

        activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
        let after_first = db::get_snippet_by_id(&conn, id).unwrap().content;
        let content = activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
        let after_second = db::get_snippet_by_id(&conn, id).unwrap().content;

        assert_eq!(*content, LEGACY_PLAINTEXT.as_bytes());
        assert_eq!(
            after_first, after_second,
            "a current-format blob is not rewritten"
        );
    }

    #[test]
    fn test_activate_legacy_blob_wrong_password_leaves_blob_unchanged() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();

        let result = activate_snippet_get_content(&conn, id, "wrong password");

        assert_eq!(result.unwrap_err(), "Wrong password");
        assert_eq!(
            db::get_snippet_by_id(&conn, id).unwrap().content,
            LEGACY_BLOB
        );
        // The right password still works afterwards.
        let content = activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
        assert_eq!(*content, LEGACY_PLAINTEXT.as_bytes());
    }

    #[test]
    fn test_activate_legacy_blob_reencryption_keeps_other_columns() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();
        let other = db::create_snippet(&conn, "other old", LEGACY_BLOB.to_vec(), true).unwrap();
        conn.execute(
            "UPDATE snippets SET created_at = '2026-01-02T03:04:05.000',
                                 updated_at = '2026-02-03T04:05:06.000'",
            [],
        )
        .unwrap();
        let before = db::get_snippet_by_id(&conn, id).unwrap();

        activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();

        let after = db::get_snippet_by_id(&conn, id).unwrap();
        assert_eq!(after.title, before.title);
        assert_eq!(after.created_at, before.created_at);
        assert_eq!(
            after.updated_at, before.updated_at,
            "re-encryption is not an edit"
        );
        assert!(after.is_encrypted);
        // Only the activated snippet is re-encrypted.
        assert_eq!(
            db::get_snippet_by_id(&conn, other).unwrap().content,
            LEGACY_BLOB
        );
    }

    #[test]
    fn test_activate_current_format_blob_is_not_rewritten() {
        let conn = setup();
        let id = db::create_snippet(&conn, "new secret", V2_BLOB.to_vec(), true).unwrap();

        let content = activate_snippet_get_content(&conn, id, V2_PASSWORD).unwrap();

        assert_eq!(*content, V2_PLAINTEXT.as_bytes());
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().content, V2_BLOB);
    }

    #[test]
    fn test_activate_legacy_blob_survives_failed_reencryption() {
        // The largest plaintext the legacy format could store: its base64 text is exactly
        // 65,536 bytes, the limit of the content column. The current format is three bytes
        // longer, so the database refuses the new blob. The snippet must still be returned
        // and must stay readable in the legacy format.
        let conn = setup();
        let plaintext = vec![b'x'; 49_108];
        let legacy = crypto::encrypt_legacy(&plaintext, "pass");
        assert_eq!(legacy.len(), 65_536);
        let id = db::create_snippet(&conn, "largest old", legacy.clone(), true).unwrap();

        let content = activate_snippet_get_content(&conn, id, "pass").unwrap();

        assert_eq!(*content, plaintext);
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().content, legacy);
        let again = activate_snippet_get_content(&conn, id, "pass").unwrap();
        assert_eq!(*again, plaintext);
    }

    #[test]
    fn test_upgrade_encrypted_blob_refuses_when_stored_blob_differs() {
        // The stored blob is no longer the one that was decrypted: nothing may be overwritten.
        let conn = setup();
        let id = db::create_snippet(&conn, "new secret", V2_BLOB.to_vec(), true).unwrap();

        let upgraded = upgrade_encrypted_blob(
            &conn,
            id,
            LEGACY_BLOB,
            LEGACY_PLAINTEXT.as_bytes(),
            LEGACY_PASSWORD,
        );

        assert!(!upgraded);
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().content, V2_BLOB);
    }

    #[test]
    fn test_replace_blob_if_it_decrypts_stores_a_verified_blob() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();
        let new_blob = crypto::encrypt(LEGACY_PLAINTEXT.as_bytes(), LEGACY_PASSWORD).unwrap();

        let replaced = replace_blob_if_it_decrypts(
            &conn,
            id,
            LEGACY_BLOB,
            &new_blob,
            LEGACY_PLAINTEXT.as_bytes(),
            LEGACY_PASSWORD,
        );

        assert!(replaced);
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().content, new_blob);
    }

    #[test]
    fn test_replace_blob_if_it_decrypts_refuses_blob_with_other_content() {
        // The new blob decrypts with the password, but not to the snippet's content.
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();
        let other = crypto::encrypt(b"something else", LEGACY_PASSWORD).unwrap();

        let replaced = replace_blob_if_it_decrypts(
            &conn,
            id,
            LEGACY_BLOB,
            &other,
            LEGACY_PLAINTEXT.as_bytes(),
            LEGACY_PASSWORD,
        );

        assert!(!replaced);
        assert_eq!(
            db::get_snippet_by_id(&conn, id).unwrap().content,
            LEGACY_BLOB
        );
    }

    #[test]
    fn test_replace_blob_if_it_decrypts_refuses_blob_that_does_not_decrypt() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();

        // V2_BLOB is a valid blob, but for another password; the second one is damaged.
        for unreadable in [V2_BLOB, b"v2:not-a-real-blob".as_slice()] {
            let replaced = replace_blob_if_it_decrypts(
                &conn,
                id,
                LEGACY_BLOB,
                unreadable,
                LEGACY_PLAINTEXT.as_bytes(),
                LEGACY_PASSWORD,
            );
            assert!(!replaced);
            assert_eq!(
                db::get_snippet_by_id(&conn, id).unwrap().content,
                LEGACY_BLOB
            );
        }
    }

    #[test]
    fn test_activate_reencrypts_largest_snippet_that_fits_current_format() {
        // 49,105 bytes of content: 65,532 bytes stored in the legacy format and 65,535 in
        // the current one, just inside the 65,536-byte limit of the content column.
        let conn = setup();
        let plaintext = vec![b'x'; 49_105];
        let legacy = crypto::encrypt_legacy(&plaintext, "pass");
        assert_eq!(legacy.len(), 65_532);
        let id = db::create_snippet(&conn, "large old", legacy, true).unwrap();

        let content = activate_snippet_get_content(&conn, id, "pass").unwrap();

        assert_eq!(*content, plaintext);
        let stored = db::get_snippet_by_id(&conn, id).unwrap().content;
        assert_eq!(stored.len(), 65_535);
        assert!(crypto::is_current_format(&stored));
        assert_eq!(crypto::decrypt(&stored, "pass").unwrap(), plaintext);
    }

    #[test]
    fn test_activate_legacy_blob_in_database_file_survives_reopen() {
        // Same flow against a database file on disk, closed and opened again between the
        // steps, as it happens when the app is updated and restarted. The schema is the one
        // QuickSnippets 0.2.1 creates (db.rs did not change it).
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snippets.db");

        let id = {
            let conn = Connection::open(&path).unwrap();
            db::init_db(&conn).unwrap();
            db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap()
        };
        {
            let conn = Connection::open(&path).unwrap();
            db::init_db(&conn).unwrap();
            let content = activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
            assert_eq!(*content, LEGACY_PLAINTEXT.as_bytes());
        }
        let conn = Connection::open(&path).unwrap();
        db::init_db(&conn).unwrap();
        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(row.is_encrypted);
        assert!(crypto::is_current_format(&row.content));
        let content = activate_snippet_get_content(&conn, id, LEGACY_PASSWORD).unwrap();
        assert_eq!(*content, LEGACY_PLAINTEXT.as_bytes());
        assert!(activate_snippet_get_content(&conn, id, "wrong password").is_err());
    }

    #[test]
    fn test_create_encrypted_snippet_uses_current_format() {
        let conn = setup();
        let id = create_snippet_inner(&conn, "my secret", "secret data", "password123").unwrap();
        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(crypto::is_current_format(&row.content));
        let content = activate_snippet_get_content(&conn, id, "password123").unwrap();
        assert_eq!(*content, b"secret data");
    }

    #[test]
    fn test_update_legacy_encrypted_preserves_content_blob() {
        // Renaming does not know the password, so it must not touch the blob.
        let conn = setup();
        let id = db::create_snippet(&conn, "old secret", LEGACY_BLOB.to_vec(), true).unwrap();
        update_snippet_inner(&conn, id, "renamed secret", "ignored content").unwrap();
        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert_eq!(row.title, "renamed secret");
        assert_eq!(row.content, LEGACY_BLOB);
    }

    #[test]
    fn test_activate_nonexistent_snippet() {
        let conn = setup();
        let result = activate_snippet_get_content(&conn, 99999, "");
        assert!(result.is_err());
    }

    #[test]
    fn test_activate_snippet_get_content_returns_zeroizing() {
        // SECURITY: Verify that activate_snippet_get_content returns Zeroizing<Vec<u8>>
        // so that plaintext is securely erased from memory when out of scope.
        let conn = setup();
        let id = db::create_snippet(&conn, "test snip", b"secret text".to_vec(), false).unwrap();
        let zeroizing_content = activate_snippet_get_content(&conn, id, "").unwrap();
        // Verify content is correct
        assert_eq!(*zeroizing_content, b"secret text");
        // Verify we can convert to Vec<u8> safely
        assert_eq!(zeroizing_content.to_vec(), b"secret text");
        // The zeroizing_content will be securely erased when this scope ends
    }

    // === update_snippet ===

    #[test]
    fn test_update_unencrypted_changes_content() {
        let conn = setup();
        let id = db::create_snippet(&conn, "title", b"old content".to_vec(), false).unwrap();
        update_snippet_inner(&conn, id, "new title", "new content").unwrap();
        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert_eq!(row.title, "new title");
    }

    #[test]
    fn test_update_encrypted_preserves_content_blob() {
        // CRITICAL SECURITY CHECK: encrypted blob must not change on update
        let conn = setup();
        let encrypted = crypto::encrypt(b"secret", "pass").unwrap();
        let id = db::create_snippet(&conn, "orig title", encrypted, true).unwrap();
        let orig_blob = db::get_snippet_by_id(&conn, id).unwrap().content;
        update_snippet_inner(&conn, id, "new title", "ignored content").unwrap();
        let updated_blob = db::get_snippet_by_id(&conn, id).unwrap().content;
        assert_eq!(orig_blob, updated_blob); // blob unchanged!
    }

    // === content length validation ===
    //
    // The content column holds at most 65,536 bytes. A plain snippet is stored as it is. An
    // encrypted snippet is stored as its v2 blob, which is longer than the content: 49,105
    // bytes of content give a 65,535-byte blob, one byte more gives 65,539 bytes. Both limits
    // are checked before anything is written, so the user never gets a database error.

    /// Text that is `bytes` long in UTF-8, written in Cyrillic: two bytes per letter, with
    /// one "x" in front when `bytes` is odd.
    fn cyrillic_content(bytes: usize) -> String {
        let mut text = "x".repeat(bytes % 2);
        text.push_str(&"я".repeat(bytes / 2));
        assert_eq!(text.len(), bytes);
        text
    }

    #[test]
    fn test_create_snippet_content_too_long() {
        let conn = setup();
        let oversized = "x".repeat(MAX_CONTENT_LENGTH + 1);
        let result = create_snippet_inner(&conn, "title", &oversized, "");
        assert_eq!(
            result.unwrap_err(),
            "Content too long (65537 bytes, max 65536 bytes)"
        );
        assert!(
            search_snippets_inner(&conn, "", &LayoutConverter::default())
                .unwrap()
                .items
                .is_empty(),
            "nothing is stored"
        );
    }

    #[test]
    fn test_create_snippet_content_max_length_ok() {
        let conn = setup();
        let max_content = "x".repeat(MAX_CONTENT_LENGTH);
        let result = create_snippet_inner(&conn, "title", &max_content, "");
        assert!(result.is_ok());
    }

    #[test]
    fn test_create_snippet_limit_counts_bytes_not_letters() {
        // 32,768 Cyrillic letters are 65,536 bytes: the largest plain snippet.
        let conn = setup();
        let largest = cyrillic_content(MAX_CONTENT_LENGTH);
        let id = create_snippet_inner(&conn, "largest plain", &largest, "").unwrap();
        assert_eq!(
            db::get_snippet_by_id(&conn, id).unwrap().content,
            largest.as_bytes()
        );

        // One letter more is 65,538 bytes.
        let result = create_snippet_inner(&conn, "too large", &"я".repeat(32_769), "");
        assert_eq!(
            result.unwrap_err(),
            "Content too long (65538 bytes, max 65536 bytes)"
        );
    }

    #[test]
    fn test_create_encrypted_snippet_largest_content_that_fits() {
        let conn = setup();
        let largest = cyrillic_content(MAX_ENCRYPTED_CONTENT_LENGTH);

        let id = create_snippet_inner(&conn, "largest secret", &largest, "pass").unwrap();

        let row = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(row.is_encrypted);
        assert_eq!(
            row.content.len(),
            65_535,
            "the v2 blob just fits the content column"
        );
        let content = activate_snippet_get_content(&conn, id, "pass").unwrap();
        assert_eq!(*content, largest.as_bytes());
    }

    #[test]
    fn test_create_encrypted_snippet_one_byte_over_the_limit_gets_a_clear_error() {
        let conn = setup();
        let oversized = cyrillic_content(MAX_ENCRYPTED_CONTENT_LENGTH + 1);

        let result = create_snippet_inner(&conn, "too large secret", &oversized, "pass");

        assert_eq!(
            result.unwrap_err(),
            "Content too long for an encrypted snippet (49106 bytes, max 49105 bytes)"
        );
        assert!(
            search_snippets_inner(&conn, "", &LayoutConverter::default())
                .unwrap()
                .items
                .is_empty(),
            "nothing is stored"
        );
    }

    #[test]
    fn test_create_encrypted_snippet_far_over_the_limit_gets_a_clear_error() {
        // The most a plain snippet may hold is still too much for an encrypted one.
        let conn = setup();
        let plain_limit = "x".repeat(MAX_CONTENT_LENGTH);
        let result = create_snippet_inner(&conn, "large secret", &plain_limit, "pass");
        assert_eq!(
            result.unwrap_err(),
            "Content too long for an encrypted snippet (65536 bytes, max 49105 bytes)"
        );
    }

    #[test]
    fn test_max_encrypted_content_length_is_the_most_the_database_stores() {
        // Pins the limit to the blob format and the content column: the limit itself is
        // stored, one byte more is refused by the database. Neither too strict nor too loose.
        assert_eq!(MAX_ENCRYPTED_CONTENT_LENGTH, 49_105);
        let conn = setup();
        let fits = crypto::encrypt(&vec![b'x'; MAX_ENCRYPTED_CONTENT_LENGTH], "pass").unwrap();
        assert_eq!(fits.len(), 65_535);
        assert!(db::create_snippet(&conn, "fits", fits, true).is_ok());

        let over = crypto::encrypt(&vec![b'x'; MAX_ENCRYPTED_CONTENT_LENGTH + 1], "pass").unwrap();
        assert_eq!(over.len(), 65_539);
        let err = db::create_snippet(&conn, "over", over, true).unwrap_err();
        assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
    }

    #[test]
    fn test_update_snippet_content_too_long() {
        let conn = setup();
        let id = db::create_snippet(&conn, "title", b"old content".to_vec(), false).unwrap();
        let oversized = cyrillic_content(MAX_CONTENT_LENGTH + 1);
        let result = update_snippet_inner(&conn, id, "title", &oversized);
        assert_eq!(
            result.unwrap_err(),
            "Content too long (65537 bytes, max 65536 bytes)"
        );
        assert_eq!(
            db::get_snippet_by_id(&conn, id).unwrap().content,
            b"old content"
        );
    }

    #[test]
    fn test_update_snippet_content_max_length_ok() {
        let conn = setup();
        let id = db::create_snippet(&conn, "title", b"old content".to_vec(), false).unwrap();
        let max_content = "x".repeat(MAX_CONTENT_LENGTH);
        let result = update_snippet_inner(&conn, id, "title", &max_content);
        assert!(result.is_ok());
    }

    // === Title length: counted in characters, as the database counts them ===

    /// `count` characters of Cyrillic: 2 bytes and 1 UTF-16 unit each.
    fn cyrillic_title(count: usize) -> String {
        "Ж".repeat(count)
    }

    /// `count` emoji outside the BMP: 4 bytes and 2 UTF-16 units each.
    fn emoji_title(count: usize) -> String {
        "😀".repeat(count)
    }

    #[test]
    fn test_create_snippet_title_of_50_cyrillic_letters_is_stored() {
        let conn = setup();
        let title = cyrillic_title(TITLE_MAX_CHARS);
        let id = create_snippet_inner(&conn, &title, "content", "").unwrap();
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().title, title);
    }

    #[test]
    fn test_create_snippet_title_of_50_emoji_is_stored() {
        let conn = setup();
        let title = emoji_title(TITLE_MAX_CHARS);
        let id = create_snippet_inner(&conn, &title, "content", "pass").unwrap();
        assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().title, title);
    }

    #[test]
    fn test_create_snippet_title_of_51_characters_gets_a_clear_error() {
        for title in [cyrillic_title(51), emoji_title(51)] {
            let conn = setup();
            let result = create_snippet_inner(&conn, &title, "content", "");
            assert_eq!(
                result.unwrap_err(),
                "Title must be 3 to 50 characters (51 characters)"
            );
            assert!(
                search_snippets_inner(&conn, "", &LayoutConverter::default())
                    .unwrap()
                    .items
                    .is_empty(),
                "nothing is stored"
            );
        }
    }

    #[test]
    fn test_create_snippet_title_of_two_emoji_gets_a_clear_error_not_a_database_one() {
        // 8 bytes, 4 UTF-16 units, but 2 characters for the database.
        let conn = setup();
        let result = create_snippet_inner(&conn, &emoji_title(2), "content", "");
        assert_eq!(
            result.unwrap_err(),
            "Title must be 3 to 50 characters (2 characters)"
        );
    }

    #[test]
    fn test_create_snippet_title_of_three_emoji_is_stored() {
        let conn = setup();
        assert!(create_snippet_inner(&conn, &emoji_title(3), "content", "").is_ok());
    }

    #[test]
    fn test_update_snippet_title_of_50_characters_is_stored() {
        for title in [cyrillic_title(50), emoji_title(50)] {
            let conn = setup();
            let id = db::create_snippet(&conn, "old title", b"content".to_vec(), false).unwrap();
            update_snippet_inner(&conn, id, &title, "content").unwrap();
            assert_eq!(db::get_snippet_by_id(&conn, id).unwrap().title, title);
        }
    }

    #[test]
    fn test_update_snippet_title_of_51_characters_gets_a_clear_error() {
        for title in [cyrillic_title(51), emoji_title(51)] {
            let conn = setup();
            let id = db::create_snippet(&conn, "old title", b"content".to_vec(), false).unwrap();
            let result = update_snippet_inner(&conn, id, &title, "new content");
            assert_eq!(
                result.unwrap_err(),
                "Title must be 3 to 50 characters (51 characters)"
            );
            let row = db::get_snippet_by_id(&conn, id).unwrap();
            assert_eq!(row.title, "old title", "the old title stays");
            assert_eq!(row.content, b"content", "the old content stays");
        }
    }

    #[test]
    fn test_update_snippet_title_too_short_gets_a_clear_error() {
        let conn = setup();
        let id = db::create_snippet(&conn, "old title", b"content".to_vec(), false).unwrap();
        let result = update_snippet_inner(&conn, id, &emoji_title(2), "content");
        assert_eq!(
            result.unwrap_err(),
            "Title must be 3 to 50 characters (2 characters)"
        );
    }

    #[test]
    fn test_update_encrypted_snippet_title_is_checked_too() {
        let conn = setup();
        let id = create_snippet_inner(&conn, "secret", "data", "pass").unwrap();
        let result = update_snippet_inner(&conn, id, &emoji_title(51), "");
        assert_eq!(
            result.unwrap_err(),
            "Title must be 3 to 50 characters (51 characters)"
        );
    }

    #[test]
    fn test_title_limits_are_the_ones_the_database_stores() {
        // Pins the check to the CHECK of the title column, which counts characters
        // (code points), not bytes or UTF-16 units. Neither too strict nor too loose.
        assert_eq!((TITLE_MIN_CHARS, TITLE_MAX_CHARS), (3, 50));
        let conn = setup();
        for title in [emoji_title(3), emoji_title(50), cyrillic_title(50)] {
            assert!(
                db::create_snippet(&conn, &title, b"c".to_vec(), false).is_ok(),
                "{title}"
            );
        }
        for title in [emoji_title(2), emoji_title(51), cyrillic_title(51)] {
            let err = db::create_snippet(&conn, &title, b"c".to_vec(), false).unwrap_err();
            assert!(err.to_string().contains("CHECK constraint failed"), "{err}");
        }
    }

    // === delete_snippet ===

    #[test]
    fn test_delete_snippet_removes_from_search() {
        let conn = setup();
        let id = db::create_snippet(&conn, "to delete", b"data".to_vec(), false).unwrap();
        delete_snippet_inner(&conn, id).unwrap();
        let results = search_snippets_inner(&conn, "", &LayoutConverter::default())
            .unwrap()
            .items;
        assert_eq!(results.len(), 0);
    }

    // === pending notification ===

    #[test]
    fn test_pending_notification_one_shot() {
        let mut notification: Option<String> = Some("Warning!".to_string());
        let first = notification.take();
        let second = notification.take();
        assert_eq!(first, Some("Warning!".to_string()));
        assert_eq!(second, None);
    }

    // === get_sorted_snippets ===

    #[test]
    fn test_get_sorted_snippets_inner_alphabetical_asc() {
        let conn = setup();
        db::create_snippet(&conn, "Charlie", b"c".to_vec(), false).unwrap();
        db::create_snippet(&conn, "Alpha", b"a".to_vec(), false).unwrap();
        db::create_snippet(&conn, "Bravo", b"b".to_vec(), false).unwrap();

        let results = get_sorted_snippets_inner(&conn, "alphabetical", "asc")
            .unwrap()
            .items;
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].title, "Alpha");
        assert_eq!(results[1].title, "Bravo");
        assert_eq!(results[2].title, "Charlie");
        assert_eq!(results[0].score, 0);
        assert!(results[0].matched_positions.is_empty());
    }

    #[test]
    fn test_get_sorted_snippets_inner_returns_search_result_type() {
        let conn = setup();
        db::create_snippet(&conn, "Test item", b"data".to_vec(), true).unwrap();

        let results = get_sorted_snippets_inner(&conn, "modified", "desc")
            .unwrap()
            .items;
        assert_eq!(results.len(), 1);
        assert!(results[0].is_encrypted);
        assert_eq!(results[0].score, 0);
    }

    #[test]
    fn test_touch_last_used_inner_updates_timestamp() {
        let conn = setup();
        let id = db::create_snippet(&conn, "test snip", b"data".to_vec(), false).unwrap();
        let before = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(before.last_used_at.is_none());

        touch_last_used_inner(&conn, id).unwrap();
        let after = db::get_snippet_by_id(&conn, id).unwrap();
        assert!(after.last_used_at.is_some());
    }

    // === save_settings: a change of "Start with Windows" that Windows refuses ===
    // Only the registry in memory of crate::autostart: the real autostart values are shared by
    // every copy of the app, so no test touches them.

    use crate::autostart::memory::{exe, MemoryRegistry, Value, EXE, NAME};
    use crate::autostart::{RUN_KEY, TASK_MANAGER_MARK_KEY};
    use crate::settings::{load_settings_from_path, Settings};

    /// The saved settings, with "Start with Windows" `was_on`, and what the settings dialog
    /// saves over them: another theme, language and delay, and "Start with Windows" `now_on`.
    fn saved_and_changed(was_on: bool, now_on: bool) -> (Settings, Settings) {
        let saved = Settings {
            autostart: was_on,
            ..Settings::default()
        };
        let changed = Settings {
            theme: "light".into(),
            language: "de".into(),
            autotype_delay_ms: 30,
            autostart: now_on,
            ..saved.clone()
        };
        (saved, changed)
    }

    #[test]
    fn test_save_settings_refused_turn_on_keeps_it_off_and_saves_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (saved, changed) = saved_and_changed(false, true);
        let current = Mutex::new(saved);
        // The entry in quotes cannot be written.
        let registry = MemoryRegistry {
            failing_key: Some(RUN_KEY),
            ..MemoryRegistry::default()
        };

        let outcome = save_settings_inner(changed.clone(), &current, &path, &registry, NAME, exe());

        let kept = Settings {
            autostart: false,
            ..changed
        };
        assert_eq!(
            outcome,
            Ok(SaveSettingsOutcome {
                autostart_error: Some(AutostartError::CannotTurnOn)
            })
        );
        assert_eq!(load_settings_from_path(&path).unwrap(), kept);
        assert_eq!(*current.lock().unwrap(), kept);
        assert!(registry.is_empty());
    }

    #[test]
    fn test_save_settings_refused_turn_off_keeps_it_on_and_saves_the_rest() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (saved, changed) = saved_and_changed(true, false);
        let current = Mutex::new(saved);
        let registry = MemoryRegistry {
            failing_key: Some(RUN_KEY),
            ..MemoryRegistry::with(&[(RUN_KEY, NAME), (TASK_MANAGER_MARK_KEY, NAME)])
        };

        let outcome = save_settings_inner(changed.clone(), &current, &path, &registry, NAME, exe());

        let kept = Settings {
            autostart: true,
            ..changed
        };
        assert_eq!(
            outcome,
            Ok(SaveSettingsOutcome {
                autostart_error: Some(AutostartError::CannotTurnOff)
            })
        );
        assert_eq!(load_settings_from_path(&path).unwrap(), kept);
        assert_eq!(*current.lock().unwrap(), kept);
        // Windows still starts the app, as the setting says.
        assert!(registry.has(RUN_KEY, NAME));
    }

    #[test]
    fn test_save_settings_test_registry_refuses_without_touching_anything() {
        // What QUICK_SNIPPETS_TEST_AUTOSTART_ERROR makes the app use.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (saved, changed) = saved_and_changed(false, true);
        let current = Mutex::new(saved);
        let registry = crate::autostart::RefusingRegistry;

        let outcome =
            save_settings_inner(changed, &current, &path, &registry, NAME, exe()).unwrap();

        assert_eq!(outcome.autostart_error, Some(AutostartError::CannotTurnOn));
        assert!(!load_settings_from_path(&path).unwrap().autostart);
    }

    #[test]
    fn test_save_settings_turning_on_and_off_reports_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (saved, changed) = saved_and_changed(false, true);
        let current = Mutex::new(saved);
        let registry = MemoryRegistry::default();

        let outcome = save_settings_inner(changed.clone(), &current, &path, &registry, NAME, exe());
        assert_eq!(outcome, Ok(SaveSettingsOutcome::default()));
        assert_eq!(load_settings_from_path(&path).unwrap(), changed);
        // The path of this exe, in quotes.
        assert_eq!(
            registry.value(RUN_KEY, NAME),
            Some(Value::String(format!("\"{EXE}\"")))
        );

        let off = Settings {
            autostart: false,
            ..changed
        };
        let outcome = save_settings_inner(off.clone(), &current, &path, &registry, NAME, exe());
        assert_eq!(outcome, Ok(SaveSettingsOutcome::default()));
        assert_eq!(*current.lock().unwrap(), off);
        assert!(registry.is_empty());
    }

    #[test]
    fn test_save_settings_without_a_change_of_autostart_does_not_ask_windows() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let (saved, changed) = saved_and_changed(true, true);
        let current = Mutex::new(saved);
        let registry = MemoryRegistry {
            failing_key: Some(RUN_KEY),
            ..MemoryRegistry::default()
        };

        let outcome = save_settings_inner(changed.clone(), &current, &path, &registry, NAME, exe());

        assert_eq!(outcome, Ok(SaveSettingsOutcome::default()));
        assert_eq!(load_settings_from_path(&path).unwrap(), changed);
        assert!(registry.calls().is_empty());
    }

    #[test]
    fn test_save_settings_unwritable_file_changes_neither_memory_nor_registry() {
        // A directory where the file should be: it cannot be written.
        let dir = tempfile::tempdir().unwrap();
        let (saved, changed) = saved_and_changed(false, true);
        let current = Mutex::new(saved.clone());
        let registry = MemoryRegistry::default();

        let outcome = save_settings_inner(changed, &current, dir.path(), &registry, NAME, exe());

        assert!(outcome.is_err());
        assert_eq!(*current.lock().unwrap(), saved);
        assert!(registry.calls().is_empty());
    }

    #[test]
    fn test_save_settings_outcome_reaches_the_page_in_snake_case() {
        // src/types/index.ts reads these names: change the two together.
        let refused = SaveSettingsOutcome {
            autostart_error: Some(AutostartError::CannotTurnOff),
        };
        assert_eq!(
            serde_json::to_value(refused).unwrap(),
            serde_json::json!({ "autostart_error": "cannot_turn_off" })
        );
        assert_eq!(
            serde_json::to_value(SaveSettingsOutcome::default()).unwrap(),
            serde_json::json!({ "autostart_error": null })
        );
    }

    // === end-to-end command integration ===

    #[test]
    fn test_full_flow_create_search_activate_delete() {
        let conn = setup();
        let id = create_snippet_inner(&conn, "my test", "hello world", "").unwrap();
        let results = search_snippets_inner(&conn, "test", &LayoutConverter::default())
            .unwrap()
            .items;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, id);
        let content = activate_snippet_get_content(&conn, id, "").unwrap();
        assert_eq!(String::from_utf8(content.to_vec()).unwrap(), "hello world");
        delete_snippet_inner(&conn, id).unwrap();
        let results = search_snippets_inner(&conn, "", &LayoutConverter::default())
            .unwrap()
            .items;
        assert_eq!(results.len(), 0);
    }

    // === damage met while the app works (TASK-33) ===

    use crate::db::test_damage::{
        build_db, content_of, damage_middle_leaf, damage_page, overwrite_after, pages_of,
    };

    const COUNT: i64 = 90;

    #[test]
    fn test_lists_report_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = build_db(dir.path(), COUNT);
        let healthy = db::open_and_init_db(&path).unwrap();
        assert!(
            !get_sorted_snippets_inner(&healthy, "modified", "desc")
                .unwrap()
                .damaged
        );
        assert!(
            !search_snippets_inner(&healthy, "сніпет", &LayoutConverter::default())
                .unwrap()
                .damaged
        );
        drop(healthy);

        damage_middle_leaf(&path, COUNT);
        let conn = db::open_and_init_db(&path).unwrap();
        let sorted = get_sorted_snippets_inner(&conn, "modified", "desc").unwrap();
        assert!(sorted.damaged);
        assert!(
            !sorted.items.is_empty(),
            "the snippets before the damaged page are still listed"
        );
        assert!(
            get_sorted_snippets_inner(&conn, "alphabetical", "asc")
                .unwrap()
                .damaged
        );
        let found = search_snippets_inner(&conn, "сніпет", &LayoutConverter::default()).unwrap();
        assert!(found.damaged);
        assert_eq!(found.items.len(), sorted.items.len());
    }

    /// The list reaches the frontend as { items, damaged } (src/types/index.ts reads these names).
    #[test]
    fn test_snippet_list_view_names_for_the_frontend() {
        let view = SnippetListView {
            items: vec![],
            damaged: true,
        };
        assert_eq!(
            serde_json::to_value(view).unwrap(),
            serde_json::json!({ "items": [], "damaged": true })
        );
    }

    /// Up to 0.3.5 every command passed SQLite's English "database disk image is malformed" on.
    #[test]
    fn test_commands_report_a_damaged_page_as_database_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let path = build_db(dir.path(), COUNT);
        let unreadable = damage_middle_leaf(&path, COUNT);
        let id = unreadable[0];
        let conn = db::open_and_init_db(&path).unwrap();

        assert_eq!(
            get_snippet_by_id_inner(&conn, id).err().unwrap(),
            db::DATABASE_DAMAGED
        );
        assert_eq!(
            activate_snippet_get_content(&conn, id, "").err().unwrap(),
            db::DATABASE_DAMAGED
        );
        assert_eq!(
            update_snippet_inner(&conn, id, "New title", "x").unwrap_err(),
            db::DATABASE_DAMAGED
        );
        assert_eq!(
            delete_snippet_inner(&conn, id).unwrap_err(),
            db::DATABASE_DAMAGED
        );
    }

    /// Damage in an index stops every change of the table, also of snippets that read fine.
    #[test]
    fn test_saving_with_a_damaged_index_reports_database_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let path = build_db(dir.path(), COUNT);
        damage_page(&path, pages_of(&path, "idx_snippets_title", "leaf")[0]);
        let conn = db::open_and_init_db(&path).unwrap();

        assert_eq!(
            create_snippet_inner(&conn, "Brand new", "text", "").unwrap_err(),
            db::DATABASE_DAMAGED
        );
        assert_eq!(
            create_snippet_inner(&conn, "Brand new secret", "text", "pass").unwrap_err(),
            db::DATABASE_DAMAGED
        );
        assert_eq!(
            update_snippet_inner(&conn, 1, "Renamed", "x").unwrap_err(),
            db::DATABASE_DAMAGED
        );
    }

    /// A plain snippet whose text is no longer UTF-8: SNIPPET_DAMAGED, never any of its bytes
    /// (up to 0.3.5 "Invalid UTF-8 content", or "invalid utf-8 sequence ..." when opening it).
    #[test]
    fn test_damaged_text_of_one_snippet_reports_snippet_damaged() {
        let dir = tempfile::tempdir().unwrap();
        let path = build_db(dir.path(), COUNT);
        overwrite_after(&path, content_of(40).as_bytes(), None, 10, &[0xFF, 0xFF]);
        let conn = db::open_and_init_db(&path).unwrap();

        assert_eq!(
            get_snippet_by_id_inner(&conn, 40).err().unwrap(),
            db::SNIPPET_DAMAGED
        );
        let bytes = activate_snippet_get_content(&conn, 40, "").unwrap();
        let err = plaintext_to_string(&bytes).unwrap_err();
        assert_eq!(err, db::SNIPPET_DAMAGED);
        assert!(
            get_snippet_by_id_inner(&conn, 41).is_ok(),
            "the other snippets are fine"
        );
    }

    #[test]
    fn test_plaintext_to_string_keeps_text_and_never_shows_bytes() {
        assert_eq!(
            plaintext_to_string("Привіт".as_bytes()).unwrap().as_str(),
            "Привіт"
        );
        let err = plaintext_to_string(&[b's', b'e', 0xFF, b'c']).unwrap_err();
        assert_eq!(err, db::SNIPPET_DAMAGED);
        assert!(!err.contains("se"), "{err}");
    }

    /// A title that is not UTF-8 makes opening the snippet report SNIPPET_DAMAGED, and editing or
    /// deleting it DATABASE_DAMAGED (SQLite finds the index out of step).
    #[test]
    fn test_damaged_title_reports_damage() {
        let dir = tempfile::tempdir().unwrap();
        let path = build_db(dir.path(), COUNT);
        let leaves = pages_of(&path, "snippets", "leaf");
        overwrite_after(
            &path,
            crate::db::test_damage::title_of(41).as_bytes(),
            Some(&leaves),
            2,
            &[0xFF, 0xFE],
        );
        let conn = db::open_and_init_db(&path).unwrap();

        assert_eq!(
            get_snippet_by_id_inner(&conn, 41).err().unwrap(),
            db::SNIPPET_DAMAGED
        );
        let deleted = delete_snippet_inner(&conn, 41).unwrap_err();
        assert!(
            deleted == db::DATABASE_DAMAGED || deleted == db::SNIPPET_DAMAGED,
            "{deleted}"
        );
    }

    // ── Auto-type: the window hides first; a failure after that plays the error sound (TASK-42) ──

    /// Writes down the steps of `autotype_snippet_inner`, in order: "hide", "type:<text>",
    /// "paste:<text>" or "paste secret:<text>" ("paste then Enter:<text>" and "paste secret then
    /// Enter:<text>" for Ctrl+Shift+Enter, TASK-62), "keys" (a wait for released keys),
    /// "keyboard", "pause", "Enter <where>", "alert". The other fields are what the steps answer.
    struct RecordedSteps {
        steps: Vec<String>,
        typing: Result<(), String>,
        pasting: crate::paste::PasteOutcome,
        /// What the waits for released keys answer, in turn; `true` after these.
        keys_released: std::collections::VecDeque<bool>,
        /// What the looks at the keyboard answer, in turn; `WINDOW` after these.
        keyboards: std::collections::VecDeque<crate::autotype::KeyboardTarget>,
        typed_into: crate::autotype::TypedInto,
        enter: Result<(), String>,
    }

    /// The window that has the keyboard in a test of auto-type.
    const WINDOW: crate::autotype::KeyboardTarget = crate::autotype::KeyboardTarget {
        foreground: 10,
        focus: 11,
    };

    impl RecordedSteps {
        fn new(typing: Result<(), String>, pasting: crate::paste::PasteOutcome) -> RecordedSteps {
            RecordedSteps {
                steps: Vec::new(),
                typing,
                pasting,
                keys_released: Default::default(),
                keyboards: Default::default(),
                typed_into: crate::autotype::TypedInto::Window(11),
                enter: Ok(()),
            }
        }
    }

    impl AutotypeSteps for RecordedSteps {
        fn hide(&mut self) {
            self.steps.push("hide".to_string());
        }

        fn type_text(&mut self, text: &str) -> Result<crate::autotype::TypedInto, String> {
            self.steps.push(format!("type:{text}"));
            self.typing.clone().map(|()| self.typed_into)
        }

        fn paste_text(
            &mut self,
            text: &str,
            secret: bool,
            then_enter: bool,
        ) -> crate::paste::PasteOutcome {
            let way = if secret { "paste secret" } else { "paste" };
            let enter = if then_enter { " then Enter" } else { "" };
            self.steps.push(format!("{way}{enter}:{text}"));
            self.pasting.clone()
        }

        fn wait_for_released_keys(&mut self) -> bool {
            self.steps.push("keys".to_string());
            self.keys_released.pop_front().unwrap_or(true)
        }

        fn keyboard(&mut self) -> crate::autotype::KeyboardTarget {
            self.steps.push("keyboard".to_string());
            self.keyboards.pop_front().unwrap_or(WINDOW)
        }

        fn pause_before_enter(&mut self) {
            self.steps.push("pause".to_string());
        }

        fn press_enter(&mut self, into: crate::autotype::TypedInto) -> Result<(), String> {
            self.steps.push(format!("Enter {into:?}"));
            self.enter.clone()
        }

        fn alert(&mut self) {
            self.steps.push("alert".to_string());
        }
    }

    /// Auto-type with the default settings: typed character by character.
    fn run_autotype(
        state: &AppState,
        id: i64,
        password: &str,
        typing: Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        run_autotype_with(
            state,
            id,
            password,
            crate::paste::AutotypeChoice::TYPE,
            typing,
            crate::paste::PasteOutcome::Pasted,
        )
    }

    fn run_autotype_with(
        state: &AppState,
        id: i64,
        password: &str,
        choice: crate::paste::AutotypeChoice,
        typing: Result<(), String>,
        pasting: crate::paste::PasteOutcome,
    ) -> (Result<(), String>, Vec<String>) {
        let mut steps = RecordedSteps::new(typing, pasting);
        let result = autotype_snippet_inner(&state.conn, id, password, choice, false, &mut steps);
        (result, steps.steps)
    }

    /// Ctrl+Shift+Enter (TASK-62), with the answers of `steps`.
    fn run_then_enter(
        state: &AppState,
        id: i64,
        password: &str,
        choice: crate::paste::AutotypeChoice,
        mut steps: RecordedSteps,
    ) -> (Result<(), String>, Vec<String>) {
        let result = autotype_snippet_inner(&state.conn, id, password, choice, true, &mut steps);
        (result, steps.steps)
    }

    /// One of the errors of the typing itself (autotype.rs), after the window has hidden.
    const TYPING_FAILED: &str =
        "PostMessageW(WM_CHAR) failed: Invalid window handle. (os error 1400)";

    #[test]
    fn test_autotype_hides_the_window_then_types_without_a_sound() {
        let state = AppState::new_for_test();
        let id =
            create_snippet_inner(&state.conn.lock().unwrap(), "Привітання", "Привіт", "").unwrap();
        let (result, steps) = run_autotype(&state, id, "", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "type:Привіт"]);
    }

    #[test]
    fn test_autotype_typing_failure_after_hiding_plays_the_error_sound_once() {
        let state = AppState::new_for_test();
        let id =
            create_snippet_inner(&state.conn.lock().unwrap(), "Привітання", "Привіт", "").unwrap();
        let (result, steps) = run_autotype(&state, id, "", Err(TYPING_FAILED.to_string()));
        assert_eq!(
            result.unwrap_err(),
            TYPING_FAILED,
            "the error goes to the frontend as it is"
        );
        assert_eq!(steps, ["hide", "type:Привіт", "alert"]);
    }

    /// An encrypted snippet: the right password types the decrypted text; a typing failure sounds,
    /// and the error never holds the text or the password. Copying encrypted snippets is off here,
    /// as by default (TASK-60): auto-type does not depend on that setting.
    #[test]
    fn test_autotype_of_an_encrypted_snippet() {
        let state = AppState::new_for_test();
        assert!(!encrypted_copy_allowed(&state.settings));
        let id = create_snippet_inner(
            &state.conn.lock().unwrap(),
            "Таємниця",
            "секрет 456",
            "pass-42",
        )
        .unwrap();
        let (result, steps) = run_autotype(&state, id, "pass-42", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "type:секрет 456"]);

        let (result, steps) = run_autotype(&state, id, "pass-42", Err(TYPING_FAILED.to_string()));
        let err = result.unwrap_err();
        assert!(!err.contains("секрет") && !err.contains("pass-42"), "{err}");
        assert_eq!(steps.last().map(String::as_str), Some("alert"));
    }

    /// Failures before the window hides are shown in the window, which is still on screen: no
    /// hiding, no typing, no sound.
    #[test]
    fn test_autotype_failure_before_hiding_keeps_the_window_and_plays_no_sound() {
        let state = AppState::new_for_test();
        let (plain, secret, damaged) = {
            let conn = state.conn.lock().unwrap();
            let plain = create_snippet_inner(&conn, "Привітання", "Привіт", "").unwrap();
            let secret = create_snippet_inner(&conn, "Таємниця", "секрет 456", "pass-42").unwrap();
            // A text the app never writes: not UTF-8.
            let damaged =
                db::create_snippet(&conn, "Пошкоджений", vec![b's', 0xFF, 0xFE], false).unwrap();
            (plain, secret, damaged)
        };

        let missing = plain + 100;
        let (result, steps) = run_autotype(&state, missing, "", Ok(()));
        assert_eq!(result.unwrap_err(), "Query returned no rows");
        assert!(steps.is_empty(), "{steps:?}");

        let (result, steps) = run_autotype(&state, secret, "wrong", Ok(()));
        assert_eq!(result.unwrap_err(), crypto::WRONG_PASSWORD);
        assert!(steps.is_empty(), "{steps:?}");

        let (result, steps) = run_autotype(&state, damaged, "", Ok(()));
        assert_eq!(result.unwrap_err(), db::SNIPPET_DAMAGED);
        assert!(steps.is_empty(), "{steps:?}");
    }

    /// Another program holds the database: the read fails ("database is locked") before the
    /// window hides, so there is no sound; the window shows the message.
    #[test]
    fn test_autotype_with_a_locked_database_fails_before_hiding() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("snippets.db");
        let conn = db::open_and_init_db(&path).unwrap();
        let id = create_snippet_inner(&conn, "Привітання", "Привіт", "").unwrap();
        // Waiting SQLite's busy timeout of 5 s would only slow the test down.
        conn.busy_timeout(std::time::Duration::ZERO).unwrap();
        let state = AppState {
            conn: Mutex::new(conn),
            ..AppState::new_for_test()
        };
        let other = Connection::open(&path).unwrap();
        other.execute_batch("BEGIN EXCLUSIVE;").unwrap();

        let (result, steps) = run_autotype(&state, id, "", Ok(()));
        assert_eq!(result.unwrap_err(), "database is locked");
        assert!(steps.is_empty(), "{steps:?}");

        other.execute_batch("COMMIT;").unwrap();
        let (result, steps) = run_autotype(&state, id, "", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "type:Привіт"]);
    }

    // ── Auto-type by pasting through the clipboard (TASK-59) ──

    fn pasting(encrypted_copy_allowed: bool) -> crate::paste::AutotypeChoice {
        crate::paste::AutotypeChoice {
            method: crate::paste::Method::Paste,
            encrypted_copy_allowed,
        }
    }

    /// A plain snippet and an encrypted one ("секрет 456", password "pass-42").
    fn plain_and_encrypted(state: &AppState) -> (i64, i64) {
        let conn = state.conn.lock().unwrap();
        let plain = create_snippet_inner(&conn, "Привітання", "Привіт\nсвіт", "").unwrap();
        let secret = create_snippet_inner(&conn, "Таємниця", "секрет 456", "pass-42").unwrap();
        (plain, secret)
    }

    #[test]
    fn test_paste_mode_pastes_a_plain_snippet_after_hiding() {
        let state = AppState::new_for_test();
        let (plain, _) = plain_and_encrypted(&state);
        for allowed in [false, true] {
            let (result, steps) = run_autotype_with(
                &state,
                plain,
                "",
                pasting(allowed),
                Ok(()),
                crate::paste::PasteOutcome::Pasted,
            );
            assert_eq!(result, Ok(()));
            assert_eq!(steps, ["hide", "paste:Привіт\nсвіт"]);
        }
    }

    /// The user's decision for TASK-59: the text of an encrypted snippet reaches the clipboard
    /// only while copying encrypted snippets is allowed (TASK-60); otherwise it is typed.
    #[test]
    fn test_paste_mode_types_an_encrypted_snippet_unless_copying_it_is_allowed() {
        let state = AppState::new_for_test();
        let (_, secret) = plain_and_encrypted(&state);
        let run = |allowed| {
            run_autotype_with(
                &state,
                secret,
                "pass-42",
                pasting(allowed),
                Ok(()),
                crate::paste::PasteOutcome::Pasted,
            )
        };
        let (result, steps) = run(false);
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "type:секрет 456"]);

        let (result, steps) = run(true);
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "paste secret:секрет 456"]);
    }

    /// Type mode types everything, whatever copying encrypted snippets is set to.
    #[test]
    fn test_type_mode_never_pastes() {
        let state = AppState::new_for_test();
        let (plain, secret) = plain_and_encrypted(&state);
        let choice = crate::paste::AutotypeChoice {
            method: crate::paste::Method::Type,
            encrypted_copy_allowed: true,
        };
        for (id, password, text) in [
            (plain, "", "Привіт\nсвіт"),
            (secret, "pass-42", "секрет 456"),
        ] {
            let (result, steps) = run_autotype_with(
                &state,
                id,
                password,
                choice,
                Ok(()),
                crate::paste::PasteOutcome::Pasted,
            );
            assert_eq!(result, Ok(()));
            assert_eq!(steps, ["hide".to_string(), format!("type:{text}")]);
        }
    }

    /// A paste that cannot borrow the clipboard as it is leaves it alone, and the snippet is typed
    /// instead; a failure of that typing sounds as any typing failure.
    #[test]
    fn test_paste_that_cannot_borrow_the_clipboard_types_instead() {
        use crate::paste::{PasteOutcome, TypeReason};
        let state = AppState::new_for_test();
        let (plain, _) = plain_and_encrypted(&state);
        let instead = PasteOutcome::TypeInstead(TypeReason::SecretContent);
        let (result, steps) =
            run_autotype_with(&state, plain, "", pasting(false), Ok(()), instead.clone());
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "paste:Привіт\nсвіт", "type:Привіт\nсвіт"]);

        let (result, steps) = run_autotype_with(
            &state,
            plain,
            "",
            pasting(false),
            Err(TYPING_FAILED.to_string()),
            instead,
        );
        assert_eq!(result.unwrap_err(), TYPING_FAILED);
        assert_eq!(
            steps,
            ["hide", "paste:Привіт\nсвіт", "type:Привіт\nсвіт", "alert"]
        );
    }

    /// A paste that fails after the window has hidden plays the error sound, and nothing is typed:
    /// the text may have reached the program already.
    #[test]
    fn test_failed_paste_plays_the_error_sound() {
        let state = AppState::new_for_test();
        let (_, secret) = plain_and_encrypted(&state);
        let failed = crate::paste::PasteOutcome::Failed(crate::paste::NOT_RESTORED.to_string());
        let (result, steps) =
            run_autotype_with(&state, secret, "pass-42", pasting(true), Ok(()), failed);
        let err = result.unwrap_err();
        assert_eq!(err, crate::paste::NOT_RESTORED);
        assert!(!err.contains("секрет") && !err.contains("pass-42"), "{err}");
        assert_eq!(steps, ["hide", "paste secret:секрет 456", "alert"]);
    }

    /// In paste mode too, failures before the window hides are shown in the window: no hiding, no
    /// paste, no sound.
    #[test]
    fn test_paste_mode_failure_before_hiding_keeps_the_window() {
        let state = AppState::new_for_test();
        let (plain, secret) = plain_and_encrypted(&state);
        let (result, steps) = run_autotype_with(
            &state,
            secret,
            "wrong",
            pasting(true),
            Ok(()),
            crate::paste::PasteOutcome::Pasted,
        );
        assert_eq!(result.unwrap_err(), crypto::WRONG_PASSWORD);
        assert!(steps.is_empty(), "{steps:?}");

        let (result, steps) = run_autotype_with(
            &state,
            plain + 100,
            "",
            pasting(true),
            Ok(()),
            crate::paste::PasteOutcome::Pasted,
        );
        assert_eq!(result.unwrap_err(), "Query returned no rows");
        assert!(steps.is_empty(), "{steps:?}");
    }

    // ── Ctrl+Shift+Enter: auto-type, then Enter (TASK-62) ──

    #[test]
    fn test_single_line_length_leaves_out_line_breaks_at_the_end_only() {
        for (text, length) in [
            ("", Some(0)),
            ("Привіт", Some("Привіт".len())),
            ("Привіт\n", Some("Привіт".len())),
            ("Привіт\r\n\r\n", Some("Привіт".len())),
            ("\n", Some(0)),
            ("таб\tі 😀 \n", Some("таб\tі 😀 ".len())),
            ("Привіт\nсвіт", None),
            ("Привіт\rсвіт", None),
            ("Привіт\n\nсвіт\n", None),
            ("\nПривіт", None),
        ] {
            assert_eq!(single_line_length(text.as_bytes()), length, "{text:?}");
        }
    }

    fn plain_snippet(state: &AppState, content: &str) -> i64 {
        create_snippet_inner(&state.conn.lock().unwrap(), "Привітання", content, "").unwrap()
    }

    fn typing() -> RecordedSteps {
        RecordedSteps::new(Ok(()), crate::paste::PasteOutcome::Pasted)
    }

    /// The steps of Ctrl+Shift+Enter typing `text` up to the second wait for released keys.
    fn typed_then(text: &str, rest: &[&str]) -> Vec<String> {
        ["hide", "keys", "keyboard"]
            .iter()
            .map(|step| step.to_string())
            .chain([format!("type:{text}"), "pause".to_string()])
            .chain(rest.iter().map(|step| step.to_string()))
            .collect()
    }

    /// Typed, then Enter into the window that got the characters, or as input after the
    /// fallback; never a sound.
    #[test]
    fn test_then_enter_types_then_presses_enter_where_the_text_went() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        for into in [
            crate::autotype::TypedInto::Window(11),
            crate::autotype::TypedInto::Input,
        ] {
            let steps = RecordedSteps {
                typed_into: into,
                ..typing()
            };
            let (result, steps) =
                run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
            assert_eq!(result, Ok(()));
            assert_eq!(
                steps,
                typed_then("Привіт", &["keys", "keyboard", &format!("Enter {into:?}")])
            );
        }
        let row = db::get_snippet_by_id(&state.conn.lock().unwrap(), id).unwrap();
        assert!(row.last_used_at.is_some());
    }

    #[test]
    fn test_then_enter_leaves_out_line_breaks_at_the_end() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт\r\n\n");
        let (result, steps) =
            run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, typing());
        assert_eq!(result, Ok(()));
        assert_eq!(steps[3], "type:Привіт");
    }

    /// A line break inside: the fixed notice, before the window hides (no sound), the snippet
    /// not marked as used; an encrypted one only after its password, and the error holds
    /// neither. Shift+Enter still types such a snippet.
    #[test]
    fn test_then_enter_refuses_more_than_one_line_before_hiding() {
        let state = AppState::new_for_test();
        let (plain, secret) = {
            let conn = state.conn.lock().unwrap();
            let plain = create_snippet_inner(&conn, "Два рядки", "Привіт\nсвіт", "").unwrap();
            let secret = create_snippet_inner(&conn, "Таємниця", "секрет\n456", "pass-42").unwrap();
            (plain, secret)
        };
        for choice in [crate::paste::AutotypeChoice::TYPE, pasting(true)] {
            for (id, password) in [(plain, ""), (secret, "pass-42")] {
                let (result, steps) = run_then_enter(&state, id, password, choice, typing());
                let err = result.unwrap_err();
                assert_eq!(err, MULTI_LINE);
                assert!(!err.contains("секрет") && !err.contains("pass-42"), "{err}");
                assert!(steps.is_empty(), "{steps:?}");
            }
        }
        let (result, _) = run_then_enter(
            &state,
            secret,
            "wrong",
            crate::paste::AutotypeChoice::TYPE,
            typing(),
        );
        assert_eq!(result.unwrap_err(), crypto::WRONG_PASSWORD);
        for id in [plain, secret] {
            let row = db::get_snippet_by_id(&state.conn.lock().unwrap(), id).unwrap();
            assert!(row.last_used_at.is_none());
        }

        let (result, steps) = run_autotype(&state, plain, "", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "type:Привіт\nсвіт"]);
    }

    /// Ctrl+Shift+Enter has only just been pressed: nothing is typed while a key of it stays down.
    #[test]
    fn test_then_enter_types_nothing_while_keys_stay_down() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        let steps = RecordedSteps {
            keys_released: [false].into(),
            ..typing()
        };
        let (result, steps) =
            run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
        assert_eq!(result.unwrap_err(), crate::autotype::KEYS_HELD);
        assert_eq!(steps, ["hide", "keys", "alert"]);
    }

    #[test]
    fn test_then_enter_no_enter_while_keys_stay_down_after_typing() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        let steps = RecordedSteps {
            keys_released: [true, false].into(),
            ..typing()
        };
        let (result, steps) =
            run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
        assert_eq!(result.unwrap_err(), crate::autotype::KEYS_HELD);
        assert_eq!(steps, typed_then("Привіт", &["keys", "alert"]));
    }

    #[test]
    fn test_then_enter_no_enter_once_the_keyboard_has_moved() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        for moved in [
            // Another window in front.
            crate::autotype::KeyboardTarget {
                foreground: 12,
                focus: 11,
            },
            // Another field of the same window.
            crate::autotype::KeyboardTarget {
                foreground: 10,
                focus: 13,
            },
            // No window in front.
            crate::autotype::KeyboardTarget::default(),
        ] {
            let steps = RecordedSteps {
                keyboards: [WINDOW, moved].into(),
                ..typing()
            };
            let (result, steps) =
                run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
            assert_eq!(result.unwrap_err(), crate::autotype::TARGET_CHANGED);
            assert_eq!(
                steps,
                typed_then("Привіт", &["keys", "keyboard", "alert"]),
                "{moved:?}"
            );
        }
    }

    #[test]
    fn test_then_enter_no_enter_after_a_failed_typing() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        let steps = RecordedSteps {
            typing: Err(TYPING_FAILED.to_string()),
            ..typing()
        };
        let (result, steps) =
            run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
        assert_eq!(result.unwrap_err(), TYPING_FAILED);
        assert_eq!(steps, ["hide", "keys", "keyboard", "type:Привіт", "alert"]);
    }

    #[test]
    fn test_then_enter_failed_enter_plays_the_error_sound() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        let refused = "PostMessageW(WM_KEYDOWN) failed: Access is denied. (os error 5)";
        let steps = RecordedSteps {
            enter: Err(refused.to_string()),
            ..typing()
        };
        let (result, steps) =
            run_then_enter(&state, id, "", crate::paste::AutotypeChoice::TYPE, steps);
        assert_eq!(result.unwrap_err(), refused);
        assert_eq!(
            steps,
            typed_then("Привіт", &["keys", "keyboard", "Enter Window(11)", "alert"])
        );
    }

    /// An encrypted snippet is typed with its Enter as a plain one; its text is in no error.
    #[test]
    fn test_then_enter_types_an_encrypted_snippet() {
        let state = AppState::new_for_test();
        let (_, secret) = plain_and_encrypted(&state);
        let (result, steps) = run_then_enter(
            &state,
            secret,
            "pass-42",
            crate::paste::AutotypeChoice::TYPE,
            typing(),
        );
        assert_eq!(result, Ok(()));
        assert_eq!(
            steps,
            typed_then("секрет 456", &["keys", "keyboard", "Enter Window(11)"])
        );

        let steps = RecordedSteps {
            typing: Err(TYPING_FAILED.to_string()),
            ..typing()
        };
        let (result, _) = run_then_enter(
            &state,
            secret,
            "pass-42",
            crate::paste::AutotypeChoice::TYPE,
            steps,
        );
        let err = result.unwrap_err();
        assert!(!err.contains("секрет") && !err.contains("pass-42"), "{err}");
    }

    /// In paste mode the paste presses the Enter itself (`paste::paste_session`); an encrypted
    /// snippet is pasted only while copying encrypted snippets is allowed, as with Shift+Enter.
    #[test]
    fn test_then_enter_in_paste_mode_leaves_the_enter_to_the_paste() {
        let state = AppState::new_for_test();
        let (_, secret) = plain_and_encrypted(&state);
        let plain =
            create_snippet_inner(&state.conn.lock().unwrap(), "Один рядок", "Привіт", "").unwrap();
        let (result, steps) = run_then_enter(&state, plain, "", pasting(false), typing());
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "paste then Enter:Привіт"]);

        let (result, steps) = run_then_enter(&state, secret, "pass-42", pasting(true), typing());
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["hide", "paste secret then Enter:секрет 456"]);

        let (result, steps) = run_then_enter(&state, secret, "pass-42", pasting(false), typing());
        assert_eq!(result, Ok(()));
        assert_eq!(
            steps,
            typed_then("секрет 456", &["keys", "keyboard", "Enter Window(11)"])
        );
    }

    /// A paste that cannot borrow the clipboard types instead, with the same checks before the
    /// Enter; keys held at the paste fail at once, as typing would wait for them again.
    #[test]
    fn test_then_enter_paste_that_types_instead() {
        use crate::paste::{PasteOutcome, TypeReason};
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        let steps = RecordedSteps {
            pasting: PasteOutcome::TypeInstead(TypeReason::SecretContent),
            ..typing()
        };
        let (result, steps) = run_then_enter(&state, id, "", pasting(false), steps);
        assert_eq!(result, Ok(()));
        let mut expected = vec!["hide".to_string(), "paste then Enter:Привіт".to_string()];
        expected.extend(
            typed_then("Привіт", &["keys", "keyboard", "Enter Window(11)"])[1..]
                .iter()
                .cloned(),
        );
        assert_eq!(steps, expected);

        let steps = RecordedSteps {
            pasting: PasteOutcome::TypeInstead(TypeReason::ModifiersHeld),
            ..typing()
        };
        let (result, steps) = run_then_enter(&state, id, "", pasting(false), steps);
        assert_eq!(result.unwrap_err(), crate::autotype::KEYS_HELD);
        assert_eq!(steps, ["hide", "paste then Enter:Привіт", "alert"]);
    }

    /// A paste that failed, its Enter included, sounds, and nothing is typed after it.
    #[test]
    fn test_then_enter_failed_paste_plays_the_error_sound() {
        let state = AppState::new_for_test();
        let id = plain_snippet(&state, "Привіт");
        for failure in [
            crate::paste::NOT_READ,
            crate::autotype::KEYS_HELD,
            crate::autotype::TARGET_CHANGED,
        ] {
            let steps = RecordedSteps {
                pasting: crate::paste::PasteOutcome::Failed(failure.to_string()),
                ..typing()
            };
            let (result, steps) = run_then_enter(&state, id, "", pasting(false), steps);
            assert_eq!(result.unwrap_err(), failure);
            assert_eq!(steps, ["hide", "paste then Enter:Привіт", "alert"]);
        }
    }

    #[test]
    fn test_autotype_settings_read_the_method_copying_and_delay() {
        use crate::paste::{AutotypeChoice, Method};
        let settings = Mutex::new(crate::settings::Settings::default());
        assert_eq!(autotype_settings(&settings), (AutotypeChoice::TYPE, 1));

        {
            let mut s = settings.lock().unwrap();
            s.autotype_method = "paste".to_string();
            s.allow_encrypted_copy = true;
            s.autotype_delay_ms = 30;
        }
        assert_eq!(
            autotype_settings(&settings),
            (
                AutotypeChoice {
                    method: Method::Paste,
                    encrypted_copy_allowed: true
                },
                30
            )
        );

        // A value the app never writes types.
        settings.lock().unwrap().autotype_method = "clipboard".to_string();
        assert_eq!(autotype_settings(&settings).0.method, Method::Type);
    }

    /// Settings that cannot be read type, without a pause.
    #[test]
    fn test_autotype_settings_type_when_the_settings_cannot_be_read() {
        let settings = std::sync::Arc::new(Mutex::new(crate::settings::Settings {
            autotype_method: "paste".to_string(),
            allow_encrypted_copy: true,
            ..Default::default()
        }));
        let held = std::sync::Arc::clone(&settings);
        let _ = std::thread::spawn(move || {
            let _guard = held.lock().unwrap();
            panic!("a thread that fails while it holds the settings");
        })
        .join();
        assert!(settings.is_poisoned());
        assert_eq!(
            autotype_settings(&settings),
            (crate::paste::AutotypeChoice::TYPE, 0)
        );
    }

    // ── Enter: an encrypted snippet goes to the clipboard marked and is cleared later (TASK-58) ──

    /// Which way `activate_snippet_inner` copied, with the text: "plain:<text>" or
    /// "secret:<text>". `copying` is what the copy answers. Copying encrypted snippets is allowed,
    /// as TASK-58 had it; `run_activate_with` chooses.
    fn run_activate(
        state: &AppState,
        id: i64,
        password: &str,
        copying: Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        run_activate_with(state, id, password, true, copying)
    }

    /// `run_activate` with "Allow copying encrypted snippets" on or off (TASK-60).
    fn run_activate_with(
        state: &AppState,
        id: i64,
        password: &str,
        encrypted_copy_allowed: bool,
        copying: Result<(), String>,
    ) -> (Result<(), String>, Vec<String>) {
        let steps = std::cell::RefCell::new(Vec::new());
        let answer = std::cell::RefCell::new(Some(copying));
        let result = activate_snippet_inner(
            &state.conn,
            id,
            password,
            encrypted_copy_allowed,
            |text: &str| {
                steps.borrow_mut().push(format!("plain:{text}"));
                answer.borrow_mut().take().unwrap()
            },
            |text: &str| {
                steps.borrow_mut().push(format!("secret:{text}"));
                answer.borrow_mut().take().unwrap()
            },
        );
        (result, steps.into_inner())
    }

    /// The clipboard's error when another program holds it (`crate::secret_clipboard`).
    const CLIPBOARD_BUSY: &str = "The clipboard is in use by another program";

    #[test]
    fn test_enter_on_a_plain_snippet_copies_it_as_before() {
        let state = AppState::new_for_test();
        let id =
            create_snippet_inner(&state.conn.lock().unwrap(), "Привітання", "Привіт", "").unwrap();
        let (result, steps) = run_activate(&state, id, "", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["plain:Привіт"]);
    }

    #[test]
    fn test_enter_on_an_encrypted_snippet_copies_it_marked() {
        let state = AppState::new_for_test();
        let id = create_snippet_inner(
            &state.conn.lock().unwrap(),
            "Таємниця",
            "секрет 456",
            "pass-42",
        )
        .unwrap();
        let (result, steps) = run_activate(&state, id, "pass-42", Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, ["secret:секрет 456"]);
    }

    /// A snippet of 0.1.0 to 0.2.1 is encrypted too: it goes the marked way, and is stored in the
    /// current format afterwards, as with every use.
    #[test]
    fn test_enter_on_a_legacy_encrypted_snippet_copies_it_marked() {
        let state = AppState::new_for_test();
        let id = db::create_snippet(
            &state.conn.lock().unwrap(),
            "legacy",
            LEGACY_BLOB.to_vec(),
            true,
        )
        .unwrap();
        let (result, steps) = run_activate(&state, id, LEGACY_PASSWORD, Ok(()));
        assert_eq!(result, Ok(()));
        assert_eq!(steps, [format!("secret:{LEGACY_PLAINTEXT}")]);
        let row = db::get_snippet_by_id(&state.conn.lock().unwrap(), id).unwrap();
        assert!(crypto::is_current_format(&row.content));
    }

    #[test]
    fn test_enter_marks_the_snippet_as_used() {
        let state = AppState::new_for_test();
        let (plain, secret) = {
            let conn = state.conn.lock().unwrap();
            let plain = create_snippet_inner(&conn, "Привітання", "Привіт", "").unwrap();
            let secret = create_snippet_inner(&conn, "Таємниця", "секрет 456", "pass-42").unwrap();
            (plain, secret)
        };
        run_activate(&state, plain, "", Ok(())).0.unwrap();
        run_activate(&state, secret, "pass-42", Ok(())).0.unwrap();
        let conn = state.conn.lock().unwrap();
        for id in [plain, secret] {
            assert!(db::get_snippet_by_id(&conn, id)
                .unwrap()
                .last_used_at
                .is_some());
        }
    }

    /// Failures before the copy copy nothing: no part of an encrypted snippet reaches the
    /// clipboard, and no plain way is taken instead.
    #[test]
    fn test_enter_failure_before_the_copy_copies_nothing() {
        let state = AppState::new_for_test();
        let (secret, damaged) = {
            let conn = state.conn.lock().unwrap();
            let secret = create_snippet_inner(&conn, "Таємниця", "секрет 456", "pass-42").unwrap();
            let damaged =
                db::create_snippet(&conn, "Пошкоджений", vec![b's', 0xFF, 0xFE], false).unwrap();
            (secret, damaged)
        };

        let (result, steps) = run_activate(&state, secret, "wrong", Ok(()));
        assert_eq!(result.unwrap_err(), crypto::WRONG_PASSWORD);
        assert!(steps.is_empty(), "{steps:?}");

        let (result, steps) = run_activate(&state, damaged, "", Ok(()));
        assert_eq!(result.unwrap_err(), db::SNIPPET_DAMAGED);
        assert!(steps.is_empty(), "{steps:?}");

        let (result, steps) = run_activate(&state, secret + 100, "", Ok(()));
        assert_eq!(result.unwrap_err(), "Query returned no rows");
        assert!(steps.is_empty(), "{steps:?}");
    }

    /// A busy clipboard: the window shows the reason, which never holds the text or the
    /// password.
    #[test]
    fn test_enter_copy_failure_is_returned_as_it_is() {
        let state = AppState::new_for_test();
        let id = create_snippet_inner(
            &state.conn.lock().unwrap(),
            "Таємниця",
            "секрет 456",
            "pass-42",
        )
        .unwrap();
        let (result, steps) = run_activate(&state, id, "pass-42", Err(CLIPBOARD_BUSY.to_string()));
        assert_eq!(result.unwrap_err(), CLIPBOARD_BUSY);
        assert_eq!(steps, ["secret:секрет 456"]);
    }

    // ── Enter while copying encrypted snippets is off, the default (TASK-60) ──

    /// The refusal comes before the password is tried: a wrong or empty password gets the same
    /// answer as the right one, so nothing was decrypted. Nothing is copied, and the snippet is
    /// not marked as used.
    #[test]
    fn test_enter_on_an_encrypted_snippet_with_copying_off_is_refused_before_the_password() {
        let state = AppState::new_for_test();
        let id = create_snippet_inner(
            &state.conn.lock().unwrap(),
            "Таємниця",
            "секрет 456",
            "pass-42",
        )
        .unwrap();
        for password in ["pass-42", "wrong", ""] {
            let (result, steps) = run_activate_with(&state, id, password, false, Ok(()));
            assert_eq!(result.unwrap_err(), ENCRYPTED_COPY_OFF, "{password}");
            assert!(steps.is_empty(), "{steps:?}");
        }
        let row = db::get_snippet_by_id(&state.conn.lock().unwrap(), id).unwrap();
        assert!(row.last_used_at.is_none());
    }

    /// A snippet of 0.1.0 to 0.2.1 stays in the legacy format: only a decryption would store it
    /// anew, and none happens.
    #[test]
    fn test_enter_with_copying_off_leaves_a_legacy_snippet_as_it_is() {
        let state = AppState::new_for_test();
        let id = db::create_snippet(
            &state.conn.lock().unwrap(),
            "legacy",
            LEGACY_BLOB.to_vec(),
            true,
        )
        .unwrap();
        let (result, steps) = run_activate_with(&state, id, LEGACY_PASSWORD, false, Ok(()));
        assert_eq!(result.unwrap_err(), ENCRYPTED_COPY_OFF);
        assert!(steps.is_empty(), "{steps:?}");
        let row = db::get_snippet_by_id(&state.conn.lock().unwrap(), id).unwrap();
        assert_eq!(row.content, LEGACY_BLOB.to_vec());
        assert!(row.last_used_at.is_none());
    }

    /// Plain snippets are copied as before, whatever the setting.
    #[test]
    fn test_enter_on_a_plain_snippet_copies_it_whatever_the_setting() {
        let state = AppState::new_for_test();
        let id =
            create_snippet_inner(&state.conn.lock().unwrap(), "Привітання", "Привіт", "").unwrap();
        for allowed in [false, true] {
            let (result, steps) = run_activate_with(&state, id, "", allowed, Ok(()));
            assert_eq!(result, Ok(()), "allowed: {allowed}");
            assert_eq!(steps, ["plain:Привіт"], "allowed: {allowed}");
        }
    }

    /// A snippet that is no longer there gets the database's answer, as before.
    #[test]
    fn test_enter_with_copying_off_on_a_missing_snippet() {
        let state = AppState::new_for_test();
        let (result, steps) = run_activate_with(&state, 99999, "", false, Ok(()));
        assert_eq!(result.unwrap_err(), "Query returned no rows");
        assert!(steps.is_empty(), "{steps:?}");
    }

    #[test]
    fn test_encrypted_copy_allowed_reads_the_setting() {
        let settings = Mutex::new(crate::settings::Settings::default());
        assert!(!encrypted_copy_allowed(&settings), "off by default");
        settings.lock().unwrap().allow_encrypted_copy = true;
        assert!(encrypted_copy_allowed(&settings));
    }

    /// Settings that cannot be read count as off.
    #[test]
    fn test_encrypted_copy_allowed_is_off_when_the_settings_cannot_be_read() {
        let settings = std::sync::Arc::new(Mutex::new(crate::settings::Settings {
            allow_encrypted_copy: true,
            ..Default::default()
        }));
        let held = std::sync::Arc::clone(&settings);
        let _ = std::thread::spawn(move || {
            let _guard = held.lock().unwrap();
            panic!("a thread that fails while it holds the settings");
        })
        .join();
        assert!(settings.is_poisoned());
        assert!(!encrypted_copy_allowed(&settings));
    }
}
