---
id: TASK-50
title: Remove the Ctrl+Shift+Space "announce selected snippet" shortcut
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T08:21:29Z'
updated_date: '2026-12-04T10:55:58Z'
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
- [x] #1 Ctrl+Shift+Space does nothing in the app window (no toast, no announcement)
- [x] #2 The announce handler and its wiring are gone from the code, with no leftover unused code or translation keys
- [x] #3 The in-app shortcut help no longer lists Ctrl+Shift+Space in en, uk and de, and its item count is one less
- [x] #4 README.md, README_UK.md and README_DE.md no longer mention the shortcut
- [x] #5 just smoke no longer expects the removed help item and passes
- [x] #6 CHANGELOG.md [Unreleased] says the shortcut was removed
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
1. Remove the Ctrl+Shift+Space handler and onAnnounce from useKeyboard.ts, handleAnnounce from App.tsx, onAnnounce from the test handlers.
2. Remove the help entry in en/uk/de and the "of" translation key that only handleAnnounce used.
3. Remove the README rows (en/uk/de) and the expected help item in scripts/smoke-nvda.ps1.
4. Add a test that Ctrl+Shift+Space runs no handler; CHANGELOG [Unreleased] Removed.
5. lint, test:all, release build, just smoke.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Also removed the "of" translation key (en/uk/de): only handleAnnounce used it. The "encrypted" key stays (EditSnippetModal uses it). The useKeyboard comment no longer lists Space among the special keys, since no shortcut uses it now.

Checks: npm run lint OK; npm run test:all OK (626 frontend, 418 Rust). Release exe built from 2f2a609.
just smoke run 1: step 1 failed (start-up: NVDA read "web content, region", then the window hid), 90 steps skipped; the build had just finished, a known first-show timing problem, unrelated to this change. Run 2 with the same exe: 91 steps OK, 0 failed, NVDA checks 355 of 355; help steps 34-38 OK with 20 items.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Removed the Ctrl+Shift+Space shortcut ("Announce the selected snippet (screen reader)"): it did nothing useful in 0.3.7 and screen readers already read the selected snippet as the selection moves. Gone: the handler and onAnnounce (useKeyboard.ts), handleAnnounce (App.tsx), the help entry in en/uk/de (21 -> 20 items), the now unused "of" translation, the README rows in three languages and the expected help item in the NVDA smoke test. A new test checks that the key combination runs no handler and keeps its default. CHANGELOG [Unreleased] has a Removed entry.
Verified: lint, test:all (626 + 418), release build, just smoke 91/91 steps and 355/355 NVDA checks (second run; the first stopped at the start-up step, unrelated to this change).
<!-- SECTION:FINAL_SUMMARY:END -->
