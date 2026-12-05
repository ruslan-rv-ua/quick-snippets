---
id: TASK-61
title: Stop NVDA from reading every select's value when the settings dialog opens
status: To Do
assignee: []
created_date: '2026-12-05T12:11:30Z'
updated_date: '2026-12-05T12:13:02Z'
labels:
  - accessibility frontend settings
milestone: m-2
dependencies: []
references:
  - src/components/SettingsModal.tsx
  - scripts/smoke-nvda.ps1
priority: low
ordinal: 9000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
When the settings dialog opens, NVDA sometimes reads the selected value of every select first and only then the dialog: "Темна, 1 із 2 | Українська, 3 із 4 | Через 1 хвилину, 3 із 4 | Друкувати по символу, 1 із 2 | Налаштування, діалог, QuickSnippets версія 0.3.8 | Вигляд і мова, групування | Тема, комбінований список, Темна, згорнуто". The user works with NVDA, so these phrases come before the dialog's name at most openings they make (they open the settings rarely, and it happens mostly at the first openings after the app starts), and each new select adds one more.

In the just smoke run of 2026-12-05 (TASK-59) it happened in 5 of 13 openings: steps 18, 27, 36, 60 and 99, not in 47, 54, 56 to 58, 91, 100 and 104. Smoke runs of 0.3.1, 0.3.3, 0.3.4, 0.3.5 and 0.3.7 show the same with the selects of their time, so it is not new. The smoke checks do not catch it: the extra phrases contain no forbidden word.

The dialog already appears only once the settings are loaded, so the selects do not change value after they appear; the cause is unknown and may lie in WebView2 or in NVDA, where a reliable workaround may not exist.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The cause is found and recorded in the task notes: what makes NVDA read the select values, and why mostly at the first openings after the app starts
- [ ] #2 Before any code change, the proposed fix is recorded in the task notes and approved by the user; if no reliable fix exists, the notes say why and the task closes without a code change
- [ ] #3 With the fix, opening the settings dialog (also the first time after the app starts) makes NVDA say no select value before the dialog's name, and the dialog is read as now: title, version, group, first control
- [ ] #4 just smoke checks at every opening of the settings dialog that no select value is said before the dialog's name, and passes
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
