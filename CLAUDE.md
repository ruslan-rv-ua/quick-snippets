# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Development Environment

- OS: Windows (Native, not WSL)
- Shell: PowerShell / CMD
- Use PowerShell-compatible commands, not bash

## Project Overview

QuickSnippets is a portable Windows desktop app (Tauri 2 + React 19 + Rust) for managing and quickly accessing text snippets with optional AES-256-GCM encryption.

## Commands

```bash
# Development
npm run dev              # Vite dev server (frontend only)
npm run tauri dev        # Full Tauri dev build with hot reload

# Build
npm run build            # Frontend production build
npx tauri build --no-bundle  # Portable build (no installer); used in CI release

# Build (fast — larger exe, quick compile; uses release-fast Cargo profile)
just build-fast          # or: npm run tauri build -- -- --profile release-fast

# Testing
npm run test             # Frontend: Vitest (single run)
npm run test:watch       # Frontend: Vitest watch mode
npm run test:coverage    # Frontend: Vitest with v8 coverage
npm run test:rust        # Backend: cargo test --lib (single-threaded, required for SQLite)
npm run test:all         # Both frontend and backend tests

# Run a single frontend test file
npx vitest run src/hooks/__tests__/useSearchLogic.test.ts

# NVDA smoke test of the built release exe (~4 min, hands off; NVDA log level "input/output";
# see DEVELOPMENT.md)
just smoke               # scripts/smoke-nvda.ps1; report also in %TEMP%\quick-snippets-smoke-report.txt
just smoke-tray          # the same with the test copy started in the tray: the window must not appear
                         # at startup, and NVDA must read the first Ctrl+Alt+Space show

# Lint
npm run lint             # TypeScript strict noEmit + cargo clippy --all-targets -D warnings
                         # (Rust test code too; CI and the release run it, so a finding in a
                         # test stops them: fix it without weakening the test)

# Format (rustfmt's default style, no rustfmt.toml; TASK-48). Only `just final-checks` runs
# `cargo fmt --check`: npm run lint, CI and the release do not (their Rust has no rustfmt).
# Formatting-only commits go into .git-blame-ignore-revs (full hash, in a commit of its own).
just format              # cd src-tauri; cargo fmt
```

## Architecture

### Frontend → Backend Communication

All IPC calls go through [src/hooks/useIpc.ts](src/hooks/useIpc.ts), which wraps `invoke()` with typed signatures. Never call `invoke()` directly from components — add new commands to `useIpc.ts` first.

Key invariant: **plaintext for encrypted snippets never leaves the Rust backend**. When a snippet is encrypted, the frontend receives an empty `content` string. Decryption and clipboard copy happen atomically in `activate_snippet` on the Rust side. An encrypted snippet goes to the clipboard through `secret_clipboard.rs` (privacy marks, cleared after the time set in the settings), a plain one through the clipboard plugin as before (`activate_snippet_inner` picks the way). Enter (or a click) copies an encrypted snippet only while the setting `allow_encrypted_copy` is on (TASK-60; off by default, also for a settings file without it): `handleActivate` in `App.tsx` reads the settings at each press and, while it is off, shows a notice without a button (a toast) instead of the password dialog; `activate_snippet_inner` refuses such a copy too, before any decryption (`ENCRYPTED_COPY_OFF`, mirrored in `src/utils/errors.ts`). Auto-type (Shift+Enter) types an encrypted snippet, without the clipboard, unless the auto-type method is "paste" and `allow_encrypted_copy` is on (TASK-59: `AutotypeChoice::pastes` in paste.rs, decided in the backend from the settings in memory). Ctrl+Shift+Enter (TASK-62) does the same and then presses Enter, for single-line snippets only: for an encrypted one the backend checks that after decrypting and sends only the fixed text `MULTI_LINE` (mirrored in `src/utils/errors.ts`), so the frontend never learns anything of the text.

### State Flow

```
SearchBox → useSearchLogic (100ms debounce) → IPC searchSnippets → Rust search::search (as typed, then in the other installed layouts)
SearchBox (empty query) → useSearchLogic → IPC getSortedSnippets → Rust list_snippets_sorted
SnippetItem click / Enter → (encrypted: getSettings; password dialog only with allow_encrypted_copy, else a notice) → activateSnippet IPC → Rust decrypts + copies to clipboard
Shift+Enter → (encrypted: password dialog) → autotypeSnippet IPC → Rust decrypts, hides the window, types (autotype.rs) or pastes (paste.rs)
Ctrl+Shift+Enter → (encrypted: password dialog, PasswordAction 'autotypeEnter') → autotypeSnippetThenEnter IPC → Rust decrypts, refuses more than one line (MULTI_LINE → a notice, window stays), hides the window, types or pastes, then presses Enter
```

