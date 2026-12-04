---
id: TASK-58
title: >-
  Encrypted snippet copied with Enter: keep it out of clipboard history and
  clear it after a set time
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T12:22:51Z'
updated_date: '2026-12-04T14:42:58Z'
labels:
  - clipboard
  - security
  - settings
milestone: m-11
dependencies: []
references:
  - src-tauri/src/commands.rs
  - src-tauri/src/settings.rs
  - src/components/SettingsModal.tsx
ordinal: 4500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Pressing Enter on an encrypted snippet decrypts it and puts its plaintext into the clipboard as plain text, with nothing that marks it as secret, and leaves it there until the next copy (found in TASK-52). With Windows clipboard history on, the secret lands in Win+V history; with automatic cloud sync it is uploaded to the user's account; clipboard managers such as Ditto and CopyQ (whose history is unencrypted by default) store it. Any program can read it while it stays in the clipboard, and a later Ctrl+V can paste it by mistake.

Windows documents clipboard formats that keep an item out of history and sync, and clipboard managers honour them: ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0, and the older "Clipboard Viewer Ignore" (Ditto, CopyQ and KeePass use them). arboard 3.6.1, already in the build through tauri-plugin-clipboard-manager, can write the first three in the same clipboard session (SetExtWindows); the plugin itself does not expose them.

Password managers also clear the clipboard after a while (KeePassXC by default after 10 seconds). Here clearing has a cost: QuickSnippets asks for the password at every copy of an encrypted snippet, and a screen reader user may need longer to reach the target field. So the user chose (2026-12-04) to make clearing a setting. Reasoning and proposed values: TASK-52 notes, section "Clearing the clipboard after Enter on an encrypted snippet: a setting?".
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Enter on an encrypted snippet puts its text in the clipboard together with ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0 and Clipboard Viewer Ignore, written in the same clipboard session as the text
- [x] #2 With Windows clipboard history on, an encrypted snippet copied with Enter does not appear in Win+V history, while a plain snippet copied with Enter still does (checked by hand)
- [x] #3 Settings has a choice "Clear the clipboard after copying an encrypted snippet" with Never, after 30 seconds, after 1 minute and after 5 minutes; the default is after 1 minute, also for existing settings files
- [x] #4 When the time is up the clipboard is emptied only if it still holds that copy; if anything was copied since, by the user or another program, it is left alone
- [x] #5 A clearing still pending when the app quits is done at quit; a clearing that finds the clipboard busy or the session locked is retried
- [x] #6 Plain snippets copied with Enter behave as before: no marks, never cleared
- [x] #7 The CHANGELOG tells users that the copy of an encrypted snippet is now cleared after 1 minute by default and where to change it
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
1. Backend, new module secret_clipboard.rs: write an encrypted snippet's text through Win32 in one clipboard opening: the four marks first (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0, Clipboard Viewer Ignore), then CF_UNICODETEXT; record GetClipboardSequenceNumber after CloseClipboard. arboard writes only three marks, hence own code (windows-sys).
2. Clearing: one worker thread; after the set time it empties the clipboard only if the sequence number is still the recorded one (checked again with the clipboard open). OpenClipboard refused or no answer about the sequence number (0: no access, e.g. locked session) = busy: retried with growing pauses (0.25 s up to 10 s) for as long as the app runs. A newer encrypted copy replaces the pending clearing; "Never" cancels it. At quit (RunEvent::Exit in lib.rs) a pending clearing is done at once (a few quick tries).
3. activate_snippet: encrypted snippets go through the new module; plain snippets keep the plugin path unchanged (no marks, never cleared).
4. Settings: clear_clipboard_after_secs (0 = never, 30, 60, 300; default 60 through serde default, also for existing files; an unknown value counts as 60, in the backend and the dialog).
5. Settings dialog: new group "Clipboard" before "Auto-type" with a select and a hint (aria-describedby); strings in en, uk, de.
6. Tests: Rust logic with an in-memory clipboard (clears when unchanged, leaves a newer copy alone, busy and no-access retried, quit clears, newer copy and Never replace the pending one, settings default); Win32 code tested in a private window station created by the test, so the user's clipboard is never touched; frontend tests for the select.
7. Smoke test: new Tab stop in the settings, marks after the encrypted Enter copy and none after the plain one, clipboard empty after quitting with a pending clearing.
8. CHANGELOG, README, CLAUDE.md, DEVELOPMENT.md; npm run test:all, npm run lint; release build, just smoke with the user's permission; Win+V check by hand (AC 2).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision of the user (2026-12-04): the default of the clearing setting is "after 1 minute" (TASK-52 recommendation confirmed).

