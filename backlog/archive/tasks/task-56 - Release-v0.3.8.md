---
id: TASK-56
title: Release v0.3.8
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T11:22:24Z'
updated_date: '2026-12-04T11:46:23Z'
labels:
  - release model-sonnet effort-medium
milestone: m-10
dependencies: []
references:
  - DEVELOPMENT.md
  - CHANGELOG.md
  - .github/workflows/release.yml
priority: medium
ordinal: 7000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Ships the changes made after 0.3.7. For users (CHANGELOG [Unreleased]): TASK-55, the search also finds snippets when the query was typed in the wrong keyboard layout (Added); TASK-50, the Ctrl+Shift+Space "announce selected snippet" shortcut is removed (Removed). TASK-54 was research only. Planned as a patch release: snippets.db and settings.json keep the 0.3.7 format (git diff v0.3.7..develop of db.rs, settings.rs and crypto.rs is empty; Cargo.toml only gained the windows-sys feature Win32_UI_TextServices; checked by the managing session on 2026-12-04), so going back to 0.3.7 stays safe. The user asked for 0.3.8 (2026-12-04); if a format turns out to have changed, ask the user about the version again.

Same procedure as v0.3.7 (DEVELOPMENT.md "Release Process"; see the archived TASK-49 for every step and check). CI does not run on push, so do not wait for CI after pushing develop or main (develop has about 15 unpushed commits: push them with the release). The Release workflow runs lint and both test suites on a clean machine before the build; if a check fails there, read its log and ask the user before running it again. Replace the generated release notes with the v0.3.8 CHANGELOG section. Finish the release with --no-ff and --notag: main gets a release merge commit, and the Release workflow creates the tag.

The user's answers before the start (question dialog, 2026-12-04, managing session):
- How to work: «Автономно (Recommended)», that is everything (version bump, checks, push of main and develop, Release workflow, notes, Excavator, Scoop update) without further questions; stop only if something goes wrong.
- just smoke / just smoke-tray: «Без smoke (Recommended)». Reason given to the user: the TASK-50 session already ran just smoke on build 2f2a609, which holds every 0.3.8 change; the release only adds the version number; window creation and show code are unchanged since 0.3.7. So do NOT run either smoke test in this release.
- Update the user's Scoop copy to 0.3.8: «Так, оновити (Recommended)», with a backup of the data folder first and checksums before and after, as in TASK-49; the app is not started.

