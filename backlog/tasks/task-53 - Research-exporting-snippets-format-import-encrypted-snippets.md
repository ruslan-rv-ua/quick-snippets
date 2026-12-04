---
id: TASK-53
title: 'Research: exporting snippets (format, import, encrypted snippets)'
status: To Do
assignee: []
created_date: '2026-12-04T08:32:28Z'
updated_date: '2026-12-04T10:05:23Z'
labels:
  - research export
milestone: m-11
dependencies: []
ordinal: 4000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: should QuickSnippets be able to export snippets, and if so, how? Nothing is decided yet, including whether it is worth doing at all.

Context at the time of writing:
- All snippets live in one SQLite file, quick-snippets-data/snippets.db next to the exe (portable app, no AppData). Copying that file is already a full backup, but it is readable only by this app.
- Encrypted snippets are stored as AES-256-GCM blobs (src-tauri/src/crypto.rs, permanent formats: legacy and `v2:`); each one may have its own password, and the plaintext never leaves the Rust backend (CLAUDE.md "Key invariant").
- Snippet fields: title (unique), content, encryption flag, created / modified / last used dates.

Questions to answer:
- Is export worth doing: who needs it and what for (backup, moving to another computer, sharing some snippets, reading or editing them elsewhere, leaving the app)?
- Which format, or several: for example JSON (exact, re-importable), CSV (spreadsheets), plain text or Markdown (people), formats of other snippet or text-expander programs. Line breaks, tabs and Unicode must survive.
- Whether import is needed then, and what happens on a title that already exists (skip, rename, replace).
- Encrypted snippets: leave them out, export them as they are (encrypted blob, readable only by QuickSnippets), or decrypt them with their passwords (where the plaintext then ends up on disk unprotected). Also whether to export all snippets or a chosen few.
- Where it would live in the UI and how it works with a screen reader (NVDA).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A short write-up (task notes or a Backlog doc) says whether export is worth adding, for which uses, with reasons
- [ ] #2 Candidate formats are compared and one or more are recommended
- [ ] #3 The write-up says whether import is needed and how title conflicts would be handled
- [ ] #4 The write-up recommends how encrypted snippets are handled, with the security trade-offs of each option
- [ ] #5 Follow-up implementation task(s) are proposed if the answer is yes; nothing is implemented in this task
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
