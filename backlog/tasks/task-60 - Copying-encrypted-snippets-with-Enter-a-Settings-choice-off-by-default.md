---
id: TASK-60
title: 'Copying encrypted snippets with Enter: a Settings choice, off by default'
status: To Do
assignee: []
created_date: '2026-12-04T14:51:29Z'
labels:
  - clipboard
  - security
  - settings
milestone: m-11
dependencies:
  - TASK-58
references:
  - src/App.tsx
  - src-tauri/src/commands.rs
  - src-tauri/src/settings.rs
  - src-tauri/src/secret_clipboard.rs
  - src/components/SettingsModal.tsx
ordinal: 4750
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Enter (or a click) on an encrypted snippet decrypts it and puts its text into the clipboard. TASK-58 (done, not released yet) marks that copy so it stays out of Win+V history, cloud sync and clipboard managers that respect the marks, and clears it after a set time (1 minute by default). While the copy is there, any program can still read it, a clipboard manager that ignores the marks keeps it, and a later Ctrl+V can paste it by mistake. Auto-type (Shift+Enter) types encrypted snippets without touching the clipboard, so it is the safer way.

Found on 2026-12-04 while reviewing TASK-59: forbidding the paste of encrypted snippets there (a fraction of a second in the clipboard) while Enter keeps them in the clipboard for a minute or more was inconsistent. The user chose to make copying encrypted snippets a setting, off by default. Copying stays available as a fallback where typing fails: windows run as administrator (Windows blocks the typed characters), programs that ignore typed characters, long or multi-line secrets. Without copying there is no other way to get such a text out, since decrypted text never reaches the interface.

With copying off, Enter does not ask for the password: it says why nothing was copied and how to go on (the user's choice). The notice has no button: it disappears by itself, a screen reader user cannot easily reach a button inside it, and Ctrl+Comma already opens the settings.

TASK-58's protection (the four marks, the clearing setting) stays as it is and applies whenever copying is on. TASK-58 has not been released, so users of 0.3.8 see one change in the next version: Enter no longer copies encrypted snippets unless they turn it on.

Open question for the user before implementing: while copying is off, does the clearing choice stay as it is, with a hint that it applies only when copying is on, or does it change in some way? (Disabled controls are hard to reach for screen reader users.)
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Settings has a choice "Allow copying encrypted snippets" in the Clipboard group; it is off by default, also for existing settings files
- [ ] #2 With it off, Enter or a click on an encrypted snippet asks for no password, decrypts nothing and leaves the clipboard untouched; the backend refuses such a copy too
- [ ] #3 With it off, a notice says that copying encrypted snippets is turned off, that Shift+Enter types the snippet, and that copying can be turned on in the settings (Ctrl+Comma), Clipboard group; screen readers read it once; it has no button
- [ ] #4 With it on, Enter or a click on an encrypted snippet copies it exactly as TASK-58 does (the four marks, cleared after the set time)
- [ ] #5 Plain snippets are copied as before whatever the setting, and Shift+Enter on an encrypted snippet types it as before whatever the setting
- [ ] #6 The CHANGELOG [Unreleased] entries from TASK-58 are reworded together with this change, so users of 0.3.8 read one story: encrypted snippets are no longer copied unless they turn it on, where to turn it on, and what protection the copy then gets; "Before you upgrade" says what going back to 0.3.8 does
- [ ] #7 The shortcut list (F1), the READMEs (en, uk, de) and SECURITY.md describe the new behaviour
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 `npm run test:all` passes
- [ ] #2 `npm run lint` passes
- [ ] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [ ] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [ ] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->
