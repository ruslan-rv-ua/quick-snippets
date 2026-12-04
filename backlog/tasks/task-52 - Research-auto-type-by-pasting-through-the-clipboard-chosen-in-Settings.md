---
id: TASK-52
title: 'Research: auto-type by pasting through the clipboard, chosen in Settings'
status: Done
assignee:
  - '@claude'
created_date: '2026-12-04T08:26:37Z'
updated_date: '2026-12-04T12:29:33Z'
labels:
  - research autotype settings
milestone: m-11
dependencies: []
ordinal: 1500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Research task, the user's request of 2026-12-04: is it worth adding a second way to auto-type a snippet, by pasting it through the clipboard, next to the current way (typing it character by character)? The user would choose the way in Settings.

Why: typing character by character (PostMessage WM_CHAR, SendInput fallback; src-tauri/src/autotype.rs) is slow for long snippets and some programs handle it badly; a paste is instant and keeps the text exactly as it is.

What the user wants looked into above all: the clipboard side effects. The clipboard may already hold something of the user's (text, an image, files, several formats at once); what happens to it.

Points to cover, at the time of writing (add others found):
- Saving and restoring the previous clipboard content: all formats or only text, delayed-rendering formats, when it is safe to restore (the target may read the clipboard after the paste key), what if the user copies something in between.
- Windows clipboard history (Win+V) and cloud clipboard sync, clipboard managers: a pasted snippet, especially an encrypted one, would stay there. Windows has formats to keep data out of history and sync (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory, CanUploadToCloudClipboard); check them.
- Encrypted snippets: the plaintext would pass through the clipboard (Enter already copies it there today; compare).
- Which paste key to send (Ctrl+V, Shift+Insert) and programs where it differs or does nothing (consoles and terminals, programs run as administrator, which block simulated input from a normal program).
- Screen readers (NVDA): what is read during and after the paste, compared with typing now.
- How the setting would look (per app, maybe per snippet) and how it combines with the "type, then press Enter" idea of TASK-51.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A short write-up (task notes or a Backlog doc) says whether the feature is worth adding, with reasons
- [x] #2 The write-up says what happens to the previous clipboard content and recommends how to keep it (or why not), covering non-text content
- [x] #3 The write-up covers clipboard history, cloud sync and clipboard managers, with a recommendation for encrypted snippets
- [x] #4 Programs where pasting fails or behaves differently are listed, with the fallback proposed for them
- [x] #5 A recommendation is given for the Settings option (names, default, scope) and the follow-up implementation task(s); nothing is implemented in this task
- [x] #6 The write-up assesses the idea of always typing encrypted snippets character by character (never through the clipboard) and recommends for or against it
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
Idea from the user (2026-12-04): never paste encrypted snippets through the clipboard; always type them character by character, whatever the setting says. Then their plaintext would never reach the clipboard, its history or cloud sync through auto-type, and that part of the problem goes away. Check whether this is sensible: speed for long encrypted snippets, whether users would understand why the setting does not apply to them (say so next to the setting?), and how it fits with Enter, which already copies an encrypted snippet's plaintext to the clipboard.

## Findings (research only, no code changed)

### What exists today
- Shift+Enter (`autotype_snippet_inner` in commands.rs, autotype.rs): reads the snippet (decrypts an encrypted one), hides the window, waits 150 ms, then posts WM_CHAR for every UTF-16 unit to the focused control of the foreground window (GetFocus through AttachThreadInput). `\n` and `\r\n` become an Enter key press and `\t` a Tab key press (WM_KEYDOWN/WM_KEYUP posted to the same window). SendInput Unicode is the fallback when no window is found (at least 50 ms per character). A failure after the hide plays the Windows error sound (TASK-42). A target run as administrator refuses PostMessage (UIPI, GetLastError 5), so typing into it fails that way today.
- Speed, measured on this PC with the same `thread::sleep` autotype.rs uses: the default delay of 1 ms costs about 1.6 ms per character, before the target's own work. 1,000 characters take about 1.6 s, 10,000 about 16 s, the largest plain snippet (65,536 bytes) almost 2 minutes. With delay 0 there is no sleep, but a message queue holds at most 10,000 posted messages (PostMessage docs, ERROR_NOT_ENOUGH_QUOTA after that), so a long snippet can stop part way into a slow program.
- Enter (`activate_snippet`): tauri-plugin-clipboard-manager 2.3.2 -> arboard 3.6.1 `set_text` -> CF_UNICODETEXT only, as stored (bare LF line breaks), no exclusion marks, never cleared. arboard has the marks (`SetExtWindows::exclude_from_history`, `exclude_from_cloud`, `exclude_from_monitoring`, written in the same open clipboard session), but the plugin does not use them. So today the plaintext of an encrypted snippet copied with Enter goes into Win+V history (if on), cloud sync (if automatic) and the history of clipboard managers such as Ditto or CopyQ (CopyQ keeps its history unencrypted by default).

