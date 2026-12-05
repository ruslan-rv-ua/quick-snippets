//! Tests only: a clipboard of Windows that is never the user's.
//!
//! Every window station has a clipboard of its own, and the user's is the one of `WinSta0`.
//! `PrivateWindowStation` moves the test process, while it lives, to the window station that
//! Windows keeps for the programs of this logon session that have no desktop (`Service-0x…$`; a
//! program of the user may not create a window station with a name of its own, measured in
//! TASK-58). The clipboard tests of `secret_clipboard` and `paste` write there and empty it
//! again, never the user's clipboard.
//!
//! A window, such as the owner window of a paste (TASK-59), needs a desktop: `spawn` runs code on
//! a new thread that belongs to a desktop the guard creates in that window station.
//!
//! The functions below it read and write that clipboard the way another program does: opened
//! without a window, every format a block of memory.

use std::sync::{Mutex, MutexGuard};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HANDLE, HGLOBAL};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
    GetClipboardSequenceNumber, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, CloseWindowStation, CreateDesktopW, CreateWindowStationW,
    GetProcessWindowStation, GetUserObjectInformationW, SetProcessWindowStation, SetThreadDesktop,
    HDESK, HWINSTA, UOI_NAME,
};

/// All access rights to a window station.
const WINSTA_ALL_ACCESS: u32 = 0x37F;

/// All access rights to a desktop (GENERIC_ALL).
const DESKTOP_ALL_ACCESS: u32 = 0x1000_0000;

/// The interactive window station: the user's clipboard is the one of this window station.
const USER_WINDOW_STATION: &str = "WinSta0";

/// One test at a time: the window station is the process's, and so is its clipboard.
static ONE_STATION_AT_A_TIME: Mutex<()> = Mutex::new(());

/// While it lives, the process is in a window station other than the user's. When dropped, the
/// clipboard of that window station is emptied and the process goes back to its own window
/// station. Tests that start threads run them to the end before they drop it.
pub(crate) struct PrivateWindowStation {
    original: HWINSTA,
    own: HWINSTA,
    /// A desktop in `own` for the threads of `spawn`; created at the first `spawn`.
    desktop: Mutex<HDESK>,
    /// Set once the checks have shown that the process is out of the user's window station.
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
    pub(crate) fn enter() -> Self {
        let one_at_a_time = ONE_STATION_AT_A_TIME
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let original = unsafe { GetProcessWindowStation() };
        // Without a name: the window station of this logon session's programs without a
        // desktop, which the first program that asks creates.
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
            desktop: Mutex::new(0),
            checked: false,
            _one_at_a_time: one_at_a_time,
        };
        assert_ne!(
            unsafe { SetProcessWindowStation(own) },
            0,
            "SetProcessWindowStation failed: {}",
            std::io::Error::last_os_error()
        );
        // Checked before anything is written. The clipboard is the one of the process's window
        // station, whatever this thread did before (measured in TASK-58).
        assert_eq!(unsafe { GetProcessWindowStation() }, own);
        let name = station_name(own);
        assert!(
            !name.eq_ignore_ascii_case(USER_WINDOW_STATION),
            "{name}: the user's window station, no test writes to its clipboard"
        );
        station.checked = true;
        station
    }

    /// The desktop of `spawn`, created in this window station at the first call.
    fn desktop(&self) -> HDESK {
        let mut desktop = self.desktop.lock().unwrap_or_else(|e| e.into_inner());
        if *desktop == 0 {
            let name: Vec<u16> = "QuickSnippetsTests".encode_utf16().chain(Some(0)).collect();
            *desktop = unsafe {
                CreateDesktopW(
                    name.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null(),
                    0,
                    DESKTOP_ALL_ACCESS,
                    std::ptr::null(),
                )
            };
            assert_ne!(
                *desktop,
                0,
                "CreateDesktopW failed: {}",
                std::io::Error::last_os_error()
            );
        }
        *desktop
    }

    /// A function that puts the thread that calls it on the desktop of this window station. It
    /// must be the first thing the thread does: a thread that has a window can no longer change
    /// its desktop. For threads that tested code starts by itself.
    pub(crate) fn thread_setup(&self) -> impl Fn() + Send + Sync + 'static {
        let desktop = self.desktop();
        move || {
            assert_ne!(
                unsafe { SetThreadDesktop(desktop) },
                0,
                "SetThreadDesktop failed: {}",
                std::io::Error::last_os_error()
            );
        }
    }

    /// Runs `f` on a new thread on the desktop of this window station, so that it may create
    /// windows. Join it before the guard drops.
    pub(crate) fn spawn<T: Send + 'static>(
        &self,
        f: impl FnOnce() -> T + Send + 'static,
    ) -> std::thread::JoinHandle<T> {
        let setup = self.thread_setup();
        std::thread::spawn(move || {
            setup();
            f()
        })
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
            let desktop = *self.desktop.lock().unwrap_or_else(|e| e.into_inner());
            if desktop != 0 {
                CloseDesktop(desktop);
            }
            CloseWindowStation(self.own);
        }
    }
}

