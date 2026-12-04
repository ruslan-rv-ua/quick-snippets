---
id: TASK-59
title: Auto-type by pasting through the clipboard (Settings choice, off by default)
status: To Do
assignee: []
created_date: '2026-12-04T12:23:04Z'
updated_date: '2026-12-04T14:51:53Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision of the user (2026-12-04): encrypted snippets are no longer "always typed". They follow the auto-type method only while copying encrypted snippets is allowed (new TASK-60, off by default); while copying is off they are typed. Reason: Enter already puts an encrypted snippet into the clipboard for a minute or more (TASK-58), so forbidding a paste that keeps it there for a fraction of a second protected nothing and pushed users to Enter. Added: AC on a failed restore after pasting an encrypted snippet; dependency on TASK-60.
<!-- SECTION:NOTES:END -->
