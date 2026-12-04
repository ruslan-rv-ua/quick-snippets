//! The clipboard copy of an encrypted snippet (TASK-58).
//!
//! Enter on an encrypted snippet puts its text in the clipboard together with four marks, each a
//! clipboard format of its own with a DWORD of 0 as its data:
//!
//! - `ExcludeClipboardContentFromMonitorProcessing`: clipboard monitors leave the copy alone;
//! - `CanIncludeInClipboardHistory` = 0: the copy stays out of clipboard history (Win+V);
//! - `CanUploadToCloudClipboard` = 0: the copy is not synced to the user's other devices;
//! - `Clipboard Viewer Ignore`: the older sign that many clipboard managers follow.
//!
//! The marks and the text are written in one opening of the clipboard, the marks first. Windows
//! lets a second program open the clipboard while it is being written when neither gives a window
//! (measured in TASK-58), and a program that reads it in the middle must never find the text
//! without the marks. arboard, behind tauri-plugin-clipboard-manager, writes only the first three
//! marks and writes them after the text; hence this module of its own. Plain snippets still go
//! through the plugin: no marks, never cleared.
//!
//! After the time chosen in the settings (`clear_delay`) the clipboard is emptied, but only if it
//! still holds that copy. Windows counts every change of the clipboard
//! (`GetClipboardSequenceNumber`): a different count means that the user or another program has
//! copied something since, and that is left alone. A clipboard that another program holds open,
//! or that gives no count (no access, for example), is tried again with growing pauses for as long
//! as the app runs. At quit a clearing that still waits is done at once (`clear_now`).

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The names of the clipboard formats that mark a copy as private, in the order they are written,
/// all before the text.
pub const SECRET_MARKS: [&str; 4] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
    "Clipboard Viewer Ignore",
];

/// The choices of "Clear the clipboard after copying an encrypted snippet", in seconds: never,
/// after 30 seconds, after 1 minute, after 5 minutes. The settings dialog offers the same ones
/// (src/components/SettingsModal.tsx): change them together.
pub const CLEAR_AFTER_CHOICES_SECS: [u64; 4] = [0, 30, 60, 300];

/// The default choice, after 1 minute; settings files from before the setting existed get it too
/// (the user's decision of 2026-12-04 in TASK-58).
pub const DEFAULT_CLEAR_AFTER_SECS: u64 = 60;

/// How long after a copy the clipboard is cleared for the setting's value `secs`; `None` for
/// never. A value that is not one of the choices (a settings file changed by hand) counts as the
/// default, as in the settings dialog.
pub fn clear_delay(secs: u64) -> Option<Duration> {
    let secs = if CLEAR_AFTER_CHOICES_SECS.contains(&secs) {
        secs
    } else {
        DEFAULT_CLEAR_AFTER_SECS
    };
    (secs > 0).then_some(Duration::from_secs(secs))
}

/// What a clearing found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearOutcome {
    /// The clipboard held the copy and is empty now.
    Cleared,
    /// Something else has been copied since: the clipboard is left alone.
    Changed,
    /// The clipboard could not be opened or gave no count: try again later.
    Busy,
}

/// The clipboard as `SecretCopies` uses it: `SystemClipboard` is the one of Windows; the tests
/// use one in memory.
pub trait SecretClipboard: Send + Sync + 'static {
    /// Puts `text` in the clipboard with the `SECRET_MARKS`, the marks first, all in one opening
    /// of the clipboard. Returns the clipboard's sequence number right after the copy, or `None`
    /// when there is no telling later whether the clipboard still holds it (the copy is then not
    /// cleared). After an error the clipboard holds no part of the text.
    fn write(&self, text: &str) -> Result<Option<u32>, String>;

    /// Empties the clipboard if it still holds the copy that `write` gave `seq` for.
    fn clear_if_unchanged(&self, seq: u32) -> ClearOutcome;
}

/// The pauses of `SecretCopies`; the tests use short ones.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    /// The pause before a busy clipboard is tried again. It doubles with every try, up to
    /// `retry_max`.
    pub retry_first: Duration,
    pub retry_max: Duration,
    /// At quit: how many times a busy clipboard is tried, and the pause between the tries. The
    /// app waits for them before it ends, so they are few and short.
    pub quit_tries: u32,
    pub quit_pause: Duration,
}

impl Timing {
    /// The pauses of the app: at quit a busy clipboard delays the end by half a second at most.
    pub const APP: Timing = Timing {
        retry_first: Duration::from_millis(250),
        retry_max: Duration::from_secs(10),
        quit_tries: 10,
        quit_pause: Duration::from_millis(50),
    };
}

