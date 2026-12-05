---
id: TASK-59
title: Auto-type by pasting through the clipboard (Settings choice, off by default)
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T12:23:04Z'
updated_date: '2026-12-05T10:57:47Z'
labels:
  - autotype
  - clipboard
  - settings
milestone: m-11
dependencies:
  - TASK-60
references:
  - src-tauri/src/autotype.rs
  - src-tauri/src/commands.rs
  - src-tauri/src/settings.rs
  - src/components/SettingsModal.tsx
  - src-tauri/src/secret_clipboard.rs
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Auto-type (Shift+Enter) types a snippet character by character (PostMessage WM_CHAR, src-tauri/src/autotype.rs). That is slow for long snippets (about 1.6 ms per character at the default delay, measured in TASK-52: 10,000 characters take about 16 s), and programs change typed text: AutoCorrect in Word, auto-indent and closing brackets in code editors, suggestion pop-ups. Every line break is an Enter key press, so a chat app sends each line as its own message and a terminal runs each line at once. A paste is instant and keeps the text as it is, but it borrows the user's clipboard, which may hold text, an image, files or a password-manager copy.

TASK-52 researched how to paste without side effects; its notes are the reference for this task (sections 2 to 6, "NVDA" and "For TASK-51"): a full save and restore of the previous content, with typing instead when that cannot be complete; the four marks that keep an item out of clipboard history, cloud sync and clipboard managers; waiting until the target has read the text (delayed rendering) before the restore; Ctrl+V only (a simulated Shift+Insert would be taken by NVDA, whose modifier key is Insert); waiting for released modifier keys; the Windows error sound for detected failures, as for typing failures (TASK-42); CR LF line breaks; a built-in list of terminals that need typing.

Encrypted snippets (the user's decision of 2026-12-04, replacing "always typed" from TASK-52 section 6): they follow the chosen method only while copying encrypted snippets is allowed (TASK-60's setting, off by default). Then they are pasted like plain snippets, with the four marks, and stay in the clipboard only for the paste instead of the minute or more after Enter. While copying is off they are always typed, so their text never reaches the clipboard. A pasted encrypted snippet with Tab or Enter in it (a login sequence) arrives as characters, like a plain one; the user can keep such snippets working by leaving copying off or the method on typing.