// ── The clipboard as another program sees it ──────────────────────────────────────────────────

/// `CF_UNICODETEXT`: text in UTF-16, ended by a 0.
pub(crate) const CF_UNICODETEXT: u32 = 13;

/// The clipboard, opened by this thread without a window; closed when dropped. Waits up to a
/// second while another thread holds it open.
pub(crate) struct OpenedByTest;

impl OpenedByTest {
    pub(crate) fn open() -> OpenedByTest {
        for _ in 0..100 {
            if unsafe { OpenClipboard(0) } != 0 {
                return OpenedByTest;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!(
            "the clipboard does not open: {}",
            std::io::Error::last_os_error()
        );
    }
}

impl Drop for OpenedByTest {
    fn drop(&mut self) {
        unsafe { CloseClipboard() };
    }
}

/// The number of the clipboard format called `name`.
pub(crate) fn format_named(name: &str) -> u32 {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let id = unsafe { RegisterClipboardFormatW(wide.as_ptr()) };
    assert_ne!(id, 0, "RegisterClipboardFormatW failed");
    id
}

/// The clipboard's sequence number.
pub(crate) fn clipboard_sequence() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

/// The formats in the clipboard, in the order Windows lists them: those written, then the ones
/// Windows makes of them.
pub(crate) fn formats_in_clipboard() -> Vec<u32> {
    let _opened = OpenedByTest::open();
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
pub(crate) fn data_in_clipboard(format: u32) -> Option<Vec<u8>> {
    let _opened = OpenedByTest::open();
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

/// UTF-16 text in bytes up to its ending 0, as a string.
pub(crate) fn text_of(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16(&units).expect("UTF-16")
}

pub(crate) fn text_in_clipboard() -> Option<String> {
    data_in_clipboard(CF_UNICODETEXT).map(|bytes| text_of(&bytes))
}

/// `text` as CF_UNICODETEXT data: UTF-16 with its ending 0.
pub(crate) fn unicode_text(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(Some(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// A new movable block of global memory holding `bytes`.
pub(crate) fn block_of(bytes: &[u8]) -> HANDLE {
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
        assert!(!block.is_null(), "GlobalAlloc failed");
        let data = GlobalLock(block).cast::<u8>();
        assert!(!data.is_null(), "GlobalLock failed");
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), data, bytes.len());
        GlobalUnlock(block);
        block as HANDLE
    }
}

/// What another program does when it copies: the clipboard holds only `items`, each a block of
/// memory, written in this order.
pub(crate) fn copy_as_another_program(items: &[(u32, &[u8])]) {
    let _opened = OpenedByTest::open();
    unsafe {
        assert_ne!(EmptyClipboard(), 0, "EmptyClipboard failed");
        for &(format, bytes) in items {
            assert_ne!(
                SetClipboardData(format, block_of(bytes)),
                0,
                "SetClipboardData({format}) failed: {}",
                std::io::Error::last_os_error()
            );
        }
    }
}

/// Another program copies `text`: the clipboard holds only that text.
pub(crate) fn copy_text_as_another_program(text: &str) {
    copy_as_another_program(&[(CF_UNICODETEXT, &unicode_text(text))]);
}
