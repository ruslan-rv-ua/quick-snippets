---
id: TASK-57
title: 'Rescue tests: 1-second limits too tight for slow GitHub runners'
status: To Do
assignee: []
created_date: '2026-12-04T11:49:44Z'
labels:
  - test
  - flaky
  - conditional
milestone: m-2
dependencies: []
references:
  - src-tauri/src/db.rs
  - .github/workflows/release.yml
priority: low
ordinal: 8000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: on 2026-12-04 the first Release workflow run for v0.3.8 (run 47325279879) stopped in "Rust tests" on one test, `db::tests::test_rescue_if_damaged_with_a_garbage_id_asks_at_once`: `recv_timeout(Duration::from_secs(1))` panicked with "the dialog comes within a second: Timeout". No tag or release had been created. The GitHub runner was slow that time (the Rust suite took 33 s there against 14 s locally); locally the test passes in about 0.1 s, three runs in a row. The second run (47326331904) passed without any change. Details in the archived/finished TASK-56 notes.

The 1-second limit is there on purpose: the rescue tests run the rescue in a thread and wait at most a fixed time, so that a rescue that never ends (for example a loop over a garbage id such as 5374248273442940325 from a damaged page, see `snippet_ceiling`) fails its test instead of hanging the single-threaded test run. Any change must keep that protection. The same 1-second pattern is also in `test_rescue_if_damaged_yes_puts_a_snippet_with_overwritten_dates_last` (src-tauri/src/db.rs), and the helper `copy_within` takes a limit as well.

When to do it (conditional, may never be needed): only if such a timeout fails again in CI or in the Release workflow (once more is enough), or if the user decides to harden the tests before a release. Until then a single failure is treated as a slow runner and the workflow is simply run again, with the user's OK. Before starting, ask the user whether the task is still wanted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every rescue test in src-tauri/src/db.rs that waits for a thread with a fixed limit uses a limit that a slow GitHub runner meets (for example several seconds), the same value or helper for all of them
- [ ] #2 A rescue that never ends still fails its test within that limit instead of hanging the test run
- [ ] #3 npm run test:rust and npm run lint pass; no other test changes its meaning
- [ ] #4 The change is checked once with a Release dry run (see DEVELOPMENT.md), not with a real release
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
