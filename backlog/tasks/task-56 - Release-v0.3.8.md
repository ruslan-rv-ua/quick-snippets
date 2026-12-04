---
id: TASK-56
title: Release v0.3.8
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-04T11:22:24Z'
updated_date: '2026-12-04T11:23:33Z'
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
- [ ] #1 Version 0.3.8 in src-tauri/Cargo.toml, src-tauri/tauri.conf.json and package.json (and both lock files); just final-checks passes
- [ ] #2 CHANGELOG.md has a v0.3.8 section with user-facing notes only, and the GitHub release notes are that section
- [ ] #3 git flow release finished with --no-ff: main and develop contain the release and main has a release merge commit; tag v0.3.8 created by the Release workflow
- [ ] #4 The GitHub release has the ZIP and its .sha256, and the Scoop manifest shows 0.3.8 after Excavator runs
- [ ] #5 The user's Scoop copy is updated to 0.3.8 after a backup of its data folder; data checksums match before and after
- [ ] #6 The release build is copied to C:\5-quicksnippets\real_db\ as quick-snippets-TASK-<id>-<short commit>.exe
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