### 1. Worth adding? (AC 1)
Yes, as a second method the user picks in Settings, off by default. Typing stays the default, and the only method for encrypted snippets (section 6).
For:
- Speed: a paste takes the same short time for 10 characters or 60,000.
- The text arrives exactly as stored. Typed text goes through what programs do to typing: AutoCorrect and AutoFormat in Word (quotes, dashes, lists), auto-indent and auto-closing brackets in code editors (typed code often ends up with doubled indentation or extra brackets), suggestion pop-ups (address bars, @mentions, :emoji: in chat apps). A paste avoids most of this.
- Multi-line snippets: typing presses Enter at every line break, so a chat app (Teams, Slack, Telegram) sends each line as its own message and a terminal runs each line at once. A paste puts all lines in at once; Windows Terminal even asks before pasting several lines (multiLinePasteWarning, on by default).
- Less screen reader noise (see "NVDA" below).
Against:
- The clipboard is borrowed for a moment. It must be saved and put back with care (section 2), and when that is not possible the app has to type instead.
- More code: an own hidden clipboard window, a wait for the target, a restore step. Failures are harder to detect than with typing.
- Some programs still need typing (section 4).
For comparison: Espanso, a widely used open-source text expander, does this by default: in its "auto" mode it pastes texts longer than 100 characters (clipboard_threshold) and restores the previous clipboard 300 ms later (restore_clipboard_delay); its docs say that a too short delay makes the target paste the previous content.

### 2. The previous clipboard content (AC 2)
What happens without care: writing the snippet empties the clipboard. Whatever was there (text, an image, files, a range of Excel cells in a dozen formats) is gone, and its owner program is told it no longer owns the clipboard (WM_DESTROYCLIPBOARD), so formats it had promised but not yet rendered are lost too. Saving only the text is not enough: it would destroy a copied image or copied files.
Recommendation, in this order:
1. Save before writing. Open the clipboard (retry a few times: another program may hold it open), list its formats and read each one:
   - memory-block formats (most of them: Unicode text, HTML Format, RTF, PNG, DIB/DIBV5, file lists CF_HDROP, shell and Office formats, other private formats) as bytes;
   - CF_ENHMETAFILE through CopyEnhMetaFile;
   - skip the formats Windows synthesizes from another one that is present (CF_TEXT/CF_OEMTEXT from CF_UNICODETEXT, CF_BITMAP/CF_DIB/CF_DIBV5 from each other, CF_METAFILEPICT from CF_ENHMETAFILE): they come back by themselves.
   Reading makes the owner render the formats it had delayed (Excel does this for a large range). This can take a moment and some memory; it is the price of a full save.
2. If the save is not complete, do not paste: type the snippet instead and leave the clipboard untouched. Cases: a listed format that cannot be read or copied (data that exists only as an OLE stream, such as attachments or files from a phone; owner-display; a GDI format with no way to copy it), more than a size limit (to tune, e.g. 32 MB), the clipboard still busy after the retries. Also when the previous content carries any of the four "secret" marks (section 3): it comes from a password manager, whose timer may clear it only while the content is its own, so putting it back could keep a password in the clipboard longer. The rule: paste mode never loses clipboard content and never prolongs a secret; at worst it is as slow as typing.
3. Write the snippet: CF_UNICODETEXT with CR LF line breaks (the Windows convention for clipboard text; the app stores LF) and the four marks, in one open-close session, so that no clipboard monitor ever sees the text without them. Put the text with delayed rendering (SetClipboardData with NULL; the app's window answers WM_RENDERFORMAT): this tells the app when the target actually reads it.
4. Restore after the target has read the text plus a short margin (a program may read twice or read other formats; to measure, about 200 ms), at the latest after about 2 s. Restore only if the app's window still owns the clipboard (GetClipboardOwner): if anything else wrote in between (the user copied something, another program), that content stays and the saved copy is dropped. GetClipboardSequenceNumber does not fit here: with delayed rendering it changes only when the data is rendered. The restore puts back every saved format plus the four marks, so that history and managers do not record the old content a second time; an empty clipboard is restored as empty. The saved copy is then erased from memory (it may be private).
5. If nobody reads the text within the wait (the paste key did nothing, the focus is on something that cannot paste, the key was dropped), restore and play the error sound, as typing failures do (TASK-42). Do not type then: a target that reads late would get the text twice.
What cannot be kept, whatever the method: the source program's "live" copy (Excel's moving border and its paste options end when another program takes the clipboard). Cut files (Ctrl+X in Explorer): whether a later paste still moves them after a restore is unverified; test it, and if it does not, count cut files as "cannot save" (type instead). A program that reads later than the wait (a very slow remote desktop) gets the old content: the wait is a trade-off. Clipboard managers that ignore the marks still see a plain snippet for that moment.

