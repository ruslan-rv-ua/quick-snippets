---
id: TASK-60
title: 'Copying encrypted snippets with Enter: a Settings choice, off by default'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T14:51:29Z'
updated_date: '2026-12-04T15:47:14Z'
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
- [x] #1 Settings has a choice "Allow copying encrypted snippets" in the Clipboard group; it is off by default, also for existing settings files
- [x] #2 With it off, Enter or a click on an encrypted snippet asks for no password, decrypts nothing and leaves the clipboard untouched; the backend refuses such a copy too
- [x] #3 With it off, a notice says that copying encrypted snippets is turned off, that Shift+Enter types the snippet, and that copying can be turned on in the settings (Ctrl+Comma), Clipboard group; screen readers read it once; it has no button
- [x] #4 With it on, Enter or a click on an encrypted snippet copies it exactly as TASK-58 does (the four marks, cleared after the set time)
- [x] #5 Plain snippets are copied as before whatever the setting, and Shift+Enter on an encrypted snippet types it as before whatever the setting
- [x] #6 The CHANGELOG [Unreleased] entries from TASK-58 are reworded together with this change, so users of 0.3.8 read one story: encrypted snippets are no longer copied unless they turn it on, where to turn it on, and what protection the copy then gets; "Before you upgrade" says what going back to 0.3.8 does
- [x] #7 The shortcut list (F1), the READMEs (en, uk, de) and SECURITY.md describe the new behaviour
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
1. Backend: settings.rs gets `allow_encrypted_copy` (bool, default off through `Settings::default`, so settings files without it, from 0.3.8 or with TASK-58's field only, get off). commands.rs: `activate_snippet_inner` is told whether copying encrypted snippets is allowed; for an encrypted snippet while it is off it returns the fixed error ENCRYPTED_COPY_OFF before anything else happens: no decryption (so no password check and no re-encryption of a legacy blob), no last-use mark, no clipboard. The Tauri command reads the setting from AppState (a lock that cannot be taken counts as off). Plain snippets and auto-type (Shift+Enter) are unchanged.
2. Rust tests: default off, also for settings files without the field (0.3.8, TASK-58); round trip; refusal with the right and with a wrong password, a legacy blob stays as it is, last use untouched, nothing copied; plain snippets copied whatever the setting; encrypted ones copied marked when on; reading the setting.
3. Frontend: `Settings.allow_encrypted_copy` (types); Settings dialog: check box "Allow copying encrypted snippets" with a hint, first in the Clipboard group; the clearing select stays where it is and usable, and its hint says it applies only while copying encrypted snippets is allowed (user's decision 2026-12-04). App `handleActivate` (Enter and click): for an encrypted snippet it reads the settings (get_settings) and opens the password dialog only when copying is on; when off it shows a notice without a button (toast, 8 s): copying encrypted snippets is turned off, Shift+Enter types the snippet, copying can be turned on in the settings (Ctrl+Comma), Clipboard group. errors.ts: ENCRYPTED_COPY_OFF, given a localized reason in `failureMessage` (password dialog, in case the backend refuses). Strings in en, uk, de; F1 row for Enter.
4. Frontend tests: the dialog (check box, its place, off by default and for a missing field, saved, uk/de, the clearing select not disabled and its new hint), App (notice read once, no password dialog, no activate_snippet; click too; on: password dialog; Shift+Enter with copying off: password dialog for auto-type; plain Enter copies; uk/de), password dialog (refusal reason), errors.ts.
5. Smoke script: the test copy starts with copying off (its settings.json has no such field, as 0.3.8's). Enter on the encrypted snippet: notice read once, no password dialog, clipboard unchanged, window stays; Shift+Enter types it into the test window; then from the keyboard: Ctrl+Comma, Tab to the new check box (group, "not checked", hint), Space, Ctrl+Enter, saved in settings.json; then the existing password, marks and quit steps. In the settings Tab walk a new stop for the check box (now checked); the clearing select gets its new hint.
6. Docs: CHANGELOG [Unreleased] (TASK-58 entries reworded with this change as one story, "Before you upgrade"), README en/uk/de, SECURITY.md, CLAUDE.md, DEVELOPMENT.md.
7. Checks: npm run test:all, npm run lint, just format and cargo fmt --check; release build; just smoke with the user's permission; final exe to C:\5-quicksnippets\real_db\.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Decision of the user (2026-12-04), answering the open question of the description: the choice "Clear the clipboard after copying an encrypted snippet" stays where it is and usable also while copying encrypted snippets is off. Its hint says that it applies only while copying encrypted snippets is allowed. It is neither disabled nor hidden (disabled controls are hard to reach with a screen reader).

Implementation (2026-12-04):
- settings.rs: `allow_encrypted_copy` (bool) in `Settings`, false in `Default`; `#[serde(default)]` gives files without it (0.3.8, TASK-58) off.
- commands.rs: `activate_snippet_inner` takes `encrypted_copy_allowed`; it reads the row first and, for an encrypted snippet while copying is off, returns `ENCRYPTED_COPY_OFF` before `row_plaintext` (new helper, split out of `snippet_plaintext`): no password check, no re-encryption of a legacy blob, no last-use mark, no clipboard. The Tauri command passes `encrypted_copy_allowed(&state.settings)` (a poisoned lock counts as off). Auto-type is unchanged.
- Frontend: `Settings.allow_encrypted_copy`; Settings dialog: check box first in the Clipboard group, with a hint; the clearing select stays usable with a new hint (user's decision above). App `handleActivate` reads `getSettings()` at each Enter or click on an encrypted snippet: on → password dialog as before; off → toast 'info' for 8 s (no button; the toast region is polite, additions only, so it is read once), the window stays. errors.ts: `ENCRYPTED_COPY_OFF`, `isEncryptedCopyOff`, `failureMessage` gives it a localized reason (`encryptedCopyOffReason`), in case the backend refuses inside the password dialog. New strings in en, uk, de: `encryptedCopyOff`, `encryptedCopyOffReason`, `allowEncryptedCopyLabel`, `allowEncryptedCopyHint`; `clearClipboardHint` and the F1 row for Enter reworded.
- Smoke (scripts/smoke-nvda.ps1): the test copy starts without the field (copying off). New steps: Enter on the encrypted snippet → notice read once, no password dialog, clipboard unchanged, window stays with focus on the snippet; Shift+Enter types it into the test window, clipboard unchanged; Ctrl+Comma, Tab to «Дозволити копіювати зашифровані сніпети» (group, «не позначено», hint), Space, Ctrl+Enter → `allow_encrypted_copy: true` in settings.json, other settings unchanged; then Enter asks for the password and the TASK-58 password, marks and quit steps follow. Settings Tab walk: a stop for the check box (now checked); the clearing select no longer expects the group name.
- Docs: CHANGELOG [Unreleased] (TASK-58 entries reworded with this change as one story, Before you upgrade), README en/uk/de, SECURITY.md, CLAUDE.md, DEVELOPMENT.md.

Checks (2026-12-04):
- `npm run test:all`: Vitest 662 passed; Rust 458 passed, 3 ignored. `npm run lint` clean; `just format` and `cargo fmt --check` clean. The app code has not changed since (later commits touch only the smoke script and docs).
- Release exe built from f20f2be. `just smoke`, run 1 (with the user's permission): the steps up to the new copying-off notice passed (notice read once, no password dialog, clipboard unchanged, window stays), then it stopped at the new Shift+Enter step for the encrypted snippet: the script's test window (a WinForms text box) ignores Ctrl+A, so its old text was not removed. The plain Shift+Enter step before it had passed only because the box was still empty. A fault of the script, not of the app: fixed with `Clear-TargetText` (End, Shift+Home, Delete) in 3e2466a.
- `just smoke`, run 2 (with the user's permission): 99 steps OK, 0 failed, 0 skipped; NVDA checks 394 of 394 OK. New steps: the notice read exactly once with all three parts, no password dialog, clipboard unchanged, focus stays on the snippet; Shift+Enter typed the encrypted snippet into the test window with copying off, clipboard unchanged; the check box read with the group «Буфер обміну», «не позначено» and its hint; Space and Ctrl+Enter saved `allow_encrypted_copy: true`, other settings unchanged; then Enter asked for the password; in the settings Tab walk the check box is read as checked. The autostart registry values were restored as before the test.
- Final release exe copied to C:\5-quicksnippets\real_db\quick-snippets-TASK-60-f20f2be.exe (not run there).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Copying encrypted snippets with Enter is now a Settings choice, "Allow copying encrypted snippets" (Clipboard group), off by default and for settings files without it (0.3.8, TASK-58). While it is off, Enter or a click on an encrypted snippet asks for no password and copies nothing; a notice without a button, read once by screen readers, says that copying is off, that Shift+Enter types the snippet and where to turn copying on (Ctrl+Comma, Clipboard group). The backend refuses such a copy too (`ENCRYPTED_COPY_OFF`), before the password is tried. With it on, the copy works exactly as in TASK-58 (four marks, clearing). Plain snippets and Shift+Enter are unchanged. The clearing choice stays usable while copying is off; its hint says it applies only while copying is allowed (user's decision 2026-12-04).

Why: TASK-58 protects the copy but cannot stop other programs from reading the clipboard while it is there; auto-type is the safer way, and copying stays available as a fallback where typing fails (windows run as administrator).

Verification: `npm run test:all` (Vitest 662; Rust 458 passed, 3 ignored), `npm run lint`, `just format` and `cargo fmt --check` clean; release build; `just smoke` passed (99 steps, NVDA checks 394 of 394; a first run had stopped on a fault in the test script, fixed).

Docs: CHANGELOG [Unreleased] reworded as one story with TASK-58 (Before you upgrade: going back to 0.3.8), README en/uk/de, SECURITY.md, CLAUDE.md, DEVELOPMENT.md, F1 list.

Not verified: what Windows clipboard history (Win+V) holds after a copy is checked by hand only (unchanged from TASK-58).
<!-- SECTION:FINAL_SUMMARY:END -->
