---
id: TASK-62
title: 'Ctrl+Shift+Enter: auto-type the selected snippet, then press Enter'
status: To Do
assignee: []
created_date: '2026-12-05T13:00:29Z'
updated_date: '2026-12-05T13:29:05Z'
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
- [ ] #1 In the main window Ctrl+Shift+Enter auto-types the selected snippet as Shift+Enter does (typed, or pasted when chosen in Settings) and then presses Enter once in the target program; Enter and Shift+Enter keep their meaning
- [ ] #2 Other modifier combinations with Enter do nothing in the main window (today Ctrl+Enter and Alt+Enter copy), so a stray Ctrl+Enter after a dialog closes neither copies nor sends
- [ ] #3 An encrypted snippet gets the password dialog first, as with Shift+Enter, with a button naming the new action; it is then typed, or pasted only in paste mode while copying encrypted snippets is allowed, and Enter follows
- [ ] #4 Only single-line snippets count (line breaks at the end do not): on a multi-line snippet nothing is typed or pasted and the window says so in a message screen readers read (for an encrypted snippet after the password)
- [ ] #5 Line breaks at the end of a snippet are dropped before typing or pasting, so exactly one Enter is pressed
- [ ] #6 Before typing or pasting, and again right before the Enter, the app waits until Shift, Ctrl, Alt and Windows are released (at most 2 s); if they stay down, nothing is typed (or no Enter is pressed) and the Windows error sound plays
- [ ] #7 Enter is pressed only if typing or pasting succeeded and the foreground window and its focus window are still those of the start; otherwise the text stays unsent and the Windows error sound plays
- [ ] #8 Typing: the Enter goes to the same window as the characters, after them and a short pause (tuned by hand and recorded in the notes; the SendInput fallback likewise). Pasting: the Enter is sent with SendInput after the target's read and the margin, before the clipboard is put back; no Enter when nobody read the paste
- [ ] #9 Rust tests with stand-ins cover the order of the steps and that no Enter follows a failure, held modifier keys, a changed window or a multi-line snippet; frontend tests cover the keys and the message; just smoke covers Ctrl+Shift+Enter into its test window
- [ ] #10 The F1 list, the READMEs (en, uk, de) and CHANGELOG describe the key, the single-line rule and that the Enter sends in chat programs
- [ ] #11 Checked by hand with NVDA in both auto-type methods, with a plain and an encrypted snippet: Notepad, a browser text field, a chat program (for example Unigram or a web chat), Windows Terminal or the console
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The user's decision of 2026-12-05 (asked in the managing session after TASK-51): keep AC #2. In the main window Ctrl+Enter and Alt+Enter will do nothing (today they copy like Enter), so a stray Ctrl+Enter after a dialog closes neither copies nor sends.
<!-- SECTION:NOTES:END -->