App-level state lives in [src/App.tsx](src/App.tsx) via `useSnippets`, `useSearchLogic`, `useAppModals`, `useKeyboard`, `useWindowHiding`, and `useToast` hooks. Context providers (`ThemeContext`, `LanguageContext`) wrap the app for theme and i18n.

### Backend Modules

| File | Responsibility |
|------|---------------|
| [src-tauri/src/commands.rs](src-tauri/src/commands.rs) | `AppState` definition + all `#[tauri::command]` IPC handlers |
| [src-tauri/src/db.rs](src-tauri/src/db.rs) | SQLite CRUD (`snippets` table; `title` has UNIQUE constraint); `last_used_at` column with migration via `PRAGMA user_version`; opening at start-up (`open_db_or_ask`): a damaged file is renamed to `snippets-damaged-<date-time>.db` next to it, never deleted; any other error only offers to try again. Then `rescue_if_damaged` runs `PRAGMA quick_check` (opening reads only the header and the schema): on damage inside, Yes copies every readable snippet (`copy_readable_snippets` over `read_snippets_one_by_one`: same ids and bytes, intact dates as they are; a date that damage overwrote or emptied, i.e. not in the one format the app writes (`is_app_date`), is not copied: creation and change get the oldest intact date of the copy (`fill_damaged_dates`, the user's choice in TASK-45: such a snippet goes to the end of "newest first" instead of the top), last use is left empty; titles of lost ones from the title index; a damaged page gives scans garbage ids such as 5374248273442940325, so every loop and the new id counter stop at `snippet_ceiling`, the old counter where it agrees with the ids read) into `snippets-rescue.tmp`, renames the damaged file the same way and puts the copy in its place; No keeps working with the damaged file. The damaged file is only read. During work, damage reaches the frontend as the fixed texts `DATABASE_DAMAGED` / `SNIPPET_DAMAGED` (`damage_of`; src/utils/errors.ts has the same), and the list functions say when damage cut them short (`Listing.damaged`) |
| [src-tauri/src/error_dialogs.rs](src-tauri/src/error_dialogs.rs) | Texts (en, uk, de) of the native start-up dialogs for unreadable settings, an unopenable database and a database damaged inside (counts, up to 10 titles of unreadable snippets), shown before the web interface exists; their language: the settings language, else the Windows display language. Settings are read before the database for this |
| [src-tauri/src/crypto.rs](src-tauri/src/crypto.rs) | AES-256-GCM + PBKDF2-HMAC-SHA256; writes the `v2:` format (600k iterations), still reads the legacy format of 0.1.0–0.2.1 (100k, no marker); keys are `zeroize`d |
| [src-tauri/src/secret_clipboard.rs](src-tauri/src/secret_clipboard.rs) | The clipboard copy of an encrypted snippet (TASK-58; made only while `allow_encrypted_copy` is on, TASK-60), written straight through user32, not through the plugin (arboard writes only three marks, and after the text): in one opening of the clipboard, first the four marks `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` = 0, `CanUploadToCloudClipboard` = 0 and `Clipboard Viewer Ignore` (each a DWORD 0), then the text, so that a program reading in the middle never finds the text without them. It remembers Windows' clipboard sequence number after closing and, after `clear_clipboard_after_secs`, empties the clipboard only if the number is still the same (checked again with the clipboard open); a clipboard held by another program, or giving no number, is retried with pauses from 250 ms doubling to 10 s. `SecretCopies` (in `AppState`) keeps at most one waiting clearing, the latest copy's, and a worker thread only while one waits; `clear_now` runs at quit; `clear_soon` empties a given copy as soon as the clipboard lets it (a paste whose restore failed, paste.rs). Its Windows tests run on a window station of their own (`test_window_station.rs`) |
| [src-tauri/src/paste.rs](src-tauri/src/paste.rs) | Auto-type by pasting (TASK-59; setting `autotype_method` = "paste", off by default). `paste_session`: PuTTY, KiTTY or mintty in front (class of the foreground or focus window) → typed; a target with a higher integrity level → `TARGET_ELEVATED` before the clipboard is touched; waits up to 2 s for Shift, Ctrl, Alt and Windows to be up; saves every format of the clipboard and writes the four marks of `secret_clipboard.rs` plus the text (CR LF, delayed rendering, so the app sees the target's read) in one opening; Ctrl+V; waits for the read plus 200 ms, at most 2 s; puts the saved content back with the four marks unless something was copied since. A clipboard it cannot save completely (`plan_saving`: GDI handles without a DIB, owner-display, private formats), over 64 MiB, busy, or with one of the marks (a password manager's copy; content the app itself put back is recognised by owner window and sequence number and borrowed again) → `TypeInstead`, clipboard untouched. `Paster` (in `AppState`) runs every paste on one thread for the app's lifetime, whose message-only window owns the clipboard and answers `WM_RENDERFORMAT`: that thread must keep answering messages, other programs wait for it. Failures after the hide get the error sound; a failed restore of an encrypted snippet → `SecretCopies::clear_soon`. With `then_enter` (Ctrl+Shift+Enter, TASK-62) it notes the keyboard target (`KeyboardTarget`: the foreground window and its focus) before Ctrl+V and, after the read and the 200 ms, presses Enter through SendInput, before the restore: only if Shift, Ctrl, Alt and Windows are up again within 2 s (else `KEYS_HELD`) and the target is the same (else `TARGET_CHANGED`); a failed restore is reported over a failed Enter. Tests: the steps with stand-ins, the Windows part on a private window station |
| [src-tauri/src/test_window_station.rs](src-tauri/src/test_window_station.rs) | Tests only. `PrivateWindowStation` moves the test process to a window station of its own, so no test touches the user's clipboard: `CreateWindowStationW(NULL)` gives the logon session's service station `Service-0x0-<LUID>$`; the guard checks it is not `WinSta0`, and empties its clipboard afterwards. A window needs a desktop: `spawn` runs code on a thread of one created there. Helpers read and write that clipboard as another program does |
| [src-tauri/src/search.rs](src-tauri/src/search.rs) | Fuzzy match: sequential char search, multi-term AND logic. Since TASK-55 every word of the query is also read as typed on the same keys in each other installed keyboard layout (`LayoutConverter`): results found as typed come first, in exactly the order the old search gave (a test compares with a verbatim copy of it); results found only through another layout follow. No setting |
| [src-tauri/src/keyboard_layouts.rs](src-tauri/src/keyboard_layouts.rs) | Tables of what each physical key types in every keyboard layout installed in Windows (`GetKeyboardLayoutList`, `MapVirtualKeyExW`, `ToUnicodeEx`), for the wrong-layout search. Only reads: never loads, activates or switches a layout, never touches the registry. `InstalledLayouts` (in `AppState`) asks Windows for the list at every search and reads the tables again only when the list changed. Tests use fixed tables of real layouts (`test_tables`: en-US, Ukrainian Enhanced, German) |
| [src-tauri/src/paths.rs](src-tauri/src/paths.rs) | Path helpers: `quick-snippets-data/` (snippets, settings) and `quick-snippets-webview/` (WebView2 profile), both next to `.exe` |
| [src-tauri/src/settings.rs](src-tauri/src/settings.rs) | JSON settings file in data directory (not AppData); includes `autotype_delay_ms`, `autotype_method` ("type" or "paste"; anything else, and a file without it, types; TASK-59), `sort_mode`, `sort_direction`, `clear_clipboard_after_secs` (0 = never, 30, 60, 300; a file without it gets 60), `allow_encrypted_copy` (Enter may copy encrypted snippets; off by default and for a file without it, TASK-60). Every save (`save_settings_to_path`, `replace_file`) first opens the old file for writing without changing it (read-only or held → the Windows error, nothing written), writes `settings.json.tmp` in the same folder, flushes it, then renames it over `settings.json`: the file is always the old one or the new one. Saves run one at a time; a failed save removes its temp file, a leftover one is never read and is written over |
| [src-tauri/src/autostart.rs](src-tauri/src/autostart.rs) | "Start with Windows" in the registry (HKCU, value name `QuickSnippets`, the same for every copy): changed only when the setting itself changes (`save_settings` compares with the settings in memory, after writing the file); the app writes and removes both values itself (`WindowsRegistry`; tauri-plugin-autostart, used up to 0.3.4, wrote the path without quotes and is no longer a dependency): on → the `...\CurrentVersion\Run` entry, REG_SZ, the exe path in quotes and nothing after it (`command_line`), then Task Manager's `...\Explorer\StartupApproved\Run` mark "enabled" (only if that key exists; if the mark cannot be written, the entry is removed again); off → both removed, a missing value counting as removed. An unquoted entry from 0.3.4 or older stays until the setting is turned off and on. A change Windows refuses (the entry or the mark cannot be written, or the entry is still there after turning off; a mark left alone does not count) keeps the previous value in settings.json and in memory, and `save_settings` reports it (`save_settings_inner` in commands.rs), so the settings dialog stays open and says so. `QUICK_SNIPPETS_TEST_AUTOSTART_ERROR` makes every change fail without touching the registry: only for `just smoke`, never break the real values for a test |
| [src-tauri/src/autotype.rs](src-tauri/src/autotype.rs) | Windows keyboard input simulation (PostMessage primary, SendInput fallback); for Ctrl+Shift+Enter also `press_enter` (into the window the text went to), `wait_for_released_modifiers`, `keyboard_target`, and the texts `KEYS_HELD` / `TARGET_CHANGED`, shared with paste.rs and mirrored in `src/utils/errors.ts` |
| [src-tauri/src/window_blur.rs](src-tauri/src/window_blur.rs) | Decides what happens after the web content loses the keyboard: hide once the window is no longer the active one, or give the keyboard back while it still is |
| [src-tauri/src/startup.rs](src-tauri/src/startup.rs) | How the main window first appears after a start: the pause before the first show while a screen reader runs, and the gate that holds back every show until the start-up is over |
| [src-tauri/src/lib.rs](src-tauri/src/lib.rs) | Creates the main window in `setup` (always hidden and without focus; WebView2 data in `quick-snippets-webview/` next to the exe), shows it (`show_main_window`, `finish_startup`), tray icon (dynamic 16×16 RGBA), menu labels, plugin registration, window events, Ctrl+Alt+Space global hotkey (shows the window; it never hides it); at quit (`RunEvent::Exit`, every way to quit) clears a copy of an encrypted snippet whose clearing still waits (`SecretCopies::clear_now`) |
| [src-tauri/src/main.rs](src-tauri/src/main.rs) | App entry (calls `quick_snippets_lib::run`) |

### Autotype

The autotype module simulates keyboard input to type snippet content into the focused window:
- **Primary method**: `PostMessage(WM_CHAR)` — bypasses keyboard hooks, critical for screen reader compatibility.
- **Fallback**: `SendInput(KEYEVENTF_UNICODE)` — used when target window handle can't be determined.
- Control characters (`\n`, `\r`, `\t`) are sent as virtual key presses (VK_RETURN, VK_TAB).
- Configurable `char_delay_ms` with enforced minimum 50ms in SendInput fallback for screen reader safety.
- Handles UTF-16 surrogate pairs for emoji/non-BMP characters.
- `autotype_snippet` hides the window before it types, so a failure of the typing itself (PostMessage refused by a target run as administrator, a target closed while typing, a full message queue) lands in a hidden window that no screen reader reads: it plays the Windows error sound (`error_sound`, MessageBeep MB_ICONERROR) instead, the user's choice in TASK-42. Failures before the hide (the database, the password, damage) are shown in the window. The flow is `autotype_snippet_inner` in commands.rs, tested with stand-ins for hiding, typing, pasting and the sound.
- With the auto-type method "paste" (TASK-59) the same flow hands the text to `Paster::paste` (paste.rs) after the hide; a `TypeInstead` outcome types it as above, a `Failed` one plays the error sound. `autotype_settings` reads the method, `allow_encrypted_copy` and the delay from the settings in memory; settings it cannot read mean typing.
- `autotype_snippet_then_enter` (Ctrl+Shift+Enter, TASK-62) runs the same flow with `then_enter`. Before the hide it refuses a snippet with a line break inside (`single_line_length`: CR and LF at the end are dropped) with `MULTI_LINE`, shown as a notice in the window; such a snippet is not marked as used. Typing (`type_then_enter`): waits up to 2 s for Shift, Ctrl, Alt and Windows to be up, notes the keyboard target, types, waits `ENTER_PAUSE` (200 ms), waits for the keys again and posts Enter to the window that took the text (SendInput after the fallback), only if the target is unchanged. Pasting: `paste_session` presses the Enter itself (see paste.rs); keys held at its first wait fail at once with `KEYS_HELD` instead of typing. Every failure after the hide plays the error sound and leaves the text unsent. In the main window Ctrl+Enter and Alt+Enter do nothing (`useSearchBoxKeyboard`).

### Frontend Testing

- Vitest v5 with jsdom environment (Vite 8), setup in [src/test/setup.ts](src/test/setup.ts).
- Tauri APIs (`invoke`, `listen`, `emit`, `getCurrentWindow`) are mocked globally in setup.
- TypeScript strict mode with `noUnusedLocals` and `noUnusedParameters` enforced.
- Test files follow pattern: `src/**/__tests__/*.test.{ts,tsx}`.
- A key press or a focus check after something the mocked backend answers (rendering the app, opening a dialog, Save) comes after `await settle()` ([src/test/settle.ts](src/test/settle.ts)), called right after that action, not after `waitFor`/`findBy…`: key handlers (`useModalKeyboard`, `useKeyboard`) and a dialog's first focus are set in effects, React 19 runs effects in a later step than the screen update, and on a busy computer the key reached the handler from before the answer (TASK-46). Do not put the action itself inside an async `act`: a click there no longer renders at once, and its update can merge with the answer's.

### Release & CI

- GitHub Actions release triggered manually via `workflow_dispatch` (version specified in UI).
- Release runs `npm run build`, `npm run lint`, `npm run test` and `npm run test:rust` before the Tauri build; a failing check stops it before any tag or release exists. Only then does it create and push tag `v{version}` and publish the release.
- The `dry_run` input runs checks, build and packaging but skips the tag and the release. Check changes to `release.yml` only this way (see DEVELOPMENT.md): never create a real release or tag as a test, because the Scoop Excavator would ship it.
- Uses `npx tauri build --no-bundle` — skips Wix/NSIS installer generation for portability.
- ZIP contains `.exe`, `LICENSE`, `README.md`.
- CI (`ci.yml`) runs build, lint, and both test suites only on pull requests and when started by hand, not on push; the release procedure does not wait for CI on develop.
- Scoop: the manifest lives in the `ruslan-rv-ua/scoop-bucket` repo and is updated there by its Excavator workflow (`checkver` + `autoupdate` from the `.sha256` asset). Keep release asset names `quick-snippets-{version}-windows-x64.zip[.sha256]` unchanged.
- Release exe size: keep `removeUnusedCommands` in `tauri.conf.json`, generate `icons/icon.ico` with `npx tauri icon` (PNG-compressed layers), and check for unused crates with `cargo machete`.
- Release profile: `strip = true`, `lto = true`, `codegen-units = 1`, `opt-level = "z"`, `panic = "abort"`. Only the `sha2` crate is built with `opt-level = 3`: it halves the PBKDF2 wait on every use of an encrypted snippet.
- CHANGELOG.md is for users: list only changes a user can notice (features, fixes, behaviour, security impact, upgrade and downgrade notes). Tooling and dependency upgrades, tests, `just smoke`, CI, build settings and other internal details go to commit messages, Backlog task notes or DEVELOPMENT.md instead.

### Key Design Constraints

- **Portable**: No installer, no registry (except the two autostart values while "Start with Windows" is on, see `autostart.rs`), no AppData — the user's data stays in `quick-snippets-data/` next to the `.exe`. Handles Scoop `persist` directory stubs. The embedded browser's profile (WebView2 cache and its own state) goes to `quick-snippets-webview/`, also next to the `.exe` but outside the data folder, so Scoop does not persist it and backups of the data folder skip it: `setup` in `lib.rs` passes `paths::get_webview_data_dir()` to `data_directory`. Never drop that call and never use the `dataDirectory` config option (Tauri resolves it inside `%LOCALAPPDATA%`): without it Tauri puts the profile in `%LOCALAPPDATA%\com.quicksnippets.app`, shared by every copy of the app. Versions up to 0.3.3 did so; the app never reads, changes or deletes that folder (older copies may still use it; removing it is the user's call). `just smoke` checks both in its last step.
- **Encrypted blob formats are permanent**: users' snippets exist in both the legacy and the `v2:` format, so the iteration constants, the marker and the blob layout in `crypto.rs` must never change. A new key derivation setting needs a new marker (`v3:`) and the old ones must stay readable. Legacy blobs are re-encrypted in `activate_snippet_get_content` after a successful decrypt (the only place the password is known); versions before 0.3.0 cannot read `v2:` blobs.
- **Rust tests must run single-threaded** (`--test-threads=1`) because SQLite connections are not `Send`-safe across threads in the test setup.
- **Tests never use the user's clipboard**: the Rust tests of the Windows clipboard (`secret_clipboard.rs`, `paste.rs`) run in a window station of their own (`test_window_station.rs`); only `just smoke` uses the real clipboard, and it puts the user's text back at the end. For the paste steps it writes only its own test formats: a registered format without text, or its sentinel text with the four marks. Clipboard history (Win+V) holds the user's private data: check what lands there by hand. A script that reads it needs the user's consent first and may look only for its own test text, reporting found or not found.
- **Screen reader support**: WebView2 accessibility tree is pre-initialized via `--force-renderer-accessibility` browser argument. Keep semantic HTML and ARIA labels on all interactive elements. After changes to capabilities, focus handling, dialogs or announcements, rebuild and run `just smoke` (drives the real exe and checks what NVDA says). After changes to how the window is created, started in the tray or shown, also run `just smoke-tray`. Each test copy starts with an empty browser profile, the hardest case for the first show of the window (see "Window at start" below); `-BrowserProfileFrom` runs it with an existing one (see DEVELOPMENT.md).
- **i18n**: All user-facing strings must be added to [src/i18n/translations.ts](src/i18n/translations.ts) for English (`en`), Ukrainian (`uk`), and German (`de`). Tray menu labels and the start-up error dialogs (`error_dialogs.rs`) are localized in Rust.
- **Windows-only target**: The build and some APIs (tray, global hotkey, autostart, autotype, keyboard layouts) are Windows-specific. Do not abstract for cross-platform unless explicitly requested.
- **Single instance**: `tauri-plugin-single-instance` prevents multiple app instances.
- **Window at start**: Tauri does not create the main window itself (`"create": false` in `tauri.conf.json`); `setup` in `lib.rs` builds it from that config, always hidden and without focus. With `start_in_tray` on it stays so until the user asks for it. Otherwise `finish_startup` shows it once the page has reported that it is ready (the `frontend_ready` command, sent by `App.tsx` when the list is loaded with the saved theme, language and sort order; after 3 s without a report the start-up goes on anyway). With a screen reader running (Windows flag `SPI_GETSCREENREADER`) the first show also waits: three times as long as the start took up to then, between 1 and 4 s (`startup.rs`). Every way to show the window goes through `show_main_window`, which remembers a show asked for before the start-up is over and makes it then.
  - Why the wait: NVDA reads WebView2 content the usual way (IAccessible2) only if its helper has already attached to the browser's process, and the helper attaches at the first focus event that process raises, the very event of the page getting the keyboard. While the browser's process is still starting up, NVDA reads that event first and takes UI Automation instead: it says "web content, region" or the document address, reads the search box twice or without its states, and keeps the first Escape for itself. Up to 0.3.3 a default start showed the window at once and got through only with an existing browser profile. Measured in TASK-29: a show 0.4 s after the page was ready was read the wrong way, 0.6 s after it the right way.
  - Never give the hidden window or its web content the keyboard, not even for a moment. A newly started process may take the foreground, so the hidden window becomes the foreground window and the screen reader reads a window that is not on screen. A hidden window that keeps the keyboard of its own input queue also raises no focus event when it is shown, and the screen reader then says nothing. Hidden alone is not enough either: WebView2 focuses itself when it is created, hence also "without focus".
  - Never create the window visible and hide it afterwards: up to 0.3.3 that put it on screen for a quarter of a second at every start in the tray and took the keyboard from the active program.
  - A window created without focus is shown without being activated, so `show_main_window_now` also calls `set_focus()`.
  - Until the window has been shown for the first time, no snippet is marked as selected (`markedIndex` in `App.tsx`), although the first list is loaded and its first snippet selected while the window is still hidden. A screen reader in the search box reads the first snippet only when it becomes the selected one, and that has to happen with the show, as on every later show (hiding clears the selection). Do not rely on the order in which the page gets its answers during the start, and do not unselect and select again at the show: within a few milliseconds that does not count as newly selected.
- **Window behavior**: blur → hide with 200ms delay, but only once the window is no longer the foreground window; move/resize → debounced settings save (500ms); close requires confirmation dialog. On Windows, Tauri's `Focused(false)` means "the WebView2 control lost focus", which also happens while the window stays active (a UI Automation Invoke or Toggle moves the keyboard between WebView2's internal windows); the window then stays and the keyboard is given back to the web content. The frontend clears the search and closes the password dialog only on the `window:hidden` event the backend emits right before such a hide, never on a DOM `blur`.
