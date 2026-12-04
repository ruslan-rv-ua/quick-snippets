---
id: TASK-55
title: Search finds snippets when the query is typed in the wrong keyboard layout
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T08:56:10Z'
updated_date: '2026-12-04T10:02:52Z'
labels:
  - search keyboard
milestone: m-10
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
- [x] #1 A query typed with the right keys in another installed layout finds the same snippets as the intended query (for example "іуфкср" in the Ukrainian layout finds "search")
- [x] #2 Works for any pair of layouts installed in Windows, at least English, Ukrainian and German, without hand-made tables or registry changes
- [x] #3 Queries typed in the right layout give the same results and order as before; wrong-layout variants do not push better direct matches down
- [x] #4 Search stays fast enough for typing (the 100 ms debounce) on a large snippet list
- [x] #5 Rust tests cover en, uk and de, mixed queries, and a layout that is not installed
- [x] #6 Works without a setting (on by default) unless the work shows that an on/off option is needed
- [x] #7 CHANGELOG.md [Unreleased] and the READMEs describe the new search behaviour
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

Verification (2026-12-04, feature/wrong-layout-search):
- AC1: tests search::test_ukrainian_layout_finds_english_title ("іуфкср" -> "Search engines"), test_english_layout_finds_ukrainian_title ("ghbdsn" -> "Привіт"), test_wrong_layout_query_finds_every_snippet_the_intended_query_finds (156 titles of en/uk/de words; 10 typed/intended pairs incl. two-word ones: the typed query finds every snippet the intended one finds), commands::test_search_snippets_finds_query_typed_in_another_layout (real SQLite database), keyboard_layouts::test_installed_english_and_ukrainian_convert (the real tables of this computer: "іуфкср" -> "search"). Timing report: "іуфкср" finds the same 4375 of 20,000 titles as "search".
- AC2: product code has no tables: layout_list + read_table read whatever Windows has installed; test_tables_read_from_windows compares en-US with its fixture exactly and checks the Ukrainian letter rows. Pairs en/uk, en/de and uk/de covered by tests. No registry, no LoadKeyboardLayout/ActivateKeyboardLayout; ToUnicodeEx with flag 4 leaves the keyboard state alone.
- AC3: test_search_without_other_layouts_gives_what_it_gave_before and test_fuzzy_match_finds_what_it_found_before compare with a verbatim copy of the old search (mod before) on 1,371 titles x 135+ queries; test_search_with_layouts_keeps_the_results_as_typed_first_and_in_order checks that with en+uk+de the old result list is the start of the new one, unchanged; test_results_as_typed_come_before_wrong_layout_results.
- AC4: timing_report_search, release profile, 20,000 titles, en+uk+de: 10-13 ms per query (before: 11-54 ms without layouts); tables read once in 0.4 ms, list check ~1 microsecond. Far under the 100 ms debounce.
- AC5: en/uk/de fixtures (en-US and Ukrainian (Enhanced) dumped from Windows 11, German from KBDGR); mixed queries: "sуфкср", "адр лншм", "search утпшту", "утпіуф" (split), "штм 2024б" (digits, punctuation); not installed: test_layout_that_is_not_installed_is_not_used (German-typed "yoo" and Russian "ыуфкср" with only en+uk), test_one_layout_converts_nothing.
- AC6: no setting. Not needed: results as typed stay first and unchanged; extra results only come after them.
- AC7: CHANGELOG [Unreleased] "Added"; README.md, README_UK.md, README_DE.md (features bullet and a paragraph after "Finding and copying a snippet").
- DoD: npm run test:all (625 Vitest, 418 Rust, 3 ignored timing/print tests), npm run lint, cargo fmt --check pass. No new user-facing strings in the UI. No change to focus, dialogs or announcements, so no just smoke (TASK brief: probably not needed); the window was not driven by simulated keys.
- Release build (npx tauri build --no-bundle) from 056f8ef: C:\5-quicksnippets\real_db\quick-snippets-TASK-55-056f8ef.exe, 3,908,608 bytes (+8 KB), SHA-256 53A866D7...936ADE. Not run there.
- Not done: CLAUDE.md (module table, state flow) was not updated: the edit was refused by the auto-mode permission check; proposed text in the session hand-over note.
- Known limits: the search box and NVDA still show/read the letters as typed; short queries list more results (after the ones as typed), so the "N results" count is larger; a word typed half in each of two Latin layouts (en/de) without a space is not converted part by part.

Merged into develop: git flow feature finish --no-ff, merge commit 025263c (not pushed); its tree is the same as the feature tip c3304eb, where test:all, lint and fmt passed.

CLAUDE.md updated afterwards (2026-12-04): state flow, search.rs row, new keyboard_layouts.rs row, Windows-only list. The user tested the build by hand: all 16 checks work.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The search now also finds snippets when the query was typed in the wrong keyboard layout: it reads each word as typed on the same physical keys in every other layout installed in Windows ("іуфкср" in the Ukrainian layout finds "search", "ghbdsn" in English finds "Привіт", German "yoo" finds "zoo"). The tables come from Windows (GetKeyboardLayoutList, MapVirtualKeyExW, ToUnicodeEx with flag 4), so any installed layout works, nothing is hand-made, and nothing in Windows changes (no switch, no loaded layout, no registry). Results as typed come first, exactly as before (proved against a verbatim copy of the old search); results found through another layout follow. No setting. The matcher was rewritten without allocations and with a one-pass split check, so 20,000 titles take 10-13 ms with three layouts instead of 11-54 ms before. Docs: CHANGELOG [Unreleased], README.md/README_UK.md/README_DE.md. Checks: test:all (625 + 418), lint, fmt pass; release exe in real_db as quick-snippets-TASK-55-056f8ef.exe. Not done: CLAUDE.md module table (edit refused by the permission check; proposed text in the hand-over note). Risks/limits: the search box and NVDA still show the letters as typed; short queries list more results after the usual ones; not tried in the real window (no simulated keys).
<!-- SECTION:FINAL_SUMMARY:END -->
