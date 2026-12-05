---
id: TASK-51
title: 'Research: shortcut to auto-type the selected snippet and then press Enter'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T08:24:19Z'
updated_date: '2026-12-05T13:01:17Z'
labels:
  - research keyboard autotype
milestone: m-11
dependencies:
  - TASK-52
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: is it worth adding one more shortcut in the main window that auto-types the selected snippet into the active program (as Shift+Enter does now) and then presses Enter there by itself? Typical use: a snippet that is a chat message, a command or a search query, sent at once without an extra key press.

The user's first idea for the key is Ctrl+Enter, but a better combination should be looked for.

Context at the time of writing:
- Main window today: Enter copies the selected snippet, Shift+Enter auto-types it (src/hooks/useKeyboard.ts; autotype in src-tauri/src/autotype.rs, flow in `autotype_snippet_inner` in commands.rs).
- Ctrl+Enter is already "Confirm or save, in every dialog" in the shortcut help. In the main window it is free, but the same key meaning "confirm" in dialogs and "type and send" in the list may confuse; candidates such as Ctrl+Shift+Enter or Alt+Enter should be compared.
- Screen reader users (NVDA) are the main audience; the window hides before typing, and a typing failure only plays the Windows error sound (TASK-42).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons
- [x] #2 Key candidates (at least Ctrl+Enter, Ctrl+Shift+Enter, Alt+Enter) are compared for conflicts with existing app shortcuts, NVDA keys, Windows and common target programs
- [x] #3 Risks of the automatic Enter are named (sending an unfinished message, multi-line snippets, a target that lost focus while typing) with a proposed way to handle each
- [x] #4 A recommendation is given: key, whether it needs a setting, and the follow-up implementation task(s) to create; nothing is implemented in this task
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
Order (2026-12-04): done after TASK-52. Whether auto-type pastes or types decides part of this research: how long the target waits before the Enter, whether a multi-line snippet arrives as one paste, the focus risk. The write-up should cover both ways.

## Findings (research only, no code changed)

### What exists today
- Main window: the keyboard stays in the search box, a combobox inside a root with role="application", so NVDA stays in focus mode there (never browse mode) and passes keys to the app. `useSearchBoxKeyboard`: Enter copies, Shift+Enter auto-types. Ctrl and Alt are not checked, so today Ctrl+Enter and Alt+Enter copy like Enter (a plain snippet is copied and the window hides), and Ctrl+Shift+Enter auto-types like Shift+Enter. In every dialog Ctrl+Enter confirms or saves (`useModalKeyboard`; it ignores Shift, so Ctrl+Shift+Enter confirms there too). With NVDA a held key reaches the app as separate presses (comment in `useKeyboard`): the app cannot tell a held key from a second press.
- Auto-type (`autotype_snippet_inner`): reads the snippet (an encrypted one after the password dialog), hides the window, waits 150 ms, then types or pastes. Typing (autotype.rs) posts WM_CHAR to the focus window found once at the start; `\n` and `\t` are posted WM_KEYDOWN/WM_KEYUP of Enter and Tab; SendInput is the fallback. Typing does not wait for released modifier keys. Pasting (paste.rs) waits up to 2 s for Shift, Ctrl, Alt and Windows to be up, presses Ctrl+V with SendInput, waits for the target's read plus 200 ms, then puts the clipboard back; `paste_session` marks the place for this task's Enter (after the read and the margin, before the restore). Failures after the hide play the Windows error sound (TASK-42).
- A hidden way exists already: snippet text is stored as written (nothing trims it), so a snippet that ends with a line break gets an Enter at the end when it is typed. Only in typing mode (a paste inserts the line break as text), only per snippet, and nobody would find it.