/// A clearing that waits for its time.
#[derive(Clone, Copy, Debug)]
struct Pending {
    /// The clipboard's sequence number right after the copy.
    seq: u32,
    /// When to clear, or to try again.
    due: Instant,
    /// The pause before the next try if this one finds the clipboard busy.
    retry: Duration,
}

#[derive(Default)]
struct State {
    pending: Option<Pending>,
    /// Whether the worker thread runs.
    worker: bool,
}

/// The copies of encrypted snippets and their clearing. At most one clearing waits, that of the
/// latest copy: an earlier copy is no longer in the clipboard anyway. A worker thread waits for it
/// while there is one, and ends when there is none.
pub struct SecretCopies<C: SecretClipboard> {
    clipboard: C,
    timing: Timing,
    state: Mutex<State>,
    /// Wakes the worker when the waiting clearing changes.
    changed: Condvar,
}

impl<C: SecretClipboard> SecretCopies<C> {
    pub fn new(clipboard: C, timing: Timing) -> Arc<Self> {
        Arc::new(SecretCopies {
            clipboard,
            timing,
            state: Mutex::new(State::default()),
            changed: Condvar::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Every change of the state is complete when it is stored, so a panic elsewhere while
        // the lock was held leaves nothing half-done.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts `text` in the clipboard, marked as private, and clears it after `clear_after`
    /// (`None`: never). The clearing of an earlier copy is dropped: the clipboard no longer holds
    /// that copy. When the write fails, the earlier clearing stays as it was.
    pub fn copy(self: &Arc<Self>, text: &str, clear_after: Option<Duration>) -> Result<(), String> {
        // Held during the write, so the worker never empties the clipboard between the write and
        // the new clearing.
        let mut state = self.lock();
        let seq = self.clipboard.write(text)?;
        state.pending = match (seq, clear_after) {
            (Some(seq), Some(after)) => Some(Pending {
                seq,
                due: Instant::now() + after,
                retry: self.timing.retry_first,
            }),
            _ => None,
        };
        if state.pending.is_some() && !state.worker {
            state.worker = self.start_worker();
        }
        self.changed.notify_all();
        Ok(())
    }

    /// Starts the worker thread. `false` when Windows refuses a thread: the copy then waits for
    /// the next copy, which tries again, or for the quit.
    fn start_worker(self: &Arc<Self>) -> bool {
        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name("clipboard-clearing".to_string())
            .spawn(move || this.work())
            .is_ok()
    }

    /// The worker thread: waits for the time of the clearing, clears, and ends when no clearing
    /// waits.
    fn work(self: Arc<Self>) {
        let mut state = self.lock();
        while let Some(pending) = state.pending {
            let now = Instant::now();
            if now < pending.due {
                state = match self.changed.wait_timeout(state, pending.due - now) {
                    Ok((state, _)) => state,
                    Err(e) => e.into_inner().0,
                };
                continue;
            }
            state.pending = match self.clipboard.clear_if_unchanged(pending.seq) {
                ClearOutcome::Cleared | ClearOutcome::Changed => None,
                ClearOutcome::Busy => Some(Pending {
                    due: Instant::now() + pending.retry,
                    retry: (pending.retry * 2).min(self.timing.retry_max),
                    ..pending
                }),
            };
        }
        state.worker = false;
    }

    /// At quit: a clearing that still waits is done now. A busy clipboard is tried
    /// `Timing::quit_tries` times; after that the app ends anyway, and the copy stays.
    pub fn clear_now(&self) {
        let mut state = self.lock();
        let Some(pending) = state.pending.take() else {
            return;
        };
        // The worker finds nothing to wait for and ends.
        self.changed.notify_all();
        for attempt in 1..=self.timing.quit_tries {
            if self.clipboard.clear_if_unchanged(pending.seq) != ClearOutcome::Busy {
                return;
            }
            if attempt < self.timing.quit_tries {
                std::thread::sleep(self.timing.quit_pause);
            }
        }
    }
}

#[cfg(test)]
impl<C: SecretClipboard> SecretCopies<C> {
    /// Waits until no clearing waits and the worker thread has ended; after 10 s the test fails
    /// instead of hanging.
    fn wait_until_idle(&self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            {
                let state = self.lock();
                if state.pending.is_none() && !state.worker {
                    return;
                }
            }
            assert!(Instant::now() < deadline, "the clearing did not end");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

pub use system::SystemClipboard;

#[cfg(target_os = "windows")]
mod system {
    use super::{ClearOutcome, SecretClipboard, SECRET_MARKS};
    use std::time::Duration;
    use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardSequenceNumber, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use zeroize::Zeroize;

    /// `CF_UNICODETEXT`: text in UTF-16, ended by a 0.
    const CF_UNICODETEXT: u32 = 13;

    /// How many times a copy tries to open a clipboard that another program holds open, and the
    /// pause between the tries.
    const OPEN_TRIES: u32 = 10;
    const OPEN_PAUSE: Duration = Duration::from_millis(10);

    /// The error of a copy when the clipboard stays held by another program. The window shows
    /// it after "Could not copy the snippet", as it shows the reasons Windows gives.
    const CLIPBOARD_BUSY: &str = "The clipboard is in use by another program";

    /// The clipboard of the window station the app runs in: the user's clipboard.
    pub struct SystemClipboard;

    /// The clipboard, opened by this thread without an owner window (as arboard opens it); closed
    /// when dropped.
    struct Opened;

    impl Opened {
        /// Opens the clipboard; `tries` times, `pause` apart, while another program holds it.
        fn open(tries: u32, pause: Duration) -> Option<Opened> {
            for attempt in 1..=tries {
                if unsafe { OpenClipboard(0) } != 0 {
                    return Some(Opened);
                }
                if attempt < tries {
                    std::thread::sleep(pause);
                }
            }
            None
        }
    }

    impl Drop for Opened {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    /// The number of the clipboard format called `name`; the first program that asks for a name
    /// registers it.
    fn format_id(name: &str) -> Result<u32, String> {
        let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        match unsafe { RegisterClipboardFormatW(wide.as_ptr()) } {
            0 => Err(format!(
                "RegisterClipboardFormatW failed: {}",
                std::io::Error::last_os_error()
            )),
            id => Ok(id),
        }
    }

    /// A new movable block of global memory, the form the clipboard takes, of `size` bytes that
    /// `fill` writes.
    fn global_block(size: usize, fill: impl FnOnce(&mut [u8])) -> Result<HGLOBAL, String> {
        unsafe {
            let block = GlobalAlloc(GMEM_MOVEABLE, size);
            if block.is_null() {
                return Err(format!(
                    "GlobalAlloc failed: {}",
                    std::io::Error::last_os_error()
                ));
            }
            let data = GlobalLock(block).cast::<u8>();
            if data.is_null() {
                let err = std::io::Error::last_os_error();
                GlobalFree(block);
                return Err(format!("GlobalLock failed: {err}"));
            }
            fill(std::slice::from_raw_parts_mut(data, size));
            GlobalUnlock(block);
            Ok(block)
        }
    }

    /// Erases a block of global memory and frees it.
    fn wipe_and_free(block: HGLOBAL) {
        unsafe {
            let size = GlobalSize(block);
            let data = GlobalLock(block).cast::<u8>();
            if !data.is_null() {
                std::slice::from_raw_parts_mut(data, size).zeroize();
                GlobalUnlock(block);
            }
            GlobalFree(block);
        }
    }

    /// Hands `block` to the opened clipboard as `format`; from then on it belongs to Windows. A
    /// block the clipboard refuses is erased and freed here.
    fn set(format: u32, block: HGLOBAL) -> Result<(), String> {
        if unsafe { SetClipboardData(format, block as HANDLE) } != 0 {
            return Ok(());
        }
        let err = std::io::Error::last_os_error();
        wipe_and_free(block);
        Err(format!("SetClipboardData failed: {err}"))
    }

    /// Empties the opened clipboard and writes `marks`, then `text`. When a step after the
    /// emptying fails, the clipboard is emptied again: no text without its marks.
    fn put(marks: &[u32], text: &str) -> Result<(), String> {
        if unsafe { EmptyClipboard() } == 0 {
            return Err(format!(
                "EmptyClipboard failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let written = put_into_empty(marks, text);
        if written.is_err() {
            unsafe { EmptyClipboard() };
        }
        written
    }

    fn put_into_empty(marks: &[u32], text: &str) -> Result<(), String> {
        for &mark in marks {
            set(mark, global_block(4, |data| data.fill(0))?)?;
        }
        // Encoded straight into the clipboard's block: no other copy of the text is left behind.
        let units = text.encode_utf16().count() + 1;
        let block = global_block(units * 2, |data| {
            let (pairs, _) = data.as_chunks_mut::<2>();
            for (pair, unit) in pairs.iter_mut().zip(text.encode_utf16().chain(Some(0))) {
                *pair = unit.to_le_bytes();
            }
        })?;
        set(CF_UNICODETEXT, block)
    }

    /// The clipboard's sequence number after a write, if it still holds the copy: its text and
    /// its last mark are there, and the number did not change while this looked. `None`
    /// otherwise: another program has copied something in the meantime, or there is no count.
    fn current_copy(last_mark: u32) -> Option<u32> {
        unsafe {
            let seq = GetClipboardSequenceNumber();
            let ours = seq != 0
                && IsClipboardFormatAvailable(last_mark) != 0
                && IsClipboardFormatAvailable(CF_UNICODETEXT) != 0
                && GetClipboardSequenceNumber() == seq;
            ours.then_some(seq)
        }
    }

    impl SecretClipboard for SystemClipboard {
        fn write(&self, text: &str) -> Result<Option<u32>, String> {
            let mut marks = [0u32; SECRET_MARKS.len()];
            for (id, name) in marks.iter_mut().zip(SECRET_MARKS) {
                *id = format_id(name)?;
            }
            let opened =
                Opened::open(OPEN_TRIES, OPEN_PAUSE).ok_or_else(|| CLIPBOARD_BUSY.to_string())?;
            let written = put(&marks, text);
            // The count goes on rising while the clipboard closes (Windows adds the forms it
            // can make of the text), so it is read after the closing.
            drop(opened);
            written?;
            let [.., last_mark] = marks;
            Ok(current_copy(last_mark))
        }

        fn clear_if_unchanged(&self, seq: u32) -> ClearOutcome {
            // 0: no count, for example without access to the clipboard. Nothing is known then.
            match unsafe { GetClipboardSequenceNumber() } {
                0 => return ClearOutcome::Busy,
                now if now != seq => return ClearOutcome::Changed,
                _ => {}
            }
            let Some(_opened) = Opened::open(1, Duration::ZERO) else {
                return ClearOutcome::Busy;
            };
            // Once more with the clipboard open, right before it is emptied.
            match unsafe { GetClipboardSequenceNumber() } {
                0 => ClearOutcome::Busy,
                now if now != seq => ClearOutcome::Changed,
                _ => {
                    if unsafe { EmptyClipboard() } == 0 {
                        ClearOutcome::Busy
                    } else {
                        ClearOutcome::Cleared
                    }
                }
            }
        }
    }

    // ── Tests on a clipboard of Windows, never the user's ──────────────────────────────────────

    #[cfg(test)]
    mod tests {
        use super::super::{SecretCopies, Timing};
        use super::*;
        use std::sync::{Mutex, MutexGuard};
        use windows_sys::Win32::System::DataExchange::{EnumClipboardFormats, GetClipboardData};
        use windows_sys::Win32::System::StationsAndDesktops::{
            CloseWindowStation, CreateWindowStationW, GetProcessWindowStation,
            GetUserObjectInformationW, SetProcessWindowStation, HWINSTA, UOI_NAME,
        };

        /// All access rights to a window station.
        const WINSTA_ALL_ACCESS: u32 = 0x37F;

        /// The interactive window station: the user's clipboard is the one of this window
        /// station.
        const USER_WINDOW_STATION: &str = "WinSta0";

        static ONE_STATION_AT_A_TIME: Mutex<()> = Mutex::new(());

        /// Moves this process, while it lives, to the window station that Windows keeps for the
        /// programs of this logon session that have no desktop (`Service-0x…$`; a program of the
        /// user may not create a window station with a name of its own). Every window station
        /// has a clipboard of its own, and the user's is the one of `WinSta0`: the tests write to
        /// the other one and empty it again, never the user's. When dropped, the process goes
        /// back to its own window station. Tests that start worker threads run them to the end
        /// before they drop it.
        struct PrivateWindowStation {
            original: HWINSTA,
            own: HWINSTA,
            /// Set once the checks have shown that the process is out of the user's window
            /// station.
            checked: bool,
            _one_at_a_time: MutexGuard<'static, ()>,
        }

        /// The name of a window station.
        fn station_name(station: HWINSTA) -> String {
            let mut name = [0u16; 256];
            let mut needed = 0u32;
            let read = unsafe {
                GetUserObjectInformationW(
                    station,
                    UOI_NAME,
                    name.as_mut_ptr().cast(),
                    std::mem::size_of_val(&name) as u32,
                    &mut needed,
                )
            };
            assert_ne!(
                read,
                0,
                "GetUserObjectInformationW failed: {}",
                std::io::Error::last_os_error()
            );
            let end = name
                .iter()
                .position(|&unit| unit == 0)
                .unwrap_or(name.len());
            String::from_utf16_lossy(&name[..end])
        }

        impl PrivateWindowStation {
            fn enter() -> Self {
                let one_at_a_time = ONE_STATION_AT_A_TIME
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let original = unsafe { GetProcessWindowStation() };
                // Without a name: the window station of this logon session's programs without
                // a desktop, which the first program that asks creates.
                let own = unsafe {
                    CreateWindowStationW(std::ptr::null(), 0, WINSTA_ALL_ACCESS, std::ptr::null())
                };
                assert_ne!(
                    own,
                    0,
                    "CreateWindowStationW failed: {}",
                    std::io::Error::last_os_error()
                );
                // From here on a failing check moves the process back (Drop).
                let mut station = PrivateWindowStation {
                    original,
                    own,
                    checked: false,
                    _one_at_a_time: one_at_a_time,
                };
                assert_ne!(
                    unsafe { SetProcessWindowStation(own) },
                    0,
                    "SetProcessWindowStation failed: {}",
                    std::io::Error::last_os_error()
                );
                // Checked before anything is written. The clipboard is the one of the process's
                // window station, whatever this thread did before (measured in TASK-58).
                assert_eq!(unsafe { GetProcessWindowStation() }, own);
                let name = station_name(own);
                assert!(
                    !name.eq_ignore_ascii_case(USER_WINDOW_STATION),
                    "{name}: the user's window station, no test writes to its clipboard"
                );
                station.checked = true;
                station
            }
        }

        impl Drop for PrivateWindowStation {
            fn drop(&mut self) {
                unsafe {
                    // Nothing of a test stays in that clipboard.
                    if self.checked && OpenClipboard(0) != 0 {
                        EmptyClipboard();
                        CloseClipboard();
                    }
                    SetProcessWindowStation(self.original);
                    CloseWindowStation(self.own);
                }
            }
        }

        fn mark_ids() -> Vec<u32> {
            SECRET_MARKS
                .into_iter()
                .map(|name| format_id(name).unwrap())
                .collect()
        }

        /// The formats in the clipboard, in the order they were written; the forms Windows makes
        /// of the text come after them.
        fn formats_in_clipboard() -> Vec<u32> {
            let _opened = Opened::open(1, Duration::ZERO).expect("the clipboard opens");
            let mut formats = Vec::new();
            let mut format = 0;
            loop {
                format = unsafe { EnumClipboardFormats(format) };
                if format == 0 {
                    return formats;
                }
                formats.push(format);
            }
        }

        /// The data of `format` in the clipboard, as bytes; `None` without such data.
        fn data_in_clipboard(format: u32) -> Option<Vec<u8>> {
            let _opened = Opened::open(1, Duration::ZERO).expect("the clipboard opens");
            unsafe {
                let handle = GetClipboardData(format);
                if handle == 0 {
                    return None;
                }
                let block = handle as HGLOBAL;
                let size = GlobalSize(block);
                let data = GlobalLock(block).cast::<u8>();
                assert!(!data.is_null(), "GlobalLock failed");
                let bytes = std::slice::from_raw_parts(data, size).to_vec();
                GlobalUnlock(block);
                Some(bytes)
            }
        }

        fn text_in_clipboard() -> Option<String> {
            let bytes = data_in_clipboard(CF_UNICODETEXT)?;
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&pair| u16::from_le_bytes(pair))
                .take_while(|&unit| unit != 0)
                .collect();
            Some(String::from_utf16(&units).expect("UTF-16"))
        }

        /// What another program does when it copies `text`: the clipboard holds only that text.
        fn copy_as_another_program(text: &str) {
            let _opened = Opened::open(1, Duration::ZERO).expect("the clipboard opens");
            put(&[], text).unwrap();
        }

        /// Two lines with Cyrillic letters, an emoji (two UTF-16 units) and a tab.
        const SECRET: &str = "Пароль: секрет 456 😀\r\nдругий рядок\tкінець";

        #[test]
        fn test_write_puts_the_four_marks_first_then_the_text() {
            let _station = PrivateWindowStation::enter();
            let seq = SystemClipboard
                .write(SECRET)
                .unwrap()
                .expect("the clipboard holds the copy");
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, seq);

            let marks = mark_ids();
            let formats = formats_in_clipboard();
            assert_eq!(
                formats[..5],
                [marks[0], marks[1], marks[2], marks[3], CF_UNICODETEXT],
                "{formats:?}"
            );
            for mark in marks {
                let data = data_in_clipboard(mark).expect("the mark has data");
                assert!(data.len() >= 4 && data[..4] == [0, 0, 0, 0], "{data:?}");
            }
            assert_eq!(text_in_clipboard().as_deref(), Some(SECRET));
            // Reading changes nothing that a clearing compares.
            assert_eq!(unsafe { GetClipboardSequenceNumber() }, seq);
        }

        #[test]
        fn test_write_of_the_largest_encrypted_snippet() {
            let _station = PrivateWindowStation::enter();
            // 49,105 bytes of UTF-8 (MAX_ENCRYPTED_CONTENT_LENGTH in commands.rs).
            let text = format!("{}x", "я".repeat(24_552));
            assert_eq!(text.len(), 49_105);
            SystemClipboard.write(&text).unwrap().unwrap();
            assert_eq!(text_in_clipboard().as_deref(), Some(text.as_str()));
        }

        #[test]
        fn test_clear_empties_the_clipboard_that_still_holds_the_copy() {
            let _station = PrivateWindowStation::enter();
            let seq = SystemClipboard.write(SECRET).unwrap().unwrap();
            assert_eq!(
                SystemClipboard.clear_if_unchanged(seq),
                ClearOutcome::Cleared
            );
            assert_eq!(formats_in_clipboard(), Vec::<u32>::new());
            // Emptying is a change of its own: a second clearing finds nothing of the copy.
            assert_eq!(
                SystemClipboard.clear_if_unchanged(seq),
                ClearOutcome::Changed
            );
        }

        #[test]
        fn test_clear_leaves_a_later_copy_of_another_program_alone() {
            let _station = PrivateWindowStation::enter();
            let seq = SystemClipboard.write(SECRET).unwrap().unwrap();
            copy_as_another_program("інший текст");
            assert_eq!(
                SystemClipboard.clear_if_unchanged(seq),
                ClearOutcome::Changed
            );
            assert_eq!(text_in_clipboard().as_deref(), Some("інший текст"));
        }

        #[test]
        fn test_clear_of_an_earlier_copy_leaves_the_later_one_alone() {
            let _station = PrivateWindowStation::enter();
            let first = SystemClipboard.write("перший").unwrap().unwrap();
            let second = SystemClipboard.write("другий").unwrap().unwrap();
            assert_ne!(first, second);
            assert_eq!(
                SystemClipboard.clear_if_unchanged(first),
                ClearOutcome::Changed
            );
            assert_eq!(text_in_clipboard().as_deref(), Some("другий"));
            assert_eq!(
                SystemClipboard.clear_if_unchanged(second),
                ClearOutcome::Cleared
            );
        }

        /// The quit (`RunEvent::Exit` in lib.rs) on a clipboard of Windows: a copy whose clearing
        /// waits is cleared at once.
        #[test]
        fn test_quit_empties_a_copy_whose_clearing_waits() {
            let _station = PrivateWindowStation::enter();
            let copies = SecretCopies::new(SystemClipboard, Timing::APP);
            copies
                .copy(SECRET, Some(Duration::from_secs(3600)))
                .unwrap();
            assert_eq!(text_in_clipboard().as_deref(), Some(SECRET));
            copies.clear_now();
            assert_eq!(formats_in_clipboard(), Vec::<u32>::new());
            copies.wait_until_idle();
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod system {
    use super::{ClearOutcome, SecretClipboard};

    /// The app runs on Windows only; elsewhere nothing is copied.
    pub struct SystemClipboard;

    impl SecretClipboard for SystemClipboard {
        fn write(&self, _text: &str) -> Result<Option<u32>, String> {
            Err("The clipboard is available on Windows only".to_string())
        }

        fn clear_if_unchanged(&self, _seq: u32) -> ClearOutcome {
            ClearOutcome::Changed
        }
    }
}

// ── Tests of the clearing, on a clipboard in memory ────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Short pauses: a test waits milliseconds where the app waits seconds.
    const FAST: Timing = Timing {
        retry_first: Duration::from_millis(5),
        retry_max: Duration::from_millis(20),
        quit_tries: 3,
        quit_pause: Duration::from_millis(1),
    };

    const HOUR: Duration = Duration::from_secs(3600);

    const REFUSED: &str = "The clipboard is in use by another program";

    #[derive(Default)]
    struct Memory {
        /// Grows with every change of the clipboard, as the sequence number of Windows.
        seq: u32,
        text: Option<String>,
        /// How many of the next clearings find the clipboard busy.
        busy: u32,
        /// The next write fails.
        refuse_write: bool,
        /// Writes give no sequence number.
        no_sequence: bool,
        /// What happened, in order, and when.
        log: Vec<(String, Instant)>,
    }

    /// A clipboard in memory that records what happens to it.
    #[derive(Default)]
    struct MemoryClipboard(Mutex<Memory>);

    impl MemoryClipboard {
        fn memory(&self) -> MutexGuard<'_, Memory> {
            self.0.lock().unwrap()
        }

        /// The user or another program copies `text`.
        fn copy_elsewhere(&self, text: &str) {
            let mut memory = self.memory();
            memory.seq += 1;
            memory.text = Some(text.to_string());
            memory.log.push((format!("other:{text}"), Instant::now()));
        }

        fn text(&self) -> Option<String> {
            self.memory().text.clone()
        }

        /// What happened: "write:<text>", "refused:<text>", "other:<text>", "clear:<outcome>".
        fn steps(&self) -> Vec<String> {
            self.memory()
                .log
                .iter()
                .map(|(step, _)| step.clone())
                .collect()
        }

        /// When the clearings were tried.
        fn clearing_times(&self) -> Vec<Instant> {
            self.memory()
                .log
                .iter()
                .filter(|(step, _)| step.starts_with("clear:"))
                .map(|&(_, time)| time)
                .collect()
        }
    }

    impl SecretClipboard for Arc<MemoryClipboard> {
        fn write(&self, text: &str) -> Result<Option<u32>, String> {
            let mut memory = self.memory();
            if std::mem::take(&mut memory.refuse_write) {
                memory.log.push((format!("refused:{text}"), Instant::now()));
                return Err(REFUSED.to_string());
            }
            memory.seq += 1;
            memory.text = Some(text.to_string());
            memory.log.push((format!("write:{text}"), Instant::now()));
            Ok((!memory.no_sequence).then_some(memory.seq))
        }

        fn clear_if_unchanged(&self, seq: u32) -> ClearOutcome {
            let mut memory = self.memory();
            let outcome = if memory.busy > 0 {
                memory.busy -= 1;
                ClearOutcome::Busy
            } else if memory.seq != seq {
                ClearOutcome::Changed
            } else {
                memory.seq += 1;
                memory.text = None;
                ClearOutcome::Cleared
            };
            memory
                .log
                .push((format!("clear:{outcome:?}"), Instant::now()));
            outcome
        }
    }

    type Copies = SecretCopies<Arc<MemoryClipboard>>;

    fn fixture() -> (Arc<MemoryClipboard>, Arc<Copies>) {
        let clipboard = Arc::new(MemoryClipboard::default());
        (Arc::clone(&clipboard), SecretCopies::new(clipboard, FAST))
    }

    // ── The setting ──

    #[test]
    fn test_clear_delay_of_every_choice() {
        assert_eq!(clear_delay(0), None);
        assert_eq!(clear_delay(30), Some(Duration::from_secs(30)));
        assert_eq!(clear_delay(60), Some(Duration::from_secs(60)));
        assert_eq!(clear_delay(300), Some(Duration::from_secs(300)));
        assert_eq!(DEFAULT_CLEAR_AFTER_SECS, 60);
    }

    #[test]
    fn test_clear_delay_of_a_value_that_is_no_choice_is_one_minute() {
        for secs in [1, 29, 45, 120, 3600, u64::MAX] {
            assert_eq!(clear_delay(secs), Some(Duration::from_secs(60)), "{secs}");
        }
    }

    // ── The clearing ──

    #[test]
    fn test_copy_is_cleared_when_its_time_is_up() {
        let (clipboard, copies) = fixture();
        copies.copy("секрет", Some(ms(30))).unwrap();
        assert_eq!(clipboard.text().as_deref(), Some("секрет"));
        copies.wait_until_idle();
        assert_eq!(clipboard.text(), None);
        assert_eq!(clipboard.steps(), ["write:секрет", "clear:Cleared"]);
        let log = clipboard.memory().log.clone();
        assert!(log[1].1 - log[0].1 >= ms(30), "cleared before its time");
    }

    #[test]
    fn test_copy_of_another_program_since_is_left_alone() {
        let (clipboard, copies) = fixture();
        copies.copy("секрет", Some(ms(30))).unwrap();
        clipboard.copy_elsewhere("інше");
        copies.wait_until_idle();
        assert_eq!(clipboard.text().as_deref(), Some("інше"));
        assert_eq!(
            clipboard.steps(),
            ["write:секрет", "other:інше", "clear:Changed"]
        );
    }

    #[test]
    fn test_busy_clipboard_is_tried_again_with_growing_pauses() {
        let (clipboard, copies) = fixture();
        clipboard.memory().busy = 4;
        copies.copy("секрет", Some(ms(1))).unwrap();
        copies.wait_until_idle();
        assert_eq!(clipboard.text(), None);
        assert_eq!(
            clipboard.steps(),
            [
                "write:секрет",
                "clear:Busy",
                "clear:Busy",
                "clear:Busy",
                "clear:Busy",
                "clear:Cleared"
            ]
        );
        // 5 ms, doubled with every try, but never more than 20 ms.
        let times = clipboard.clearing_times();
        let pauses: Vec<Duration> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
        for (pause, least) in pauses.iter().zip([5, 10, 20, 20]) {
            assert!(*pause >= ms(least), "{pauses:?}");
        }
    }

    #[test]
    fn test_newer_copy_replaces_the_waiting_clearing() {
        let (clipboard, copies) = fixture();
        copies.copy("перший", Some(HOUR)).unwrap();
        copies.copy("другий", Some(ms(20))).unwrap();
        // With the first clearing still waiting, this would wait an hour.
        copies.wait_until_idle();
        assert_eq!(clipboard.text(), None);
        assert_eq!(
            clipboard.steps(),
            ["write:перший", "write:другий", "clear:Cleared"]
        );
    }

    #[test]
    fn test_newer_copy_with_never_drops_the_waiting_clearing() {
        let (clipboard, copies) = fixture();
        copies.copy("перший", Some(ms(20))).unwrap();
        copies.copy("другий", None).unwrap();
        copies.wait_until_idle();
        copies.clear_now();
        assert_eq!(clipboard.text().as_deref(), Some("другий"));
        assert_eq!(clipboard.steps(), ["write:перший", "write:другий"]);
    }

    #[test]
    fn test_copy_with_never_is_never_cleared() {
        let (clipboard, copies) = fixture();
        copies.copy("секрет", None).unwrap();
        copies.wait_until_idle();
        copies.clear_now();
        assert_eq!(clipboard.text().as_deref(), Some("секрет"));
        assert_eq!(clipboard.steps(), ["write:секрет"]);
    }

    #[test]
    fn test_failed_copy_keeps_the_waiting_clearing() {
        let (clipboard, copies) = fixture();
        copies.copy("перший", Some(ms(30))).unwrap();
        clipboard.memory().refuse_write = true;
        assert_eq!(copies.copy("другий", Some(HOUR)).unwrap_err(), REFUSED);
        copies.wait_until_idle();
        assert_eq!(clipboard.text(), None);
        assert_eq!(
            clipboard.steps(),
            ["write:перший", "refused:другий", "clear:Cleared"]
        );
    }

    #[test]
    fn test_copy_without_a_sequence_number_is_not_cleared() {
        let (clipboard, copies) = fixture();
        clipboard.memory().no_sequence = true;
        copies.copy("секрет", Some(ms(1))).unwrap();
        copies.wait_until_idle();
        copies.clear_now();
        assert_eq!(clipboard.steps(), ["write:секрет"]);
    }

    #[test]
    fn test_every_copy_gets_its_clearing() {
        let (clipboard, copies) = fixture();
        copies.copy("перший", Some(ms(5))).unwrap();
        copies.wait_until_idle();
        copies.copy("другий", Some(ms(5))).unwrap();
        copies.wait_until_idle();
        assert_eq!(
            clipboard.steps(),
            [
                "write:перший",
                "clear:Cleared",
                "write:другий",
                "clear:Cleared"
            ]
        );
    }

    // ── The quit ──

    #[test]
    fn test_quit_clears_a_waiting_copy_at_once() {
        let (clipboard, copies) = fixture();
        copies.copy("секрет", Some(HOUR)).unwrap();
        copies.clear_now();
        assert_eq!(clipboard.text(), None);
        copies.wait_until_idle();
        assert_eq!(clipboard.steps(), ["write:секрет", "clear:Cleared"]);
    }

    #[test]
    fn test_quit_tries_a_busy_clipboard_again() {
        let (clipboard, copies) = fixture();
        clipboard.memory().busy = 2;
        copies.copy("секрет", Some(HOUR)).unwrap();
        copies.clear_now();
        assert_eq!(clipboard.text(), None);
        assert_eq!(
            clipboard.steps(),
            ["write:секрет", "clear:Busy", "clear:Busy", "clear:Cleared"]
        );
    }

    /// The app has to end: after `quit_tries` tries the copy stays.
    #[test]
    fn test_quit_gives_up_on_a_clipboard_that_stays_busy() {
        let (clipboard, copies) = fixture();
        clipboard.memory().busy = 100;
        copies.copy("секрет", Some(HOUR)).unwrap();
        copies.clear_now();
        assert_eq!(
            clipboard.steps(),
            ["write:секрет", "clear:Busy", "clear:Busy", "clear:Busy"]
        );
        copies.wait_until_idle();
    }

    #[test]
    fn test_quit_leaves_a_later_copy_of_another_program_alone() {
        let (clipboard, copies) = fixture();
        copies.copy("секрет", Some(HOUR)).unwrap();
        clipboard.copy_elsewhere("інше");
        copies.clear_now();
        assert_eq!(clipboard.text().as_deref(), Some("інше"));
        assert_eq!(
            clipboard.steps(),
            ["write:секрет", "other:інше", "clear:Changed"]
        );
    }

    #[test]
    fn test_quit_without_a_waiting_clearing_does_nothing() {
        let (clipboard, copies) = fixture();
        copies.clear_now();
        assert_eq!(clipboard.steps(), Vec::<String>::new());
    }
}
