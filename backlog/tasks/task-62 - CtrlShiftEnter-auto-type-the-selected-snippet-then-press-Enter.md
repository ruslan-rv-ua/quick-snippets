---
id: TASK-62
title: 'Ctrl+Shift+Enter: auto-type the selected snippet, then press Enter'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-05T13:00:29Z'
updated_date: '2026-12-05T14:35:40Z'
labels:
  - keyboard
  - autotype
milestone: m-11
dependencies: []
references:
  - src/hooks/useSearchBoxKeyboard.ts
  - src/App.tsx
  - src/components/PasswordModal.tsx
  - src-tauri/src/commands.rs
  - src-tauri/src/autotype.rs
  - src-tauri/src/paste.rs
  - scripts/smoke-nvda.ps1
ordinal: 10000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The user's request of 2026-12-04, researched in TASK-51 (its notes are the reference: the key comparison, the risks, the timing for both auto-type methods). A key in the main window auto-types the selected snippet into the active program as Shift+Enter does (typed character by character, or pasted when chosen in Settings) and then presses Enter there, so a chat message, a terminal command, a search query or a login goes out at once. The app knows when the text is in; a screen reader user who presses Enter by hand cannot hear when a long typed snippet ends, and an Enter pressed too early sends only the first part.

Sending cannot be undone, so the Enter comes only when the app is sure the text arrived where the auto-type began, with no modifier key down. The user's decisions of 2026-12-05: the key is Ctrl+Shift+Enter (Ctrl+Enter confirms every dialog, so a second press after a dialog closes would send the selected snippet); no setting; single-line snippets only (typing turns every line break into an Enter, and Windows Terminal's paste questions have "Paste anyway" as the default button); encrypted snippets as with Shift+Enter (password dialog first; typed, or pasted only while copying encrypted snippets is allowed).