### 1. Worth adding? (AC 1)
Yes, as a key of its own next to Shift+Enter, with the checks of section 3. Shift+Enter stays "insert only".
For:
- One action for the common "insert and send" cases: a chat reply, a terminal command, a search query, a login (password, then Enter: KeePass's default auto-type sequence is {USERNAME}{TAB}{PASSWORD}{ENTER}, KeePassXC's the same), a value in Excel (Enter stores the cell and moves down).
- The app knows when the text is in; the user does not. NVDA may speak typed characters one by one (TASK-52), so the end of a long typed snippet is hard to hear. An Enter pressed too early is handled before the characters not yet posted: the first part is sent and the rest typed into an empty box. The app presses Enter after the last character, or after the target has read the paste.
- In paste mode the Enter comes before the clipboard is put back, so the target still has the text when it handles the Enter.
Against:
- Sending cannot be undone: a wrong target, a half-written message already in the field, a suggestion pop-up that takes the Enter. Section 3 lists what the app can check; the rest is the user's choice of key at each press.
- Plain Enter does not send everywhere (end of section 2): there the key gives "inserted plus a new line", which is harmless. A setting for which key to press after the text is not worth it now.
- More code in both auto-type paths, one more key to learn.

### 2. Key candidates (AC 2)
The combination is pressed in QuickSnippets, which has the keyboard; the target never sees it. In the target two things matter: (a) whether the modifiers are still down when the app presses Enter there (or types a Tab or a line break): the target then gets that combination instead of Enter; (b) what a plain Enter does there.

