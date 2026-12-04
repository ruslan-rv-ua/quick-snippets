---
id: TASK-50
title: Remove the Ctrl+Shift+Space "announce selected snippet" shortcut
status: To Do
assignee: []
created_date: '2026-12-04T08:21:29Z'
updated_date: '2026-12-04T10:05:23Z'
labels:
  - accessibility keyboard
milestone: m-10
dependencies: []
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Ctrl+Shift+Space shortcut ("Announce the selected snippet (screen reader)") does not work in 0.3.7: pressing it gives the user nothing useful. The user decided the feature is not needed at all (2026-12-04): a screen reader already reads the selected snippet as the selection moves, so the shortcut is removed instead of fixed.

Known places at the time of writing (check again, there may be more):
- src/hooks/useKeyboard.ts: the Ctrl+Shift+Space handler, `onAnnounce` in the handler type and the comment listing shortcuts
- src/App.tsx: `handleAnnounce` and `onAnnounce: handleAnnounce`
- src/hooks/__tests__/useKeyboard.test.ts: `onAnnounce` in the test handlers
- src/i18n/translations.ts: the shortcut-list entries in en, uk, de (the in-app shortcut help; it now has 21 items)
- README.md, README_UK.md, README_DE.md: the shortcut table rows
- scripts/smoke-nvda.ps1: the expected help item 'Оголосити вибраний сніпет' in the list of help texts
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Ctrl+Shift+Space does nothing in the app window (no toast, no announcement)
- [ ] #2 The announce handler and its wiring are gone from the code, with no leftover unused code or translation keys
- [ ] #3 The in-app shortcut help no longer lists Ctrl+Shift+Space in en, uk and de, and its item count is one less
- [ ] #4 README.md, README_UK.md and README_DE.md no longer mention the shortcut
- [ ] #5 just smoke no longer expects the removed help item and passes
- [ ] #6 CHANGELOG.md [Unreleased] says the shortcut was removed
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
