//! Auto-type by pasting through the clipboard (TASK-59).
//!
//! With the setting "Auto-type method" on "Paste through the clipboard", Shift+Enter puts a
//! snippet into the program with Ctrl+V instead of typing it character by character
//! (autotype.rs). A paste is instant and keeps the text as it is, but it borrows the user's
//! clipboard, so a paste (`paste_session`):
//!
//! 1. looks at the target: in a terminal that pastes with other keys (PuTTY, KiTTY, mintty) the
//!    snippet is typed instead; a program run as administrator takes no simulated keys from the
//!    app, so the paste fails at once, before the clipboard is touched;
//! 2. waits until Shift, Ctrl, Alt and Windows are up: Shift+Enter starts it, and Ctrl+Shift+V is
//!    another command in many programs;
//! 3. saves every format in the clipboard and writes the snippet in the same opening of the
//!    clipboard: the four marks of `crate::secret_clipboard::SECRET_MARKS` first, then the text
//!    with delayed rendering, so that the app learns when the target reads it. When the save
//!    cannot be complete (a format that cannot be copied and put back, too much data, content
//!    marked as secret by a password manager, a clipboard that stays busy), the clipboard is left
//!    as it is and the snippet is typed instead;
//! 4. presses Ctrl+V (never Shift+Insert: Insert is NVDA's key);
//! 5. waits until the target has read the text and a short margin more, or until the limit;
//! 6. for Ctrl+Shift+Enter (TASK-62), presses Enter, only if the target read the text, Shift,
//!    Ctrl, Alt and Windows are up (it waits for them again) and the foreground window and its
//!    focus window are still those of Ctrl+V; the target still finds the text in the clipboard
//!    while it handles the Enter;
//! 7. puts the saved content back, with the four marks, unless something else was copied in the
//!    meantime, which then stays; the saved copy and the text are erased.
//!
//! The marks keep both the snippet and the restored content out of clipboard history (Win+V),
//! cloud sync and clipboard managers, which look as if no paste had happened. A failure after
//! the window has hidden plays the Windows error sound, as typing failures do (TASK-42): nobody
//! read the text within the limit (the clipboard is put back first), Ctrl+V refused, a target run
//! as administrator, a restore that failed. When the restore fails after an encrypted snippet
//! was pasted, its text is cleared as soon as the clipboard lets it, like a copy made with Enter
//! (`SecretCopies::clear_soon`).
//!
//! An encrypted snippet is pasted only while copying encrypted snippets is allowed (TASK-60);
//! otherwise it is typed, so its text never reaches the clipboard (`AutotypeChoice::pastes`).
//!
//! The steps are kept apart so that the tests can stand in for Windows. The Windows part
//! (`Paster`) runs them on a thread of its own with a hidden
//! message-only window, which owns the clipboard while it holds the snippet and answers
//! WM_RENDERFORMAT. That thread answers messages all the time: another program that reads or
//! empties the clipboard waits for the owner's answer.
//!
//! Measured in TASK-59 (prototype): the first read comes 2-18 ms after Ctrl+V (a classic edit
//! box, the console, Edge, VS Code, Windows Terminal); a restore 4-5 ms after it still pasted the
//! exact text. Hence 200 ms of margin and at most 2 s of waiting.

use crate::autotype::{KeyboardTarget, KEYS_HELD, KEYS_RELEASE_LIMIT, TARGET_CHANGED};
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

// ── The setting ────────────────────────────────────────────────────────────────────────────────

/// The values of the setting `autotype_method`. The settings dialog offers the same ones
/// (src/components/SettingsModal.tsx): change them together.
pub const METHOD_TYPE: &str = "type";
pub const METHOD_PASTE: &str = "paste";

/// How auto-type puts a snippet into the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Character by character (autotype.rs): the default.
    Type,
    /// Through the clipboard, with Ctrl+V.
    Paste,
}

impl Method {
    /// The method of a value of the setting. Anything but "paste" types: the default, and a
    /// settings file changed by hand.
    pub fn from_setting(value: &str) -> Method {
        if value == METHOD_PASTE {
            Method::Paste
        } else {
            Method::Type
        }
    }
}

/// The settings that decide how auto-type puts a snippet in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutotypeChoice {
    pub method: Method,
    /// "Allow copying encrypted snippets" (TASK-60).
    pub encrypted_copy_allowed: bool,
}

impl AutotypeChoice {
    /// When the settings cannot be read: everything is typed.
    pub const TYPE: AutotypeChoice = AutotypeChoice {
        method: Method::Type,
        encrypted_copy_allowed: false,
    };

    /// Whether a snippet is pasted: in paste mode, and an encrypted one only while copying
    /// encrypted snippets is allowed (the user's decision of 2026-12-04). Otherwise it is typed,
    /// and its text never reaches the clipboard.
    pub fn pastes(&self, encrypted: bool) -> bool {
        self.method == Method::Paste && (!encrypted || self.encrypted_copy_allowed)
    }
}

// ── The outcome ────────────────────────────────────────────────────────────────────────────────

/// Why a paste types the snippet instead. The clipboard is as it was in every case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeReason {
    /// The target is a terminal in which Ctrl+V does not paste.
    Terminal,
    /// Shift, Ctrl, Alt or Windows stayed down.
    ModifiersHeld,
    /// Another program kept the clipboard open, or the owner of its content took too long to
    /// hand it over.
    ClipboardBusy,
    /// The content carries one of the four marks: a password manager's copy, which must not be
    /// put back after its own clearing would have removed it.
    SecretContent,
    /// A format in the clipboard cannot be copied and put back.
    CannotSave,
    /// The content is larger than a paste saves (`Limits::max_saved_bytes`).
    TooLarge,
    /// The snippet could not be written; the saved content was put back.
    CannotWrite,
    /// The paste's thread or its window could not be created.
    Unavailable,
}

/// The result of a paste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PasteOutcome {
    /// The target read the text.
    Pasted,
    /// The snippet is to be typed instead; the clipboard was not changed.
    TypeInstead(TypeReason),
    /// The paste failed after the app window had hidden; the error sound tells the user. The
    /// clipboard is put back wherever it could be.
    Failed(String),
}

/// The failures of a paste. The window is hidden when they happen, so the error sound tells the
/// user; the text goes back to the frontend like the errors of typing. The Enter of
/// Ctrl+Shift+Enter adds `KEYS_HELD` and `TARGET_CHANGED` of autotype.rs (TASK-62).
pub const TARGET_ELEVATED: &str =
    "The program runs as administrator and takes no keys from QuickSnippets";
pub const NOT_READ: &str = "The program did not take the pasted text";
pub const NOT_RESTORED: &str = "The clipboard could not be put back after the paste";
pub const NO_ANSWER: &str = "The paste did not finish";

/// The waits and limits of a paste; the tests use short ones.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// How long a paste waits for Shift, Ctrl, Alt and Windows to go up before it types instead,
    /// and before the Enter of Ctrl+Shift+Enter, which it leaves out otherwise.
    pub modifiers: Duration,
    /// How long after Ctrl+V the target may take to read the text.
    pub read: Duration,
    /// How long after the first read the text stays: a program may read again, or read other
    /// formats.
    pub margin: Duration,
    /// Opening the clipboard for the save: tries, and the pause between them.
    pub save_tries: u32,
    pub save_pause: Duration,
    /// Opening it for the restore: more tries, the target may still hold it.
    pub restore_tries: u32,
    pub restore_pause: Duration,
    /// After this long from the start of a paste the save no longer writes the snippet: the
    /// owner of the previous content took that long to hand it over.
    pub write_by: Duration,
    /// How long the app waits for the paste's thread to answer.
    pub answer: Duration,
    /// The most a save copies, in bytes.
    pub max_saved_bytes: usize,
}

impl Limits {
    pub const APP: Limits = Limits {
        modifiers: KEYS_RELEASE_LIMIT,
        read: Duration::from_secs(2),
        margin: Duration::from_millis(200),
        save_tries: 10,
        save_pause: Duration::from_millis(10),
        restore_tries: 50,
        restore_pause: Duration::from_millis(20),
        write_by: Duration::from_secs(5),
        answer: Duration::from_secs(20),
        max_saved_bytes: 64 << 20,
    };
}

// ── Decisions ──────────────────────────────────────────────────────────────────────────────────

/// The window classes of terminals in which Ctrl+V does not paste (they paste with Shift+Insert
/// or the right mouse button): PuTTY and its siblings PuTTYtel and pterm, KiTTY, and mintty of Git
/// Bash, Cygwin and MSYS2. The snippet is typed there (TASK-52, section 4).
const TERMINAL_CLASSES: [&str; 5] = ["PuTTY", "PuTTYtel", "pterm", "KiTTY", "mintty"];

/// Whether a window of class `class` is one of those terminals.
pub(crate) fn is_terminal_class(class: &str) -> bool {
    TERMINAL_CLASSES
        .iter()
        .any(|terminal| terminal.eq_ignore_ascii_case(class))
}

/// `text` as the clipboard takes it (CF_UNICODETEXT): UTF-16 with CR LF line breaks, ended by a
/// 0. The app stores LF; a CR LF stays as it is, and a CR alone becomes CR LF too.
pub(crate) fn clipboard_text(text: &str) -> Zeroizing<Vec<u16>> {
    // Every character gives at most two units: the vector never grows, so no copy of the text
    // is left behind in memory it gave up.
    let mut units = Zeroizing::new(Vec::with_capacity(text.chars().count() * 2 + 1));
    let mut chars = text.chars().peekable();
    let mut pair = [0u16; 2];
    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                units.extend_from_slice(&[0x0D, 0x0A]);
            }
            c => units.extend_from_slice(c.encode_utf16(&mut pair)),
        }
    }
    pair.zeroize();
    units.push(0);
    units
}

// The standard clipboard formats that a save treats apart (WinUser.h).
const CF_BITMAP: u32 = 2;
const CF_METAFILEPICT: u32 = 3;
const CF_DIB: u32 = 8;
const CF_PALETTE: u32 = 9;
const CF_UNICODETEXT: u32 = 13;
const CF_ENHMETAFILE: u32 = 14;
const CF_DIBV5: u32 = 17;
const CF_OWNERDISPLAY: u32 = 0x80;
const CF_DSPBITMAP: u32 = 0x82;
const CF_DSPMETAFILEPICT: u32 = 0x83;
const CF_DSPENHMETAFILE: u32 = 0x8E;
/// CF_PRIVATEFIRST to CF_GDIOBJLAST: formats whose data is a handle of the owner's own kind, or
/// a GDI object, that the clipboard does not copy.
const HANDLE_FORMATS: std::ops::RangeInclusive<u32> = 0x200..=0x3FF;

/// How a format of the clipboard is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keep {
    /// A block of memory, copied as its bytes: most formats.
    Bytes,
    /// An enhanced metafile, copied as its bits.
    EnhMetafile,
}