Recommended setup: Claude Sonnet 5.5, effort medium.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Version 0.3.8 in src-tauri/Cargo.toml, src-tauri/tauri.conf.json and package.json (and both lock files); just final-checks passes
- [x] #2 CHANGELOG.md has a v0.3.8 section with user-facing notes only, and the GitHub release notes are that section
- [x] #3 git flow release finished with --no-ff: main and develop contain the release and main has a release merge commit; tag v0.3.8 created by the Release workflow
- [x] #4 The GitHub release has the ZIP and its .sha256, and the Scoop manifest shows 0.3.8 after Excavator runs
- [x] #5 The user's Scoop copy is updated to 0.3.8 after a backup of its data folder; data checksums match before and after
- [x] #6 The release build is copied to C:\5-quicksnippets\real_db\ as quick-snippets-TASK-<id>-<short commit>.exe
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
1. Check that CHANGELOG [Unreleased] lists only user-visible changes and that snippets.db and settings.json keep the 0.3.7 format.
2. git flow release start 0.3.8; version 0.3.8 in package.json, tauri.conf.json, Cargo.toml and both lock files; [Unreleased] becomes "v0.3.8 - 2026-12-04".
3. On the release branch: npm run test:all, npm run lint, just final-checks, npx tauri build --no-bundle (no just smoke / smoke-tray: the user's choice).
4. Copy the release exe to C:\5-quicksnippets\real_db\ as quick-snippets-TASK-56-<short commit>.exe and compare SHA-256.
5. git flow release finish 0.3.8 --no-ff --notag --no-push; push main and develop (no tags).
6. Release workflow on main with version 0.3.8; check the ZIP and .sha256; release notes = the v0.3.8 CHANGELOG section.
7. Excavator in scoop-bucket; back up the Scoop data folder with checksums, scoop update quick-snippets, checksums after match; the app is not started.
8. Notes, acceptance criteria, final summary, status Done (not archived).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Checks before the release:
- CHANGELOG [Unreleased] held only the user-visible Added entry (TASK-55) and Removed entry (TASK-50).
- git diff v0.3.7..develop of db.rs, settings.rs and crypto.rs is empty: formats unchanged, so 0.3.8 stays a patch release and going back to 0.3.7 stays safe.

Checks on release/0.3.8 (version bump 20a6a82):
- npm run test:all: 626 Vitest tests in 26 files and 418 Rust tests (3 ignored), all pass. npm run lint (tsc + clippy --all-targets): pass.
- just final-checks: all automated checks pass; exe 3.7 MB.
- npx tauri build --no-bundle: OK, exe 3,908,096 bytes, file version 0.3.8, SHA-256 7C4A6704C183332BADE7E26112CD2A261FDD77EF52D94FBED2A16BAC5CDDB3F9.
- just smoke and just smoke-tray NOT run, the user's choice before the start (the TASK-50 session ran just smoke on 2f2a609, which holds every 0.3.8 change; window code unchanged since 0.3.7).
- No new user-facing strings in this task.
- The release build is copied to C:\5-quicksnippets\real_db\quick-snippets-TASK-56-20a6a82.exe (same SHA-256 as the build).

Release:
- Before the finish, the task's own status change was committed on the release branch (960a396 "chore(backlog): TASK-56 in progress"), since git flow finish needs a clean tree.
- git flow release finish 0.3.8 --no-ff --notag --no-push: main got the release merge commit f27c082 "Merge branch 'release/0.3.8'" (parents 896d467 and 960a396); develop got merge c2dc2cd; no local tag; release/0.3.8 deleted. Pushed main and develop (develop with its 16 earlier commits).
- Release workflow, first run 47325279879: failed in "Rust tests" before the tag and the release existed. One test, db::tests::test_rescue_if_damaged_with_a_garbage_id_asks_at_once, hit its 1-second limit (recv_timeout "the dialog comes within a second": Timeout) on a slow runner (the Rust suite took 33 s there, 14 s locally). Locally the test passed three runs in a row in 0.1 s. Asked the user (question dialog); answer: «Запустити ще раз (Recommended)».
- Second run 47326331904 on main f27c082: success in 9m50s. Tag v0.3.8 is on f27c082.
- Release https://github.com/ruslan-rv-ua/quick-snippets/releases/tag/v0.3.8 (not a draft or pre-release) has quick-snippets-0.3.8-windows-x64.zip (2,018,210 bytes) and its .sha256; the checksum dbe0f231c94b1e0bcf0094b2b9243a06692e472eaed9114a858a2698b9c56f38 matches the downloaded ZIP and GitHub's digest. The ZIP holds quick-snippets.exe (file version 0.3.8, 3,875,840 bytes, SHA-256 CF09F2D713C25DE293163CB48B88C9682548E9F6FD060020CDF35A2AD982898D), LICENSE and README.md.
- The generated notes were replaced with the v0.3.8 CHANGELOG section from main without its heading line; checked to be identical.
- Excavator run 47327888470 in scoop-bucket: success, commit bd16e2b "quick-snippets: Update to version 0.3.8"; bucket/quick-snippets.json shows 0.3.8, the v0.3.8 URL and the same hash.
- The user's Scoop copy: the data folder was first copied to C:\scoop\persist\quick-snippets\quick-snippets-data-backup-0.3.7-2026-12-04 (SHA-256 of both files identical). scoop update, then quick-snippets 0.3.7 -> 0.3.8 with the hash check OK. current points to 0.3.8, its exe is the one from the release ZIP, quick-snippets-data is still the junction to the persist folder, and the SHA-256 of both data files is the same before and after (settings.json 3F582A896B6EB678403EFF55646A252F3FD41094FA5A54FD8931703A4A2B409B, snippets.db E98F8110AFCC71AC62E235FCDE6679A9763D64732D1AC753097C214F12C8817E). The app was not running and was not started. The 0.3.7 folder stays, so scoop reset quick-snippets@0.3.7 can go back.
- real_db has the local release build from 20a6a82; f27c082 has the same code (the merge and a Backlog commit only).

Possible follow-up (not created, needs the user's OK): the 1-second limit in test_rescue_if_damaged_with_a_garbage_id_asks_at_once is too tight for GitHub runners and stopped the first release run.

DoD #5: this task changes no focus, dialog or announcement code (version and CHANGELOG only); just smoke for the 0.3.8 changes ran in TASK-50 on 2f2a609, and the user chose no smoke run for the release.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Released v0.3.8, a patch release with the user-visible changes made after 0.3.7: the search also finds snippets when the query was typed in the wrong keyboard layout (TASK-55), and the Ctrl+Shift+Space announce shortcut is removed (TASK-50). Database and settings formats are unchanged, so going back to 0.3.7 stays safe. Version bumped in the three files and both lock files, [Unreleased] turned into the v0.3.8 CHANGELOG section, git flow release finished with --no-ff so main has the release merge commit f27c082. The first Release run failed on a timing-limited Rust test on a slow runner (no tag or release was created); after the user's go-ahead the second run passed, created tag v0.3.8 and published the ZIP and .sha256. The release notes are the changelog section, and Excavator updated the Scoop manifest to 0.3.8 with the matching hash. Verified with npm run test:all (626 Vitest, 418 Rust), npm run lint, just final-checks and the published checksum; just smoke was not run, by the user's choice. The user's Scoop copy is updated to 0.3.8 after a backup of its data folder; the data checksums match before and after. Possible follow-up: loosen the 1-second limit of test_rescue_if_damaged_with_a_garbage_id_asks_at_once.
<!-- SECTION:FINAL_SUMMARY:END -->
