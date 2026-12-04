---
id: TASK-51
title: 'Research: shortcut to auto-type the selected snippet and then press Enter'
status: To Do
assignee: []
created_date: '2026-12-04T08:24:19Z'
updated_date: '2026-12-04T11:54:21Z'
labels:
  - research keyboard autotype
milestone: m-11
dependencies:
  - TASK-52
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: is it worth adding one more shortcut in the main window that auto-types the selected snippet into the active program (as Shift+Enter does now) and then presses Enter there by itself? Typical use: a snippet that is a chat message, a command or a search query, sent at once without an extra key press.

The user's first idea for the key is Ctrl+Enter, but a better combination should be looked for.

Context at the time of writing:
- Main window today: Enter copies the selected snippet, Shift+Enter auto-types it (src/hooks/useKeyboard.ts; autotype in src-tauri/src/autotype.rs, flow in `autotype_snippet_inner` in commands.rs).
- Ctrl+Enter is already "Confirm or save, in every dialog" in the shortcut help. In the main window it is free, but the same key meaning "confirm" in dialogs and "type and send" in the list may confuse; candidates such as Ctrl+Shift+Enter or Alt+Enter should be compared.
- Screen reader users (NVDA) are the main audience; the window hides before typing, and a typing failure only plays the Windows error sound (TASK-42).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons
- [ ] #2 Key candidates (at least Ctrl+Enter, Ctrl+Shift+Enter, Alt+Enter) are compared for conflicts with existing app shortcuts, NVDA keys, Windows and common target programs
- [ ] #3 Risks of the automatic Enter are named (sending an unfinished message, multi-line snippets, a target that lost focus while typing) with a proposed way to handle each
- [ ] #4 A recommendation is given: key, whether it needs a setting, and the follow-up implementation task(s) to create; nothing is implemented in this task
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
Order (2026-12-04): done after TASK-52. Whether auto-type pastes or types decides part of this research: how long the target waits before the Enter, whether a multi-line snippet arrives as one paste, the focus risk. The write-up should cover both ways.
<!-- SECTION:NOTES:END -->
