---
id: TASK-58
title: >-
  Encrypted snippet copied with Enter: keep it out of clipboard history and
  clear it after a set time
status: To Do
assignee: []
created_date: '2026-12-04T12:22:51Z'
updated_date: '2026-12-04T12:29:33Z'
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
- [ ] #1 Enter on an encrypted snippet puts its text in the clipboard together with ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0 and Clipboard Viewer Ignore, written in the same clipboard session as the text
- [ ] #2 With Windows clipboard history on, an encrypted snippet copied with Enter does not appear in Win+V history, while a plain snippet copied with Enter still does (checked by hand)
- [ ] #3 Settings has a choice "Clear the clipboard after copying an encrypted snippet" with Never, after 30 seconds, after 1 minute and after 5 minutes; the default is after 1 minute, also for existing settings files
- [ ] #4 When the time is up the clipboard is emptied only if it still holds that copy; if anything was copied since, by the user or another program, it is left alone
- [ ] #5 A clearing still pending when the app quits is done at quit; a clearing that finds the clipboard busy or the session locked is retried
- [ ] #6 Plain snippets copied with Enter behave as before: no marks, never cleared
- [ ] #7 The CHANGELOG tells users that the copy of an encrypted snippet is now cleared after 1 minute by default and where to change it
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
Decision of the user (2026-12-04): the default of the clearing setting is "after 1 minute" (TASK-52 recommendation confirmed).
<!-- SECTION:NOTES:END -->