/// What a save does with the content of the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SavePlan {
    /// Copy these formats, in this order; Windows makes the others again by itself.
    Save(Vec<(u32, Keep)>),
    /// The content carries a secret mark: leave it alone.
    Secret,
    /// This format cannot be copied and put back.
    CannotSave(u32),
}

/// Which formats a save copies, for the formats in the clipboard in the order Windows lists them.
///
/// - Every block of memory is copied, also the text and bitmap formats that Windows may have
///   made of another one: they cost little, and a program may have written them itself.
/// - A bitmap or a palette (GDI handles) comes back by itself from a DIB, and a metafile picture
///   from an enhanced metafile; without those they cannot be saved. Neither can owner-display
///   formats, nor private and GDI-object formats.
/// - Content with one of the four `marks` is secret, unless it is the app's own restored
///   content (`restored_by_app`), whose marks are written anew.
/// - The formats in `left_out` are not copied: "DataObject", the window of the program that
///   copied through OLE, which means nothing once the clipboard has another owner. Programs then
///   read the content as plain clipboard data, as after that program has quit.
pub(crate) fn plan_saving(
    formats: &[u32],
    marks: &[u32],
    left_out: &[u32],
    restored_by_app: bool,
) -> SavePlan {
    if !restored_by_app && formats.iter().any(|format| marks.contains(format)) {
        return SavePlan::Secret;
    }
    let has_dib = formats.contains(&CF_DIB) || formats.contains(&CF_DIBV5);
    let has_enh_metafile = formats.contains(&CF_ENHMETAFILE);
    let mut keep = Vec::with_capacity(formats.len());
    for &format in formats {
        if marks.contains(&format) || left_out.contains(&format) {
            continue;
        }
        match format {
            CF_ENHMETAFILE => keep.push((format, Keep::EnhMetafile)),
            CF_BITMAP | CF_PALETTE if has_dib => {}
            CF_METAFILEPICT if has_enh_metafile => {}
            CF_BITMAP | CF_PALETTE | CF_METAFILEPICT | CF_OWNERDISPLAY | CF_DSPBITMAP
            | CF_DSPMETAFILEPICT | CF_DSPENHMETAFILE => return SavePlan::CannotSave(format),
            _ if HANDLE_FORMATS.contains(&format) => return SavePlan::CannotSave(format),
            _ => keep.push((format, Keep::Bytes)),
        }
    }
    SavePlan::Save(keep)
}

// ── The steps of a paste ───────────────────────────────────────────────────────────────────────

/// The program that gets the paste: the foreground window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Target {
    /// A terminal in which Ctrl+V does not paste (`is_terminal_class`).
    pub terminal: bool,
    /// It runs with a higher integrity level than the app (as administrator): Windows drops the
    /// app's simulated keys without a word.
    pub elevated: bool,
}

/// The keyboard side of a paste. `SystemKeys` is the one of Windows; the tests stand in for it.
pub(crate) trait Keys {
    fn target(&self) -> Target;
    /// Waits until Shift, Ctrl, Alt and Windows are up, at most `limit`; `false` if one is still
    /// down.
    fn wait_for_released_modifiers(&self, limit: Duration) -> bool;
    /// Presses Ctrl+V.
    fn press_paste_key(&self) -> Result<(), String>;
    /// The foreground window and its focus window now: where Ctrl+V goes (TASK-62).
    fn keyboard(&self) -> KeyboardTarget;
    /// Presses Enter, sent the way Ctrl+V is, so that it follows the paste (TASK-62).
    fn press_enter(&self) -> Result<(), String>;
}

/// What a restore found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Restore {
    /// The saved content is back.
    Done,
    /// Something else has been copied since the write: it stays, and the saved copy is dropped.
    ChangedSince,
    /// The clipboard stayed busy: the snippet's text is still there.
    TextLeft,
    /// Putting back failed half way: the clipboard is empty.
    Lost,
}

/// The clipboard side of a paste, in the order the steps run. The Windows one is in `system`;
/// the tests stand in for it.
pub(crate) trait PasteClipboard {
    /// Saves the content of the clipboard and writes `text` (CF_UNICODETEXT units ending with 0)
    /// in its place, with the four marks, in one opening of the clipboard. Returns the clipboard's
    /// sequence number after the write, or why the snippet is to be typed instead, with the
    /// clipboard as it was. After `write_by` it no longer writes.
    fn save_and_write(&mut self, text: &[u16], write_by: Instant) -> Result<u32, TypeReason>;
    /// Waits until the target has read the text, at most `limit` from now; a read since the
    /// write counts too (the target may read while Ctrl+V is still being sent).
    fn wait_for_read(&mut self, limit: Duration) -> bool;
    /// Lets `pause` pass, still answering the clipboard.
    fn pause(&mut self, pause: Duration);
    /// Puts the saved content back in place of the text written under sequence number `seq`,
    /// unless something else was copied since; erases the saved copy and the text.
    fn restore(&mut self, seq: u32) -> Restore;
    /// Empties the clipboard as soon as it can while it still holds the text written under
    /// `seq`.
    fn clear_later(&mut self, seq: u32);
}

/// One paste of `text` (`clipboard_text`), the steps of the module comment. `secret`: the text of
/// an encrypted snippet. `then_enter`: Ctrl+Shift+Enter, Enter after the paste (TASK-62).
pub(crate) fn paste_session(
    keys: &dyn Keys,
    clipboard: &mut impl PasteClipboard,
    text: &[u16],
    secret: bool,
    then_enter: bool,
    limits: &Limits,
    write_by: Instant,
) -> PasteOutcome {
    let target = keys.target();
    if target.terminal {
        return PasteOutcome::TypeInstead(TypeReason::Terminal);
    }
    if target.elevated {
        return PasteOutcome::Failed(TARGET_ELEVATED.to_string());
    }
    if !keys.wait_for_released_modifiers(limits.modifiers) {
        return PasteOutcome::TypeInstead(TypeReason::ModifiersHeld);
    }
    let seq = match clipboard.save_and_write(text, write_by) {
        Ok(seq) => seq,
        Err(reason) => return PasteOutcome::TypeInstead(reason),
    };
    // Where Ctrl+V goes: the only place the Enter of Ctrl+Shift+Enter may go to.
    let start = then_enter.then(|| keys.keyboard());
    let pressed = keys.press_paste_key();
    let read = pressed.is_ok() && clipboard.wait_for_read(limits.read);
    if read {
        clipboard.pause(limits.margin);
    }
    // Before the restore: the target may read the text again while it handles the Enter. No
    // Enter when nothing was read, so that nothing is sent without the snippet.
    let entered = match start {
        Some(start) if read => enter_after_paste(keys, &start, limits),
        _ => Ok(()),
    };
    let restored = clipboard.restore(seq);
    if restored == Restore::TextLeft && secret {
        clipboard.clear_later(seq);
    }
    let restore_failed = matches!(restored, Restore::TextLeft | Restore::Lost);
    match (pressed, read, entered) {
        (Err(e), _, _) => PasteOutcome::Failed(e),
        (Ok(()), false, _) => PasteOutcome::Failed(NOT_READ.to_string()),
        // The user's clipboard comes first: its loss is the failure to hear of.
        (Ok(()), true, _) if restore_failed => PasteOutcome::Failed(NOT_RESTORED.to_string()),
        (Ok(()), true, Err(e)) => PasteOutcome::Failed(e),
        (Ok(()), true, Ok(())) => PasteOutcome::Pasted,
    }
}

/// The Enter of Ctrl+Shift+Enter after a paste the target has read (TASK-62): pressed only once
/// Shift, Ctrl, Alt and Windows are up, and only while the keyboard is still where Ctrl+V went.
fn enter_after_paste(
    keys: &dyn Keys,
    start: &KeyboardTarget,
    limits: &Limits,
) -> Result<(), String> {
    if !keys.wait_for_released_modifiers(limits.modifiers) {
        return Err(KEYS_HELD.to_string());
    }
    if !keys.keyboard().is_still(start) {
        return Err(TARGET_CHANGED.to_string());
    }
    keys.press_enter()
}

pub use system::Paster;

// ── Windows ────────────────────────────────────────────────────────────────────────────────────

