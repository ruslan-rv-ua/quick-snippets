---
id: TASK-55
title: Search finds snippets when the query is typed in the wrong keyboard layout
status: To Do
assignee: []
created_date: '2026-12-04T08:56:10Z'
labels:
  - search keyboard
dependencies: []
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-54 (research), chosen by the user on 2026-12-04. Problem: the user presses Ctrl+Alt+Space while writing in another program in another layout (for example Ukrainian), types the query, and gets Ukrainian letters while the snippet titles are in English (or the other way round), so the search finds nothing until the layout is switched by hand.

TASK-54 found that making search understand such a query is the safer first step: it changes nothing in the system, behaves the same in both Windows layout modes, adds no NVDA announcements and cannot affect the program the user returns to. Its notes describe the approach: convert the query by physical key into the other installed layouts (tables built at start in Rust from the installed layouts, e.g. GetKeyboardLayoutList + ToUnicodeEx / VkKeyScanEx, so any installed layout works without hand-made tables and without the registry), search with every variant and keep the best score. Known downside: the search box still shows and NVDA still echoes the letters as typed.

Search today: src-tauri/src/search.rs (fuzzy match, multi-term AND), compares characters as typed, lowercased.

The user decided not to create the optional "switch the layout when the window appears" setting for now; it may be reconsidered after this task is in use (see TASK-54 notes).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A query typed with the right keys in another installed layout finds the same snippets as the intended query (for example "іуфкср" in the Ukrainian layout finds "search")
- [ ] #2 Works for any pair of layouts installed in Windows, at least English, Ukrainian and German, without hand-made tables or registry changes
- [ ] #3 Queries typed in the right layout give the same results and order as before; wrong-layout variants do not push better direct matches down
- [ ] #4 Search stays fast enough for typing (the 100 ms debounce) on a large snippet list
- [ ] #5 Rust tests cover en, uk and de, mixed queries, and a layout that is not installed
- [ ] #6 Works without a setting (on by default) unless the work shows that an on/off option is needed
- [ ] #7 CHANGELOG.md [Unreleased] and the READMEs describe the new search behaviour
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