Ctrl+Enter (the user's first idea)
- App: free in the main window (copies like Enter today), but "confirm or save" in every dialog. After Ctrl+Enter saves the edit dialog or the settings, or confirms a deletion, the dialog closes and the search box with a selected snippet gets the keyboard back. A second press, or a key held a bit long (NVDA delivers it as separate presses), would then type and send the selected snippet into the program behind the window. Rare, but it cannot be undone, and the same key would do opposite things depending on whether a dialog is still open.
- NVDA: a command only in math navigation (NVDA+Alt+M; "report the global position"). In browse mode it is passed to the program. Not a conflict in the QuickSnippets window.
- Windows: no global use.
- If Ctrl leaked into the target: page break in Word, fills the selected cells in Excel, sends in Outlook, Gmail, Signal and Teams' expanded box, new line in Telegram (in its default mode), line below in VS Code, www./.com in the browser address bar; the Console Toolkit add-on (installed here) captures command output in terminals.
- For: two keys; "Ctrl+Enter sends" in mail programs and some chat settings.

Ctrl+Shift+Enter (recommended)
- App: free in the main window (auto-types like Shift+Enter today). Reads as "Shift+Enter, and more": Enter copies, Shift+Enter types, Ctrl+Shift+Enter types and presses Enter. A stray Ctrl+Enter after a dialog cannot trigger it. Dialogs take it as confirm too (Shift ignored): harmless, a confirm stays a confirm.
- NVDA: no command in any mode; in browse mode passed to the program.
- Windows: no global use; in Start menu search it runs the program as administrator.
- If Ctrl+Shift leaked into the target: column break in Word, legacy array formula in Excel, line above in VS Code, www./.com in a new window from the browser address bar, a new snippet in Slack, sends in Telegram Desktop (always); nothing in Windows Terminal.
- Against: three keys (with one hand on the right side: right Ctrl, right Shift, Enter).

Alt+Enter
- App: free in the main window (copies like Enter today).
- Keyboards with AltGr (German, which the app supports, and many others): the right Alt arrives as Ctrl+Alt, so only the left Alt would work.
- Alt combinations are Windows "system keys". An Alt released after the window has hidden is the case AutoHotkey guards against with its menu mask key (releasing Alt or Win after a hotkey can activate the active window's menu bar or the Start menu).
- NVDA: no command in any mode.
- Windows convention: Properties in File Explorer, full screen in the console and in Windows Terminal.
- If Alt leaked into the target: new line inside the cell in Excel, a new tab from the browser address bar, full screen in the console and Windows Terminal, all matches selected in VS Code's Find box.
- Not recommended.

Also considered: Ctrl+Alt+Enter (AltGr+Enter on many layouts, three keys anyway); Enter pressed twice (depends on timing, and NVDA turns a held key into separate presses); a per-snippet "send" flag instead of a key (section 4). Windows' own global Enter shortcuts all use the Windows key (Win+Ctrl+Enter starts Narrator).

NVDA in the target: keys sent with SendInput pass through NVDA like real ones ("Handle keys from other applications", on by default); posted messages do not. In a web page in browse mode NVDA takes a plain Enter itself (activates the element under the browse cursor and does not pass the key on); with Shift, Ctrl or Alt it moves the focus to that element and passes the key. Add-ons bind Enter in places too; on this PC: Unigram Plus ("reply" on a message in Unigram's list), Thunderbird Plus (Enter with and without Ctrl and Shift in Thunderbird's folder tree and spelling dialog), Console Toolkit (Ctrl+Enter in terminals). None of them acts in the QuickSnippets window. In the target they are why the Enter must come without modifiers and only where the text went.

What a plain Enter does in common targets: sends in chat programs in their default mode (Telegram Desktop, Slack, Teams, Signal; Shift+Enter is a new line there). Telegram and Slack can be set to send with Ctrl+Enter instead, and Teams' expanded box sends with Ctrl+Enter: there a plain Enter gives a new line. Mail (Outlook, Gmail): new line, sending is Ctrl+Enter. Browser address bar and search fields: go or search. Terminals: run the line. Word, Notepad: new paragraph. Excel: stores the cell and moves down. Windows Terminal: copies when text is selected, otherwise passes it to the shell.

### 3. Risks of the automatic Enter, and how to handle them (AC 3)
1. Unfinished message. The field may already hold text the user was writing, or the snippet may be meant to be completed. The app cannot see the field (UI Automation could read some fields, but not reliably and not without reading the user's text). Handling: the user picks the key at each press (Shift+Enter inserts only); F1 and the README say that the new key presses Enter, which sends in chat programs. The app never sends an incomplete text itself: no Enter after any failure or failed check below.
2. Multi-line snippets.
   - Typing: every line break is already an Enter, so a chat gets one message per line and a terminal runs each line; the automatic Enter would only add the last one. That already happens with Shift+Enter, except for the last line.
   - Pasting: all lines arrive in one paste, so a chat gets one message of several lines. But Windows Terminal asks before a paste of several lines (since August 2025 only when the shell has not turned on bracketed paste) and before one of more than 5 KiB, and "Paste anyway" is the default button of both questions: the automatic Enter would answer the question the user has not heard yet, and every line would run.
   - Handling (the user's decision, below): single-line snippets only, counted after dropping line breaks at the end. On a multi-line snippet nothing is typed and the window says so. A single line over 5 KiB pasted into Windows Terminal still gets the question; the Enter then confirms the paste and is used up, so the line is pasted but not run: rare and harmless.
   - Line breaks at the end of a snippet are dropped before typing or pasting, so a snippet that already ends with one gets one Enter, not two (Windows Terminal's own trimPaste does the same for single-line pastes).
3. A target that lost focus while typing.
   - Typing posts to the window found at the start, so the characters keep going there even if the user switches away; a posted Enter would go there too. A paste and its Enter go to whatever has the keyboard at that moment.
   - Handling: note the foreground window and its focus window right before typing or pasting; press Enter only if both are still the same, else no Enter and the error sound (the text stays, unsent). This catches a switch to another program, a dialog or message box of the target, a UAC prompt. It cannot see changes inside one window (a web page's own pop-up, Windows Terminal's paste question, which live in the same window).
   - Typing that failed part way, a paste nobody read, a target run as administrator: these already end in the error sound; no Enter.
4. Modifier keys still down. Ctrl and Shift are probably still held when the window hides (150 ms after the press), and a short snippet is typed within milliseconds after that. A SendInput Enter would arrive as Ctrl+Shift+Enter (section 2 lists what that does); a posted one may be read so by programs that check the key state, and a typed Tab may become Ctrl+Shift+Tab (previous tab in a browser). NVDA users also press Ctrl to stop speech, often during typing. Handling: wait until Shift, Ctrl, Alt and Windows are up before typing or pasting, and check again right before the Enter; at most 2 s each, as the paste does; still down: nothing typed (or no Enter) and the error sound.
   Seen on the way (unverified): Shift+Enter typing does not wait today, so a Tab or line break typed while Shift is still held may arrive as Shift+Tab or Shift+Enter in programs that check the key state. Follow-up task below (the user's decision).
5. Suggestion pop-ups. Typed text can open @mention, :emoji:, /command or address-bar suggestions, which then take the Enter. A paste avoids most of them. A known limit for the README; paste mode is the better choice for chat.
6. Focus not in a text field. Typed characters then go nowhere, but a posted Enter activates a focused button or link. In paste mode the Enter comes only after a read, which proves that an editable field had the focus (where NVDA is normally in focus mode and passes the Enter on). Typing has no such proof. UI Automation could check that the focused element is editable, but it is a new dependency (exe size) and uncertain in some programs: not in the first version.
7. When to press Enter.
   - Typing: post the Enter to the same window after the characters, so the same queue keeps the order. Some web apps take their text a moment after the input, so pause briefly after the last character first (about 200 ms, to tune; KeePassXC waits 500 ms before it starts typing and 25 ms between keys). The SendInput fallback sends it the same way after the same pause.
   - Pasting: press Enter with SendInput, like Ctrl+V, after the first read plus the 200 ms margin, then restore the clipboard. A posted Enter could overtake the Ctrl+V (a thread takes posted messages before its keyboard input). TASK-59 measured the first read 2-18 ms after Ctrl+V; programs insert right after reading. (Espanso, for comparison: 300 ms before the paste key and 300 ms before restoring.)
8. Encrypted snippets: the same way as Shift+Enter. The password dialog comes first; then the snippet is typed, or pasted only in paste mode while copying encrypted snippets is allowed (TASK-60, TASK-59). Use: password, then Enter, logs in. Risk: with the focus in a chat instead of a login field, the password is sent and exposed; with Shift+Enter it would stay unsent in the box. The password dialog makes an accidental choice of an encrypted snippet unlikely, and every check above applies. Allowed (the user's decision).

### 4. Setting? Per-snippet flag?
- No setting (the user's decision): a fixed key like the others, always available. A setting off by default would protect against nothing a separate three-key combination does not, and would hide the feature.
- A per-snippet "press Enter after auto-type" flag instead of a key: at the moment of the press the user cannot hear which snippets send, and such a snippet could not be inserted without sending. Not recommended; it could come later on top of the key if asked for.

### 5. Recommendation (AC 4)
Key: Ctrl+Shift+Enter in the main window: auto-type the selected snippet as Shift+Enter does (typed or pasted, per Settings), then press Enter in the target. No setting.
- Single-line snippets only (line breaks at the end dropped); on a multi-line one a notice in the window, nothing typed. For an encrypted snippet this is known only after the password, so the password dialog shows it.
- Before typing or pasting: Shift, Ctrl, Alt and Windows up (at most 2 s, else the error sound); note the foreground window and its focus window.
- Typing: post Enter to the same window after the last character and a short pause (about 200 ms, to tune; SendInput fallback likewise).
- Pasting: Enter with SendInput after the read and the margin, before the restore (the place marked in `paste_session`); no Enter when nobody read the paste.
- Before the Enter: modifiers up and the same foreground and focus window; otherwise no Enter and the error sound.
- Encrypted snippets: password dialog first, as for Shift+Enter; its button names the new action.
- In the main window only plain Enter copies, Shift+Enter types and Ctrl+Shift+Enter types and presses Enter; other modifier combinations with Enter do nothing, so a stray Ctrl+Enter after a dialog no longer copies and hides the window.
- F1 list, README (en, uk, de) and CHANGELOG; strings in en, uk and de.

### Decisions of the user (2026-12-05, question dialog)
- Key Ctrl+Shift+Enter; no setting; single-line snippets only (a multi-line one gets a message, nothing typed); encrypted snippets allowed as with Shift+Enter (password dialog first). All four as recommended.
- Implementation task created: TASK-62 "Ctrl+Shift+Enter: auto-type the selected snippet, then press Enter", milestone v0.4.0 (the 0.4.0 release waits for it). It includes the rule that other modifier combinations with Enter do nothing in the main window (today Ctrl+Enter and Alt+Enter copy and hide the window).
- The unverified Shift+Enter observation (section 3, item 4): a task of its own, TASK-63, milestone Later, low priority.

### Sources
NVDA source on GitHub (globalCommands.py, browseMode.py, keyboardHandler.py, mathPres/MathCAT/navCommands.py) and the NVDA add-ons installed on this PC (Console Toolkit, Unigram Plus, Thunderbird Plus; their gesture bindings only). Windows Terminal source (defaults.json, TerminalPage.cpp, PR #19067 for the "automatic" multi-line warning), conhost windowio.cpp. Microsoft Support: keyboard shortcuts in Windows, Word, Excel (array formulas), Teams; Microsoft's archived Vista blog (Ctrl+Shift+Enter in Start search); The Old New Thing (Outlook Ctrl+Enter). Chromium omnibox source (searchbox_utils.cc). Telegram Desktop lib_ui input_field.cpp; Slack help "Set your Enter key preference"; Signal Desktop CompositionInput; Gmail keyboard shortcuts. VS Code default keybindings. AutoHotkey v2 docs (#MenuMaskKey). KeePassXC source (Group.cpp, default sequence and delays). Espanso options. Not checked: WhatsApp, Discord and Viber (their help pages refused access), Word's Alt+Enter, the Run dialog's Ctrl+Shift+Enter. In the repo: useSearchBoxKeyboard.ts, useModalKeyboard.ts, useKeyboard.ts, App.tsx, PasswordModal.tsx, translations.ts, commands.rs, autotype.rs, paste.rs; TASK-52 and TASK-59 notes. No experiment was run: nothing needed a live check to reach the recommendation.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Research only; no program code changed. Verdict: worth adding a key that auto-types the selected snippet and then presses Enter in the target, as a key of its own next to Shift+Enter (which stays "insert only"), with checks before the Enter. Key: Ctrl+Shift+Enter, compared with Ctrl+Enter (it confirms every dialog, so a second press after a dialog closes would send the selected snippet) and Alt+Enter (right Alt is AltGr on many layouts; Properties and full screen in Windows). No NVDA command and no global Windows shortcut uses Ctrl+Shift+Enter, and the QuickSnippets window is never in browse mode.

Risks and handling (notes, section 3): single-line snippets only (typing turns line breaks into Enters, and Windows Terminal's paste questions default to "Paste anyway"); line breaks at the end dropped; wait for released Shift, Ctrl, Alt and Windows before typing or pasting and again before the Enter; Enter only after success and with the same foreground and focus window, otherwise the error sound and the text stays unsent; typing posts the Enter to the same window after a short pause, pasting sends it with SendInput after the read and before the clipboard restore; encrypted snippets after the password dialog, as with Shift+Enter. No setting.

The user accepted all four recommendations (key, no setting, single-line only, encrypted allowed). Follow-ups created with the user's consent: TASK-62 (implementation, milestone v0.4.0, so the 0.4.0 release waits for it) and TASK-63 (whether a held Shift changes what Shift+Enter types, milestone Later). Seen on the way: today Ctrl+Enter and Alt+Enter in the main window copy like Enter; TASK-62 makes them do nothing.

Checks: npm run test:all (Vitest 672 of 672; Rust 509 passed, 3 ignored) and npm run lint pass; code unchanged. No CHANGELOG entry, strings or smoke run: nothing user-visible changed, as in TASK-52.
<!-- SECTION:FINAL_SUMMARY:END -->
