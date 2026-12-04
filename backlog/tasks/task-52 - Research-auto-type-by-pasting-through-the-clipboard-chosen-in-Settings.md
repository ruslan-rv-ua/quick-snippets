---
id: TASK-52
title: 'Research: auto-type by pasting through the clipboard, chosen in Settings'
status: To Do
assignee: []
created_date: '2026-12-04T08:26:37Z'
updated_date: '2026-12-04T10:05:23Z'
labels:
  - research autotype settings
milestone: m-11
dependencies: []
ordinal: 3000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: is it worth adding a second way to auto-type a snippet, by pasting it through the clipboard, next to the current way (typing it character by character)? The user would choose the way in Settings.

Why: typing character by character (PostMessage WM_CHAR, SendInput fallback; src-tauri/src/autotype.rs) is slow for long snippets and some programs handle it badly; a paste is instant and keeps the text exactly as it is.

What the user wants looked into above all: the clipboard side effects. The clipboard may already hold something of the user's (text, an image, files, several formats at once); what happens to it.

Points to cover, at the time of writing (add others found):
- Saving and restoring the previous clipboard content: all formats or only text, delayed-rendering formats, when it is safe to restore (the target may read the clipboard after the paste key), what if the user copies something in between.
- Windows clipboard history (Win+V) and cloud clipboard sync, clipboard managers: a pasted snippet, especially an encrypted one, would stay there. Windows has formats to keep data out of history and sync (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory, CanUploadToCloudClipboard); check them.
- Encrypted snippets: the plaintext would pass through the clipboard (Enter already copies it there today; compare).
- Which paste key to send (Ctrl+V, Shift+Insert) and programs where it differs or does nothing (consoles and terminals, programs run as administrator, which block simulated input from a normal program).
- Screen readers (NVDA): what is read during and after the paste, compared with typing now.
- How the setting would look (per app, maybe per snippet) and how it combines with the "type, then press Enter" idea of TASK-51.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons
- [ ] #2 The write-up says what happens to the previous clipboard content and recommends how to keep it (or why not), covering non-text content
- [ ] #3 The write-up covers clipboard history, cloud sync and clipboard managers, with a recommendation for encrypted snippets
- [ ] #4 Programs where pasting fails or behaves differently are listed, with the fallback proposed for them
- [ ] #5 A recommendation is given for the Settings option (names, default, scope) and the follow-up implementation task(s); nothing is implemented in this task
- [ ] #6 The write-up assesses the idea of always typing encrypted snippets character by character (never through the clipboard) and recommends for or against it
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
Idea from the user (2026-12-04): never paste encrypted snippets through the clipboard; always type them character by character, whatever the setting says. Then their plaintext would never reach the clipboard, its history or cloud sync through auto-type, and that part of the problem goes away. Check whether this is sensible: speed for long encrypted snippets, whether users would understand why the setting does not apply to them (say so next to the setting?), and how it fits with Enter, which already copies an encrypted snippet's plaintext to the clipboard.
<!-- SECTION:NOTES:END -->