Keep the paste steps apart (save, write, paste key, wait for the read, restore), so that TASK-51 ("type, then press Enter") can add its Enter before the restore.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Settings has an "Auto-type method" choice in the Auto-type group: type character by character (the default, also for existing settings files) or paste through the clipboard, with a hint that encrypted snippets are pasted only while copying them is allowed and typed otherwise
- [x] #2 In paste mode Shift+Enter puts a plain snippet into the target program with Ctrl+V, exactly as stored, with CR LF line breaks
- [x] #3 After the paste the clipboard holds what it held before (text, rich text, an image, files, or nothing), unless something was copied in the meantime, which then stays
- [x] #4 The snippet text and the restored content carry the four marks (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0, Clipboard Viewer Ignore), so Win+V history, cloud sync, Ditto and CopyQ look as before the paste
- [x] #5 When the previous content cannot be saved completely, is over the size limit, carries a secret mark, or the clipboard stays busy, the snippet is typed instead and the clipboard is not touched
- [x] #6 Encrypted snippets are pasted like plain snippets only while copying encrypted snippets is allowed (TASK-60); while it is off they are typed character by character, whatever the method
- [x] #7 If the previous content cannot be put back after pasting an encrypted snippet, the snippet text does not stay in the clipboard: it is emptied while it still holds that text, retried like the clearing of TASK-58
- [x] #8 The paste waits until Shift, Ctrl, Alt and Windows are released; a target run as administrator, or a paste nobody reads within the wait, gives the Windows error sound and leaves the clipboard as it was
- [x] #9 In PuTTY, KiTTY and mintty windows the snippet is typed instead of pasted
- [x] #10 Checked by hand in Notepad, Word, a browser, VS Code, Windows Terminal, the console, PuTTY and Excel, with the clipboard holding text, an image, files, an Excel range, a password-manager copy and nothing, and with NVDA (what it says during and after a paste)
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 `npm run test:all` passes
- [x] #2 `npm run lint` passes
- [x] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [x] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [x] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Prototype first (scratchpad, not committed): the same Win32 calls as planned for the app: a hidden owner window, a full save of the clipboard, the four marks and CF_UNICODETEXT with delayed rendering, Ctrl+V through SendInput, a log of every WM_RENDERFORMAT (time after Ctrl+V, the requesting window's class and process), clipboard sequence numbers before and after the render and after reads of synthesized formats, the restore. Run it first without the keyboard in a private window station (format order, sequence numbers), then, with the user's permission, against real windows to measure the read signal and the margin. Decide between the signal and a fixed wait; record the numbers in the notes.
2. Backend, new module src-tauri/src/paste.rs. Pure part: the method from the settings ("type" or "paste"; anything else types); whether to paste (method paste, and for an encrypted snippet only while copying encrypted snippets is allowed); the text as UTF-16 with CR LF; the terminal list (window classes of PuTTY, KiTTY, mintty and PuTTY's siblings); the plan of the formats to save (synthesized ones skipped; GDI, owner-display and private handle formats count as "cannot save"; a size limit).
3. Windows part: a worker thread with a message-only window that owns the clipboard during a paste and answers WM_RENDERFORMAT. Separate steps: check the target (foreground window class, integrity level), wait until Shift, Ctrl, Alt and Windows are released, save (all readable formats; type instead when the save is incomplete, too large, marked secret, except the app's own restored content, or the clipboard stays busy) and write (four marks, then CF_UNICODETEXT with delayed rendering) in one opening of the clipboard, press Ctrl+V (SendInput), wait for the read plus a margin or the time limit, restore (only while the app's window still owns the clipboard: the four marks and the saved formats; an empty clipboard stays empty), erase the saved copy and the text. TASK-51 can add its Enter between the wait and the restore.
4. Failures after the window hid play the Windows error sound (TASK-42): nobody reads in time (restore, sound), Ctrl+V refused, target run as administrator (sound, clipboard untouched). A restore that fails after pasting an encrypted snippet hands the copy to TASK-58's clearing (SecretCopies gets a way to clear a copy already in the clipboard: same retries, done at quit).
5. Reuse from secret_clipboard.rs instead of copying: SECRET_MARKS and the Win32 helpers (format ids, global memory blocks, erasing), Timing, and the private window station of the tests (moved to a test helper both modules use).
6. commands.rs: autotype_snippet_inner gets the method and encrypted_copy_allowed, decides after reading the snippet, and types when the paste answers "type instead"; the Tauri command reads the settings and uses the paste worker kept in AppState. settings.rs: autotype_method, default "type" (also for files without it).
7. Frontend: Settings type; settings dialog: select "Auto-type method" first in the Auto-type group, with a hint about encrypted snippets; the delay hint says it is for typing; F1 row for Shift+Enter; strings in en, uk, de; tests.
8. Rust tests: the pure logic; the Win32 save, write, render and restore in the private window station, with a reader thread standing in for the target program (exact text with CR LF, the marks, previous text, image, files, custom formats and an empty clipboard put back, a copy made in between kept, marked content and a busy clipboard leading to typing, time limit leading to a restore and a failure); routing tests in commands.rs.
9. Smoke script: Tab stop of the new select; paste mode: a plain snippet pasted into the home window, the clipboard put back (a custom format, and an empty clipboard); a marked clipboard leads to typing with the clipboard unchanged; an encrypted snippet with copying allowed is pasted and the clipboard put back.
10. Docs: CHANGELOG [Unreleased], README (en, uk, de), SECURITY.md, CLAUDE.md, DEVELOPMENT.md. Checks: npm run test:all, npm run lint, just format and cargo fmt --check, release build, just smoke (user's permission), checklist for the user's manual check (AC 10), final exe to C:\5-quicksnippets\real_db\.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision of the user (2026-12-04): encrypted snippets are no longer "always typed". They follow the auto-type method only while copying encrypted snippets is allowed (new TASK-60, off by default); while copying is off they are typed. Reason: Enter already puts an encrypted snippet into the clipboard for a minute or more (TASK-58), so forbidding a paste that keeps it there for a fraction of a second protected nothing and pushed users to Enter. Added: AC on a failed restore after pasting an encrypted snippet; dependency on TASK-60.

Prototype (2026-12-04, scratchpad, not committed; Rust with windows-sys 0.52, the same calls as planned for the app):

Private window station (never the user's clipboard):
- Synthesized formats are listed after the native one of their group: native CF_TEXT gives CF_TEXT, CF_LOCALE, CF_OEMTEXT, CF_UNICODETEXT; native CF_UNICODETEXT gives CF_UNICODETEXT, CF_LOCALE, CF_TEXT, CF_OEMTEXT. So "the first of its group in the list" is the one to save.
- A delayed CF_UNICODETEXT (SetClipboardData with NULL, owner = a message-only window) is rendered on the first GetClipboardData; the clipboard sequence number does not change on the render, nor on later reads of CF_TEXT, CF_OEMTEXT or CF_LOCALE (TASK-52 assumed it did). It changes only on writes. Another program's EmptyClipboard sends WM_DESTROYCLIPBOARD to the owner window; so does the owner's own EmptyClipboard (GetOpenClipboardWindow then names the owner).
- A full save and restore (CF_UNICODETEXT, HTML Format, CF_DIB, CF_HDROP, a private registered format, CF_ENHMETAFILE through GetEnhMetaFileBits, CF_LOCALE) gave the same bytes back; Windows synthesized CF_TEXT, CF_OEMTEXT, CF_METAFILEPICT, CF_BITMAP and CF_DIBV5 again by itself.
- SetClipboardData refuses a block of 0 bytes, so a format whose data cannot be locked counts as "cannot save".
- Windows tests can create a desktop (CreateDesktopW) in the logon session's service window station and give threads to it (SetThreadDesktop): an owner window and a reader thread both work there.

Real desktop (with the user's permission; windows started by the script, each pasted into twice, then closed; the user's clipboard, text copied from Claude with HTML and Chromium formats, saved and put back each time, identical bytes):
- First WM_RENDERFORMAT after Ctrl+V: WinForms text box (classic EDIT) 2-3 ms, console (conhost) 4 ms, Edge (Chromium) 4-6 ms, VS Code (Electron) 5-18 ms, Windows Terminal 3-4 ms. mintty: no read at all (Ctrl+V is not its paste key), as expected.
- Restoring 4-5 ms after the first render still pasted the exact text in Edge (checked through the page title, both pastes intact) and the WinForms box (exact, CR LF).
- With the four marks, nothing read the delayed text in the 300 ms between the write and Ctrl+V: Windows clipboard history (on) and other monitors left it alone.
- The integrity level of every target (including the packaged Windows Terminal) could be read: 0x2000, the same as the app's.
- Found: the render can be handled while SendInput is still running (NVDA's keyboard hook makes SendInput wait), so the read must be counted from the write, not from after SendInput returns.

Decision: use the read signal (delayed rendering), restore 200 ms after the first read (margin for programs that read again or read other formats), at most 2 s after Ctrl+V when nobody reads (then restore and the error sound). No fixed wait.

Implementation (2026-12-04), src-tauri/src/paste.rs:
- The save copies every format that is a block of memory, also the text and DIB forms Windows may have made by itself: a program may have written a second one natively, and the save cannot tell. This replaces "the first of its group" of the prototype notes; the bytes are the same. CF_BITMAP and CF_PALETTE are skipped when a DIB is there, CF_METAFILEPICT when an enhanced metafile is there (Windows makes them again). Without those, and for owner-display, private (0x200-0x2FF) and GDI-object (0x300-0x3FF) formats, the snippet is typed.
- "DataObject" (the window of the program that copied through OLE) is not put back: it means nothing once the clipboard has another owner, and programs then read the content as plain clipboard data, as after that program quits. Everything else comes back, "Ole Private Data" included.
- The paste runs on a thread of its own ("clipboard-paste") with a message-only owner window, started at the first paste; the Tauri command waits for its answer (at most 20 s). A paste that would begin more than 5 s after Shift+Enter (the previous one held the thread) fails with the error sound instead of pasting or typing late; a save still running 5 s after Shift+Enter (an owner slow to hand over its content) types instead without writing.
- The thread is woken by an event, not a window message, so it also wakes on the tests' desktop.
- Modifier keys still down after 2 s: typed instead.
- A target whose integrity level cannot be read is pasted into; if it takes no keys, nobody reads, and the 2 s wait ends with the error sound.
- A restore that fails (the clipboard held by another program for about a second: 50 tries 20 ms apart) plays the error sound. After an encrypted snippet its text is cleared as soon as the clipboard lets it (SecretCopies::clear_soon, AC 7); a plain snippet's text stays.
- Content the app put back carries the four marks; the next paste recognises it as the app's own (its owner is still the paste window, its sequence number the one after the restore) and borrows it again. Known limit: after the app restarts that content is no longer recognised, so a paste types until something else is copied.
- Known limit: a clipboard monitor that ignores the four marks and reads the snippet right after the write counts as the target's read; the target still has the 200 ms margin after Ctrl+V (reads came 2-18 ms after Ctrl+V in the prototype).
- Tests: 24 without Windows (method, choice, terminals, text, the save plan, the order of the steps with stand-ins) and 13 on a real clipboard in a private window station and desktop, where a thread stands in for the target: exact text with CR LF and the marks first; previous text, HTML, DIB, files, a custom format and an EMF back byte for byte; an empty clipboard stays empty; marked, busy, unsaveable and too large content left alone; nobody reads -> restored and failed; a copy made during the paste stays; after a failed restore an encrypted snippet's text is cleared and a plain one's stays. Stable in 10 runs in a row. Routing and settings tests in commands.rs and settings.rs. Both open questions of the plan are settled by these tests: the clearing thread, not on the tests' desktop, empties a clipboard owned by a window there, and the paste window cannot open a clipboard another thread holds.

Checks (2026-12-04 and 2026-12-05):
- npm run test:all: vitest 672 of 672 (26 files), Rust 509 passed, 3 ignored. npm run lint (tsc, clippy -D warnings) OK, cargo fmt --check OK. Release build of 2026-12-04 21:46, 3,937,792 bytes.
- First just smoke (with the user's permission): 106 of 106 steps, but 410 of 411 NVDA checks. Step 41 forbids «не позначено» on the allow-copy checkbox, and the new Ukrainian hint said «Поки не позначено, Shift+Enter ...»: NVDA read the state word twice with opposite meanings. The hint now says «Інакше Shift+Enter ...» (en and de never had the state words).
- Second just smoke after the rebuild (with the user's permission): 106 of 106 steps, 411 of 411 NVDA checks, exit code 0, no errors in the NVDA log. Paste steps: the method select is reached by Tab (typing by default; the allow-copy checkbox off while the file lacks the field); Down and Ctrl+Enter save "paste" and keep the rest; a plain snippet is pasted and a registered test format comes back byte for byte with the four marks before it; an empty clipboard stays empty; marked text (as from a password manager) is typed and the clipboard unchanged; an encrypted snippet is typed while copying is off (clipboard unchanged) and pasted while it is on (content back).
- Run time: about 4 minutes (12:12 to 12:16) where the docs said about 2.5 (TASK-47 already took 3.5). Now "about 4 minutes" in the script, Justfile, CLAUDE.md and DEVELOPMENT.md.
- Seen, not caused by this task: when the settings dialog opens, NVDA sometimes reads the value of every select ("Темна, 1 із 2 | Українська, 3 із 4 | Через 1 хвилину, 3 із 4 | ...") before "Налаштування, діалог". Smoke runs of 0.3.1, 0.3.3, 0.3.4, 0.3.5 and 0.3.7 show the same; the new select adds one more value. No task covers it.

Manual check (AC 10), 2026-12-05, by the user with NVDA on the test build (paste method on, copying encrypted snippets off):
- Settings: Tab to "Спосіб автодруку"; NVDA read the group, the select with "Друкувати по символу" and the hint; Down and Ctrl+Enter saved "paste".
- "тест рядки" (three lines with an emoji) was pasted exactly, without extra blank lines, and the user's copied word came back (Ctrl+V afterwards) in Notepad++, the default browser (a textarea on a local test page) and VS Code. NVDA behaved as usual.
- Notepad run as administrator: the Windows error sound, nothing inserted, the clipboard unchanged.
- Win+V history after three pastes and their restores: no extra entries (the snippet text once, from the user's own copy; the word without repeats).
- Not installed: Word, Excel, PuTTY, KiTTY. By the user's decision ("only what needs a person, count the rest"), Windows Terminal, the console, mintty (Git Bash), an image, files, an Excel range, a password-manager copy and an empty clipboard were not checked by hand. They rest on the automated evidence: smoke steps 20 to 22, 26 and 34 (a real window under NVDA, byte-for-byte restore with the four marks, an empty clipboard, marked content typed, the encrypted rule); the Rust tests on a private window station (text, HTML, DIB, files, a custom format and an EMF back byte for byte, an empty clipboard, marked, busy, unsaveable and too large content, a copy made during the paste, the terminal classes); and the prototype's real-desktop measurements (conhost, Windows Terminal, Edge and VS Code read the delayed text 2 to 18 ms after Ctrl+V; mintty did not read Ctrl+V at all).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Auto-type (Shift+Enter) can now paste through the clipboard instead of typing character by character: a new "Auto-type method" choice in Settings (Auto-type group), typing by default, also for settings files without it. Pasting is instant and keeps the text as it is (no AutoCorrect, auto-indent or line-by-line sending).

How (src-tauri/src/paste.rs): every format of the clipboard is saved; the snippet is written with the four privacy marks of TASK-58 through delayed rendering; Ctrl+V; the app waits for the target's read plus 200 ms (at most 2 s) and puts the saved content back with the same marks, unless something was copied meanwhile. It types instead, leaving the clipboard untouched, when the content cannot be saved completely, is over 64 MiB, carries a privacy mark (a password manager's copy), the clipboard stays busy, modifier keys stay down, or the target is PuTTY, KiTTY or mintty. A target run as administrator, or a paste nobody reads, gets the Windows error sound. Encrypted snippets are pasted only while copying them is allowed (TASK-60), otherwise typed; a failed restore after an encrypted paste empties the clipboard as soon as it can. The steps stay apart for TASK-51's Enter.

Verification: npm run test:all (Vitest 672; Rust 509 passed, 3 ignored, including the Windows clipboard tests on a private window station), npm run lint, cargo fmt --check; just smoke 106 of 106 steps and 411 of 411 NVDA checks (after rewording the uk allow-copy hint, which said «не позначено»). Manual check by the user with NVDA: Notepad++, the browser, VS Code, Notepad run as administrator, Win+V history; the other manual items counted on automated evidence by the user's decision (notes). Test build: C:\5-quicksnippets\real_db\quick-snippets-TASK-59-18b81c2.exe.

Known limits: after the app restarts, content it put back is no longer recognised as its own, so the next paste types until something else is copied; a clipboard monitor that ignores the marks and reads right after the write counts as the target's read. Seen, not caused here: when the settings dialog opens, NVDA sometimes reads every select's value first (since 0.3.1); no task covers it.
<!-- SECTION:FINAL_SUMMARY:END -->