Implementation (branch feature/secret-clipboard; commits 5a3e694 feat, 74ff5e1 docs):

- New module src-tauri/src/secret_clipboard.rs. `SystemClipboard::write` opens the clipboard once (owner NULL, as arboard does), empties it, writes the four marks (each a registered format with a DWORD 0) and then CF_UNICODETEXT, straight through user32 (windows-sys features Win32_System_DataExchange and Win32_System_Memory). The marks come first because a program without a window can open the clipboard while another program without a window holds it open (measured): a reader in the middle must never find the text without them. arboard 3.6.1 writes only three marks, after the text, so it is not used for this copy.
- The copy is identified by GetClipboardSequenceNumber, read after CloseClipboard (closing adds the formats Windows makes from the text and counts again). `write` returns Some(seq) only when the number is not 0 and the last mark and the text are there under the same number; otherwise no clearing is scheduled (a copy that cannot be identified is never cleared).
- `SecretCopies` (in AppState) keeps at most one waiting clearing (the latest copy's) and a worker thread "clipboard-clearing" only while one waits. When the time is up, `clear_if_unchanged` empties the clipboard only if the number is unchanged, checked again with the clipboard open. Busy (OpenClipboard refused, EmptyClipboard failed, or number 0 = no access) is retried with pauses from 250 ms doubling to 10 s, as long as the app runs. A newer copy replaces the waiting clearing, "Never" drops it, a failed copy keeps the earlier one.
- Quit: lib.rs now builds the app and runs it with a RunEvent handler; RunEvent::Exit (tray Quit, Alt+F4, close button) calls `clear_now` (up to 10 tries 50 ms apart).
- commands.rs: `activate_snippet_inner(conn, id, password, copy_plain, copy_secret)`. A plain snippet goes to the clipboard plugin as before (no marks, never cleared); an encrypted one to `SecretCopies::copy` with `clear_delay(settings.clear_clipboard_after_secs)`.
- settings.rs: `clear_clipboard_after_secs` (0 never, 30, 60, 300), serde default 60, so settings files from before get 1 minute. A value that is not a choice counts as 60, in the backend (`clear_delay`) and in the dialog (`toClearAfter`).
- Settings dialog: new group "Clipboard" before "Auto-type" with the select `settings-clear-clipboard` and a hint (aria-describedby); texts in en, uk, de.
- Tests: 16 logic tests with a clipboard in memory; 6 tests of the Win32 code on a real Windows clipboard; routing tests in commands.rs (plain / encrypted / legacy encrypted, touch_last_used, no copy after a failure, copy errors returned); settings default tests; frontend tests for the select (options, default, unknown value, Never saved and kept, uk texts).
- Deviation from plan item 6: a user process may not create a window station with a name of its own (error 5), and CreateWindowStationW(NULL) gives the logon session's shared service station `Service-0x0-<LUID>$`. The Win32 tests move the process there (`PrivateWindowStation`), check that it is not WinSta0 before anything is written, and empty that station's clipboard afterwards. The user's clipboard (WinSta0) is never written: its sequence number stayed the same through the test runs.
- Smoke script: Tab stop of the new select (group, label, value "Через 1 хвилину", hint); no marks after the plain Enter copy; four marks before the text after the encrypted copy; an encrypted copy just before quitting must leave the clipboard empty once the copy has quit.
- Docs: CHANGELOG [Unreleased], README (en, uk, de), SECURITY.md (clipboard section, limitation, 0.4.0 entry), CLAUDE.md, DEVELOPMENT.md.
- Not verified: the Win32 tests on a GitHub-hosted runner (CreateWindowStationW and SetProcessWindowStation there); a locked session (handled like a busy clipboard, by design).

Verification (2026-12-04, release exe built from 74ff5e1 at 16:27):

- `npm run test:all`: frontend 632 passed (26 files); Rust 449 passed, 0 failed, 3 ignored (the three timing/report tests run by hand). Among them the 6 Win32 tests in secret_clipboard::system::tests and the 16 logic tests. `npm run lint` passed (tsc noEmit, clippy --all-targets -D warnings); `cargo fmt --check` clean.
- `just smoke` (NVDA 2026.2): first run stopped at step 1 (the known first-show race: NVDA read the newly started window through UI Automation, "веб-вміст, регіон", and kept the first Escape; DEVELOPMENT.md "Перший показ вікна після запуску"; window creation and showing are unchanged by this task). Second run with the user's permission: 93 steps OK, 0 failed, 0 skipped; NVDA checks 362 of 362. New step 30 read "Буфер обміну, групування | Очищати буфер обміну після копіювання зашифрованого сніпета, комбінований список, Через 1 хвилину, згорнуто, Стосується зашифрованих сніпетів, скопійованих клавішею Enter. Те, що ви скопіюєте тим часом, лишиться." Step 16: plain copy without marks; step 23: encrypted copy with all four marks before the text; step 84: clipboard empty after quitting with a waiting clearing.
- AC 2, with the user's consent an automated one-off check instead of a manual one (script kept outside the repo, scratchpad winv-check.ps1): Windows clipboard history on; a throwaway copy of the release exe created one plain and one encrypted snippet with texts unique to the run (pasted in two halves, so only the app's copy could hold a whole one) and copied each with Enter. The script looked through the history in memory only for these two texts and printed only found / not found: plain = found, encrypted = not found. It then deleted its own test entries from the history, put the user's clipboard text back, and confirmed that quitting left the clipboard empty.
- Final release exe copied to C:\5-quicksnippets\real_db\quick-snippets-TASK-58-74ff5e1.exe.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Enter on an encrypted snippet now copies its text together with the four Windows marks ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0 and Clipboard Viewer Ignore, written before the text in the same clipboard session (new module secret_clipboard.rs, straight through user32: arboard writes only three marks, after the text). The copy stays out of Win+V history and the cloud clipboard. A new setting "Clear the clipboard after copying an encrypted snippet" (Never, 30 s, 1 min, 5 min; default 1 min, also for existing settings files) empties the clipboard only while it still holds that copy (clipboard sequence number), retries a busy clipboard, and a clearing still waiting is done at quit. Plain snippets are copied as before: no marks, never cleared.

Verified: npm run test:all (632 frontend, 449 Rust incl. 6 tests on a real Windows clipboard in the logon session's service window station, never the user's), npm run lint, just smoke 93/93 steps and 362/362 NVDA checks (second run; the first stopped at the known first-show race), and AC 2 by an automated one-off check the user chose instead of a manual one: plain copy found in Win+V history, encrypted copy not found. Docs: CHANGELOG, READMEs en/uk/de, SECURITY.md, CLAUDE.md, DEVELOPMENT.md.

Risks / follow-ups: the Win32 clipboard tests have not run on a GitHub-hosted runner yet (CreateWindowStationW there); the first CI or release dry run will show it. Going back to 0.3.8 drops the setting (back to 1 minute after updating again), as the CHANGELOG says.
<!-- SECTION:FINAL_SUMMARY:END -->
