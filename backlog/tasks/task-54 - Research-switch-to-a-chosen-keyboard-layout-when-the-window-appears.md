---
id: TASK-54
title: 'Research: switch to a chosen keyboard layout when the window appears'
status: To Do
assignee: []
created_date: '2026-12-04T08:36:51Z'
labels:
  - research keyboard settings
dependencies: []
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: should QuickSnippets switch to a chosen keyboard layout (input language) by itself when its window appears? Typical case: the user writes in Ukrainian in another program, presses Ctrl+Alt+Space, and the search box gets Ukrainian letters while the snippet titles are in English (or the other way round), so the first search goes wrong and the layout has to be switched by hand.

Context at the time of writing:
- App shortcuts already work in any layout (they use the physical key, `event.code`, in src/hooks/useKeyboard.ts); only text typed into the search box and the dialogs depends on the layout.
- The window is shown by `show_main_window` in src-tauri/src/lib.rs and hidden on blur or Escape; auto-type sends characters (WM_CHAR / SendInput Unicode), which should not depend on the layout, but check.

Questions to answer:
- Is it worth doing, or are there better answers (for example search that also matches text typed in the wrong layout, such as "ыуфкср" for "search")?
- How Windows handles layouts: per thread / per window by default, or one for all apps when "Let me use a different input method for each app window" is off; what the app can switch (ActivateKeyboardLayout, WM_INPUTLANGCHANGEREQUEST) and whether that changes the layout of the program the user goes back to.
- Returning to the previous program: its layout must stay as it was after QuickSnippets hides.
- Screen reader (NVDA): it announces layout changes; whether that adds noise at every show, and whether it disturbs the first show at start-up (see "Window at start" in CLAUDE.md).
- Settings: off by default or not, how to pick the layout (from the installed ones), what happens if that layout is removed later.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons, and compares it with alternatives such as wrong-layout search
- [ ] #2 The write-up explains how Windows per-app and global layout modes affect the feature and confirms the previous program keeps its layout
- [ ] #3 The effect on NVDA (layout announcements, the first show at start-up) is described
- [ ] #4 A recommendation is given for the setting (default, how the layout is chosen) and the follow-up implementation task(s); nothing is implemented in this task
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
