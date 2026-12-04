---
id: TASK-55
title: Search finds snippets when the query is typed in the wrong keyboard layout
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-04T08:56:10Z'
updated_date: '2026-12-04T09:24:52Z'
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

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. New module src-tauri/src/keyboard_layouts.rs: read the installed layouts from Windows (GetKeyboardLayoutList; per layout MapVirtualKeyExW scan code -> key code and ToUnicodeEx with flag 4, "keep the keyboard state") for the 48 keys of the typing area (scan codes, i.e. physical keys) in 4 shift states (none, Shift, AltGr, Shift+AltGr). LayoutConverter: one char map per ordered pair of different layouts; characters a layout does not type stay. InstalledLayouts (in AppState) asks for the layout list at every search and reads the tables again only when the list changed.
2. search.rs: results found as typed come first, exactly as before (same set, same order); after them the snippets found only with a word converted to another installed layout. Multi-word queries: each word as typed or converted (words typed in different layouts work). One word: best of its conversions, whole before split. Rewrite the matcher on char slices (no allocations, split fallback found in one pass) so that the extra variants cost nothing noticeable.
3. Tests: fixtures en-US and Ukrainian (Enhanced) dumped from Windows 11, German from KBDGR (kbdlayout.info); tests on the real Windows tables; equivalence with a verbatim copy of the old search; timing report (ignored test).
4. Docs: CHANGELOG [Unreleased], README.md / README_UK.md / README_DE.md, CLAUDE.md module table.
5. Checks: npm run test:all, npm run lint, just format; release build copied to C:\5-quicksnippets\real_db\.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Progress (2026-12-04):
- keyboard_layouts.rs reads the tables from Windows: on this computer en-US (HKL 0x04090409) and Ukrainian (Enhanced) (HKL 0xF0A80422) give exactly the expected tables (print_installed_tables, ignored test). German is not installed here; its fixture comes from kbdlayout.info/kbdgr (KBDGR.DLL), dead keys and Ctrl+Alt control codes left out as read_table leaves them out.
- Conversion is by scan code (physical key), not by key code: the German "z" sits on the key of the English "y", so a German-typed "yoo" becomes "zoo" in English.
- Order: results as typed first, exactly the old list (proved by tests against a verbatim copy of the old search on a generated corpus of titles and queries, with and without layouts); then the results found only through a converted word.
- Speed (timing_report_search, release profile, 20,000 titles, en+uk+de): before 11-54 ms per query without layouts; now 10-13 ms with the three layouts. The old split fallback allocated two strings per split and searched the title for each split; it is now found in one pass (longest start and longest end of the word found in order), with the same result. Reading the installed tables: 0.4 ms once (2 layouts); checking the list again: ~1 microsecond.
<!-- SECTION:NOTES:END -->