`paste_session` in paste.rs marks the place for the Enter: after the target's read and the margin, before the clipboard is put back. In typing mode the Enter can be posted to the same window as the characters, so the same message queue keeps the order.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In the main window Ctrl+Shift+Enter auto-types the selected snippet as Shift+Enter does (typed, or pasted when chosen in Settings) and then presses Enter once in the target program; Enter and Shift+Enter keep their meaning
- [x] #2 Other modifier combinations with Enter do nothing in the main window (today Ctrl+Enter and Alt+Enter copy), so a stray Ctrl+Enter after a dialog closes neither copies nor sends
- [x] #3 An encrypted snippet gets the password dialog first, as with Shift+Enter, with a button naming the new action; it is then typed, or pasted only in paste mode while copying encrypted snippets is allowed, and Enter follows
- [x] #4 Only single-line snippets count (line breaks at the end do not): on a multi-line snippet nothing is typed or pasted and the window says so in a message screen readers read (for an encrypted snippet after the password)
- [x] #5 Line breaks at the end of a snippet are dropped before typing or pasting, so exactly one Enter is pressed
- [x] #6 Before typing or pasting, and again right before the Enter, the app waits until Shift, Ctrl, Alt and Windows are released (at most 2 s); if they stay down, nothing is typed (or no Enter is pressed) and the Windows error sound plays
- [x] #7 Enter is pressed only if typing or pasting succeeded and the foreground window and its focus window are still those of the start; otherwise the text stays unsent and the Windows error sound plays
- [x] #8 Typing: the Enter goes to the same window as the characters, after them and a short pause (tuned by hand and recorded in the notes; the SendInput fallback likewise). Pasting: the Enter is sent with SendInput after the target's read and the margin, before the clipboard is put back; no Enter when nobody read the paste
- [x] #9 Rust tests with stand-ins cover the order of the steps and that no Enter follows a failure, held modifier keys, a changed window or a multi-line snippet; frontend tests cover the keys and the message; just smoke covers Ctrl+Shift+Enter into its test window
- [x] #10 The F1 list, the READMEs (en, uk, de) and CHANGELOG describe the key, the single-line rule and that the Enter sends in chat programs
- [x] #11 Checked by hand with NVDA in both auto-type methods, with a plain and an encrypted snippet: Notepad, a browser text field, a chat program (for example Unigram or a web chat), Windows Terminal or the console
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
1. Backend (commands.rs, autotype.rs, paste.rs): `autotype_snippet_inner` gets `then_enter`. After reading (and decrypting) the snippet, line breaks at the end are dropped; a line break left inside gives the fixed error MULTI_LINE before the window hides (no sound). Typing path: wait for released Shift, Ctrl, Alt and Windows (2 s), note the foreground window and its focus window, type, pause, wait again, check the same windows, then post Enter to the window that got the characters (SendInput in the fallback). Paste path: `paste_session` notes the windows before Ctrl+V and, after the read and the margin, before the restore, waits for released keys, checks the windows and presses Enter with SendInput; no Enter when nobody read. Every refusal or failure after the hide plays the error sound. New Tauri command `autotype_snippet_then_enter`.
2. Frontend: Ctrl+Shift+Enter in useSearchBoxKeyboard (only plain Enter copies, only Shift+Enter types; other modifier combinations do nothing; a repeat is ignored); App handler; password dialog action with its own button; multi-line notice (toast in the main window, message above the buttons in the password dialog); constants mirrored in src/utils/errors.ts; strings in en, uk, de; F1 row.
3. Tests: Rust with stand-ins (order of steps; no Enter after a failure, held keys, a changed window or a multi-line snippet), paste_session steps, one test on the private window station; Vitest for the keys, the notice and the dialog.
4. Smoke: the home window records each Enter and the text at that moment; steps for typing, pasting, an encrypted snippet, the multi-line notice and Ctrl+Enter/Alt+Enter doing nothing; F1 row list.
5. Docs: F1 list, README en/uk/de, CHANGELOG [Unreleased], CLAUDE.md, DEVELOPMENT.md, SECURITY.md.
6. Checks: npm run test:all, npm run lint, just format and cargo fmt --check, release build, just smoke (with the user's permission), manual check list for the user (AC #11), copy to real_db.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The user's decision of 2026-12-05 (asked in the managing session after TASK-51): keep AC #2. In the main window Ctrl+Enter and Alt+Enter will do nothing (today they copy like Enter), so a stray Ctrl+Enter after a dialog closes neither copies nor sends.

Implementation (2026-12-05) in feature/autotype-then-enter: 2fb2a13 (code, with the READMEs: a test compares their shortcut tables with the F1 list), d0ba7a9 (docs), 81d8670 (smoke).

Backend
- commands.rs: autotype_snippet_inner(.., then_enter, steps); new command autotype_snippet_then_enter. single_line_length drops CR and LF at the end and gives MULTI_LINE for a line break inside. The check runs inside the database lock after reading (and decrypting), before touch_last_used (a refused snippet is not marked as used) and before the hide (no sound: the window shows the notice). The frontend gets only the fixed text.
- Typing (type_then_enter): wait for released Shift, Ctrl, Alt and Windows (2 s, else KEYS_HELD), note keyboard() (foreground window and its focus window, GetGUIThreadInfo), type, ENTER_PAUSE (200 ms), wait for the keys again, keyboard().is_still(start) (else TARGET_CHANGED), then press_enter(into): VK_RETURN posted to the window that took the characters (TypedInto::Window), or SendInput after the SendInput fallback (TypedInto::Input).
- Pasting: paste_session(.., then_enter, ..) notes keyboard() before Ctrl+V; after the target's read and the margin, before the restore: wait for the keys, same target, Enter with SendInput (scan code of the foreground layout). No Enter when nobody read the paste. A failed restore is reported over a failed Enter. Keys still held at the first wait in paste mode fail at once with KEYS_HELD instead of typing after another 2 s wait.
- Every failure after the hide plays the error sound, as before, and the text stays unsent.

Frontend
- useSearchBoxKeyboard: Enter copies, Shift+Enter types, Ctrl+Shift+Enter types and presses Enter (a key repeat is ignored); Ctrl+Enter, Alt+Enter and Windows+Enter do nothing.
- PasswordModal: action copy / autotype / autotypeEnter, with the button "Auto-type and press Enter"; MULTI_LINE shows above the buttons and the password stays.
- App: handleAutotypeEnter; MULTI_LINE gives an info toast for 8 s (ADVICE_TOAST_MS, also used by the copy-off notice); the window stays.
- errors.ts mirrors KEYS_HELD, TARGET_CHANGED and MULTI_LINE; autotypeFailureReason maps the two reasons.

ENTER_PAUSE (AC #8): 200 ms, the same margin as after a paste. The order of text and Enter is kept by the message queue (PostMessage to one window, SendInput into one input queue); the pause is for programs that handle input asynchronously, such as web pages. Checked by hand: see the manual check below.

Known limits, not changed here
- A key held long enough to repeat (about 0.5 s) can repeat into the target, as with Shift+Enter today (held Shift: TASK-63).
- A snippet of line breaks only types nothing and presses Enter.
- The main thread waits during the key waits and the pause (at most 2 s + 2 s + 0.2 s when typing), as it already did while typing.

Docs: F1 row (en, uk, de), README en/uk/de (feature, Getting Started, shortcut table, Auto-type settings, security bullet in en), CHANGELOG [Unreleased] (Added, Changed, downgrade note), SECURITY.md, CLAUDE.md, DEVELOPMENT.md (smoke steps).

Verification (2026-12-05)
- npm run test:all: Vitest 711 of 711 (26 files); Rust 533 passed, 3 ignored. npm run lint: OK. cargo fmt --check: OK.
- Release exe of 2fb2a13 (3,941,888 bytes), copied to C:\5-quicksnippets\real_db\quick-snippets-TASK-62-2fb2a13.exe.
- just smoke with the user's permission (about 16:18 to 16:23, 261 s): 112 of 112 steps, 430 of 430 NVDA checks, exit code 0. New steps: 16 (Ctrl+Enter and Alt+Enter do nothing; NVDA silent, clipboard unchanged, window stays), 19 (typed: the whole text, then one Enter; clipboard unchanged), 23 (pasted: one Enter after the whole text; the clipboard got its probe format back), 30 (encrypted, typed after the password; the dialog button reads «Надрукувати й натиснути Enter»), 39 (encrypted, pasted while copying is allowed), 91 (two lines: the notice read once, nothing typed, window and focus stay). Steps 53 and 54 read the new F1 row. The NVDA log had the one known error of NVDA's own script_caret_newLine (Enter in a text field, known since TASK-18). No line of the report held «сповіщення».
- Seen in step 23: the test window handled the pasted Enter after the clipboard had been put back. The app sends the Enter before the restore, but the target takes it from its input queue a moment later; the whole text was in the field before the Enter either way.
- AC #11: the user decided on 2026-12-05 not to check by hand and to count the automated checks (Vitest, Rust tests, just smoke). So ENTER_PAUSE (200 ms) was not tuned live in real programs (AC #8); the step list for a later manual check is TASK-62-manual-check.md in the managing session's notes folder.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Ctrl+Shift+Enter in the main window auto-types the selected snippet as Shift+Enter does (typed, or pasted when chosen) and then presses Enter once in the target program, so a chat message, a command or a search goes out. Single-line snippets only (line breaks at the end are dropped); a snippet of several lines gets a notice that screen readers read once, and nothing is typed. Enter comes only when the text went in, Shift, Ctrl, Alt and Windows are up and the keyboard is still in the same window and field; otherwise the Windows error sound plays and the text stays unsent. Encrypted snippets get the password dialog first, with the button "Auto-type and press Enter". Ctrl+Enter and Alt+Enter in the main window now do nothing.

Verified: Vitest 711, Rust 533 (+3 ignored), lint, cargo fmt --check, just smoke 112 of 112 steps and 430 of 430 NVDA checks, with new steps for typing, pasting, encrypted snippets, the multi-line notice and Ctrl+Enter/Alt+Enter. The manual check (AC #11) was waived by the user in favour of these automated checks, so the 200 ms pause before Enter was not tuned live.

Risks and follow-ups: a key held long enough to auto-repeat can repeat into the target (as with Shift+Enter; see TASK-63 for held Shift); with pasting, the target may handle the Enter after the clipboard was put back (harmless: the text is already in); a snippet of line breaks only presses a bare Enter.
<!-- SECTION:FINAL_SUMMARY:END -->
