---
id: TASK-63
title: >-
  Shift+Enter typing: check whether a held Shift changes a typed Tab or line
  break
status: To Do
assignee: []
created_date: '2026-12-05T13:00:41Z'
labels:
  - autotype
  - keyboard
milestone: m-2
dependencies: []
references:
  - src-tauri/src/autotype.rs
  - src-tauri/src/paste.rs
  - src-tauri/src/commands.rs
priority: low
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen in TASK-51, not verified. Auto-type by typing (autotype.rs) does not wait for released modifier keys, unlike the paste (paste.rs waits up to 2 s). Shift+Enter starts it and the window hides 150 ms later, so Shift may still be down while the first characters are posted. WM_CHAR does not mind, but a Tab or a line break is posted as a key press (WM_KEYDOWN/WM_KEYUP), and a program that reads the key state for the modifiers of a key press (Chromium does) may take it as Shift+Tab (back to the previous field) or Shift+Enter (a new line instead of sending).

TASK-62's Ctrl+Shift+Enter waits for released modifier keys before it types; this task checks whether Shift+Enter needs the same, and can reuse that wait. The user's decision of 2026-12-05: a task of its own, milestone Later.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Checked by hand whether a Tab or line break that Shift+Enter types while Shift is still held arrives as Shift+Tab or Shift+Enter, at least in a browser text field and in Notepad; the result is recorded in the notes
- [ ] #2 If it does: typing with Shift+Enter waits until Shift, Ctrl, Alt and Windows are released before the first character (at most 2 s, as the paste does), and what happens when they stay down is agreed with the user and documented
- [ ] #3 If it does not: the task is closed with that evidence and no code change
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