### 3. Clipboard history, cloud sync, clipboard managers (AC 3)
- Windows clipboard history (Win+V) keeps text, HTML and bitmaps up to 4 MB per item, the last 25 items, cleared at restart except pinned ones. "Clipboard history across your devices" syncs them through the Microsoft or work account, automatically for text or on request.
- Microsoft's documented marks ("Cloud Clipboard and Clipboard History Formats", registered formats): ExcludeClipboardContentFromMonitorProcessing (any data; keeps the content out of history and sync), CanIncludeInClipboardHistory (DWORD 0: not in history), CanUploadToCloudClipboard (DWORD 0: not synced). The older convention "Clipboard Viewer Ignore" is still honoured by managers. These are the four marks meant everywhere in this write-up.
- Managers: Ditto skips a change that carries "Clipboard Viewer Ignore" or ExcludeClipboardContentFromMonitorProcessing (its source code); CopyQ treats any of the four as secret and ignores the change by default (its security docs); KeePass marks its own copies (history and cloud since 2.41, monitor processing since 2.44). A manager that ignores the marks still records the text.
- Recommendation for paste mode: put all four marks on the temporary snippet text and on the restored content. Win+V history, cloud sync, Ditto and CopyQ then look as if no paste happened.
- Encrypted snippets: never through the clipboard in auto-type (section 6). Separately, Enter copies their plaintext today without marks and keeps it until the next copy: recommended as a small follow-up task, add the marks there (arboard already supports them) and, if the user wants it, clear the clipboard after some seconds while it still holds that copy, as password managers do.

### 4. Programs where pasting fails or behaves differently (AC 4)
Paste key: Ctrl+V only.
- Not Shift+Insert: Insert is NVDA's modifier key by default, and NVDA by default also handles keys sent by other programs ("Handle keys from other applications", on), so a simulated Shift+Insert would most likely be taken by NVDA and never reach the program. If the Shift were lost, Insert alone toggles overwrite mode in many editors.
- Before Ctrl+V, wait until the user has released Shift, Ctrl, Alt and Windows: Shift+Enter starts auto-type, and with Shift still down the program gets Ctrl+Shift+V, which in Word pastes formatting instead of text. Wait at most about 1 s, then the error sound.
Where it fails or differs, and the fallback:
- Programs run as administrator (while QuickSnippets is not): Windows silently drops simulated keys, and neither SendInput's return value nor GetLastError says so (SendInput docs). Fallback: compare the integrity level of the target process with the app's before touching the clipboard; if it is higher, play the error sound at once (typing fails there today too).
- PuTTY and KiTTY: paste is the right mouse button or Shift+Insert; Ctrl+V is not a paste key. mintty (Git Bash, Cygwin, WSLtty): Shift+Insert; Ctrl+V only with extra options. Fallback: a short built-in list of window classes in which the app types instead of pasting (no setting).
- Windows console with "Use legacy console" on: no Ctrl+V paste; the wait of section 2 ends with the error sound. Windows Terminal and the normal console paste with Ctrl+V. Windows Terminal asks before pasting several lines or more than 5 KiB (both on by default); NVDA reads the question. That is safer than typing, where every line break runs a command.
- Fields that refuse a paste (some web forms for passwords or e-mail confirmation, some games): nothing arrives, and the app cannot tell, because the program did read the clipboard. Fallback: the typing method.
- Remote desktop and virtual machines: the paste goes through the remote side's clipboard and can take longer; the wait covers it up to its limit.
- Tab and line breaks: typing presses the Tab and Enter keys (next field, submit, send); a paste inserts the characters. A plain snippet that fills a form ("name, Tab, password, Enter") works only when typed. Encrypted snippets, where such sequences usually live, keep working because they are always typed. A per-snippet choice can be added later if needed.
- Programs that treat a paste their own way: Excel spreads tabs and lines over cells (typing does much the same with Tab and Enter), rich editors may turn addresses into links, VS Code formats a paste only with "Format on paste" on.

