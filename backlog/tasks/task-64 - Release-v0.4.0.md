---
id: TASK-64
title: Release v0.4.0
status: Done
assignee:
  - '@claude'
created_date: '2026-12-05T14:44:18Z'
updated_date: '2026-12-05T15:02:45Z'
labels:
  - release
milestone: m-11
dependencies: []
references:
  - DEVELOPMENT.md
  - CHANGELOG.md
  - .github/workflows/release.yml
priority: medium
ordinal: 12000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Ships the changes made after 0.3.8 (CHANGELOG [Unreleased]): TASK-58 (an encrypted snippet copied with Enter stays out of clipboard history and is cleared after a set time), TASK-60 (copying encrypted snippets with Enter is a Settings choice, off by default), TASK-59 (auto-type by pasting through the clipboard, a Settings choice), TASK-62 (Ctrl+Shift+Enter auto-types and then presses Enter; Ctrl+Enter and Alt+Enter in the main window do nothing). TASK-51 and TASK-52 were research only. A minor release: settings.json gains new fields (git diff v0.3.8..develop touches settings.rs only, db.rs and crypto.rs unchanged); the CHANGELOG "Before you upgrade" notes cover going back to 0.3.8.

Same procedure as v0.3.8 (DEVELOPMENT.md "Release Process"; see the archived TASK-56). CI does not run on push. The Release workflow runs lint and both test suites on a clean machine first; if the database rescue tests fail there on their time limits, that is TASK-57 (milestone Later): ask the user. A dry run of the Release workflow (dry_run, version 0.0.0..dryrun) on main comes before the real run. Every push and every workflow run only with the user's OK, asked separately; just smoke only with the user's permission. Replace the generated release notes with the v0.4.0 CHANGELOG section. Finish with --no-ff and --notag: the Release workflow creates the tag.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Version 0.4.0 in src-tauri/Cargo.toml, src-tauri/tauri.conf.json and package.json (and both lock files)
- [x] #2 CHANGELOG.md has a v0.4.0 section with user-facing notes only, and the GitHub release notes are that section
- [x] #3 git flow release finished with --no-ff: main and develop contain the release and are pushed; tag v0.4.0 created by the Release workflow
- [x] #4 A dry run of the Release workflow passed before the real run
- [x] #5 The GitHub release v0.4.0 has quick-snippets-0.4.0-windows-x64.zip and its .sha256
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
1. Check CHANGELOG [Unreleased] (user-visible only) and formats since 0.3.8.
2. git flow release start 0.4.0; version 0.4.0 in the three files and both lock files; [Unreleased] becomes v0.4.0 - 2026-12-05.
3. npm run test:all, npm run lint, cargo fmt --check, npx tauri build --no-bundle, just smoke with the user's permission.
4. Copy the exe to C:\5-quicksnippets\real_db\.
5. git flow release finish 0.4.0 --no-ff --notag --no-push; push main and develop with the user's OK.
6. Dry run of the Release workflow on main with the user's OK.
7. Real Release workflow with the user's OK; check tag, ZIP, .sha256; notes = CHANGELOG section.
8. Notes, final summary, Done.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Checks before the release:
- CHANGELOG [Unreleased] holds only user-visible entries (Before you upgrade, Added, Changed) from TASK-58, TASK-59, TASK-60 and TASK-62.
- git diff v0.3.8..develop: db.rs and crypto.rs unchanged; settings.rs gains the new fields (minor release); the CHANGELOG covers going back to 0.3.8.

Checks on release/0.4.0 (version bump dc35c43):
- npm run test:all: 711 Vitest tests and 533 Rust tests (3 ignored), all pass. npm run lint: pass. cargo fmt --check: pass.
- npx tauri build --no-bundle: OK (the first try failed because an old build from target\release was still running; closed with the user's OK). exe 3,941,888 bytes, file version 0.4.0, SHA-256 AC25790E960F437EBFD4A6202CD242AEA682D92637C9B2FF45180149C6A5839C.
- just smoke NOT run, the user's choice (asked twice in the question dialog): the program code is unchanged since the TASK-62 smoke run (112/112 steps on 2fb2a13); since then only docs, the smoke script and the version changed, and window creation and show are unchanged since 0.3.8.
- No new user-facing strings in this task.
- Release build copied to C:\5-quicksnippets\real_db\quick-snippets-TASK-64-dc35c43.exe (same SHA-256).

Release: git flow release finish 0.4.0 --no-ff --notag --no-push: main got merge a964b55, develop 7a2a3f8; no local tag. Pushed main and develop with the user's OK. Dry run 47532833201 on main a964b55 (version 0.0.0..dryrun, the user's OK): success; every check, the build and the package passed, tag and release steps skipped; package quick-snippets-0.0.0..dryrun-windows-x64.zip with quick-snippets.exe, LICENSE and README.md.

- Release workflow 47533393253 on main a964b55 (version 0.4.0, the user's explicit OK): success on the first try. Tag v0.4.0 is on a964b55.
- Release https://github.com/ruslan-rv-ua/quick-snippets/releases/tag/v0.4.0 (not a draft or pre-release) has quick-snippets-0.4.0-windows-x64.zip (2,041,045 bytes) and its .sha256; the checksum e8374dbfb0a4a7bbaf02754492fb46f54749d512cb8bf5242109a2ccf990bf0d matches the downloaded ZIP and GitHub's digest. The ZIP holds quick-snippets.exe (file version 0.4.0, 3,909,120 bytes), LICENSE and README.md.
- The generated notes were replaced with the v0.4.0 CHANGELOG section from main without its heading line; checked to be identical.
- Not done in this task (not in its brief): running Excavator in scoop-bucket now (it also runs daily) and updating the user's Scoop copy.
- The other Done tasks of m-11 stay Done and are not archived, as with TASK-56.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Released v0.4.0, a minor release with the user-visible changes made after 0.3.8: copying encrypted snippets with Enter is a Settings choice, off by default (TASK-60); such a copy stays out of clipboard history and is cleared after a set time (TASK-58); auto-type can paste through the clipboard (TASK-59); Ctrl+Shift+Enter auto-types and then presses Enter, and Ctrl+Enter and Alt+Enter in the main window do nothing (TASK-62). Version bumped in the three files and both lock files, [Unreleased] turned into the v0.4.0 CHANGELOG section, git flow release finished with --no-ff (main merge a964b55), main and develop pushed. A dry run of the Release workflow passed, then the real run created tag v0.4.0 and published the ZIP and .sha256; the release notes are the changelog section. Verified with npm run test:all (711 Vitest, 533 Rust), npm run lint, cargo fmt --check, the local release build and the published checksum; just smoke was not run, by the user's choice, since the program code is the one TASK-62 smoke-tested.
<!-- SECTION:FINAL_SUMMARY:END -->
