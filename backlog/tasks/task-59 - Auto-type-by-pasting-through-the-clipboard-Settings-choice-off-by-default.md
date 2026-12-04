---
id: TASK-59
title: Auto-type by pasting through the clipboard (Settings choice, off by default)
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-04T12:23:04Z'
updated_date: '2026-12-04T16:28:37Z'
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
- [ ] #1 Settings has an "Auto-type method" choice in the Auto-type group: type character by character (the default, also for existing settings files) or paste through the clipboard, with a hint that encrypted snippets are pasted only while copying them is allowed and typed otherwise
- [ ] #2 In paste mode Shift+Enter puts a plain snippet into the target program with Ctrl+V, exactly as stored, with CR LF line breaks
- [ ] #3 After the paste the clipboard holds what it held before (text, rich text, an image, files, or nothing), unless something was copied in the meantime, which then stays
- [ ] #4 The snippet text and the restored content carry the four marks (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0, Clipboard Viewer Ignore), so Win+V history, cloud sync, Ditto and CopyQ look as before the paste
- [ ] #5 When the previous content cannot be saved completely, is over the size limit, carries a secret mark, or the clipboard stays busy, the snippet is typed instead and the clipboard is not touched
- [ ] #6 Encrypted snippets are pasted like plain snippets only while copying encrypted snippets is allowed (TASK-60); while it is off they are typed character by character, whatever the method
- [ ] #7 If the previous content cannot be put back after pasting an encrypted snippet, the snippet text does not stay in the clipboard: it is emptied while it still holds that text, retried like the clearing of TASK-58
- [ ] #8 The paste waits until Shift, Ctrl, Alt and Windows are released; a target run as administrator, or a paste nobody reads within the wait, gives the Windows error sound and leaves the clipboard as it was
- [ ] #9 In PuTTY, KiTTY and mintty windows the snippet is typed instead of pasted
- [ ] #10 Checked by hand in Notepad, Word, a browser, VS Code, Windows Terminal, the console, PuTTY and Excel, with the clipboard holding text, an image, files, an Excel range, a password-manager copy and nothing, and with NVDA (what it says during and after a paste)
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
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
<!-- SECTION:NOTES:END -->