#[cfg(target_os = "windows")]
mod system {
    use super::*;
    use crate::autotype::win::{focus_of, keyboard_target, modifier_down};
    use crate::secret_clipboard::system::{
        format_id, global_block, mark_ids, put_marks, set, Opened,
    };
    use crate::secret_clipboard::{SecretCopies, SystemClipboard, SECRET_MARKS};
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, Mutex, MutexGuard};
    use std::thread::JoinHandle;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, SetLastError, ERROR_CLASS_ALREADY_EXISTS, ERROR_SUCCESS, HANDLE,
        HGLOBAL, HWND, LPARAM, LRESULT, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        DeleteEnhMetaFile, GetEnhMetaFileBits, SetEnhMetaFileBits,
    };
    use windows_sys::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel,
        TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::DataExchange::{
        EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner,
        GetClipboardSequenceNumber, IsClipboardFormatAvailable, SetClipboardData,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, GetCurrentProcess, OpenProcess, OpenProcessToken, SetEvent, INFINITE,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, MapVirtualKeyExW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
        KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, VIRTUAL_KEY, VK_CONTROL, VK_RETURN, VK_V,
    };
    use windows_sys::Win32::UI::TextServices::HKL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassNameW,
        GetForegroundWindow, GetWindowThreadProcessId, MsgWaitForMultipleObjects, PeekMessageW,
        RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG, PM_REMOVE, QS_ALLINPUT,
        WM_RENDERALLFORMATS, WM_RENDERFORMAT, WNDCLASSW,
    };

    /// The class of the owner window.
    const WINDOW_CLASS: &str = "QuickSnippetsClipboardPaste";

    /// The integrity level of a normal program (SECURITY_MANDATORY_MEDIUM_RID), taken as the
    /// app's own when Windows does not say.
    const MEDIUM_INTEGRITY: u32 = 0x2000;

    /// How often the wait for released modifier keys looks at them.
    const MODIFIER_POLL: Duration = Duration::from_millis(10);

    /// The format of the window of a program that copied through OLE (see `plan_saving`).
    const OLE_SOURCE_WINDOW: &str = "DataObject";

    fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
        // What the mutexes guard is complete whenever it is stored.
        mutex.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ── The owner window ──

    /// The text the owner window has promised to the clipboard, on the paste's thread.
    #[derive(Default)]
    struct Promise {
        /// CF_UNICODETEXT units ending with 0; erased when the paste ends.
        text: Option<Zeroizing<Vec<u16>>>,
        /// How many times the clipboard asked for the text since it was written.
        reads: u32,
    }

    thread_local! {
        static PROMISE: RefCell<Promise> = RefCell::new(Promise::default());
    }

    /// Promises `text`, and counts the reads from now on.
    fn promise(text: &[u16]) {
        PROMISE.with(|promise| {
            let mut promise = promise.borrow_mut();
            promise.text = Some(Zeroizing::new(text.to_vec()));
            promise.reads = 0;
        });
    }

    /// Erases the promised text: a read after this gets nothing.
    fn forget_text() {
        PROMISE.with(|promise| promise.borrow_mut().text = None);
    }

    fn reads() -> u32 {
        PROMISE.with(|promise| promise.borrow().reads)
    }

    /// WM_RENDERFORMAT for the text: a program reads it, and the clipboard gets it now.
    fn render_text() {
        let block = PROMISE.with(|promise| {
            let mut promise = promise.borrow_mut();
            promise.reads += 1;
            let text = promise.text.as_ref()?;
            // Encoded straight into the clipboard's block.
            global_block(text.len() * 2, |data| {
                let (pairs, _) = data.as_chunks_mut::<2>();
                for (pair, unit) in pairs.iter_mut().zip(text.iter()) {
                    *pair = unit.to_le_bytes();
                }
            })
            .ok()
        });
        if let Some(block) = block {
            // A block the clipboard refuses is erased by `set`, and the reader gets nothing.
            let _ = set(CF_UNICODETEXT, block);
        }
    }

    unsafe extern "system" fn window_proc(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match message {
            WM_RENDERFORMAT => {
                if wparam as u32 == CF_UNICODETEXT {
                    render_text();
                }
                0
            }
            // The window goes away (the app quits) while the text is only promised: the promise
            // is dropped, and the text never reaches the clipboard.
            WM_RENDERALLFORMATS => 0,
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }

    /// A message-only window of this thread, to own the clipboard.
    fn create_window() -> Option<HWND> {
        let class: Vec<u16> = WINDOW_CLASS.encode_utf16().chain(Some(0)).collect();
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null());
            let window_class = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(window_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: 0,
                hCursor: 0,
                hbrBackground: 0,
                lpszMenuName: std::ptr::null(),
                lpszClassName: class.as_ptr(),
            };
            // Registered once per process; the tests start a window for every test.
            if RegisterClassW(&window_class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return None;
            }
            let window = CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                0,
                instance,
                std::ptr::null(),
            );
            (window != 0).then_some(window)
        }
    }

    /// Answers the messages waiting for this thread's windows.
    fn answer_messages() {
        unsafe {
            let mut message: MSG = std::mem::zeroed();
            while PeekMessageW(&mut message, 0, 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    /// Answers messages until `done`, at most `limit`; returns `done()`.
    fn answer_until(limit: Duration, done: impl Fn() -> bool) -> bool {
        let end = Instant::now() + limit;
        loop {
            answer_messages();
            if done() {
                return true;
            }
            let now = Instant::now();
            if now >= end {
                return false;
            }
            let wait = (end - now).as_millis().clamp(1, u128::from(INFINITE - 1)) as u32;
            unsafe { MsgWaitForMultipleObjects(0, std::ptr::null(), 0, wait, QS_ALLINPUT) };
        }
    }

    // ── The target and the keys ──

    /// The keyboard and the foreground window of Windows.
    pub(crate) struct SystemKeys;

    fn class_name(window: HWND) -> String {
        let mut name = [0u16; 256];
        let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16_lossy(&name[..length.max(0) as usize])
    }

    /// The integrity level of a process: the last part of its mandatory label, 0x2000 for a
    /// normal program, 0x3000 for one run as administrator. `None` when Windows does not say.
    fn integrity_level(process: HANDLE) -> Option<u32> {
        unsafe {
            let mut token = 0;
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut needed = 0u32;
            GetTokenInformation(
                token,
                TokenIntegrityLevel,
                std::ptr::null_mut(),
                0,
                &mut needed,
            );
            // u64 units: aligned for the label's pointer.
            let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
            let read = needed as usize >= std::mem::size_of::<TOKEN_MANDATORY_LABEL>()
                && GetTokenInformation(
                    token,
                    TokenIntegrityLevel,
                    buffer.as_mut_ptr().cast(),
                    needed,
                    &mut needed,
                ) != 0;
            CloseHandle(token);
            if !read {
                return None;
            }
            let sid = (*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid;
            let count = *GetSidSubAuthorityCount(sid);
            (count > 0).then(|| *GetSidSubAuthority(sid, u32::from(count) - 1))
        }
    }

    fn integrity_level_of(process_id: u32) -> Option<u32> {
        if process_id == 0 {
            return None;
        }
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
            if process == 0 {
                return None;
            }
            let level = integrity_level(process);
            CloseHandle(process);
            level
        }
    }

    fn send(inputs: &[INPUT]) -> usize {
        let size = std::mem::size_of::<INPUT>() as i32;
        unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size) as usize }
    }

    /// The keyboard layout of the foreground window's thread: simulated keys get its scan codes,
    /// as the target's own key presses have them.
    fn foreground_layout() -> HKL {
        unsafe {
            let foreground = GetForegroundWindow();
            let thread = if foreground == 0 {
                0
            } else {
                GetWindowThreadProcessId(foreground, std::ptr::null_mut())
            };
            GetKeyboardLayout(thread)
        }
    }

    /// A press (`up`: a release) of `key`, with its scan code in `layout`.
    fn key_event(key: VIRTUAL_KEY, up: bool, layout: HKL) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: key,
                    wScan: unsafe { MapVirtualKeyExW(u32::from(key), MAPVK_VK_TO_VSC, layout) }
                        as u16,
                    dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }

    impl Keys for SystemKeys {
        fn target(&self) -> Target {
            let foreground = unsafe { GetForegroundWindow() };
            if foreground == 0 {
                // Nobody to paste into: nothing reads, and the wait ends with the error sound.
                return Target::default();
            }
            let mut process_id = 0;
            let thread = unsafe { GetWindowThreadProcessId(foreground, &mut process_id) };
            // The focus too: a terminal may sit inside another window (PuTTY in a tabbed
            // manager).
            let terminal = is_terminal_class(&class_name(foreground))
                || focus_of(thread).is_some_and(|focus| is_terminal_class(&class_name(focus)));
            // Not known: pasted. A target that takes no keys reads nothing, and the wait ends
            // with the error sound.
            let elevated = integrity_level_of(process_id).is_some_and(|level| {
                level > integrity_level(unsafe { GetCurrentProcess() }).unwrap_or(MEDIUM_INTEGRITY)
            });
            Target { terminal, elevated }
        }

        fn wait_for_released_modifiers(&self, limit: Duration) -> bool {
            let end = Instant::now() + limit;
            loop {
                if !modifier_down() {
                    return true;
                }
                if Instant::now() >= end {
                    return false;
                }
                // The window may own the clipboard (the content put back by the last paste).
                answer_until(MODIFIER_POLL, || false);
            }
        }

        fn press_paste_key(&self) -> Result<(), String> {
            let layout = foreground_layout();
            let key = |key: VIRTUAL_KEY, up: bool| key_event(key, up, layout);
            let keys = [
                key(VK_CONTROL, false),
                key(VK_V, false),
                key(VK_V, true),
                key(VK_CONTROL, true),
            ];
            let sent = send(&keys);
            if sent == keys.len() {
                return Ok(());
            }
            let error = std::io::Error::last_os_error();
            // What went down goes up again: a Ctrl left down would change the user's next keys.
            match sent {
                1 | 3 => {
                    send(&[key(VK_CONTROL, true)]);
                }
                2 => {
                    send(&[key(VK_V, true), key(VK_CONTROL, true)]);
                }
                _ => {}
            }
            Err(format!(
                "Ctrl+V could not be pressed ({sent} of 4 key events sent): {error}"
            ))
        }

        fn keyboard(&self) -> KeyboardTarget {
            keyboard_target()
        }

        fn press_enter(&self) -> Result<(), String> {
            let layout = foreground_layout();
            let keys = [
                key_event(VK_RETURN, false, layout),
                key_event(VK_RETURN, true, layout),
            ];
            let sent = send(&keys);
            if sent == keys.len() {
                return Ok(());
            }
            let error = std::io::Error::last_os_error();
            // An Enter left down would repeat in the target.
            if sent == 1 {
                send(&keys[1..]);
            }
            Err(format!(
                "Enter could not be pressed ({sent} of 2 key events sent): {error}"
            ))
        }
    }

    // ── The clipboard ──

    /// The saved content of the clipboard, in the order of its formats; erased when dropped.
    struct Saved(Vec<(u32, SavedData)>);

    enum SavedData {
        Bytes(Zeroizing<Vec<u8>>),
        EnhMetafile(Zeroizing<Vec<u8>>),
    }

    /// The formats of the opened clipboard, in the order Windows lists them; `None` when the
    /// list cannot be read.
    fn formats_in_open_clipboard() -> Option<Vec<u32>> {
        let mut formats = Vec::new();
        let mut format = 0;
        unsafe {
            SetLastError(ERROR_SUCCESS);
            loop {
                format = EnumClipboardFormats(format);
                if format == 0 {
                    break;
                }
                formats.push(format);
            }
            (GetLastError() == ERROR_SUCCESS).then_some(formats)
        }
    }

    /// A copy of the block of memory of `format` in the opened clipboard. `budget`: the bytes a
    /// save may still copy.
    fn read_bytes(format: u32, budget: &mut usize) -> Result<SavedData, TypeReason> {
        unsafe {
            let handle = GetClipboardData(format);
            if handle == 0 {
                return Err(TypeReason::CannotSave);
            }
            let block = handle as HGLOBAL;
            let size = GlobalSize(block);
            // The clipboard refuses a block of 0 bytes (measured in TASK-59): it cannot be put
            // back.
            if size == 0 {
                return Err(TypeReason::CannotSave);
            }
            *budget = budget.checked_sub(size).ok_or(TypeReason::TooLarge)?;
            let data = GlobalLock(block).cast::<u8>();
            if data.is_null() {
                return Err(TypeReason::CannotSave);
            }
            let bytes = Zeroizing::new(std::slice::from_raw_parts(data, size).to_vec());
            GlobalUnlock(block);
            Ok(SavedData::Bytes(bytes))
        }
    }

    /// A copy of the enhanced metafile in the opened clipboard, as its bits.
    fn read_enh_metafile(budget: &mut usize) -> Result<SavedData, TypeReason> {
        unsafe {
            let metafile = GetClipboardData(CF_ENHMETAFILE);
            if metafile == 0 {
                return Err(TypeReason::CannotSave);
            }
            let size = GetEnhMetaFileBits(metafile, 0, std::ptr::null_mut());
            if size == 0 {
                return Err(TypeReason::CannotSave);
            }
            *budget = budget
                .checked_sub(size as usize)
                .ok_or(TypeReason::TooLarge)?;
            let mut bits = Zeroizing::new(vec![0u8; size as usize]);
            if GetEnhMetaFileBits(metafile, size, bits.as_mut_ptr()) != size {
                return Err(TypeReason::CannotSave);
            }
            Ok(SavedData::EnhMetafile(bits))
        }
    }

    fn put_saved(format: u32, data: &SavedData) -> Result<(), String> {
        match data {
            SavedData::Bytes(bytes) => set(
                format,
                global_block(bytes.len(), |block| block.copy_from_slice(bytes))?,
            ),
            SavedData::EnhMetafile(bits) => unsafe {
                let metafile = SetEnhMetaFileBits(bits.len() as u32, bits.as_ptr());
                if metafile == 0 {
                    return Err(format!(
                        "SetEnhMetaFileBits failed: {}",
                        std::io::Error::last_os_error()
                    ));
                }
                if SetClipboardData(CF_ENHMETAFILE, metafile) == 0 {
                    let error = std::io::Error::last_os_error();
                    DeleteEnhMetaFile(metafile);
                    return Err(format!("SetClipboardData failed: {error}"));
                }
                Ok(())
            },
        }
    }

    /// What `put_back` did.
    enum PutBack {
        Done,
        /// The clipboard could not be emptied: what it held stays.
        NotEmptied,
        /// A write failed, and the clipboard was emptied again.
        Emptied,
    }

    /// Empties the opened clipboard and writes `saved` into it, the four marks first. An empty
    /// clipboard stays empty, without marks. When a write fails, the clipboard is emptied again:
    /// nothing half put back.
    fn put_back(saved: &Saved, marks: &[u32]) -> PutBack {
        if unsafe { EmptyClipboard() } == 0 {
            return PutBack::NotEmptied;
        }
        if saved.0.is_empty() {
            return PutBack::Done;
        }
        let written = put_marks(marks).and_then(|()| {
            saved
                .0
                .iter()
                .try_for_each(|(format, data)| put_saved(*format, data))
        });
        if written.is_err() {
            unsafe { EmptyClipboard() };
            return PutBack::Emptied;
        }
        PutBack::Done
    }

    /// The clipboard of the paste's thread, whose window owns it from the write to the restore.
    struct WindowsClipboard {
        window: HWND,
        marks: [u32; SECRET_MARKS.len()],
        /// The format "DataObject" (`OLE_SOURCE_WINDOW`), 0 if it has no number.
        ole_source: u32,
        limits: Limits,
        /// The clipboard's sequence number after the app's last restore. Content under this
        /// number that the window owns is the app's own: it carries the app's marks.
        restored: Option<u32>,
        /// What `save_and_write` saved, until `restore`.
        saved: Option<Saved>,
        secret_copies: Arc<SecretCopies<SystemClipboard>>,
    }

    impl WindowsClipboard {
        fn create(
            limits: Limits,
            secret_copies: Arc<SecretCopies<SystemClipboard>>,
        ) -> Option<WindowsClipboard> {
            let marks = mark_ids().ok()?;
            let ole_source = format_id(OLE_SOURCE_WINDOW).unwrap_or(0);
            let window = create_window()?;
            Some(WindowsClipboard {
                window,
                marks,
                ole_source,
                limits,
                restored: None,
                saved: None,
                secret_copies,
            })
        }

        /// Opens the clipboard for the window, answering messages between the tries.
        fn open(&self, tries: u32, pause: Duration) -> Option<Opened> {
            for attempt in 1..=tries {
                if let Some(opened) = Opened::try_open(self.window) {
                    return Some(opened);
                }
                if attempt < tries {
                    answer_until(pause, || false);
                }
            }
            None
        }

        /// Whether the clipboard still holds what the window wrote under sequence number `seq`
        /// (0: Windows gave none, the owner alone tells).
        fn still_holds(&self, seq: u32) -> bool {
            unsafe {
                GetClipboardOwner() == self.window
                    && (seq == 0 || GetClipboardSequenceNumber() == seq)
            }
        }

        /// Saves the content of the opened clipboard (`plan_saving`).
        fn save(&self) -> Result<Saved, TypeReason> {
            let formats = formats_in_open_clipboard().ok_or(TypeReason::CannotSave)?;
            let restored_by_app = self.restored.is_some_and(|seq| self.still_holds(seq));
            let plan = match plan_saving(&formats, &self.marks, &[self.ole_source], restored_by_app)
            {
                SavePlan::Save(plan) => plan,
                SavePlan::Secret => return Err(TypeReason::SecretContent),
                SavePlan::CannotSave(_) => return Err(TypeReason::CannotSave),
            };
            let mut budget = self.limits.max_saved_bytes;
            let mut saved = Vec::with_capacity(plan.len());
            for (format, keep) in plan {
                let data = match keep {
                    Keep::Bytes => read_bytes(format, &mut budget)?,
                    Keep::EnhMetafile => read_enh_metafile(&mut budget)?,
                };
                saved.push((format, data));
            }
            Ok(Saved(saved))
        }

        /// Writes the marks and the promise of `text` into the opened clipboard, emptied
        /// already.
        fn write_into_empty(&self, text: &[u16]) -> Result<(), String> {
            promise(text);
            put_marks(&self.marks)?;
            unsafe {
                SetClipboardData(CF_UNICODETEXT, 0);
                // A promise gives 0 even when the clipboard keeps it: the list of formats says.
                if IsClipboardFormatAvailable(CF_UNICODETEXT) == 0 {
                    return Err("The clipboard did not take the text".to_string());
                }
            }
            Ok(())
        }
    }

    impl Drop for WindowsClipboard {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.window) };
        }
    }

    impl PasteClipboard for WindowsClipboard {
        fn save_and_write(&mut self, text: &[u16], write_by: Instant) -> Result<u32, TypeReason> {
            let opened = self
                .open(self.limits.save_tries, self.limits.save_pause)
                .ok_or(TypeReason::ClipboardBusy)?;
            let saved = self.save()?;
            // The owner of the content may take long to hand it over (Excel makes the formats of
            // a large range only when they are asked for): such a paste types instead.
            if Instant::now() > write_by || unsafe { EmptyClipboard() } == 0 {
                return Err(TypeReason::ClipboardBusy);
            }
            if self.write_into_empty(text).is_err() {
                forget_text();
                // Still in the same opening: no other program has seen the clipboard empty.
                put_back(&saved, &self.marks);
                return Err(TypeReason::CannotWrite);
            }
            drop(opened);
            self.saved = Some(saved);
            // After the closing, which adds the formats Windows makes of the text.
            Ok(unsafe { GetClipboardSequenceNumber() })
        }

        fn wait_for_read(&mut self, limit: Duration) -> bool {
            answer_until(limit, || reads() > 0)
        }

        fn pause(&mut self, pause: Duration) {
            answer_until(pause, || false);
        }

        fn restore(&mut self, seq: u32) -> Restore {
            let restored = match self.saved.take() {
                Some(saved) => self.put_back_unless_changed(seq, &saved),
                // Nothing was written: nothing to put back.
                None => Restore::ChangedSince,
            };
            forget_text();
            restored
        }

        fn clear_later(&mut self, seq: u32) {
            self.secret_copies.clear_soon(seq);
        }
    }

    impl WindowsClipboard {
        fn put_back_unless_changed(&mut self, seq: u32, saved: &Saved) -> Restore {
            if !self.still_holds(seq) {
                return Restore::ChangedSince;
            }
            let Some(opened) = self.open(self.limits.restore_tries, self.limits.restore_pause)
            else {
                return Restore::TextLeft;
            };
            // Once more with the clipboard open, right before it is emptied.
            if !self.still_holds(seq) {
                return Restore::ChangedSince;
            }
            let put = put_back(saved, &self.marks);
            drop(opened);
            match put {
                PutBack::Done => {
                    self.restored = Some(unsafe { GetClipboardSequenceNumber() });
                    Restore::Done
                }
                PutBack::NotEmptied => Restore::TextLeft,
                PutBack::Emptied => Restore::Lost,
            }
        }
    }

    // ── The paste's thread ──

    /// A paste waiting for the paste's thread.
    struct Job {
        text: Zeroizing<Vec<u16>>,
        secret: bool,
        then_enter: bool,
        write_by: Instant,
        answer: mpsc::SyncSender<PasteOutcome>,
    }

    /// What the app's threads share with the paste's thread.
    struct Shared {
        job: Mutex<Option<Job>>,
        stop: AtomicBool,
        /// Wakes the paste's thread for a job or the stop. An event, not a window message: it
        /// reaches a thread on any desktop (the tests put the window on a desktop of their own).
        wake: HANDLE,
    }

    impl Drop for Shared {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.wake) };
        }
    }

    struct Worker {
        shared: Arc<Shared>,
        thread: Option<JoinHandle<()>>,
    }

    /// The paste of auto-type, kept in `AppState`. Its thread, with the owner window, starts at
    /// the first paste and runs as long as the app.
    pub struct Paster {
        secret_copies: Arc<SecretCopies<SystemClipboard>>,
        keys: Arc<dyn Keys + Send + Sync>,
        /// Runs first on the paste's thread: the tests move it to a desktop of their own.
        thread_setup: Arc<dyn Fn() + Send + Sync>,
        limits: Limits,
        worker: Mutex<Option<Worker>>,
        one_at_a_time: Mutex<()>,
    }

    impl Paster {
        pub fn new(secret_copies: Arc<SecretCopies<SystemClipboard>>) -> Paster {
            Paster::with(
                secret_copies,
                Arc::new(SystemKeys),
                Arc::new(|| {}),
                Limits::APP,
            )
        }

        pub(crate) fn with(
            secret_copies: Arc<SecretCopies<SystemClipboard>>,
            keys: Arc<dyn Keys + Send + Sync>,
            thread_setup: Arc<dyn Fn() + Send + Sync>,
            limits: Limits,
        ) -> Paster {
            Paster {
                secret_copies,
                keys,
                thread_setup,
                limits,
                worker: Mutex::new(None),
                one_at_a_time: Mutex::new(()),
            }
        }

        /// Pastes `text` into the foreground program (`paste_session`) and waits until the
        /// paste is over. `secret`: the text of an encrypted snippet. `then_enter`: Enter after
        /// the paste, for Ctrl+Shift+Enter (TASK-62).
        pub fn paste(&self, text: &str, secret: bool, then_enter: bool) -> PasteOutcome {
            let _one_at_a_time = lock(&self.one_at_a_time);
            let Some(shared) = self.worker() else {
                return PasteOutcome::TypeInstead(TypeReason::Unavailable);
            };
            let (answer, outcome) = mpsc::sync_channel(1);
            *lock(&shared.job) = Some(Job {
                text: clipboard_text(text),
                secret,
                then_enter,
                write_by: Instant::now() + self.limits.write_by,
                answer,
            });
            unsafe { SetEvent(shared.wake) };
            match outcome.recv_timeout(self.limits.answer) {
                Ok(outcome) => outcome,
                Err(_) => {
                    // Taken back if the thread has not begun it: neither a paste nor typing may
                    // come this late, into whatever has the keyboard by then.
                    lock(&shared.job).take();
                    PasteOutcome::Failed(NO_ANSWER.to_string())
                }
            }
        }

        /// The paste's thread, started if it does not run yet; `None` if it cannot start.
        fn worker(&self) -> Option<Arc<Shared>> {
            let mut worker = lock(&self.worker);
            if worker.is_none() {
                *worker = self.start_worker();
            }
            worker.as_ref().map(|worker| Arc::clone(&worker.shared))
        }

        fn start_worker(&self) -> Option<Worker> {
            // Auto-reset, not signalled.
            let wake = unsafe { CreateEventW(std::ptr::null(), 0, 0, std::ptr::null()) };
            if wake == 0 {
                return None;
            }
            let shared = Arc::new(Shared {
                job: Mutex::new(None),
                stop: AtomicBool::new(false),
                wake,
            });
            let (ready, started) = mpsc::channel();
            let parts = (
                Arc::clone(&shared),
                Arc::clone(&self.keys),
                Arc::clone(&self.thread_setup),
                Arc::clone(&self.secret_copies),
                self.limits,
            );
            let thread = std::thread::Builder::new()
                .name("clipboard-paste".to_string())
                .spawn(move || {
                    let (shared, keys, thread_setup, secret_copies, limits) = parts;
                    thread_setup();
                    work(&shared, &*keys, secret_copies, limits, ready);
                })
                .ok()?;
            if started.recv() == Ok(true) {
                Some(Worker {
                    shared,
                    thread: Some(thread),
                })
            } else {
                let _ = thread.join();
                None
            }
        }
    }

    impl Drop for Paster {
        fn drop(&mut self) {
            let worker = lock(&self.worker).take();
            if let Some(mut worker) = worker {
                worker.shared.stop.store(true, Ordering::SeqCst);
                unsafe { SetEvent(worker.shared.wake) };
                if let Some(thread) = worker.thread.take() {
                    let _ = thread.join();
                }
            }
        }
    }

    /// The paste's thread: creates the owner window, then answers its messages and runs the
    /// pastes until the stop.
    fn work(
        shared: &Shared,
        keys: &dyn Keys,
        secret_copies: Arc<SecretCopies<SystemClipboard>>,
        limits: Limits,
        ready: mpsc::Sender<bool>,
    ) {
        let Some(mut clipboard) = WindowsClipboard::create(limits, secret_copies) else {
            let _ = ready.send(false);
            return;
        };
        let _ = ready.send(true);
        loop {
            answer_messages();
            if shared.stop.load(Ordering::SeqCst) {
                return;
            }
            let job = lock(&shared.job).take();
            if let Some(job) = job {
                let outcome = if Instant::now() > job.write_by {
                    // The last paste kept the thread this long: begun now, this one would paste,
                    // or type, into whatever has the keyboard by now.
                    PasteOutcome::Failed(NO_ANSWER.to_string())
                } else {
                    paste_session(
                        keys,
                        &mut clipboard,
                        &job.text,
                        job.secret,
                        job.then_enter,
                        &limits,
                        job.write_by,
                    )
                };
                let _ = job.answer.send(outcome);
                continue;
            }
            unsafe { MsgWaitForMultipleObjects(1, &shared.wake, 0, INFINITE, QS_ALLINPUT) };
        }
    }

    // ── Tests on a clipboard of Windows, never the user's ──────────────────────────────────────

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::secret_clipboard::Timing;
        use crate::test_window_station::{
            block_of, clipboard_sequence, copy_as_another_program, copy_text_as_another_program,
            data_in_clipboard, format_named, formats_in_clipboard, text_in_clipboard, text_of,
            unicode_text, OpenedByTest, PrivateWindowStation,
        };
        use std::collections::BTreeMap;
        use windows_sys::Win32::Graphics::Gdi::{CloseEnhMetaFile, CreateEnhMetaFileW};
        use windows_sys::Win32::System::DataExchange::{CloseClipboard, OpenClipboard};

        /// Short limits: a test waits milliseconds where the app waits seconds.
        const FAST: Limits = Limits {
            modifiers: Duration::from_millis(100),
            read: Duration::from_millis(500),
            margin: Duration::from_millis(20),
            save_tries: 3,
            save_pause: Duration::from_millis(5),
            restore_tries: 3,
            restore_pause: Duration::from_millis(5),
            write_by: Duration::from_secs(10),
            answer: Duration::from_secs(20),
            max_saved_bytes: 1 << 20,
        };

        /// The pauses of the clearing in a test.
        const FAST_CLEARING: Timing = Timing {
            retry_first: Duration::from_millis(5),
            retry_max: Duration::from_millis(20),
            quit_tries: 3,
            quit_pause: Duration::from_millis(1),
        };

        const PREVIOUS: &str = "попередній текст";
        /// Two lines with Cyrillic letters, a tab and an emoji (two UTF-16 units).
        const SNIPPET: &str = "рядок 1\nрядок 2\tкінець 😀";
        const SNIPPET_CRLF: &str = "рядок 1\r\nрядок 2\tкінець 😀";

        /// What the program standing in for the target does when Ctrl+V is pressed.
        #[derive(Clone, Copy)]
        enum Reaction {
            /// Reads the text, as a program that pastes.
            Reads,
            /// Nothing: Ctrl+V went nowhere.
            Ignores,
            /// Reads, then copies something else: the user copies during the paste.
            ReadsThenCopies(&'static str),
            /// Reads, then keeps the clipboard open for a while: another program at the restore.
            ReadsThenHolds(Duration),
        }

        /// What the stand-in found at its read.
        #[derive(Debug)]
        struct Read {
            text: Option<String>,
            formats: Vec<u32>,
        }

        /// The keys of a test: Ctrl+V makes a thread on the test desktop react as the target.
        struct StandInKeys {
            reaction: Reaction,
            setup: Arc<dyn Fn() + Send + Sync>,
            reads: Mutex<mpsc::Sender<Read>>,
            threads: Mutex<Vec<JoinHandle<()>>>,
            /// The text in the clipboard at each Enter (TASK-62).
            enters: Mutex<Vec<Option<String>>>,
        }

        /// Where the keyboard is in a test: always in the same window.
        const KEYBOARD: KeyboardTarget = KeyboardTarget {
            foreground: 1,
            focus: 2,
        };

        impl Keys for StandInKeys {
            fn target(&self) -> Target {
                Target::default()
            }

            fn wait_for_released_modifiers(&self, _limit: Duration) -> bool {
                true
            }

            fn press_paste_key(&self) -> Result<(), String> {
                let reaction = self.reaction;
                if let Reaction::Ignores = reaction {
                    return Ok(());
                }
                let setup = Arc::clone(&self.setup);
                let reads = lock(&self.reads).clone();
                // Another thread: the paste's thread answers the read meanwhile.
                lock(&self.threads).push(std::thread::spawn(move || {
                    setup();
                    let _ = reads.send(read_as_the_target());
                    match reaction {
                        Reaction::ReadsThenCopies(text) => copy_text_as_another_program(text),
                        Reaction::ReadsThenHolds(time) => hold_the_clipboard(time),
                        Reaction::Reads | Reaction::Ignores => {}
                    }
                }));
                Ok(())
            }

            fn keyboard(&self) -> KeyboardTarget {
                KEYBOARD
            }

            fn press_enter(&self) -> Result<(), String> {
                // What a target that reads the clipboard again at the Enter would find.
                lock(&self.enters).push(text_in_clipboard());
                Ok(())
            }
        }

        /// The formats and the text in the clipboard, read in one opening as a program that
        /// pastes reads them.
        fn read_as_the_target() -> Read {
            let _opened = OpenedByTest::open();
            let mut formats = Vec::new();
            let mut format = 0;
            loop {
                format = unsafe { EnumClipboardFormats(format) };
                if format == 0 {
                    break;
                }
                formats.push(format);
            }
            let text = unsafe {
                let handle = GetClipboardData(CF_UNICODETEXT);
                (handle != 0).then(|| {
                    let block = handle as HGLOBAL;
                    let data = GlobalLock(block).cast::<u8>();
                    assert!(!data.is_null(), "GlobalLock failed");
                    let text = text_of(std::slice::from_raw_parts(data, GlobalSize(block)));
                    GlobalUnlock(block);
                    text
                })
            };
            Read { text, formats }
        }

        /// A message-only window of this thread, of a class Windows has.
        fn plain_window() -> HWND {
            let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
            let window = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    std::ptr::null(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    0,
                    0,
                    std::ptr::null(),
                )
            };
            assert_ne!(window, 0, "CreateWindowExW failed");
            window
        }

        /// Another program with a window opens the clipboard and keeps it open until `until`
        /// returns.
        fn hold_the_clipboard_until(held: impl FnOnce(), until: impl FnOnce()) {
            let window = plain_window();
            let mut tries = 0;
            while unsafe { OpenClipboard(window) } == 0 {
                tries += 1;
                assert!(tries < 100, "the clipboard does not open");
                std::thread::sleep(Duration::from_millis(5));
            }
            held();
            until();
            unsafe {
                CloseClipboard();
                DestroyWindow(window);
            }
        }

        fn hold_the_clipboard(time: Duration) {
            hold_the_clipboard_until(|| {}, || std::thread::sleep(time));
        }

        /// A paste of a test, in a window station of its own, with the target standing in.
        struct TestPaste {
            paster: Option<Paster>,
            keys: Arc<StandInKeys>,
            reads: mpsc::Receiver<Read>,
            copies: Arc<SecretCopies<SystemClipboard>>,
            station: PrivateWindowStation,
        }

        impl TestPaste {
            fn new(reaction: Reaction) -> TestPaste {
                TestPaste::with_limits(reaction, FAST)
            }

            fn with_limits(reaction: Reaction, limits: Limits) -> TestPaste {
                let station = PrivateWindowStation::enter();
                let setup: Arc<dyn Fn() + Send + Sync> = Arc::new(station.thread_setup());
                let (sender, reads) = mpsc::channel();
                let keys = Arc::new(StandInKeys {
                    reaction,
                    setup: Arc::clone(&setup),
                    reads: Mutex::new(sender),
                    threads: Mutex::new(Vec::new()),
                    enters: Mutex::new(Vec::new()),
                });
                let copies = SecretCopies::new(SystemClipboard, FAST_CLEARING);
                let paster = Paster::with(Arc::clone(&copies), keys.clone(), setup, limits);
                TestPaste {
                    paster: Some(paster),
                    keys,
                    reads,
                    copies,
                    station,
                }
            }

            fn paste(&self, text: &str, secret: bool) -> PasteOutcome {
                self.paster.as_ref().unwrap().paste(text, secret, false)
            }

            /// A paste of Ctrl+Shift+Enter (TASK-62).
            fn paste_then_enter(&self, text: &str) -> PasteOutcome {
                self.paster.as_ref().unwrap().paste(text, false, true)
            }

            /// The text in the clipboard at each Enter so far.
            fn enters(&self) -> Vec<Option<String>> {
                lock(&self.keys.enters).clone()
            }

            /// The texts the stand-in has read so far.
            fn reads(&self) -> Vec<Read> {
                self.reads.try_iter().collect()
            }

            /// The paste's thread and the stand-in's threads end.
            fn finish_threads(&mut self) {
                self.paster.take();
                let threads: Vec<_> = lock(&self.keys.threads).drain(..).collect();
                for thread in threads {
                    thread.join().expect("the stand-in thread");
                }
            }
        }

        impl Drop for TestPaste {
            fn drop(&mut self) {
                // Every thread ends before the window station goes.
                self.finish_threads();
                self.copies.wait_until_idle();
            }
        }

        fn marks() -> [u32; 4] {
            mark_ids().unwrap()
        }

        fn assert_marked_first(formats: &[u32]) {
            assert_eq!(formats[..4], marks(), "{formats:?}");
            for mark in marks() {
                assert_eq!(
                    data_in_clipboard(mark).expect("the mark has data")[..4],
                    [0, 0, 0, 0]
                );
            }
        }

        #[test]
        fn test_target_reads_the_marked_text_then_the_previous_text_is_back_with_marks() {
            let test = TestPaste::new(Reaction::Reads);
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(test.paste(SNIPPET, false), PasteOutcome::Pasted);

            let reads = test.reads();
            assert_eq!(reads.len(), 1, "{reads:?}");
            assert_eq!(reads[0].text.as_deref(), Some(SNIPPET_CRLF));
            let [a, b, c, d] = marks();
            assert_eq!(reads[0].formats[..5], [a, b, c, d, CF_UNICODETEXT]);

            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
            let formats = formats_in_clipboard();
            assert_marked_first(&formats);
            assert_eq!(formats[4], CF_UNICODETEXT);
            assert!(test.enters().is_empty(), "Shift+Enter presses no Enter");
        }

        /// TASK-62: the Enter of Ctrl+Shift+Enter comes after the target has read the text and
        /// before the restore, so that a target reading again at the Enter still finds the text.
        #[test]
        fn test_enter_after_a_paste_comes_while_the_text_is_still_in_the_clipboard() {
            const ONE_LINE: &str = "один рядок 😀";
            let test = TestPaste::new(Reaction::Reads);
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(test.paste_then_enter(ONE_LINE), PasteOutcome::Pasted);
            assert_eq!(test.reads()[0].text.as_deref(), Some(ONE_LINE));
            assert_eq!(test.enters(), [Some(ONE_LINE.to_string())]);
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
            assert_marked_first(&formats_in_clipboard());
        }

        /// TASK-62: no Enter when nothing read the text, so nothing is sent without it.
        #[test]
        fn test_no_enter_after_a_paste_nobody_read() {
            let test = TestPaste::new(Reaction::Ignores);
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(
                test.paste_then_enter("один рядок"),
                PasteOutcome::Failed(NOT_READ.to_string())
            );
            assert!(test.enters().is_empty());
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
        }

        /// The data of every format in the clipboard but the marks: blocks of memory as their
        /// bytes, the enhanced metafile as its bits, other handles as nothing.
        fn snapshot() -> BTreeMap<u32, Option<Vec<u8>>> {
            let marks = marks();
            let formats = formats_in_clipboard();
            let _opened = OpenedByTest::open();
            formats
                .into_iter()
                .filter(|format| !marks.contains(format))
                .map(|format| {
                    let data = unsafe {
                        let handle = GetClipboardData(format);
                        match format {
                            CF_BITMAP | CF_METAFILEPICT | CF_PALETTE => None,
                            CF_ENHMETAFILE => {
                                let size = GetEnhMetaFileBits(handle, 0, std::ptr::null_mut());
                                let mut bits = vec![0u8; size as usize];
                                GetEnhMetaFileBits(handle, size, bits.as_mut_ptr());
                                Some(bits)
                            }
                            _ => {
                                let block = handle as HGLOBAL;
                                let data = GlobalLock(block).cast::<u8>();
                                let bytes =
                                    std::slice::from_raw_parts(data, GlobalSize(block)).to_vec();
                                GlobalUnlock(block);
                                Some(bytes)
                            }
                        }
                    };
                    (format, data)
                })
                .collect()
        }

        /// A 2×2 DIB, 32 bits a pixel.
        fn dib() -> Vec<u8> {
            let mut dib = Vec::new();
            for field in [40u32, 2, 2] {
                dib.extend_from_slice(&field.to_le_bytes());
            }
            dib.extend_from_slice(&1u16.to_le_bytes());
            dib.extend_from_slice(&32u16.to_le_bytes());
            dib.extend_from_slice(&[0; 24]);
            dib.extend((0..16).map(|byte| byte * 7));
            dib
        }

        /// A list of one file (DROPFILES with wide names).
        fn files() -> Vec<u8> {
            let mut drop = Vec::new();
            for field in [20u32, 0, 0, 0, 1] {
                drop.extend_from_slice(&field.to_le_bytes());
            }
            drop.extend("C:\\x.txt\0\0".encode_utf16().flat_map(u16::to_le_bytes));
            drop
        }

        #[test]
        fn test_every_format_comes_back_byte_for_byte_but_the_ole_window() {
            let test = TestPaste::new(Reaction::Reads);
            let html = format_named("HTML Format");
            let own = format_named("QuickSnippetsTestFormat");
            let ole_source = format_named(OLE_SOURCE_WINDOW);
            const CF_HDROP: u32 = 15;
            {
                let _opened = OpenedByTest::open();
                unsafe {
                    assert_ne!(EmptyClipboard(), 0);
                    for (format, bytes) in [
                        (CF_UNICODETEXT, unicode_text(PREVIOUS)),
                        (html, b"Version:0.9\r\n<b>x</b>\0".to_vec()),
                        (CF_DIB, dib()),
                        (CF_HDROP, files()),
                        (own, vec![1, 2, 3, 4, 5]),
                        (ole_source, vec![0; 8]),
                    ] {
                        assert_ne!(SetClipboardData(format, block_of(&bytes)), 0);
                    }
                    let drawing =
                        CreateEnhMetaFileW(0, std::ptr::null(), std::ptr::null(), std::ptr::null());
                    assert_ne!(
                        SetClipboardData(CF_ENHMETAFILE, CloseEnhMetaFile(drawing)),
                        0
                    );
                }
            }
            let mut before = snapshot();
            assert!(before.remove(&ole_source).is_some());

            assert_eq!(test.paste(SNIPPET, false), PasteOutcome::Pasted);
            assert_eq!(snapshot(), before);
            assert_marked_first(&formats_in_clipboard());
        }

        #[test]
        fn test_empty_clipboard_stays_empty() {
            let test = TestPaste::new(Reaction::Reads);
            copy_as_another_program(&[]);
            assert_eq!(test.paste(SNIPPET, false), PasteOutcome::Pasted);
            assert_eq!(test.reads()[0].text.as_deref(), Some(SNIPPET_CRLF));
            assert_eq!(formats_in_clipboard(), Vec::<u32>::new());
        }

        /// A password manager's copy (KeePass marks its own) is typed over, never borrowed.
        #[test]
        fn test_secret_content_is_left_alone_and_the_snippet_typed() {
            let test = TestPaste::new(Reaction::Reads);
            let viewer_ignore = format_named("Clipboard Viewer Ignore");
            copy_as_another_program(&[
                (viewer_ignore, &[0; 4]),
                (CF_UNICODETEXT, &unicode_text("пароль")),
            ]);
            let seq = clipboard_sequence();
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::TypeInstead(TypeReason::SecretContent)
            );
            assert_eq!(clipboard_sequence(), seq);
            assert_eq!(text_in_clipboard().as_deref(), Some("пароль"));
            assert!(test.reads().is_empty());
        }

        /// The content a paste put back carries the marks, and the next paste borrows it again.
        #[test]
        fn test_next_paste_borrows_the_content_the_last_one_put_back() {
            let test = TestPaste::new(Reaction::Reads);
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(test.paste("перший", false), PasteOutcome::Pasted);
            assert_eq!(test.paste("другий", false), PasteOutcome::Pasted);
            let texts: Vec<_> = test.reads().into_iter().map(|read| read.text).collect();
            assert_eq!(
                texts,
                [Some("перший".to_string()), Some("другий".to_string())]
            );
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
            let formats = formats_in_clipboard();
            assert_marked_first(&formats);
            let marks = marks();
            assert_eq!(formats.iter().filter(|f| marks.contains(f)).count(), 4);
        }

        #[test]
        fn test_busy_clipboard_is_left_alone_and_the_snippet_typed() {
            let test = TestPaste::new(Reaction::Reads);
            copy_text_as_another_program(PREVIOUS);
            let seq = clipboard_sequence();
            let (held, is_held) = mpsc::channel();
            let (release, released) = mpsc::channel::<()>();
            let holder = test.station.spawn(move || {
                hold_the_clipboard_until(
                    || held.send(()).unwrap(),
                    || {
                        let _ = released.recv();
                    },
                )
            });
            is_held.recv().unwrap();
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::TypeInstead(TypeReason::ClipboardBusy)
            );
            drop(release);
            holder.join().unwrap();
            assert_eq!(clipboard_sequence(), seq);
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
            assert!(test.reads().is_empty());
        }

        #[test]
        fn test_nobody_reads_the_previous_text_is_back_and_the_paste_fails() {
            let test = TestPaste::new(Reaction::Ignores);
            copy_text_as_another_program(PREVIOUS);
            let started = Instant::now();
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::Failed(NOT_READ.to_string())
            );
            assert!(started.elapsed() >= FAST.read);
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
        }

        #[test]
        fn test_copy_made_during_the_paste_stays() {
            let limits = Limits {
                margin: Duration::from_millis(300),
                ..FAST
            };
            let test = TestPaste::with_limits(Reaction::ReadsThenCopies("інше"), limits);
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(test.paste(SNIPPET, false), PasteOutcome::Pasted);
            assert_eq!(text_in_clipboard().as_deref(), Some("інше"));
        }

        #[test]
        fn test_content_that_cannot_be_put_back_is_left_alone() {
            let test = TestPaste::new(Reaction::Reads);
            {
                let _opened = OpenedByTest::open();
                unsafe {
                    assert_ne!(EmptyClipboard(), 0);
                    assert_ne!(
                        SetClipboardData(CF_UNICODETEXT, block_of(&unicode_text(PREVIOUS))),
                        0
                    );
                    // CF_PRIVATEFIRST: a handle of the owner's own kind (left to leak here).
                    assert_ne!(SetClipboardData(0x200, block_of(&[1, 2, 3])), 0);
                }
            }
            let seq = clipboard_sequence();
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::TypeInstead(TypeReason::CannotSave)
            );
            assert_eq!(clipboard_sequence(), seq);
            assert_eq!(text_in_clipboard().as_deref(), Some(PREVIOUS));
        }

        #[test]
        fn test_content_over_the_limit_is_left_alone() {
            let limits = Limits {
                max_saved_bytes: 1024,
                ..FAST
            };
            let test = TestPaste::with_limits(Reaction::Reads, limits);
            let own = format_named("QuickSnippetsTestFormat");
            copy_as_another_program(&[(own, &[7; 2000])]);
            let seq = clipboard_sequence();
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::TypeInstead(TypeReason::TooLarge)
            );
            assert_eq!(clipboard_sequence(), seq);
            assert_eq!(data_in_clipboard(own), Some(vec![7; 2000]));
        }

        /// AC 7: the text of an encrypted snippet does not stay in the clipboard when it cannot
        /// be put back at once: it is emptied as soon as the other program lets go.
        #[test]
        fn test_encrypted_text_left_after_a_failed_restore_is_cleared() {
            let test = TestPaste::new(Reaction::ReadsThenHolds(Duration::from_millis(300)));
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(
                test.paste("секрет 456", true),
                PasteOutcome::Failed(NOT_RESTORED.to_string())
            );
            test.copies.wait_until_idle();
            assert_eq!(formats_in_clipboard(), Vec::<u32>::new());
        }

        /// The same with a plain snippet: its text stays, as after any copy.
        #[test]
        fn test_plain_text_left_after_a_failed_restore_stays() {
            let mut test = TestPaste::new(Reaction::ReadsThenHolds(Duration::from_millis(300)));
            copy_text_as_another_program(PREVIOUS);
            assert_eq!(
                test.paste(SNIPPET, false),
                PasteOutcome::Failed(NOT_RESTORED.to_string())
            );
            test.finish_threads();
            test.copies.wait_until_idle();
            assert_eq!(text_in_clipboard().as_deref(), Some(SNIPPET_CRLF));
        }

        #[test]
        fn test_integrity_level_of_this_process_is_known() {
            let level = integrity_level(unsafe { GetCurrentProcess() }).expect("a level");
            assert!((0x1000..=0x4000).contains(&level), "{level:#x}");
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod system {
    use super::{PasteOutcome, TypeReason};
    use crate::secret_clipboard::{SecretCopies, SystemClipboard};
    use std::sync::Arc;

    /// The app runs on Windows only; elsewhere every paste types instead.
    pub struct Paster;

    impl Paster {
        pub fn new(_secret_copies: Arc<SecretCopies<SystemClipboard>>) -> Paster {
            Paster
        }

        pub fn paste(&self, _text: &str, _secret: bool, _then_enter: bool) -> PasteOutcome {
            PasteOutcome::TypeInstead(TypeReason::Unavailable)
        }
    }
}

// ── Tests of the decisions and the steps ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    // ── The setting ──

    #[test]
    fn test_method_of_the_setting() {
        assert_eq!(Method::from_setting(METHOD_PASTE), Method::Paste);
        for value in [METHOD_TYPE, "", "Paste", "PASTE", "clipboard", " paste"] {
            assert_eq!(Method::from_setting(value), Method::Type, "{value:?}");
        }
    }

    #[test]
    fn test_which_snippets_are_pasted() {
        let choice = |method, encrypted_copy_allowed| AutotypeChoice {
            method,
            encrypted_copy_allowed,
        };
        for allowed in [false, true] {
            for encrypted in [false, true] {
                assert!(!choice(Method::Type, allowed).pastes(encrypted));
            }
            assert!(choice(Method::Paste, allowed).pastes(false));
        }
        assert!(choice(Method::Paste, true).pastes(true));
        assert!(!choice(Method::Paste, false).pastes(true));
        assert!(!AutotypeChoice::TYPE.pastes(false));
    }

    // ── Terminals ──

    #[test]
    fn test_terminals_in_which_ctrl_v_does_not_paste() {
        for class in [
            "PuTTY", "putty", "PuTTYtel", "pterm", "KiTTY", "mintty", "MINTTY",
        ] {
            assert!(is_terminal_class(class), "{class}");
        }
        for class in [
            "Notepad",
            "ConsoleWindowClass",
            "CASCADIA_HOSTING_WINDOW_CLASS",
            "Chrome_WidgetWin_1",
            "PuTTYConfigBox",
            "",
        ] {
            assert!(!is_terminal_class(class), "{class}");
        }
    }

    // ── The text ──

    fn units(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    #[test]
    fn test_clipboard_text_has_cr_lf_line_breaks_and_an_ending_zero() {
        assert_eq!(*clipboard_text(""), units(""));
        assert_eq!(*clipboard_text("рядок"), units("рядок"));
        assert_eq!(*clipboard_text("a\nb"), units("a\r\nb"));
        assert_eq!(*clipboard_text("a\r\nb"), units("a\r\nb"));
        assert_eq!(*clipboard_text("a\rb"), units("a\r\nb"));
        assert_eq!(*clipboard_text("\n\n"), units("\r\n\r\n"));
        assert_eq!(*clipboard_text("\r\r\n\n"), units("\r\n\r\n\r\n"));
        assert_eq!(*clipboard_text("a\tb\n"), units("a\tb\r\n"));
        // An emoji is two UTF-16 units.
        assert_eq!(*clipboard_text("😀\n😀"), units("😀\r\n😀"));
    }

    #[test]
    fn test_clipboard_text_never_grows_its_buffer() {
        for text in ["", "a", "\n\n\n", "😀😀", "рядок\r\nрядок\n"] {
            let units = clipboard_text(text);
            assert_eq!(units.capacity(), text.chars().count() * 2 + 1, "{text:?}");
        }
    }

    // ── Which formats a save copies ──

    const CF_TEXT: u32 = 1;
    const CF_OEMTEXT: u32 = 7;
    const CF_HDROP: u32 = 15;
    const CF_LOCALE: u32 = 16;
    const MARKS: [u32; 4] = [0xC100, 0xC101, 0xC102, 0xC103];
    const HTML: u32 = 0xC200;
    const OLE_SOURCE: u32 = 0xC300;

    fn plan(formats: &[u32]) -> SavePlan {
        plan_saving(formats, &MARKS, &[OLE_SOURCE], false)
    }

    fn bytes(formats: &[u32]) -> SavePlan {
        SavePlan::Save(formats.iter().map(|&f| (f, Keep::Bytes)).collect())
    }

    #[test]
    fn test_text_and_its_forms_are_all_copied() {
        let formats = [CF_UNICODETEXT, CF_LOCALE, CF_TEXT, CF_OEMTEXT];
        assert_eq!(plan(&formats), bytes(&formats));
    }

    #[test]
    fn test_bitmap_and_palette_come_back_from_a_dib() {
        assert_eq!(
            plan(&[CF_DIB, CF_BITMAP, CF_DIBV5, CF_PALETTE]),
            bytes(&[CF_DIB, CF_DIBV5])
        );
        assert_eq!(plan(&[CF_BITMAP, CF_DIBV5]), bytes(&[CF_DIBV5]));
        assert_eq!(plan(&[CF_BITMAP]), SavePlan::CannotSave(CF_BITMAP));
        assert_eq!(
            plan(&[CF_UNICODETEXT, CF_PALETTE]),
            SavePlan::CannotSave(CF_PALETTE)
        );
    }

    #[test]
    fn test_metafile_picture_comes_back_from_an_enhanced_metafile() {
        assert_eq!(
            plan(&[CF_METAFILEPICT, CF_ENHMETAFILE]),
            SavePlan::Save(vec![(CF_ENHMETAFILE, Keep::EnhMetafile)])
        );
        assert_eq!(
            plan(&[CF_METAFILEPICT]),
            SavePlan::CannotSave(CF_METAFILEPICT)
        );
    }

    #[test]
    fn test_handles_the_clipboard_does_not_copy_cannot_be_saved() {
        for format in [
            CF_OWNERDISPLAY,
            CF_DSPBITMAP,
            CF_DSPMETAFILEPICT,
            CF_DSPENHMETAFILE,
            0x200,
            0x2FF,
            0x300,
            0x3FF,
        ] {
            assert_eq!(
                plan(&[CF_UNICODETEXT, format]),
                SavePlan::CannotSave(format),
                "{format:#x}"
            );
        }
        // Next to them: blocks of memory.
        assert_eq!(plan(&[0x1FF, 0x400]), bytes(&[0x1FF, 0x400]));
    }

    #[test]
    fn test_files_html_and_formats_of_programs_are_copied_in_their_order() {
        let formats = [HTML, CF_UNICODETEXT, CF_HDROP, 0xC555, CF_LOCALE];
        assert_eq!(plan(&formats), bytes(&formats));
    }

    #[test]
    fn test_the_ole_window_is_left_out() {
        assert_eq!(
            plan(&[OLE_SOURCE, CF_UNICODETEXT, 0xC555]),
            bytes(&[CF_UNICODETEXT, 0xC555])
        );
    }

    #[test]
    fn test_any_secret_mark_makes_the_content_secret() {
        for mark in MARKS {
            assert_eq!(plan(&[CF_UNICODETEXT, mark]), SavePlan::Secret);
            // Also next to a format that could not be saved.
            assert_eq!(plan(&[CF_BITMAP, mark]), SavePlan::Secret);
        }
    }

    #[test]
    fn test_content_the_app_put_back_is_copied_without_its_marks() {
        let mut formats = MARKS.to_vec();
        formats.extend([CF_UNICODETEXT, CF_LOCALE]);
        assert_eq!(
            plan_saving(&formats, &MARKS, &[OLE_SOURCE], true),
            bytes(&[CF_UNICODETEXT, CF_LOCALE])
        );
    }

    #[test]
    fn test_empty_clipboard_saves_nothing() {
        assert_eq!(plan(&[]), SavePlan::Save(Vec::new()));
    }

    // ── The steps ──

    /// Where the keyboard is at Ctrl+V in a test.
    const START: KeyboardTarget = KeyboardTarget {
        foreground: 10,
        focus: 11,
    };

    /// What happens in a test paste.
    #[derive(Clone)]
    struct Scene {
        target: Target,
        modifiers_released: bool,
        key: Result<(), String>,
        save: Result<u32, TypeReason>,
        read: bool,
        restore: Restore,
        secret: bool,
        /// Ctrl+Shift+Enter (TASK-62), and what its Enter finds.
        then_enter: bool,
        keyboard_at_start: KeyboardTarget,
        modifiers_released_at_enter: bool,
        keyboard_at_enter: KeyboardTarget,
        enter: Result<(), String>,
    }

    impl Default for Scene {
        fn default() -> Scene {
            Scene {
                target: Target::default(),
                modifiers_released: true,
                key: Ok(()),
                save: Ok(7),
                read: true,
                restore: Restore::Done,
                secret: false,
                then_enter: false,
                keyboard_at_start: START,
                modifiers_released_at_enter: true,
                keyboard_at_enter: START,
                enter: Ok(()),
            }
        }
    }

    type Log = Rc<RefCell<Vec<String>>>;

    struct FakeKeys {
        log: Log,
        scene: Scene,
        /// How many times the modifiers and the keyboard have been looked at.
        waits: Cell<u32>,
        looks: Cell<u32>,
    }

    impl FakeKeys {
        fn new(log: Log, scene: Scene) -> FakeKeys {
            FakeKeys {
                log,
                scene,
                waits: Cell::new(0),
                looks: Cell::new(0),
            }
        }

        fn note(&self, step: String) {
            self.log.borrow_mut().push(step);
        }
    }

    impl Keys for FakeKeys {
        fn target(&self) -> Target {
            self.note("target".to_string());
            self.scene.target
        }

        fn wait_for_released_modifiers(&self, limit: Duration) -> bool {
            self.note(format!("modifiers {limit:?}"));
            self.waits.set(self.waits.get() + 1);
            if self.waits.get() == 1 {
                self.scene.modifiers_released
            } else {
                self.scene.modifiers_released_at_enter
            }
        }

        fn press_paste_key(&self) -> Result<(), String> {
            self.note("Ctrl+V".to_string());
            self.scene.key.clone()
        }

        fn keyboard(&self) -> KeyboardTarget {
            self.note("keyboard".to_string());
            self.looks.set(self.looks.get() + 1);
            if self.looks.get() == 1 {
                self.scene.keyboard_at_start
            } else {
                self.scene.keyboard_at_enter
            }
        }

        fn press_enter(&self) -> Result<(), String> {
            self.note("Enter".to_string());
            self.scene.enter.clone()
        }
    }

    struct FakeClipboard(Log, Scene);

    impl PasteClipboard for FakeClipboard {
        fn save_and_write(&mut self, text: &[u16], _write_by: Instant) -> Result<u32, TypeReason> {
            let text = String::from_utf16(&text[..text.len() - 1]).unwrap();
            self.0.borrow_mut().push(format!("save and write:{text}"));
            self.1.save
        }

        fn wait_for_read(&mut self, limit: Duration) -> bool {
            self.0.borrow_mut().push(format!("wait for read {limit:?}"));
            self.1.read
        }

        fn pause(&mut self, pause: Duration) {
            self.0.borrow_mut().push(format!("pause {pause:?}"));
        }

        fn restore(&mut self, seq: u32) -> Restore {
            self.0.borrow_mut().push(format!("restore {seq}"));
            self.1.restore
        }

        fn clear_later(&mut self, seq: u32) {
            self.0.borrow_mut().push(format!("clear later {seq}"));
        }
    }

    fn run(scene: Scene) -> (PasteOutcome, Vec<String>) {
        let log = Log::default();
        let keys = FakeKeys::new(Rc::clone(&log), scene.clone());
        let mut clipboard = FakeClipboard(Rc::clone(&log), scene.clone());
        let text = clipboard_text("рядок\nдругий");
        let outcome = paste_session(
            &keys,
            &mut clipboard,
            &text,
            scene.secret,
            scene.then_enter,
            &Limits::APP,
            Instant::now() + Duration::from_secs(60),
        );
        let steps = log.borrow().clone();
        (outcome, steps)
    }

    const UP_TO_THE_KEY: [&str; 4] = [
        "target",
        "modifiers 2s",
        "save and write:рядок\r\nдругий",
        "Ctrl+V",
    ];

    fn steps(rest: &[&str]) -> Vec<String> {
        UP_TO_THE_KEY
            .iter()
            .chain(rest)
            .map(|step| step.to_string())
            .collect()
    }

    #[test]
    fn test_paste_runs_its_steps_in_order() {
        let (outcome, log) = run(Scene::default());
        assert_eq!(outcome, PasteOutcome::Pasted);
        assert_eq!(
            log,
            steps(&["wait for read 2s", "pause 200ms", "restore 7"])
        );
    }

    #[test]
    fn test_terminal_types_instead_before_the_clipboard_is_touched() {
        let (outcome, log) = run(Scene {
            target: Target {
                terminal: true,
                elevated: false,
            },
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::TypeInstead(TypeReason::Terminal));
        assert_eq!(log, ["target"]);
    }

    #[test]
    fn test_target_run_as_administrator_fails_before_the_clipboard_is_touched() {
        let (outcome, log) = run(Scene {
            target: Target {
                terminal: false,
                elevated: true,
            },
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(TARGET_ELEVATED.to_string()));
        assert_eq!(log, ["target"]);
    }

    #[test]
    fn test_modifiers_held_type_instead() {
        let (outcome, log) = run(Scene {
            modifiers_released: false,
            ..Scene::default()
        });
        assert_eq!(
            outcome,
            PasteOutcome::TypeInstead(TypeReason::ModifiersHeld)
        );
        assert_eq!(log, ["target", "modifiers 2s"]);
    }

    #[test]
    fn test_save_that_cannot_be_complete_types_instead_without_a_key() {
        for reason in [
            TypeReason::ClipboardBusy,
            TypeReason::SecretContent,
            TypeReason::CannotSave,
            TypeReason::TooLarge,
            TypeReason::CannotWrite,
        ] {
            let (outcome, log) = run(Scene {
                save: Err(reason),
                ..Scene::default()
            });
            assert_eq!(outcome, PasteOutcome::TypeInstead(reason));
            assert_eq!(log, UP_TO_THE_KEY[..3], "{reason:?}");
        }
    }

    #[test]
    fn test_nobody_reads_the_clipboard_is_put_back_and_the_paste_fails() {
        let (outcome, log) = run(Scene {
            read: false,
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(NOT_READ.to_string()));
        assert_eq!(log, steps(&["wait for read 2s", "restore 7"]));
    }

    #[test]
    fn test_refused_key_puts_the_clipboard_back_and_fails_without_waiting() {
        let (outcome, log) = run(Scene {
            key: Err("refused".to_string()),
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed("refused".to_string()));
        assert_eq!(log, steps(&["restore 7"]));
    }

    #[test]
    fn test_copy_made_meanwhile_stays_and_the_paste_counts() {
        let (outcome, _) = run(Scene {
            restore: Restore::ChangedSince,
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Pasted);
    }

    #[test]
    fn test_encrypted_text_left_in_the_clipboard_is_cleared_later() {
        for read in [true, false] {
            let (outcome, log) = run(Scene {
                restore: Restore::TextLeft,
                secret: true,
                read,
                ..Scene::default()
            });
            assert!(matches!(outcome, PasteOutcome::Failed(_)), "{outcome:?}");
            assert_eq!(
                log[log.len() - 2..],
                ["restore 7".to_string(), "clear later 7".to_string()]
            );
        }
    }

    #[test]
    fn test_failed_restore_fails_and_only_encrypted_text_is_cleared() {
        for (restore, secret) in [
            (Restore::TextLeft, false),
            (Restore::Lost, false),
            (Restore::Lost, true),
        ] {
            let (outcome, log) = run(Scene {
                restore,
                secret,
                ..Scene::default()
            });
            assert_eq!(outcome, PasteOutcome::Failed(NOT_RESTORED.to_string()));
            assert_eq!(log.last().map(String::as_str), Some("restore 7"));
        }
    }

    // ── Enter after the paste (Ctrl+Shift+Enter, TASK-62) ──

    fn run_then_enter(scene: Scene) -> (PasteOutcome, Vec<String>) {
        run(Scene {
            then_enter: true,
            ..scene
        })
    }

    /// The steps of Ctrl+Shift+Enter up to Ctrl+V: the keyboard is noted right before it.
    fn steps_then_enter(rest: &[&str]) -> Vec<String> {
        UP_TO_THE_KEY[..3]
            .iter()
            .chain(&["keyboard", "Ctrl+V"])
            .chain(rest)
            .map(|step| step.to_string())
            .collect()
    }

    /// After the read and its margin, and before the restore; the keys and the window are looked
    /// at again right before it.
    #[test]
    fn test_enter_comes_after_the_read_and_before_the_restore() {
        let (outcome, log) = run_then_enter(Scene::default());
        assert_eq!(outcome, PasteOutcome::Pasted);
        assert_eq!(
            log,
            steps_then_enter(&[
                "wait for read 2s",
                "pause 200ms",
                "modifiers 2s",
                "keyboard",
                "Enter",
                "restore 7",
            ])
        );
    }

    #[test]
    fn test_no_enter_when_the_target_did_not_read() {
        let (outcome, log) = run_then_enter(Scene {
            read: false,
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(NOT_READ.to_string()));
        assert_eq!(log, steps_then_enter(&["wait for read 2s", "restore 7"]));
    }

    #[test]
    fn test_no_enter_when_ctrl_v_was_refused() {
        let (outcome, log) = run_then_enter(Scene {
            key: Err("refused".to_string()),
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed("refused".to_string()));
        assert_eq!(log, steps_then_enter(&["restore 7"]));
    }

    #[test]
    fn test_no_enter_while_a_modifier_key_stays_down() {
        let (outcome, log) = run_then_enter(Scene {
            modifiers_released_at_enter: false,
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(KEYS_HELD.to_string()));
        assert_eq!(
            log,
            steps_then_enter(&[
                "wait for read 2s",
                "pause 200ms",
                "modifiers 2s",
                "restore 7"
            ])
        );
    }

    #[test]
    fn test_no_enter_once_the_keyboard_has_moved() {
        for moved in [
            // Another window in front.
            KeyboardTarget {
                foreground: 12,
                focus: 11,
            },
            // Another field of the same window.
            KeyboardTarget {
                foreground: 10,
                focus: 13,
            },
            // No window in front.
            KeyboardTarget::default(),
        ] {
            let (outcome, log) = run_then_enter(Scene {
                keyboard_at_enter: moved,
                ..Scene::default()
            });
            assert_eq!(
                outcome,
                PasteOutcome::Failed(TARGET_CHANGED.to_string()),
                "{moved:?}"
            );
            assert_eq!(
                log,
                steps_then_enter(&[
                    "wait for read 2s",
                    "pause 200ms",
                    "modifiers 2s",
                    "keyboard",
                    "restore 7",
                ]),
                "{moved:?}"
            );
        }
    }

    /// Without a window in front at Ctrl+V nobody can tell where the text went.
    #[test]
    fn test_no_enter_without_a_window_in_front_at_ctrl_v() {
        let (outcome, log) = run_then_enter(Scene {
            keyboard_at_start: KeyboardTarget::default(),
            keyboard_at_enter: KeyboardTarget::default(),
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(TARGET_CHANGED.to_string()));
        assert!(!log.contains(&"Enter".to_string()), "{log:?}");
    }

    #[test]
    fn test_refused_enter_fails_after_the_restore() {
        let (outcome, log) = run_then_enter(Scene {
            enter: Err("Enter refused".to_string()),
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed("Enter refused".to_string()));
        assert_eq!(log[log.len() - 2..], ["Enter", "restore 7"]);
    }

    /// A failed restore is the failure reported, Enter or not: the user's clipboard is lost.
    #[test]
    fn test_failed_restore_after_the_enter_is_the_failure_reported() {
        for enter in [Ok(()), Err("Enter refused".to_string())] {
            let (outcome, _) = run_then_enter(Scene {
                restore: Restore::Lost,
                enter: enter.clone(),
                ..Scene::default()
            });
            assert_eq!(
                outcome,
                PasteOutcome::Failed(NOT_RESTORED.to_string()),
                "{enter:?}"
            );
        }
    }

    #[test]
    fn test_encrypted_text_left_after_the_enter_is_cleared_later() {
        let (outcome, log) = run_then_enter(Scene {
            restore: Restore::TextLeft,
            secret: true,
            ..Scene::default()
        });
        assert_eq!(outcome, PasteOutcome::Failed(NOT_RESTORED.to_string()));
        assert_eq!(
            log[log.len() - 3..],
            ["Enter", "restore 7", "clear later 7"]
        );
    }
}