### NVDA
- Typing today: NVDA's typed-character echo (nvdaHelper typedCharacter.cpp, a WH_GETMESSAGE hook) reports a WM_CHAR when the same window got a WM_KEYDOWN before and the character differs from the previous one. The user's own key presses in the target set that window, so with "Speak typed characters" on NVDA very likely speaks the snippet letter by letter (skipping doubled letters). "Speech interrupt for typed characters" (on by default) cuts each letter off with the next and cuts off the announcement of the target window after the app hides. With that setting on, an encrypted snippet typed into a normal text field is spoken aloud. To confirm on the user's NVDA.
- Paste: no WM_CHAR, so no echo. NVDA itself announces nothing on a paste (nothing about it in the user guide); some programs do (a terminal's new text is read). A successful paste is mostly silent; the error sound covers the detected failures. NVDA+c ("Read clipboard text") reads the restored old content, not the snippet.
- The simulated Ctrl+V goes through NVDA's keyboard hook; NVDA has no Ctrl+V command, so it reaches the program. With "Speak command keys" on, NVDA may say the key. To check in a browser in browse mode.

### 5. Settings (AC 5)
- One global choice in the Auto-type group, a select like Theme and Language: label "Auto-type method", options "Type character by character" (default) and "Paste through the clipboard". settings.json: `autotype_method`, "type" or "paste", serde default "type", so existing files keep typing. An older version that saves the settings drops the field, so after a downgrade paste mode is off again (CHANGELOG).
- Hint under it (aria-describedby, like the other rows), en/uk/de: "Paste is instant and keeps the text exactly as it is. The clipboard gets back what it held. Encrypted snippets are always typed character by character."
- The delay setting stays. It applies to typing, so also to encrypted snippets and to the cases where paste mode types instead; its hint says so.
- No per-program setting (the built-in terminal list instead), no per-snippet setting in the first version, no "auto by length" mode as in Espanso: a screen reader user should be able to predict what happens, and multi-line snippets would behave differently from one snippet to the next.
- Shift+Enter stays the key and uses the chosen method.

### 6. Encrypted snippets always typed (AC 6)
Recommendation: for.
- Their plaintext never reaches the clipboard through auto-type: no copy in history, cloud or managers (also those that ignore the marks), no other program can read it from the clipboard during the paste, nothing is left behind if a restore fails or the app stops mid-paste, no copy lands on a remote computer's clipboard. KeePass's auto-type also simulates key presses instead of pasting.
- Speed costs little: encrypted snippets are mostly short (passwords, keys, card numbers: under a second). Only a very long one is slow (the largest, 49,105 bytes, takes over a minute at the default delay).
- Typing keeps Tab and Enter as keys, which login sequences need.
- Against: NVDA may speak the characters (see NVDA); typed text gets the program's corrections; the setting does not apply to them, which the hint next to the setting says (no extra message at auto-type time).
- Enter stays the way to put an encrypted snippet into a program where typing fails, by the user's explicit choice. That is why the Enter follow-up (marks, optional clearing) matters more for encrypted snippets than paste mode does.
- Considered and rejected: pasting encrypted snippets too, with the marks and a quick restore. It would expose less than Enter does today, but a manager that ignores the marks or a missed restore would keep the secret; not worth the small gain in speed.

### For TASK-51 (type, then press Enter)
- Multi-line snippets: with paste all lines arrive as one, and the automatic Enter sends one message. With typing every line break is already an Enter (separate messages, each line run in a terminal). TASK-51 should decide whether the automatic Enter is allowed for multi-line snippets in typing mode.
- Order: in paste mode the Enter must be sent the same way as Ctrl+V (SendInput) and after the paste. A posted WM_KEYDOWN, as typing uses, can overtake it: without a filter, a thread takes its posted messages before its keyboard input (PeekMessage docs). Some web apps insert pasted text a moment later, so wait for the read signal plus a margin first, and restore the clipboard after the Enter.
- In typing mode the Enter can be posted like the line breaks today (same queue, order kept).
- Modifiers: TASK-51's key will hold Ctrl, Alt or Shift. Wait until they are released before the paste and before the Enter, also when typing: a program that checks the key state may read a posted Enter with Shift still down as Shift+Enter (new line instead of send).
- Focus: a paste is quick, so there is less time for the focus to move than during long typing. Check the foreground window before the Enter; if it changed, no Enter and the error sound.
- Suggestion pop-ups opened by typed text (@mentions, :emoji:, address bars) would take the automatic Enter; a paste avoids most of them.
- Encrypted snippets are always typed, so for them TASK-51 works on the typing path.
- For the implementation of this task: keep the paste as separate steps (save, write, key, wait for the read, restore), so that TASK-51 can add the Enter before the restore.

### Proposed follow-up tasks (not created; need the user's consent)
1. Auto-type by pasting through the clipboard (setting, off by default): sections 2 to 6. Own hidden clipboard window, full save and restore with "type instead" when it cannot be complete, the four marks, wait for the read (delayed rendering) with the error sound, integrity check, wait for released modifiers, Ctrl+V, built-in terminal list, CR LF, encrypted snippets always typed, settings field + select + hint (en/uk/de), CHANGELOG. Rust tests for the decisions (which formats to save, when to type instead, the terminal list, CR LF). First step: a small prototype that measures the read signal and the margin; if the signal proves unreliable, a fixed wait (as Espanso, 300 ms) without failure detection. Manual checks: Notepad, Word, Edge or Chrome, VS Code, Windows Terminal, the console, PuTTY, Excel, an elevated Notepad; a clipboard holding text, an image, files, an Excel range, a password-manager copy, nothing; Win+V history on; Ditto or CopyQ if installed; `just smoke` with the user's permission.
2. Enter on an encrypted snippet keeps the copy out of Win+V history, cloud sync and clipboard managers (the four marks); optionally clears it after N seconds while it is still there (the user's call). Independent of 1, small, can go first.

### Sources
Microsoft Learn: Clipboard Formats (cloud clipboard and history formats, synthesized formats), Clipboard Operations (delayed rendering, ownership), Standard Clipboard Formats (CR-LF), SendInput (UIPI), PostMessage (10,000 limit, UIPI error 5), PeekMessage (message order), GetClipboardSequenceNumber; Windows Terminal interaction and actions settings; Microsoft Support "Clipboard in Windows". NVDA user guide (keyboard settings, modifier keys, Read clipboard text) and nvdaHelper/remote/typedCharacter.cpp. Espanso options. KeePass auto-type help and 2.41/2.44 release notes. Ditto source (ClipboardViewer.cpp, Clip.cpp). CopyQ docs/security.rst. PuTTY and mintty manuals. arboard 3.6.1 and clipboard-win 5.4.1 source in the Cargo cache. Typing speed measured on this PC (Rust 1.99.1).

## Addendum: the user's questions of 2026-12-04

### Encrypted snippets when paste mode is on: three variants compared
1. Type them character by character, whatever the setting (the user's first idea; recommended, section 6). Auto-type keeps working for them wherever typing works, and their plaintext never reaches the clipboard through auto-type. Cost: slow only for very long ones, NVDA may speak them, the setting does not apply to them (the hint next to it says so).
2. Do not auto-type them at all while paste mode is on (Shift+Enter on an encrypted snippet only says that this is not possible). No gain in secrecy over variant 1, since typing does not touch the clipboard either; the user loses auto-type for encrypted snippets and is pushed to Enter, which does put the plaintext into the clipboard. Not recommended.
3. Paste them as well, with the four marks and a quick restore. Fastest, and still less exposure than Enter today, but the plaintext sits in the live clipboard until the restore: readable by any program, kept by managers that ignore the marks, left behind by a failed restore, copied to a remote computer's clipboard. Not recommended.
Recommendation: variant 1.

### Clearing the clipboard after Enter on an encrypted snippet: a setting?
Yes, a setting fits here; the marks do not need one.
- Why clearing at all: after Enter the plaintext stays in the clipboard until the next copy, for hours if nothing else is copied. Any program can read it, a later Ctrl+V can paste it by mistake (into a chat, say), and NVDA+c reads it aloud. The marks keep it out of history, cloud sync and most managers, but not out of the live clipboard. Password managers clear it: KeePassXC does so by default after 10 seconds (Settings, Security, "Clear clipboard after"); KeePass clears only while the clipboard still holds what it copied.
- Why a setting and not a fixed time: the cost differs per person. QuickSnippets asks for the password at every copy of an encrypted snippet (there is no unlocked session as in a password manager), so a cleared clipboard means typing the password again; a screen reader user may need longer to reach the target field; someone who pastes the same secret into several fields needs more time. Any fixed time would be wrong for some.
- Proposal: a select in Settings, in a new "Clipboard" group: "Clear the clipboard after copying an encrypted snippet": Never, after 30 seconds, after 1 minute, after 5 minutes. Hint: only encrypted snippets copied with Enter; the clipboard is cleared only if it still holds that copy. Recommended default: after 1 minute, long enough for copy, switch, find the field and paste (even twice), short enough that a secret does not lie there for hours. This changes today's behaviour, so the CHANGELOG must say so; "Never" keeps the old behaviour. The alternative default "Never" causes no surprise, but then only users who find the setting are protected.
- Behaviour: clear only if the clipboard still holds that copy (nothing copied since; compare GetClipboardSequenceNumber with the value right after the copy), otherwise leave it alone. A clearing still pending when the app quits happens at quit. If the clipboard is busy or the session is locked, retry for a while (KeePass 2.62 added the same retry). Nothing is announced, since the window is hidden; the hint explains it, and a later paste simply pastes nothing.
- The marks (ExcludeClipboardContentFromMonitorProcessing, CanIncludeInClipboardHistory = 0, CanUploadToCloudClipboard = 0, Clipboard Viewer Ignore) are always on for encrypted snippets: there is no good reason to want a decrypted secret in Win+V history or in a manager's history. KeePass has an option for this (on by default); one can be added later if anyone asks.
- Fit with paste mode: the copy carries the marks, so paste mode treats it as secret content and types instead (section 2, step 2); it never puts the secret back after the timer would have cleared it.

### Follow-up tasks created (with the user's consent, 2026-12-04, milestone v0.4.0)
- TASK-58: Encrypted snippet copied with Enter: keep it out of clipboard history and clear it after a set time (the four marks; a clearing setting, recommended default 1 minute).
- TASK-59: Auto-type by pasting through the clipboard (Settings choice, off by default); encrypted snippets always typed.
TASK-51 (research, depends on this task) should read the section "For TASK-51" above.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Research only; no program code changed. Verdict: worth adding paste as a second auto-type method, chosen in Settings and off by default; typing stays the default and is always used for encrypted snippets (the user's idea, endorsed; three variants compared in the addendum). Typing measured at about 1.6 ms per character at the default delay (10,000 characters about 16 s).

How to paste without side effects (notes, sections 2-4): save every readable clipboard format first and type instead when the save cannot be complete or the content is marked secret; write the text with the four marks (Win+V history, cloud sync, clipboard managers; Ditto and CopyQ honour them) and with delayed rendering; restore after the target has read it, only while the app still owns the clipboard; error sound when nobody reads it. Ctrl+V only (a simulated Shift+Insert would be taken by NVDA), wait for released modifier keys, integrity check for elevated targets, PuTTY/KiTTY/mintty typed, CR LF line breaks. NVDA: typing very likely echoes each character; a paste is silent.

Found on the way: Enter copies an encrypted snippet's plaintext without marks and never clears it. Follow-ups created with the user's consent (v0.4.0): TASK-58 (marks always; clearing as a setting, default after 1 minute, confirmed by the user) and TASK-59 (paste mode). The section "For TASK-51" covers the automatic Enter for both methods (Enter through SendInput after the paste, since posted messages overtake keyboard input; modifiers; multi-line snippets; focus).

Checks: npm run lint and npm run test:all pass (626 frontend and 418 Rust tests; code unchanged). No CHANGELOG entry, strings or smoke run needed: nothing user-visible changed. To verify in TASK-59: the read signal and margin per program, cut files after a restore, what NVDA says during a paste.
<!-- SECTION:FINAL_SUMMARY:END -->
