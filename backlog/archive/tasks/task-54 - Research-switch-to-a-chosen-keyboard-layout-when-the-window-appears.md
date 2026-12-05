---
id: TASK-54
title: 'Research: switch to a chosen keyboard layout when the window appears'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T08:36:51Z'
updated_date: '2026-12-04T10:02:52Z'
labels:
  - research keyboard settings
milestone: m-10
dependencies: []
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: should QuickSnippets switch to a chosen keyboard layout (input language) by itself when its window appears? Typical case: the user writes in Ukrainian in another program, presses Ctrl+Alt+Space, and the search box gets Ukrainian letters while the snippet titles are in English (or the other way round), so the first search goes wrong and the layout has to be switched by hand.

Context at the time of writing:
- App shortcuts already work in any layout (they use the physical key, `event.code`, in src/hooks/useKeyboard.ts); only text typed into the search box and the dialogs depends on the layout.
- The window is shown by `show_main_window` in src-tauri/src/lib.rs and hidden on blur or Escape; auto-type sends characters (WM_CHAR / SendInput Unicode), which should not depend on the layout, but check.

Questions to answer:
- Is it worth doing, or are there better answers (for example search that also matches text typed in the wrong layout, such as "ыуфкср" for "search")?
- How Windows handles layouts: per thread / per window by default, or one for all apps when "Let me use a different input method for each app window" is off; what the app can switch (ActivateKeyboardLayout, WM_INPUTLANGCHANGEREQUEST) and whether that changes the layout of the program the user goes back to.
- Returning to the previous program: its layout must stay as it was after QuickSnippets hides.
- Screen reader (NVDA): it announces layout changes; whether that adds noise at every show, and whether it disturbs the first show at start-up (see "Window at start" in CLAUDE.md).
- Settings: off by default or not, how to pick the layout (from the installed ones), what happens if that layout is removed later.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons, and compares it with alternatives such as wrong-layout search
- [x] #2 The write-up explains how Windows per-app and global layout modes affect the feature and confirms the previous program keeps its layout
- [x] #3 The effect on NVDA (layout announcements, the first show at start-up) is described
- [x] #4 A recommendation is given for the setting (default, how the layout is chosen) and the follow-up implementation task(s); nothing is implemented in this task
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 `npm run test:all` passes
- [x] #2 `npm run lint` passes
- [x] #3 CHANGELOG.md [Unreleased] updated for user-visible changes only (no tooling, test, CI or build details)
- [x] #4 New user-facing strings exist in en, uk and de (src/i18n/translations.ts)
- [x] #5 After changes to focus, dialogs or screen reader announcements: release exe rebuilt and `just smoke` passes (ask the user before running it)
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
## Findings (research only, no code changed)

### What exists today
- App shortcuts already ignore the layout (`event.code` in useKeyboard.ts). Only the text typed into the search box and the dialogs depends on it.
- Auto-type does not depend on the layout, checked in autotype.rs: WM_CHAR carries the UTF-16 code unit itself, the SendInput fallback uses KEYEVENTF_UNICODE, and Enter/Tab are sent as VK_RETURN/VK_TAB. Switching layouts would not change what auto-type types.
- Search (search.rs) compares characters as typed (lowercased); there is no wrong-layout matching.

### How Windows handles layouts
- Default since Windows 8: one layout for all apps ("Let me use a different input method for each app window" is OFF). A layout switched in QuickSnippets is the layout of every program, so the program the user goes back to would get it too. To keep its layout, the app must remember the layout at the show (GetKeyboardLayout of the foreground thread, before it takes the keyboard) and switch back before it hides, while it is still the active window.
- Per-app mode (the checkbox ON): every window/thread keeps its own layout. The previous program keeps its layout by itself, and QuickSnippets also keeps the last layout the user picked in it, so in this mode the problem mostly appears only once per run. Switching back before the hide does no harm here, so one code path serves both modes and the app need not detect the mode.
- How to switch: ActivateKeyboardLayout changes only the calling thread (or process). The keyboard in QuickSnippets is held by a window of the WebView2 browser process, not by the Rust UI thread, so ActivateKeyboardLayout from Rust is not enough in per-app mode. The usual way, as the Windows language bar does, is to post WM_INPUTLANGCHANGEREQUEST to the focused window (GetGUIThreadInfo -> hwndFocus) after the show. To verify on the real exe in the implementation task (cross-process WebView2 window, both modes).
- Hide paths: Escape, copy and auto-type hide while QuickSnippets is still active, so switching back first is clean (auto-type is not affected, see above). The blur hide (the user clicked another program) is harder: the other program is already active and in the default mode already has our layout; switching back then means posting to that program's window during the 200 ms delay while the user may already be typing there. That is the main risk of the feature.
- Never use LoadKeyboardLayout for a layout that is not installed: it adds the layout to the user's list, a system change against the portable design.

### NVDA
- NVDA speaks the name of the new layout whenever the layout of the active program changes (through its in-process helper). With the feature on and the layouts differing, every use gets two extra announcements: the layout name at the show (mixed with the window title and the search box, its order depending on timing) and the old layout name when the user returns to the other program, mixed with that program's focus announcement. When the layout is already the chosen one, NVDA says nothing extra. I found no NVDA setting to silence just this announcement (not confirmed; check in the implementation task). For a blind user the announcement at the show is also useful: it says which layout is on.
- First show after start: the show must stay exactly as described in "Window at start" (the page first gets the keyboard at the show, the screen-reader pause before it). The switch must never be sent to the hidden window, only after show + set_focus. Whether a layout message at the very first focus disturbs NVDA's IAccessible2 attach is unknown; the implementation task must run `just smoke` and `just smoke-tray` (with the user's permission), and if the first show is hurt, skip the switch on the first show only.

### Alternative: search that understands the wrong layout
- Convert the query by physical key into the other installed layouts (e.g. "іуфкср" typed in the Ukrainian layout -> "search") and search with every variant, keeping the best score. The tables can be built at start in Rust from the installed layouts (GetKeyboardLayoutList + ToUnicodeEx/VkKeyScanEx), so en/uk/de and any other installed layout work without hand-made tables and without the registry.
- Pros: no system change at all, both Windows modes behave the same, no NVDA announcements, the previous program cannot be affected, works also for the first show at start, needs no setting (or one simple on/off).
- Cons: the search box still shows and NVDA still echoes the wrong letters while typing, which can confuse; more (sometimes wrong) matches for short queries; only the search box benefits, not the titles/contents typed in dialogs (there the user notices the layout anyway).

### Verdict and recommendation
- Worth doing, but in this order: first the wrong-layout search (cheap, safe, on by default, no setting needed), then, only if the user still wants it after using that, the layout switch as an optional setting.
- Setting for the switch, if made: OFF by default ("Do not change the layout"); a drop-down of the installed layouts only (GetKeyboardLayoutList, names from Windows), saved in settings.json as the layout id (KLID, e.g. 00000409), not the registry. If that layout is later removed from Windows: do nothing (no LoadKeyboardLayout), and the settings dialog shows the saved choice as "not installed". Remember-and-restore of the previous layout is part of the feature, not a separate option.

### Proposed follow-up tasks (not created; need the user's consent)
1. Search matches text typed in the wrong layout (by physical key across the installed layouts), Rust tests for en/uk/de, on by default.
2. Optional setting: switch to a chosen layout when the window appears and switch back on hide; includes a measurement on the real exe in both Windows modes (WM_INPUTLANGCHANGEREQUEST to WebView2, the blur hide), translations en/uk/de, `just smoke` and `just smoke-tray` with the user's permission.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Research only; no program code changed. Findings in the notes. Verdict: worth doing, in two steps. First, search that also matches text typed in the wrong layout (built from the installed layouts, no system change, no NVDA noise, both Windows modes alike). Then, only if still wanted, an optional setting (off by default, installed layouts only, saved as KLID in settings.json, nothing done if the layout was removed) that switches the layout after the show and switches back before the hide. In the default one-layout-for-all mode the switch-back is required, otherwise the previous program gets the new layout; in per-app mode the previous program keeps its own. Risks: the blur hide (another program already active), WM_INPUTLANGCHANGEREQUEST to the WebView2 window to be measured, NVDA speaks the layout name at show and at return, and the first show at start-up must be checked with just smoke / smoke-tray. Auto-type does not depend on the layout. Follow-up tasks proposed in the notes, not created. lint and test:all pass (code unchanged).
<!-- SECTION:FINAL_SUMMARY:END -->
