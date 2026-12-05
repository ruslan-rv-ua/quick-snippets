<#
.SYNOPSIS
    Local smoke test of the release exe with NVDA running.

.DESCRIPTION
    Drives the real app with simulated key presses, checks every result through
    UI Automation, the clipboard and the registry, and reports what NVDA said
    during each step (read from nvda.log at the "input/output" logging level).

    What it protects:
    - Your data: the test runs a copy of the exe from a temp folder with its own
      empty quick-snippets-data folder. Your snippets and settings are not touched.
      The copy keeps its browser data in quick-snippets-webview in that temp folder.
      That folder is called "test copy": its path has a space. One folder up lies a
      second copy of the exe, test.exe, which Windows would start for an autostart entry
      without quotes; it is never run (see Autostart below).
      The last step checks that it left %LOCALAPPDATA%\com.quicksnippets.app, where
      0.3.3 and older keep theirs, as it was; there it reads only the number of files
      and folders and the time of the newest change.
    - The test runs only its own copy. A running QuickSnippets is closed (the app
      allows only one copy) and is not started again afterwards. Near the end the test
      quits its own copy through the exit confirmation and starts it again with the
      same data folder, to check what a restart keeps.
    - Clipboard text is restored at the end. Test values are kept out of Windows
      clipboard history when the script runs in Windows PowerShell (STA). The test copy
      starts with «Дозволити копіювати зашифровані сніпети» off, as every settings file of
      0.3.8 and older has it: Enter on the encrypted snippet must then leave the clipboard as
      it is and show a notice, and Shift+Enter must type it (TASK-60). The test then turns
      copying on from the keyboard. The copy of an encrypted snippet must carry the four marks
      that keep it out of clipboard history, before its text, and a plain snippet none; the
      test reads only the names of the formats for that. Quitting the test copy must leave
      the clipboard empty (TASK-58).
      «Спосіб автодруку» is not in those settings either, so Shift+Enter must type and leave
      the clipboard alone. The test then sets it to pasting (TASK-59): Shift+Enter must paste,
      and the clipboard must get back what it held. For that the test puts a format of its own
      in it, a few bytes and no text (clipboard history keeps nothing of it), and checks that
      it comes back byte for byte with the four marks before it; an empty clipboard must be
      empty again. Text with the marks, as a password manager copies it, and an encrypted
      snippet while copying is off must be typed, with the clipboard left alone. Of the
      content the test reads only the names of the formats and the bytes of its own format.
    - Only the part of nvda.log written during this run is read.
    - While the app is hidden, focus stays in a small test window owned by this
      script, so NVDA does not describe your other programs into the report.
      Ctrl+Shift+Enter (TASK-62) types or pastes a snippet there and then presses Enter: the
      window records each Enter with what its field held at that moment, and drops it.
    - Autostart: every copy of QuickSnippets uses the same name, QuickSnippets, for its
      autostart entry and for the on/off mark Task Manager keeps for it. Both values are
      recorded before the run and put back exactly afterwards, and the report shows them.
      Turning autostart on must write the path of the test copy in quotes; the step then
      creates a process from that entry the way Windows reads a command line, suspended,
      checks that it is the test copy and not test.exe, and ends it before it runs.
      The autostart steps are skipped if your own autostart entry exists; the test copy
      must then leave both values as they are. After the restart near the end the test copy
      runs with the variable QUICK_SNIPPETS_TEST_AUTOSTART_ERROR: it then pretends that
      Windows refused to turn autostart on and leaves the registry alone, so that the test
      can check what NVDA says after such a failure without breaking anything.
    - To check what NVDA says when the settings cannot be saved, the test makes the settings.json
      of its own copy read-only for two steps, and writable again afterwards (also when a step
      fails). Your own settings file is never touched.
    - To check what NVDA says when a delete, a save or a decryption fails, the test locks the
      snippets.db of its own copy for a few seconds, with byte-range locks as SQLite takes them
      (see Lock-TestDatabase), and frees it right after (also when a step fails). The copy then
      waits its busy timeout of 5 s and gets "database is locked". Your own database is never
      touched.

    Do not touch the keyboard or mouse while it runs (about two and a half minutes).
    Leave a minute or more between two runs (see DEVELOPMENT.md).
    NVDA may announce notifications from other apps during the run; they end up in
    the report like any other speech.

    The settings hints and the app version are object descriptions: NVDA reads them
    only with "Report object descriptions" on (Object Presentation settings).
    The keyboard shortcuts help (F1) does not depend on that setting: every row is
    a list option whose name holds the keys and the action.

    With -StartInTray the test copy starts hidden in the tray («Запускати згорнутим у трей»
    on), as after a login with autostart. Its window is first shown by Ctrl+Alt+Space, and
    NVDA must read the search box on that very first show. The restart near the end is a
    start in the tray too. The other steps are the same as in the default run.

.PARAMETER StartInTray
    Start the test copy hidden in the tray and show its window with Ctrl+Alt+Space.

.PARAMETER TrayIdleSec
    With -StartInTray: how long the hidden copy is left alone before the first Ctrl+Alt+Space.

.PARAMETER BrowserProfileFrom
    A quick-snippets-webview folder left by an earlier copy that has quit. It is copied next to
    the test exe before the first start, so the test copy starts with an existing browser
    profile, as every start but the first after an install or update does. Without it the test
    copy starts with an empty one.

.EXAMPLE
    just smoke

.EXAMPLE
    just smoke-tray

.EXAMPLE
    powershell -NoProfile -File scripts/smoke-nvda.ps1 -Exe path\to\quick-snippets.exe
#>
[CmdletBinding()]
param(
    [string]$Exe,
    [string]$NvdaLog,
    [int]$TimeoutSec = 8,
    [int]$SpeechWaitSec = 5,
    [int]$SettleMs = 700,
    [switch]$StartInTray,
    [int]$TrayIdleSec = 5,
    [string]$BrowserProfileFrom
)

$ErrorActionPreference = 'Stop'
# Windows PowerShell 5.1 does not set $PSScriptRoot inside param() defaults.
if (-not $Exe) { $Exe = Join-Path $PSScriptRoot '..\src-tauri\target\release\quick-snippets.exe' }

# Ukrainian UI strings from src/i18n/translations.ts ("uk"). The test copy runs with language = uk.
$UI = @{
    SearchPlaceholder = 'Пошук'
    CreateTitle       = 'Створити сніпет'
    EditTitle         = 'Редагувати сніпет'
    TitleLabel        = 'Назва'
    ContentLabel      = 'Вміст'
    Saved             = 'Збережено'
    Copied            = 'Скопійовано'
    EnterPassword     = 'Введіть пароль для розшифрування'
    WrongPassword     = 'Невірний пароль'
    Encrypted         = 'зашифровано'
    Settings          = 'Налаштування'
    # Every title message starts this way; it ends with the title's number of characters.
    TitleInvalid      = 'Назва має бути від 3 до 50 символів'
    TitleEmpty        = 'Назва має бути від 3 до 50 символів, зараз 0'
    # titleLength(51): the number of characters of $Data.LongTitle
    TitleTooLong      = 'Назва має бути від 3 до 50 символів, зараз 51'
    ContentEmpty      = 'Вміст не може бути порожнім'
    PasswordMismatch  = 'Паролі не збігаються'
    # contentTooLong(50000, 49105, true): the size of $Data.TooLongText and the encrypted limit
    SecretTooLong     = 'Текст задовгий для зашифрованого сніпета: 50000 байтів, можна до 49105'
    # Settings dialog
    AppVersion        = 'QuickSnippets версія'
    GroupAppearance   = 'Вигляд і мова'
    GroupStartup      = 'Запуск і закриття'
    GroupClipboard    = 'Буфер обміну'
    GroupAutotype     = 'Автодрук'
    Theme             = 'Тема'
    Dark              = 'Темна'
    Light             = 'Світла'
    Language          = 'Мова'
    Ukrainian         = 'Українська'
    German            = 'Deutsch'
    Autostart         = 'Запускати разом з Windows'
    AutostartHint     = 'Діє з наступного входу в Windows'
    # Under «Запускати разом з Windows» when Windows refuses to turn it on (autostartTurnOnFailed);
    # its start and its last sentence for the speech checks, in case NVDA says them apart.
    AutostartOnFailed = 'Не вдалося ввімкнути «Запускати разом з Windows»: зміну заблоковано, наприклад політикою чи захисною програмою. Інші налаштування збережено.'
    AutostartOnFailedStart = 'Не вдалося ввімкнути'
    OthersSaved       = 'Інші налаштування збережено'
    # Above Cancel and Save when settings.json cannot be written (settingsSaveFailed): its start and
    # its end; the reason between them is the error of Windows, in the language of Windows.
    SaveFailedStart   = 'Не вдалося зберегти налаштування'
    NothingChanged    = 'Нічого не змінено'
    # Above the buttons of the delete, create and password dialogs when the backend fails for
    # another reason than the input (snippetDeleteFailed, snippetSaveFailed, snippetCopyFailed);
    # the reason after them is SQLite's own text, $Locked.
    DeleteFailedStart = 'Не вдалося видалити сніпет'
    SnippetSaveFailedStart = 'Не вдалося зберегти сніпет'
    CopyFailedStart   = 'Не вдалося скопіювати сніпет'
    StartInTray       = 'Запускати згорнутим у трей'
    StartInTrayHint   = 'Діє з наступного запуску. Вікно відкривається клавішами Ctrl+Alt+Space'
    ConfirmOnClose    = 'Питати перед закриттям програми'
    ConfirmOnCloseHint = 'Стосується Alt+F4 і кнопки закриття вікна'
    # Off in the test copy at first: its settings have no such field, as those of 0.3.8 (TASK-60).
    AllowEncryptedCopy = 'Дозволити копіювати зашифровані сніпети'
    AllowEncryptedCopyHint = 'Якщо позначено, Enter копіює розшифрований текст у буфер обміну, де його можуть прочитати інші програми, доки буфер не очищено. Інакше Shift+Enter друкує зашифровані сніпети без буфера обміну, хоч який спосіб автодруку вибрано'
    # The notice after Enter on an encrypted snippet while copying is off (encryptedCopyOff), in
    # three parts, in case NVDA says them apart; the last part without the quotes «».
    EncryptedCopyOffStart = 'Копіювання зашифрованих сніпетів вимкнено'
    EncryptedCopyOffTypes = 'Shift+Enter надрукує сніпет'
    EncryptedCopyOffWhere = 'Увімкнути копіювання можна в налаштуваннях (Ctrl+кома)'
    ClearClipboard    = 'Очищати буфер обміну після копіювання зашифрованого сніпета'
    ClearClipboardHint = 'Стосується зашифрованих сніпетів, скопійованих клавішею Enter, тож діє лише тоді, коли їх копіювання дозволено. Те, що ви скопіюєте тим часом, лишиться'
    # The default choice: the settings of the test copy have no such field, as those of 0.3.8.
    ClearAfter1m      = 'Через 1 хвилину'
    # The first control of the group «Автодрук» (TASK-59): «Друкувати по символу» at first, as the
    # settings of the test copy have no such field, as those of 0.3.8. Two parts of its hint,
    # without the quotes «» of the part between them.
    AutotypeMethod    = 'Спосіб автодруку'
    AutotypeMethodType = 'Друкувати по символу'
    AutotypeMethodPaste = 'Вставляти через буфер обміну'
    AutotypeMethodHint = 'Вставка миттєва й зберігає текст точно таким, як він є'
    AutotypeMethodHintEncrypted = 'Зашифровані сніпети вставляються, лише поки їх копіювання дозволено'
    # The button of the password dialog after Ctrl+Shift+Enter (autotypeEnter, TASK-62).
    AutotypeEnter     = 'Надрукувати й натиснути Enter'
    # The notice after Ctrl+Shift+Enter on a snippet of more than one line (autotypeEnterMultiLine),
    # in two parts, in case NVDA says them apart.
    MultiLineStart    = 'Цей сніпет має кілька рядків'
    MultiLineTypes    = 'Shift+Enter надрукує його без натискання Enter'
    AutotypeDelay     = 'Затримка між символами'
    AutotypeDelayHint = 'Для друку по символу. 0 — найшвидше; якщо символи губляться, спробуйте 10–50'
    Cancel            = 'Скасувати'
    Save              = 'Зберегти'
    SettingsGerman    = 'Einstellungen'
    # Keyboard shortcuts help (F1)
    HelpTitle         = 'Гарячі клавіші'
    HelpGroupGlobal   = 'Глобальні'
    HelpGroupMain     = 'Головне вікно'
    HelpGroupDialogs  = 'Форми й діалоги'
    Close             = 'Закрити'
    # Search, delete, sorting, quitting
    NoResults         = 'Нічого не знайдено'
    DeleteTitle       = 'Видалити сніпет'
    Deleted           = 'Видалено'
    ExitTitle         = 'Вийти з QuickSnippets?'
    SortPrefix        = 'Сортування: '
    SortCreatedDesc   = 'Найновіші'
    SortCreatedAsc    = 'Найстаріші'
    SortModifiedDesc  = 'Змінені ↓'
    SortModifiedAsc   = 'Змінені ↑'
    SortAlphaAsc      = 'А–Я'
    SortAlphaDesc     = 'Я–А'
    SortLastUsedDesc  = 'Нещодавні'
    SortLastUsedAsc   = 'Найдавніші'
}

# Every action in the help, in list order (helpShortcuts.uk in src/i18n/translations.ts).
# The first is also what NVDA reads when the help opens.
$HelpActions = @(
    'Показати вікно QuickSnippets'
    'Рухатися списком сніпетів'
    'Перейти до першого / останнього сніпета'
    'Скопіювати вибраний сніпет у буфер обміну; зашифрований — лише якщо його копіювання дозволено в налаштуваннях'
    'Надрукувати вибраний сніпет в активній програмі (автодрук): по символу або вставкою, якщо її вибрано в налаштуваннях'
    'Надрукувати вибраний сніпет в активній програмі й потім натиснути там Enter (у програмах для спілкування це надсилає повідомлення); лише однорядкові сніпети'
    'Створити новий сніпет'
    'Редагувати вибраний сніпет'
    'Видалити вибраний сніпет'
    'Перейти до поля пошуку'
    'Відкрити налаштування'
    'Перемкнути світлу й темну тему'
    'Сортувати за датою створення'
    'Сортувати за датою зміни'
    'Сортувати за алфавітом'
    'Сортувати за часом останнього використання'
    'Показати цей список гарячих клавіш'
    'Очистити пошук; якщо він порожній, сховати вікно'
    'Вийти з програми'
    'Підтвердити або зберегти, у будь-якому діалозі'
    'Скасувати й закрити діалог'
)

# Role and state words as NVDA says them in Ukrainian, English or German: any one counts.
$Role = @{
    Dialog     = 'діалог|dialog'
    Grouping   = 'групування|grouping|Gruppierung'
    ComboBox   = 'комбінований список|combo box|Kombinationsfeld'
    CheckBox   = 'прапорець|check box|Kontrollfeld'
    NotChecked = 'не позначено|not checked|nicht aktiviert'
    # Also part of every "not checked" phrase: forbid NotChecked next to it.
    Checked    = 'позначено|checked|aktiviert'
    SpinButton = 'кнопка прокрутки|spin button|Drehschalter'
    Button     = 'кнопка|button|Schalter'
    List       = 'список|list|Liste'
    Application = 'додаток|application|Anwendung'
    Unknown    = 'невідомо|unknown|unbekannt'
    Blank      = 'порожньо|blank|leer'
    AutoComplete = 'автоматичне заповнення|auto complete|autocomplete|Autovervollständigung'
}

# What NVDA says when focus falls to the document on its way back from a dialog to the main
# window: "unknown" (or "blank"), the window title with "document", and "application" for the
# app it then enters again. Steps without the window showing forbid these.
$FocusNoise = @($Role.Application, $Role.Unknown, 'Snippet Manager')

# The search box is read as its short name, the combo box role and its states:
# "Пошук, комбінований список, розгорнуто, можливо редагувати, відкриває список" and the query
# (or "порожньо"). Steps that read it expect the name exactly once (an empty field used to repeat
# it as the placeholder) and forbid "has autocomplete" and the old long name.
$SearchBoxNoise = @($Role.AutoComplete, 'Пошук сніпетів')

# Throwaway values for the throwaway copy of the app.
$Data = @{
    # 39 characters but 68 bytes: the backend once counted bytes (max 50) and refused it.
    PlainTitle    = 'smoke звичайний сніпет із довгою назвою'
    PlainText     = 'Привіт з QuickSnippets 123'
    PlainEdited   = 'Привіт з QuickSnippets 123, змінено'
    SecretTitle   = 'smoke зашифрований'
    SecretText    = 'Секретний текст 456'
    TempTitle     = 'smoke тимчасовий'
    # Two lines: Ctrl+Shift+Enter refuses it (TASK-62).
    TempText      = "Тимчасовий текст 789`r`nдругий рядок"
    Password      = 'smoke-pass-42'
    WrongPassword = 'wrong-pass'
    Sentinel      = 'quick-snippets smoke: clipboard not changed'
    # 50,000 bytes of UTF-8 (13 bytes per word: six Cyrillic letters and a space, then "xx"):
    # more than an encrypted snippet holds (49,105 bytes), less than a plain one (65,536).
    TooLongText   = ('секрет ' * 3846) + 'xx'
    # 51 Cyrillic letters: one character more than a title holds.
    LongTitle     = ('довга ' * 8) + 'наз'
}

$RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
# Task Manager's on/off mark for each autostart entry, under the same name (REG_BINARY).
$MarkKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
# The mark that turning autostart on writes: "enabled".
$MarkEnabled = '02 00 00 00 00 00 00 00 00 00 00 00'
# With this variable set, the app pretends that Windows refused every change of «Запускати разом з
# Windows» and leaves the registry alone (TEST_REFUSAL_VAR in src-tauri/src/autostart.rs). Only the
# restart near the end uses it (Start-RefusingCopy).
$TestRefusalVar = 'QUICK_SNIPPETS_TEST_AUTOSTART_ERROR'
$TargetTitle = 'QuickSnippets smoke target'
$ReportPath = Join-Path $env:TEMP 'quick-snippets-smoke-report.txt'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$AE = [System.Windows.Automation.AutomationElement]
$Scope = [System.Windows.Automation.TreeScope]
$IsSta = [Threading.Thread]::CurrentThread.ApartmentState -eq 'STA'

# ── Keyboard ─────────────────────────────────────────────────────────────────
# keybd_event with real scan codes: the app matches letter shortcuts by physical key
# (KeyboardEvent.code), which is empty without a scan code.
if (-not ('QsSmokeNative' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class QsSmokeNative {
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code, uint mapType);
    [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, IntPtr processId);
    [DllImport("kernel32.dll")] static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")] static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool attach);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")] static extern bool BringWindowToTop(IntPtr hWnd);
    [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr hWnd, int id, uint mods, uint vk);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr hWnd, int id);
    [DllImport("user32.dll")] static extern IntPtr SetFocus(IntPtr hWnd);
    [DllImport("user32.dll")] static extern IntPtr GetFocus();
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hWnd, System.Text.StringBuilder text, int max);
    delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr lParam);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hWnd, System.Text.StringBuilder text, int max);
    [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr hWnd, uint cmd);

    // The top-level window of this process with this title and at least one child window
    // (the web content), shown or hidden. UI Automation does not list a hidden window.
    public static IntPtr FindProcessWindow(uint processId, string title) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr l) {
            uint pid;
            GetWindowThreadProcessId(h, out pid);
            if (pid != processId) return true;
            System.Text.StringBuilder text = new System.Text.StringBuilder(256);
            GetWindowText(h, text, 256);
            if (text.ToString() != title || GetWindow(h, 5) == IntPtr.Zero) return true;  // GW_CHILD
            found = h;
            return false;
        }, IntPtr.Zero);
        return found;
    }

    // The first window of this class anywhere inside the given window.
    public static IntPtr FindDescendant(IntPtr parent, string className) {
        IntPtr found = IntPtr.Zero;
        EnumChildWindows(parent, delegate(IntPtr h, IntPtr l) {
            System.Text.StringBuilder name = new System.Text.StringBuilder(128);
            GetClassName(h, name, 128);
            if (name.ToString() == className) { found = h; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }

    [StructLayout(LayoutKind.Sequential)] struct RECT { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] struct GUITHREADINFO {
        public int cbSize; public int flags;
        public IntPtr hwndActive; public IntPtr hwndFocus; public IntPtr hwndCapture;
        public IntPtr hwndMenuOwner; public IntPtr hwndMoveSize; public IntPtr hwndCaret;
        public RECT rcCaret;
    }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint idThread, ref GUITHREADINFO info);

    public static string ClassOf(IntPtr hwnd) {
        if (hwnd == IntPtr.Zero) return "";
        System.Text.StringBuilder name = new System.Text.StringBuilder(128);
        GetClassName(hwnd, name, 128);
        return name.ToString();
    }

    // The window that has the keyboard right now (in the thread of the foreground window).
    public static IntPtr KeyboardWindow() {
        GUITHREADINFO info = new GUITHREADINFO();
        info.cbSize = Marshal.SizeOf(typeof(GUITHREADINFO));
        return GetGUIThreadInfo(0, ref info) ? info.hwndFocus : IntPtr.Zero;
    }

    // Puts the keyboard on a window of another process. A UI Automation action on a control
    // leaves it on such an internal window of the app now and then; this does it every time.
    public static bool FocusWindow(IntPtr hwnd) {
        uint me = GetCurrentThreadId();
        uint thread = GetWindowThreadProcessId(hwnd, IntPtr.Zero);
        bool attached = thread != 0 && thread != me && AttachThreadInput(me, thread, true);
        try {
            SetFocus(hwnd);
            return GetFocus() == hwnd;
        } finally {
            if (attached) AttachThreadInput(me, thread, false);
        }
    }

    [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr hWnd);
    [DllImport("user32.dll")] static extern bool CloseClipboard();
    [DllImport("user32.dll")] static extern uint EnumClipboardFormats(uint format);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClipboardFormatName(uint format, System.Text.StringBuilder name, int max);

    // The formats in the clipboard, in the order they were written: the name of each registered
    // format, "#" and the number of each standard one ("#13" is the text). Only reads the
    // clipboard; null while another program holds it.
    public static string[] ClipboardFormatNames() {
        for (int attempt = 0; attempt < 20; attempt++) {
            if (OpenClipboard(IntPtr.Zero)) {
                try {
                    var names = new System.Collections.Generic.List<string>();
                    uint format = 0;
                    while ((format = EnumClipboardFormats(format)) != 0) {
                        var name = new System.Text.StringBuilder(256);
                        names.Add(GetClipboardFormatName(format, name, 256) > 0 ? name.ToString() : "#" + format);
                    }
                    return names.ToArray();
                } finally { CloseClipboard(); }
            }
            Thread.Sleep(25);
        }
        return null;
    }

    [DllImport("user32.dll")] static extern bool EmptyClipboard();
    [DllImport("user32.dll")] static extern IntPtr SetClipboardData(uint format, IntPtr data);
    [DllImport("user32.dll")] static extern IntPtr GetClipboardData(uint format);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint RegisterClipboardFormat(string name);
    // Changes at every write of the clipboard, never at a read.
    [DllImport("user32.dll")] public static extern uint GetClipboardSequenceNumber();
    [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags, UIntPtr bytes);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr block);
    [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr block);
    [DllImport("kernel32.dll")] static extern UIntPtr GlobalSize(IntPtr block);
    [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr block);

    static bool OpenClipboardWaiting() {
        for (int attempt = 0; attempt < 20; attempt++) {
            if (OpenClipboard(IntPtr.Zero)) return true;
            Thread.Sleep(25);
        }
        return false;
    }

    // Writes the clipboard the way a program does that copies: only these formats, each a block
    // of memory, in this order. False while another program holds the clipboard or a write fails.
    static bool CopyBlocks(uint[] formats, byte[][] blocks) {
        if (!OpenClipboardWaiting()) return false;
        try {
            if (!EmptyClipboard()) return false;
            for (int i = 0; i < formats.Length; i++) {
                IntPtr block = GlobalAlloc(0x0002, (UIntPtr)(uint)blocks[i].Length);  // GMEM_MOVEABLE
                if (block == IntPtr.Zero) return false;
                IntPtr data = GlobalLock(block);
                if (data == IntPtr.Zero) { GlobalFree(block); return false; }
                Marshal.Copy(blocks[i], 0, data, blocks[i].Length);
                GlobalUnlock(block);
                if (SetClipboardData(formats[i], block) == IntPtr.Zero) { GlobalFree(block); return false; }
            }
            return true;
        } finally { CloseClipboard(); }
    }

    // A format of the test's own and nothing else: no text, so clipboard history keeps nothing.
    public static bool CopyOwnFormat(string name, byte[] bytes) {
        return CopyBlocks(new uint[] { RegisterClipboardFormat(name) }, new byte[][] { bytes });
    }

    // Text as a password manager copies it: the marks first, each a DWORD 0, then the text.
    public static bool CopyMarkedText(string[] marks, string text) {
        uint[] formats = new uint[marks.Length + 1];
        byte[][] blocks = new byte[marks.Length + 1][];
        for (int i = 0; i < marks.Length; i++) {
            formats[i] = RegisterClipboardFormat(marks[i]);
            blocks[i] = new byte[4];
        }
        formats[marks.Length] = 13;  // CF_UNICODETEXT
        blocks[marks.Length] = System.Text.Encoding.Unicode.GetBytes(text + "\0");
        return CopyBlocks(formats, blocks);
    }

    // False while another program holds the clipboard.
    public static bool EmptyTheClipboard() {
        if (!OpenClipboardWaiting()) return false;
        try { return EmptyClipboard(); } finally { CloseClipboard(); }
    }

    // The bytes of a registered format in the clipboard; null if it is not there, or while another
    // program holds the clipboard. Reads no other format.
    public static byte[] ReadOwnFormat(string name) {
        if (!OpenClipboardWaiting()) return null;
        try {
            IntPtr block = GetClipboardData(RegisterClipboardFormat(name));
            if (block == IntPtr.Zero) return null;
            IntPtr data = GlobalLock(block);
            if (data == IntPtr.Zero) return null;
            try {
                byte[] bytes = new byte[(int)(ulong)GlobalSize(block)];
                Marshal.Copy(data, bytes, 0, bytes.Length);
                return bytes;
            } finally { GlobalUnlock(block); }
        } finally { CloseClipboard(); }
    }

    // True when nobody holds Ctrl+Alt+Space: register it for a moment and release it at once.
    public static bool HotkeyFree() {
        const int id = 0x5153;
        if (!RegisterHotKey(IntPtr.Zero, id, 0x0001 | 0x0002 | 0x4000, 0x20)) return false;  // Alt|Ctrl|NoRepeat, Space
        UnregisterHotKey(IntPtr.Zero, id);
        return true;
    }

    public static uint ForegroundProcessId() {
        uint pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        return pid;
    }
    [DllImport("user32.dll", EntryPoint = "GetWindowThreadProcessId")]
    static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    // Windows only lets the foreground owner switch the foreground window. Sharing the
    // current foreground thread's input state for a moment lets this process do it.
    public static bool Activate(IntPtr hwnd) {
        IntPtr fg = GetForegroundWindow();
        if (fg == hwnd) return true;
        uint me = GetCurrentThreadId();
        uint fgThread = fg == IntPtr.Zero ? 0 : GetWindowThreadProcessId(fg, IntPtr.Zero);
        bool attached = fgThread != 0 && fgThread != me && AttachThreadInput(me, fgThread, true);
        try {
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
        } finally {
            if (attached) AttachThreadInput(me, fgThread, false);
        }
        return GetForegroundWindow() == hwnd;
    }
    public static void Chord(byte[] vks, bool[] extended) {
        for (int i = 0; i < vks.Length; i++) {
            keybd_event(vks[i], (byte)MapVirtualKey(vks[i], 0), extended[i] ? 1u : 0u, UIntPtr.Zero);
            Thread.Sleep(30);
        }
        for (int i = vks.Length - 1; i >= 0; i--) {
            keybd_event(vks[i], (byte)MapVirtualKey(vks[i], 0), (extended[i] ? 1u : 0u) | 2u, UIntPtr.Zero);
            Thread.Sleep(30);
        }
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct STARTUPINFO {
        public int cb; public string lpReserved; public string lpDesktop; public string lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2;
        public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }
    [StructLayout(LayoutKind.Sequential)] struct PROCESS_INFORMATION {
        public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId;
    }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcess(string application, System.Text.StringBuilder commandLine, IntPtr processAttributes,
        IntPtr threadAttributes, bool inheritHandles, uint flags, IntPtr environment, string directory,
        ref STARTUPINFO startup, out PROCESS_INFORMATION info);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool QueryFullProcessImageName(IntPtr process, uint flags, System.Text.StringBuilder name, ref uint size);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr process, uint exitCode);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

    // The exe Windows takes from a command line read the way CreateProcess reads one when it
    // is given no program name apart from it: for a path with spaces and no quotes it tries the
    // shorter names first. The process is created suspended and ended before it runs, so
    // nothing of the program starts.
    public static string ExeOfCommandLine(string commandLine) {
        STARTUPINFO startup = new STARTUPINFO();
        startup.cb = Marshal.SizeOf(typeof(STARTUPINFO));
        PROCESS_INFORMATION info;
        const uint CREATE_SUSPENDED = 0x4;
        if (!CreateProcess(null, new System.Text.StringBuilder(commandLine), IntPtr.Zero, IntPtr.Zero, false,
                CREATE_SUSPENDED, IntPtr.Zero, null, ref startup, out info)) {
            throw new System.ComponentModel.Win32Exception();
        }
        try {
            System.Text.StringBuilder name = new System.Text.StringBuilder(1024);
            uint size = (uint)name.Capacity;
            if (!QueryFullProcessImageName(info.hProcess, 0, name, ref size)) throw new System.ComponentModel.Win32Exception();
            return name.ToString();
        } finally {
            TerminateProcess(info.hProcess, 1);
            CloseHandle(info.hThread);
            CloseHandle(info.hProcess);
        }
    }
}
'@
}

$VK = @{ Ctrl = 0x11; Alt = 0x12; Shift = 0x10; Space = 0x20; Enter = 0x0D; Tab = 0x09; Esc = 0x1B
         Comma = 0xBC; Down = 0x28; Up = 0x26; Left = 0x25; Right = 0x27; Home = 0x24; End = 0x23; Delete = 0x2E
         Backspace = 0x08; F1 = 0x70; F4 = 0x73 }
$ExtendedVK = @(0x28, 0x26, 0x25, 0x27, 0x24, 0x23, 0x2E)

function Send-Keys([string[]]$Chords) {
    foreach ($chord in $Chords) {
        $vks = New-Object System.Collections.Generic.List[byte]
        $ext = New-Object System.Collections.Generic.List[bool]
        foreach ($name in $chord.Split('+')) {
            if ($VK.ContainsKey($name)) { $code = [int]$VK[$name] }
            elseif ($name.Length -eq 1) { $code = [int][char]$name.ToUpperInvariant() }
            else { throw "Невідома клавіша: $name" }
            $vks.Add([byte]$code)
            $ext.Add($ExtendedVK -contains $code)
        }
        [QsSmokeNative]::Chord($vks.ToArray(), $ext.ToArray())
        Start-Sleep -Milliseconds 250
    }
}

# ── Clipboard ────────────────────────────────────────────────────────────────
function Set-ClipText([string]$Text) {
    if ($IsSta) {
        $obj = New-Object System.Windows.Forms.DataObject
        $obj.SetData([System.Windows.Forms.DataFormats]::UnicodeText, $Text)
        # Keep test values out of Windows clipboard history and cloud clipboard.
        foreach ($fmt in 'ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard') {
            $obj.SetData($fmt, [IO.MemoryStream]::new([byte[]](0, 0, 0, 0)))
        }
        [System.Windows.Forms.Clipboard]::SetDataObject($obj, $true, 10, 100)
    } else {
        Set-Clipboard -Value $Text
    }
}

function Get-ClipText {
    try { return [string](Get-Clipboard -Raw) } catch { return '' }
}

# The marks that keep the copy of an encrypted snippet out of clipboard history and the cloud
# clipboard (SECRET_MARKS in src-tauri/src/secret_clipboard.rs).
$SecretMarks = @('ExcludeClipboardContentFromMonitorProcessing', 'CanIncludeInClipboardHistory', 'CanUploadToCloudClipboard', 'Clipboard Viewer Ignore')

# Which of the marks the clipboard holds, and whether they all come before the text. Only reads
# the clipboard.
function Get-ClipMarks {
    $names = [QsSmokeNative]::ClipboardFormatNames()
    if ($null -eq $names) { throw 'буфер обміну зайнятий іншою програмою' }
    $text = [array]::IndexOf($names, '#13')  # CF_UNICODETEXT
    $present = @($SecretMarks | Where-Object { $names -contains $_ })
    $late = @($present | Where-Object { [array]::IndexOf($names, $_) -gt $text })
    return [pscustomobject]@{ Present = $present; BeforeText = ($text -ge 0 -and $late.Count -eq 0) }
}

# The formats in the clipboard as one line, in the order they were written (see
# ClipboardFormatNames); '' for an empty clipboard. Only reads the clipboard.
function Get-ClipFormats {
    $names = [QsSmokeNative]::ClipboardFormatNames()
    if ($null -eq $names) { throw 'буфер обміну зайнятий іншою програмою' }
    return ($names -join ', ')
}

# For auto-type by pasting (TASK-59): a format of the test's own, a few bytes and no text, so that
# clipboard history keeps nothing of it. A paste must give it back byte for byte.
$ProbeFormat = 'QuickSnippets smoke probe'
$ProbeBytes = [Text.Encoding]::ASCII.GetBytes('quick-snippets smoke: probe 0123')

function Set-ClipProbe {
    if (-not [QsSmokeNative]::CopyOwnFormat($ProbeFormat, $ProbeBytes)) { throw 'не вдалося записати в буфер обміну тестовий формат' }
}

# What the clipboard holds after a paste over Set-ClipProbe: the four marks (paste.rs writes them
# on the content it gives back), then the test's format, byte for byte.
function Test-ClipProbeBack {
    if ((Get-ClipFormats) -ne (($SecretMarks + $ProbeFormat) -join ', ')) { return $false }
    $bytes = [QsSmokeNative]::ReadOwnFormat($ProbeFormat)
    return ($null -ne $bytes) -and ([Convert]::ToBase64String($bytes) -eq [Convert]::ToBase64String($ProbeBytes))
}

# After Set-ClipProbe and Shift+Enter: the snippet went through the clipboard (its number is no
# longer $Before) and the clipboard got back what it held.
function Assert-ClipProbeBack([uint32]$Before) {
    $back = $false
    try { $back = [bool](Wait-Until 'буфер обміну отримав назад свій вміст' { Test-ClipProbeBack } 3) } catch { }
    if ($back) { return }
    if ([QsSmokeNative]::GetClipboardSequenceNumber() -eq $Before) { throw 'сніпет надруковано, а не вставлено: буфер обміну не змінювався' }
    throw "буфер обміну не отримав назад свій вміст; у ньому: $(Get-ClipFormats)"
}

# Paste instead of typing: simulated typing loses characters while NVDA's keyboard hook is active.
function Send-Text([string]$Text) {
    Set-ClipText $Text
    Start-Sleep -Milliseconds 100
    Send-Keys 'Ctrl+V'
}

# ── UI Automation ────────────────────────────────────────────────────────────
function New-Condition($Property, $Value) {
    return [System.Windows.Automation.PropertyCondition]::new($Property, $Value)
}

function Get-TopWindow([int]$ProcId, [string]$Name) {
    $c = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.Condition[]]@(
            (New-Condition $AE::ProcessIdProperty $ProcId),
            (New-Condition $AE::NameProperty $Name)))
    return $AE::RootElement.FindFirst($Scope::Children, $c)
}

function Find-Element($Root, [string]$Id, [string]$Name, $Type) {
    if ($null -eq $Root) { return $null }
    $conds = @()
    if ($Id) { $conds += New-Condition $AE::AutomationIdProperty $Id }
    if ($Name) { $conds += New-Condition $AE::NameProperty $Name }
    if ($Type) { $conds += New-Condition $AE::ControlTypeProperty $Type }
    if ($conds.Count -eq 1) { $c = $conds[0] }
    else { $c = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.Condition[]]$conds) }
    return $Root.FindFirst($Scope::Descendants, $c)
}

function Test-HasFocus($Element) {
    return ($null -ne $Element) -and $Element.Current.HasKeyboardFocus
}

function Get-AppWindow {
    if (-not $script:AppProc) { return $null }
    return Get-TopWindow $script:AppProc.Id 'QuickSnippets'
}

function Get-SearchBox {
    return Find-Element (Get-AppWindow) -Type ([System.Windows.Automation.ControlType]::ComboBox)
}

function Get-FocusedListItem {
    $w = Get-AppWindow
    if ($null -eq $w) { return $null }
    $c = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.Condition[]]@(
            (New-Condition $AE::ControlTypeProperty ([System.Windows.Automation.ControlType]::ListItem)),
            (New-Condition $AE::HasKeyboardFocusProperty $true)))
    return $w.FindFirst($Scope::Descendants, $c)
}

# The main window is in the foreground and focus is in the search box or on a snippet
# (with a non-empty list the search combo box reports the selected snippet as focused).
function Test-AppReady {
    $w = Get-AppWindow
    if ($null -eq $w) { return $false }
    if ([QsSmokeNative]::GetForegroundWindow() -ne [IntPtr]$w.Current.NativeWindowHandle) { return $false }
    return (Test-HasFocus (Get-SearchBox)) -or ($null -ne (Get-FocusedListItem))
}

# Waits, without UI Automation, until the app window is on screen and in the foreground, then
# gives NVDA time to read it. For the first show after a start, which is what these steps
# measure: the test keeps its own queries out of the web content until NVDA has read the
# window, so that they cannot change what NVDA does with it.
# Returns $false if the window did not come to the foreground.
function Wait-ShownQuietly([int]$Seconds = 20, [int]$ReadMs = 1500) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    do {
        $h = [QsSmokeNative]::FindProcessWindow([uint32]$script:AppProc.Id, 'QuickSnippets')
        if ($h -ne [IntPtr]::Zero -and [QsSmokeNative]::IsWindowVisible($h) -and [QsSmokeNative]::GetForegroundWindow() -eq $h) {
            $script:ShownAfterMs = [int]((Get-Date) - $script:AppProc.StartTime).TotalMilliseconds
            Start-Sleep -Milliseconds $ReadMs
            return $true
        }
        Start-Sleep -Milliseconds 20
    } while ((Get-Date) -lt $deadline)
    return $false
}

# Shows the app with the hotkey, or, once the hotkey is known to be broken, by starting
# the exe again (single instance: a second launch brings up the running window).
# -Quiet: the first show after a start (see Wait-ShownQuietly).
function Show-App([switch]$Quiet) {
    if ($script:HotkeyBroken) { Start-Process $TestExe } else { Send-Keys 'Ctrl+Alt+Space' }
    if ($Quiet) { $null = Wait-ShownQuietly 8 }
    Wait-Until 'вікно програми з фокусом' { Test-AppReady }
}

# A start in the tray. Waits until the hidden copy is ready: its window with the web content
# exists, has stayed hidden for 0.3 s and the app holds Ctrl+Alt+Space. Then leaves the copy
# alone for $TrayIdleSec, as a user does who presses the hotkey some time after login.
# The window must not be on screen at any moment of the start. Up to 0.3.3 it was created
# shown and hidden a quarter of a second later: it took the keyboard from the active program
# and NVDA announced it. So the window is watched from the start, and the step fails (without
# stopping the run) if it was seen on screen.
function Wait-HiddenStart {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $wasVisible = $false
    $wasForeground = $false
    $hiddenAt = $null
    $ready = $false
    while ($clock.Elapsed.TotalSeconds -lt 20) {
        if ($script:AppProc.HasExited) { throw "програма завершилась, код $($script:AppProc.ExitCode)" }
        $h = [QsSmokeNative]::FindProcessWindow([uint32]$script:AppProc.Id, 'QuickSnippets')
        if ($h -ne [IntPtr]::Zero) {
            if ([QsSmokeNative]::IsWindowVisible($h)) {
                $wasVisible = $true
                $hiddenAt = $null
                if ([QsSmokeNative]::GetForegroundWindow() -eq $h) { $wasForeground = $true }
            } elseif ($null -eq $hiddenAt) {
                $hiddenAt = $clock.ElapsedMilliseconds
            } elseif (($clock.ElapsedMilliseconds - $hiddenAt) -ge 300) {
                if (-not [QsSmokeNative]::HotkeyFree()) { $ready = $true; break }
                Start-Sleep -Milliseconds 300
            }
        }
        Start-Sleep -Milliseconds 10
    }
    if (-not $ready) {
        if ($wasVisible -and $null -eq $hiddenAt) { throw 'вікно програми лишилося на екрані, хоча увімкнено запуск у треї' }
        throw 'не дочекався, доки схована програма зареєструє Ctrl+Alt+Space'
    }
    $screen = if ($wasForeground) { 'вікно на мить показалося на екрані й забрало клавіатуру' }
              elseif ($wasVisible) { 'вікно на мить показалося на екрані, клавіатури не забирало' }
              else { 'вікно на екрані не показувалося' }
    $script:StepInfo = "схована програма готова за $($clock.ElapsedMilliseconds) мс; $screen"
    if ($wasVisible) { $script:SoftFail = "під час запуску в треї $screen" }
    Start-Sleep -Seconds $TrayIdleSec
    if ($script:AppProc.HasExited) { throw "програма завершилась, код $($script:AppProc.ExitCode)" }
    if (Get-AppWindow) { throw 'вікно програми відкрилося само, без Ctrl+Alt+Space' }
    Enter-Target
}

function Find-TextLike([string]$Pattern) {
    $w = Get-AppWindow
    if ($null -eq $w) { return $null }
    $texts = $w.FindAll($Scope::Descendants, (New-Condition $AE::ControlTypeProperty ([System.Windows.Automation.ControlType]::Text)))
    foreach ($e in $texts) { if ($e.Current.Name -like $Pattern) { return $e } }
    return $null
}

# Process name only (never the window title): names the window that had the keyboard.
function Get-ForegroundProcessName {
    try { return (Get-Process -Id ([QsSmokeNative]::ForegroundProcessId())).ProcessName } catch { return 'невідомо' }
}

function Wait-Until([string]$What, [scriptblock]$Condition, [int]$Seconds = $TimeoutSec) {
    $deadline = (Get-Date).AddSeconds($Seconds)
    do {
        try { $r = & $Condition; if ($r) { return $r } } catch { }
        Start-Sleep -Milliseconds 100
    } while ((Get-Date) -lt $deadline)
    throw "не дочекався: $What"
}

# A toggle through UI Automation makes WebView2 move the keyboard between its internal windows.
# It is back in the content within 20 ms, or, when WebView2 leaves it on an internal window,
# 0.2 s later, when the app takes it back. Keys sent before that go nowhere, so wait for it.
function Set-Toggle($Element, [bool]$On) {
    $tp = $Element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    $want = if ($On) { 'On' } else { 'Off' }
    $keyboard = [QsSmokeNative]::KeyboardWindow()
    if ($tp.Current.ToggleState.ToString() -ne $want) { $tp.Toggle() }
    $null = Wait-Until "перемикач у стані $want" { $tp.Current.ToggleState.ToString() -eq $want } 3
    # No error here if it does not come back: the step then fails on what it checks next.
    try { $null = Wait-Until 'клавіатура знову у вмісті програми' { [QsSmokeNative]::KeyboardWindow() -eq $keyboard } 2 } catch { }
}

function Get-RunValue {
    return (Get-ItemProperty -Path $RunKey -Name 'QuickSnippets' -ErrorAction SilentlyContinue).QuickSnippets
}

# Starts the test copy with $TestRefusalVar in its environment, and only in its own: the variable
# is removed from this script's process right after the start.
function Start-RefusingCopy {
    [Environment]::SetEnvironmentVariable($TestRefusalVar, '1', 'Process')
    try { return Start-Process $TestExe -PassThru }
    finally { [Environment]::SetEnvironmentVariable($TestRefusalVar, $null, 'Process') }
}

function Get-AutostartMark {
    return (Get-ItemProperty -Path $MarkKey -Name 'QuickSnippets' -ErrorAction SilentlyContinue).QuickSnippets
}

function Format-Bytes([byte[]]$Bytes) {
    if ($null -eq $Bytes) { return '' }
    return (@($Bytes) | ForEach-Object { $_.ToString('X2') }) -join ' '
}

# Every copy of QuickSnippets writes its autostart entry and Task Manager's mark under the same
# name, QuickSnippets, so the test copy writes and removes the values of your own copy. Both are
# recorded before the run and put back exactly afterwards: the same kind and data, or no value.
function Get-AutostartValue([string]$Key) {
    $k = Get-Item -LiteralPath $Key -ErrorAction SilentlyContinue
    if ($null -eq $k -or @($k.GetValueNames()) -notcontains 'QuickSnippets') { return $null }
    $kind = $k.GetValueKind('QuickSnippets')
    $data = $k.GetValue('QuickSnippets', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $text = if ($data -is [byte[]]) { Format-Bytes $data } else { "«$data»" }
    return [pscustomobject]@{ Kind = $kind; Data = $data; Text = "$kind $text" }
}

function Get-AutostartState {
    $entry = Get-AutostartValue $RunKey
    $mark = Get-AutostartValue $MarkKey
    $entryText = if ($entry) { $entry.Text } else { 'немає' }
    $markText = if ($mark) { $mark.Text } else { 'немає' }
    return [pscustomobject]@{
        Entry = $entry
        Mark  = $mark
        Text  = "запис автозапуску: $entryText; позначка Диспетчера завдань: $markText"
    }
}

function Restore-AutostartValue([string]$Key, $Value) {
    if ($null -eq $Value) {
        Remove-ItemProperty -LiteralPath $Key -Name 'QuickSnippets' -ErrorAction SilentlyContinue
    } else {
        $null = New-ItemProperty -LiteralPath $Key -Name 'QuickSnippets' -PropertyType "$($Value.Kind)" -Value $Value.Data -Force
    }
}

function Restore-AutostartState($State) {
    Restore-AutostartValue $RunKey $State.Entry
    Restore-AutostartValue $MarkKey $State.Mark
}

# The folder where QuickSnippets 0.3.3 and older keep the data of their embedded browser,
# shared by every copy on the computer. A newer copy must neither create nor change it.
# Only whether it exists, how many files and folders it holds and when the newest of them
# changed are read: no names, no contents. Read only while no other copy of the app runs.
$OldBrowserDir = Join-Path $env:LOCALAPPDATA 'com.quicksnippets.app'
function Get-OldBrowserState {
    if (-not (Test-Path -LiteralPath $OldBrowserDir)) {
        return [pscustomobject]@{ Key = 'none'; Text = 'теки немає' }
    }
    $items = @(Get-ChildItem -LiteralPath $OldBrowserDir -Recurse -Force -ErrorAction SilentlyContinue)
    $newest = (Get-Item -LiteralPath $OldBrowserDir -Force).LastWriteTimeUtc.Ticks
    foreach ($i in $items) { if ($i.LastWriteTimeUtc.Ticks -gt $newest) { $newest = $i.LastWriteTimeUtc.Ticks } }
    $when = (New-Object DateTime $newest, ([DateTimeKind]::Utc)).ToLocalTime()
    return [pscustomobject]@{
        Key  = "$($items.Count)|$newest"
        Text = '{0} файлів і тек, остання зміна {1:dd.MM.yyyy HH:mm:ss}' -f $items.Count, $when
    }
}

# ── Home window ──────────────────────────────────────────────────────────────
# A small window with one text field, owned by this script, open for the whole run.
# It is the window the app returns focus to whenever it hides, so NVDA describes it
# instead of your own programs, and it is the target for the autotype check.
# It runs on its own STA thread in this process: no extra console window.
# Every Enter that reaches its field goes to Enters (Ctrl+Shift+Enter, TASK-62): Text, what the field
# held at that moment, and Clip, the clipboard's sequence number then. ClipNumber reads it there: a
# .NET delegate, as a script block of this thread cannot run on that one.
function Start-Target {
    $clipNumber = [Delegate]::CreateDelegate([Func[uint32]], [QsSmokeNative].GetMethod('GetClipboardSequenceNumber'))
    $script:TargetSync = [hashtable]::Synchronized(@{ Text = ''; Handle = [IntPtr]::Zero; Title = $TargetTitle; Enters = @(); ClipNumber = $clipNumber })
    $rs = [runspacefactory]::CreateRunspace()
    $rs.ApartmentState = 'STA'
    $rs.ThreadOptions = 'ReuseThread'
    $rs.Open()
    $rs.SessionStateProxy.SetVariable('sync', $script:TargetSync)
    $ps = [powershell]::Create()
    $ps.Runspace = $rs
    $null = $ps.AddScript({
            Add-Type -AssemblyName System.Windows.Forms
            $f = New-Object System.Windows.Forms.Form
            $f.Text = $sync.Title
            $f.StartPosition = 'CenterScreen'
            $f.Width = 500
            $f.Height = 120
            $t = New-Object System.Windows.Forms.TextBox
            $t.Dock = 'Top'
            $t.AccessibleName = 'Smoke target'
            $t.Add_TextChanged({ $sync.Text = $t.Text })
            # A one-line field only beeps at Enter: record it and drop its character.
            $t.Add_KeyDown({
                    param($s, $e)
                    if ($e.KeyCode -ne [System.Windows.Forms.Keys]::Enter) { return }
                    $sync.Enters = @($sync.Enters) + @([pscustomobject]@{ Text = $t.Text; Clip = $sync.ClipNumber.Invoke() })
                    $e.SuppressKeyPress = $true
                })
            $f.Controls.Add($t)
            $f.Add_Shown({ $sync.Handle = $f.Handle; $f.Activate(); $t.Focus() })
            [void]$f.ShowDialog()
            $f.Dispose()
        })
    $script:TargetPs = $ps
    $script:TargetAsync = $ps.BeginInvoke()
    $null = Wait-Until 'тестове вікно' { $script:TargetSync.Handle -ne [IntPtr]::Zero } 15
    Enter-Target
}

function Test-TargetFocused {
    return $script:TargetSync -and $script:TargetSync.Handle -ne [IntPtr]::Zero -and
        [QsSmokeNative]::GetForegroundWindow() -eq $script:TargetSync.Handle
}

# Makes sure the home window is in the foreground (Windows may refuse the first attempt).
function Enter-Target {
    try { $null = Wait-Until 'фокус у тестовому вікні' { Test-TargetFocused } 1 }
    catch {
        $null = Wait-Until 'фокус у тестовому вікні' {
            $null = [QsSmokeNative]::Activate($script:TargetSync.Handle)
            Start-Sleep -Milliseconds 150
            Test-TargetFocused
        } 5
    }
}

function Get-TargetText {
    if (-not $script:TargetSync) { return $null }
    return [string]$script:TargetSync.Text
}

# Empties the text box of the home window, which has the focus. Ctrl+A selects nothing in that
# box (seen in TASK-60: the text stayed, and Delete at its end removed nothing), so the line is
# selected from its end with Shift+Home.
function Clear-TargetText {
    Send-Keys 'End', 'Shift+Home', 'Delete'
    $null = Wait-Until 'тестове поле порожнє' { (Get-TargetText) -eq '' } 3
}

# The Enters the home window has recorded since Clear-TargetEnters (see Start-Target).
function Get-TargetEnters {
    if (-not $script:TargetSync) { return @() }
    return @($script:TargetSync.Enters)
}

function Clear-TargetEnters {
    if ($script:TargetSync) { $script:TargetSync.Enters = @() }
}

# After Ctrl+Shift+Enter (TASK-62): an Enter reached the home window with the whole snippet in its
# field, and no second one follows. Returns that Enter.
function Assert-OneEnterAfter([string]$Text) {
    try { $enter = Wait-Until 'Enter у тестовому вікні' { @(Get-TargetEnters)[0] } 5 }
    catch { throw "Enter у тестове вікно не прийшов; у тестовому полі «$(Get-TargetText)»" }
    if ($enter.Text -ne $Text) { throw "Enter прийшов, коли в тестовому полі було «$($enter.Text)»" }
    Start-Sleep -Milliseconds 500
    $count = @(Get-TargetEnters).Count
    if ($count -ne 1) { throw "у тестове вікно прийшло Enter: $count" }
    return $enter
}

function Stop-Target {
    if ($script:TargetSync -and $script:TargetSync.Handle -ne [IntPtr]::Zero) {
        $null = [QsSmokeNative]::PostMessage($script:TargetSync.Handle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)  # WM_CLOSE
    }
    if ($script:TargetPs) {
        try { $null = $script:TargetAsync.AsyncWaitHandle.WaitOne(3000) } catch { }
        try { $script:TargetPs.Runspace.Dispose(); $script:TargetPs.Dispose() } catch { }
    }
    $script:TargetPs = $null
    $script:TargetSync = $null
}

# ── NVDA log ─────────────────────────────────────────────────────────────────
# Positions are byte offsets in nvda.log: each step reads only what NVDA wrote during it.
# ── Test copy's database ─────────────────────────────────────────────────────
# SQLite on Windows locks byte ranges of the database file far beyond its end (os_win.c):
# a writer needs the RESERVED byte, a reader a shared lock on the SHARED range. Holding them
# from here makes every write (Kind 'write') or every access (Kind 'read') of the test copy
# wait its busy timeout (5 s) and then fail with "database is locked". Nothing is written.
$Locked = 'database is locked'
$script:DbLock = $null
$script:DbLockRange = $null

function Lock-TestDatabase([string]$Kind) {
    if ($script:DbLock) { throw 'база тестової копії вже заблокована' }
    $fs = [IO.File]::Open($script:DbFile, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]'ReadWrite, Delete')
    $range = if ($Kind -eq 'write') { @(0x40000001, 1) } else { @(0x40000002, 510) }
    try { $fs.Lock($range[0], $range[1]) } catch { $fs.Dispose(); throw }
    $script:DbLock = $fs
    $script:DbLockRange = $range
}

function Unlock-TestDatabase {
    if (-not $script:DbLock) { return }
    try { $script:DbLock.Unlock($script:DbLockRange[0], $script:DbLockRange[1]) } catch { }
    $script:DbLock.Dispose()
    $script:DbLock = $null
}

function Get-LogLength {
    if (-not $script:LogPath) { return 0 }
    $fs = [IO.File]::Open($script:LogPath, 'Open', 'Read', 'ReadWrite')
    try { return $fs.Length } finally { $fs.Dispose() }
}

function Read-LogRange([long]$From, [long]$To) {
    if (-not $script:LogPath) { return '' }
    $fs = [IO.File]::Open($script:LogPath, 'Open', 'Read', 'ReadWrite')
    try {
        if ($From -gt $fs.Length) { $From = 0 }  # NVDA restarted and began a new log
        if ($To -gt $fs.Length -or $To -lt $From) { $To = $fs.Length }
        $count = [int]($To - $From)
        $buf = New-Object byte[] $count
        $null = $fs.Seek($From, 'Begin')
        $read = 0
        while ($read -lt $count) {
            $n = $fs.Read($buf, $read, $count - $read)
            if ($n -le 0) { break }
            $read += $n
        }
        return [Text.Encoding]::UTF8.GetString($buf, 0, $read)
    } finally { $fs.Dispose() }
}

$HeaderRx = [regex]'^(?<lvl>[A-Z]+) - (?<src>\S+) \((?<t>\d\d:\d\d:\d\d\.\d{3})\) - .*:\s*$'
# Speech commands such as LangChangeCommand ('uk_UA') carry quoted arguments that are not speech.
$CommandRx = [regex]"\b\w+Command\s*\((?:[^()'""]|'(?:[^'\\]|\\.)*'|""(?:[^""\\]|\\.)*"")*\)"
$StringRx = [regex]"'((?:[^'\\]|\\.)*)'|""((?:[^""\\]|\\.)*)"""

function ConvertFrom-PyLiteral([string]$Text) {
    return [regex]::Replace($Text, '\\(x[0-9a-fA-F]{2}|u[0-9a-fA-F]{4}|.)', {
            param($m)
            $e = $m.Groups[1].Value
            if ($e.Length -gt 1) { return [string][char][Convert]::ToInt32($e.Substring(1), 16) }
            if ($e -ceq 'n' -or $e -ceq 't' -or $e -ceq 'r') { return ' ' }
            return $e
        })
}

function Get-SpeechText([string]$Line) {
    $body = $CommandRx.Replace($Line.Substring('Speaking'.Length), '')
    $parts = foreach ($m in $StringRx.Matches($body)) {
        $raw = if ($m.Groups[1].Success) { $m.Groups[1].Value } else { $m.Groups[2].Value }
        $t = ((ConvertFrom-PyLiteral $raw) -replace '\s+', ' ').Trim()
        if ($t) { $t }
    }
    return ($parts -join ', ')
}

function Get-NvdaEvents([string]$Text) {
    $cur = $null
    foreach ($line in ($Text -split '\r?\n')) {
        $h = $HeaderRx.Match($line)
        if ($h.Success) { $cur = $h; continue }
        if ($null -eq $cur) { continue }
        $src = $cur.Groups['src'].Value
        $lvl = $cur.Groups['lvl'].Value
        if ($src -eq 'speech.speech.speak' -and $line.StartsWith('Speaking')) {
            $s = Get-SpeechText $line
            if ($s) { [pscustomobject]@{ Kind = 'say'; Text = $s } }
        } elseif ($lvl -eq 'ERROR' -or $lvl -eq 'CRITICAL') {
            [pscustomobject]@{ Kind = 'error'; Text = ('{0}: {1}' -f $src, $line.Trim()) }
        }
        $cur = $null
    }
}

function Get-Count([string]$Haystack, [string]$Needle) {
    if (-not $Needle -or -not $Haystack) { return 0 }
    $i = 0; $n = 0
    while (($i = $Haystack.IndexOf($Needle, $i, [StringComparison]::OrdinalIgnoreCase)) -ge 0) {
        $n++
        $i += $Needle.Length
    }
    return $n
}

# True when any of the '|'-separated variants was said.
function Test-SaidAny([string]$Haystack, [string]$Variants) {
    foreach ($v in $Variants.Split('|')) { if ((Get-Count $Haystack $v) -ge 1) { return $true } }
    return $false
}

# True when any of the '|'-separated variants was said on its own, as a whole utterance
# (a character or word read at the caret), ignoring case.
function Test-SaidWhole([string[]]$Utterances, [string]$Variants) {
    foreach ($v in $Variants.Split('|')) {
        foreach ($u in $Utterances) { if ([string]::Equals($u, $v, [StringComparison]::OrdinalIgnoreCase)) { return $true } }
    }
    return $false
}

# ── Steps ────────────────────────────────────────────────────────────────────
$Results = New-Object System.Collections.Generic.List[object]
$Notes = New-Object System.Collections.Generic.List[string]
$script:Aborted = $false
$script:HotkeyBroken = $false
$script:SoftFail = $null
$script:SetupError = ''
$script:NvdaErrors = @()

# Up to the end of the log, or up to where the step set $script:SpeechUntil.
function Get-StepSpeech([long]$From) {
    $to = if ($script:SpeechUntil) { $script:SpeechUntil } else { Get-LogLength }
    return @(Get-NvdaEvents (Read-LogRange $From $to))
}

function Get-SaidText($Events) {
    return (@($Events | Where-Object { $_.Kind -eq 'say' } | ForEach-Object { $_.Text }) -join ' | ')
}

# Expect      - must be said at least once
# ExpectAny   - for each entry, one of its '|'-separated variants must be said
#               (role and state words, which depend on NVDA's language)
# ExpectCount - must be said exactly N times, e.g. @{ 'Збережено' = 2 }
# ExpectSaid  - for each entry, one of its '|'-separated variants must be said on its own, as a
#               whole utterance: a character or word NVDA reads at the caret, e.g. 'з'
# Forbid      - must not be said (none of its '|'-separated variants)
# ForbidSaid  - must not be said on its own, as a whole utterance (none of its '|'-separated
#               variants), e.g. the bare title of the app window
# Hope       - nice to hear, reported but never a failure (speech that races with the window hiding)
function Invoke-Step {
    param(
        [string]$Title,
        [scriptblock]$Action,
        [string[]]$Expect = @(),
        [string[]]$ExpectAny = @(),
        [hashtable]$ExpectCount = @{},
        [string[]]$ExpectSaid = @(),
        [string[]]$Forbid = @(),
        [string[]]$ForbidSaid = @(),
        [string[]]$Hope = @(),
        [string]$SkipReason
    )
    $r = [pscustomobject]@{ N = $Results.Count + 1; Title = $Title; Status = 'OK'; Detail = ''; Info = ''; Speech = @(); Checks = @() }
    if ($SkipReason) { $r.Status = 'ПРОПУЩЕНО'; $r.Detail = $SkipReason; $Results.Add($r); return }
    if ($script:Aborted) { $r.Status = 'ПРОПУЩЕНО'; $r.Detail = 'попередній крок не вдався'; $Results.Add($r); return }

    $from = Get-LogLength
    $script:SoftFail = $null  # a step sets this to fail without stopping the remaining steps
    $script:SpeechUntil = $null  # a step sets this log offset to ignore what NVDA says after it
    $script:StepInfo = $null  # a step sets this to add a line of measurements to the report
    try { $null = & $Action }
    catch { $r.Status = 'ПОМИЛКА'; $r.Detail = $_.Exception.Message; $script:Aborted = $true }
    if ($r.Status -eq 'OK' -and $script:SoftFail) { $r.Status = 'ПОМИЛКА'; $r.Detail = $script:SoftFail }
    if ($script:StepInfo) { $r.Info = $script:StepInfo }

    if ($script:LogPath -and $r.Status -eq 'OK' -and ($Expect.Count -or $ExpectAny.Count -or $ExpectCount.Count -or $ExpectSaid.Count)) {
        # NVDA can lag behind the app: wait until it has said what we expect.
        $deadline = (Get-Date).AddSeconds($SpeechWaitSec)
        do {
            $utterances = @(Get-StepSpeech $from | Where-Object { $_.Kind -eq 'say' } | ForEach-Object { $_.Text })
            $said = $utterances -join ' | '
            $done = $true
            foreach ($p in $Expect) { if ((Get-Count $said $p) -lt 1) { $done = $false } }
            foreach ($a in $ExpectAny) { if (-not (Test-SaidAny $said $a)) { $done = $false } }
            foreach ($k in $ExpectCount.Keys) { if ((Get-Count $said $k) -lt $ExpectCount[$k]) { $done = $false } }
            foreach ($w in $ExpectSaid) { if (-not (Test-SaidWhole $utterances $w)) { $done = $false } }
            if ($done) { break }
            Start-Sleep -Milliseconds 200
        } while ((Get-Date) -lt $deadline)
    }
    Start-Sleep -Milliseconds $SettleMs  # catch trailing speech, e.g. a repeated announcement

    if ($script:LogPath) {
        $events = Get-StepSpeech $from
        $r.Speech = @($events | Where-Object { $_.Kind -eq 'say' } | ForEach-Object { $_.Text })
        $script:NvdaErrors += @($events | Where-Object { $_.Kind -eq 'error' } | ForEach-Object { $_.Text })
        $all = $r.Speech -join ' | '
        $checks = @()
        foreach ($p in $Expect) {
            $checks += [pscustomobject]@{ Text = "звучить «$p»"; Ok = (Get-Count $all $p) -ge 1; Required = $true }
        }
        foreach ($a in $ExpectAny) {
            $variants = ($a.Split('|') | ForEach-Object { "«$_»" }) -join ' або '
            $checks += [pscustomobject]@{ Text = "звучить $variants"; Ok = (Test-SaidAny $all $a); Required = $true }
        }
        foreach ($k in $ExpectCount.Keys) {
            $c = Get-Count $all $k
            $checks += [pscustomobject]@{ Text = "«$k» звучить разів: $($ExpectCount[$k]) (прозвучало: $c)"; Ok = $c -eq $ExpectCount[$k]; Required = $true }
        }
        foreach ($w in $ExpectSaid) {
            $variants = ($w.Split('|') | ForEach-Object { "«$_»" }) -join ' або '
            $checks += [pscustomobject]@{ Text = "окремо звучить $variants"; Ok = (Test-SaidWhole $r.Speech $w); Required = $true }
        }
        foreach ($p in $Forbid) {
            $variants = ($p.Split('|') | ForEach-Object { "«$_»" }) -join ' чи '
            $checks += [pscustomobject]@{ Text = "не звучить $variants"; Ok = -not (Test-SaidAny $all $p); Required = $true }
        }
        foreach ($w in $ForbidSaid) {
            $variants = ($w.Split('|') | ForEach-Object { "«$_»" }) -join ' чи '
            $checks += [pscustomobject]@{ Text = "окремо не звучить $variants"; Ok = -not (Test-SaidWhole $r.Speech $w); Required = $true }
        }
        foreach ($p in $Hope) {
            $checks += [pscustomobject]@{ Text = "бажано, щоб звучало «$p»"; Ok = (Get-Count $all $p) -ge 1; Required = $false }
        }
        $r.Checks = $checks
    }
    $Results.Add($r)
}

# ── Preparation ──────────────────────────────────────────────────────────────
if (-not (Test-Path $Exe)) {
    Write-Host "Не знайдено $Exe"
    Write-Host 'Спершу зберіть програму: npx tauri build --no-bundle'
    exit 2
}
$Exe = (Resolve-Path $Exe).Path
$exeTime = (Get-Item $Exe).LastWriteTime
$repo = Split-Path $PSScriptRoot -Parent
# Uncommitted code edits made after the build (file dates alone mislead after git checkout/rebase).
$newer = $null
try {
    foreach ($l in @(git -C $repo status --porcelain -- src src-tauri 2>$null)) {
        $f = Join-Path $repo $l.Substring(3).Trim('"')
        if ($f -notmatch '[\\/](__tests__|test)[\\/]' -and (Test-Path $f -PathType Leaf) -and (Get-Item $f).LastWriteTime -gt $exeTime) {
            $newer = Split-Path $f -Leaf
            break
        }
    }
} catch { }

$nvdaRunning = [bool](Get-Process nvda -ErrorAction SilentlyContinue)
if (-not $NvdaLog) {
    foreach ($dir in $env:TEMP, $env:TMP) {
        if ($dir -and (Test-Path (Join-Path $dir 'nvda.log'))) { $NvdaLog = Join-Path $dir 'nvda.log'; break }
    }
}
$script:LogPath = if ($nvdaRunning -and $NvdaLog -and (Test-Path $NvdaLog)) { $NvdaLog } else { $null }

Write-Host 'Перевірка QuickSnippets з NVDA.'
if ($newer) { Write-Host "Увага: exe зібрано до змін у коді ($newer). Щоб перевірити свіжі зміни, перезберіть: npx tauri build --no-bundle" }
if (-not $script:LogPath) { Write-Host 'NVDA не запущено або лог не знайдено: перевіряю лише програму.' }
if (Get-Process quick-snippets -ErrorAction SilentlyContinue) {
    Write-Host 'Вашу копію QuickSnippets буде закрито: тест запускає лише свою копію.'
}
Write-Host 'Тест триває близько чотирьох хвилин. Не торкайтеся клавіатури й миші, доки не прозвучить «Готово».'
Start-Sleep -Seconds 4

# Closed before the test and not started again: the test runs only its own copy.
$UserApps = @(Get-Process quick-snippets -ErrorAction SilentlyContinue)
$UserRunValue = Get-RunValue
$AutostartBefore = Get-AutostartState
$AutostartAtEnd = $null
$AutostartAfter = $null
$ClipBackup = $null
$ClipHadText = $true
if ($IsSta) { $ClipHadText = [System.Windows.Forms.Clipboard]::ContainsText() }
if ($ClipHadText) { $ClipBackup = Get-ClipText }

# The test copy lies in a folder whose name has a space, next to a copy of the exe named test.exe:
# for an autostart entry without quotes (...\test copy\quick-snippets.exe) Windows would first try
# ...\test and start test.exe. The autostart steps check that the entry has quotes and that
# Windows takes the test copy from it.
$Root = Join-Path $env:TEMP ('quick-snippets-smoke-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
$Work = Join-Path $Root 'test copy'
$TestExe = Join-Path $Work 'quick-snippets.exe'
$Decoy = Join-Path $Root 'test.exe'
$script:AppProc = $null
$script:TargetPs = $null
$script:TargetSync = $null

try {
    if ($UserApps.Count) {
        $UserApps | Stop-Process -Force
        $UserApps | ForEach-Object { $null = $_.WaitForExit(5000) }
    }
    # Windows frees the hotkey of a closed process a moment later. A test copy started
    # before that silently runs without Ctrl+Alt+Space.
    try { $null = Wait-Until 'Ctrl+Alt+Space вільна' { [QsSmokeNative]::HotkeyFree() } 10 }
    catch { $Notes.Add('Ctrl+Alt+Space зайнята іншою програмою ще до запуску тестової копії QuickSnippets.') }

    $dataDir = Join-Path $Work 'quick-snippets-data'
    $script:DbFile = Join-Path $dataDir 'snippets.db'
    $null = New-Item -ItemType Directory -Force -Path $dataDir
    Copy-Item $Exe $TestExe
    Copy-Item $Exe $Decoy
    if ($BrowserProfileFrom) {
        Copy-Item -LiteralPath $BrowserProfileFrom -Destination (Join-Path $Work 'quick-snippets-webview') -Recurse
        $Notes.Add("тестова копія стартує з готовим профілем браузера з $BrowserProfileFrom")
    }
    $trayAtStart = [bool]$StartInTray
    $settings = [ordered]@{
        # Like a default install: the window opens at launch (start_in_tray off).
        # With -StartInTray: hidden at launch, as after a login with autostart.
        theme = 'dark'; start_in_tray = $trayAtStart; autostart = $false; confirm_on_close = $false; language = 'uk'
        window_state = [ordered]@{ x = 100; y = 100; width = 680; height = 520 }
        # 7: a value that no label or hint of the settings dialog contains, so the
        # settings steps can check that NVDA reads the value of the delay field.
        autotype_delay_ms = 7; sort_mode = 'modified'; sort_direction = 'desc'
        # No clear_clipboard_after_secs and no allow_encrypted_copy, as in a file of 0.3.8: the
        # clearing gets its default (1 minute) and copying encrypted snippets is off.
    }
    # No BOM: serde_json rejects it.
    [IO.File]::WriteAllText((Join-Path $dataDir 'settings.json'), ($settings | ConvertTo-Json), (New-Object Text.UTF8Encoding $false))

    # The old browser folder before the test copy first starts. A copy closed just now may
    # still be writing there for a moment: wait until two reads half a second apart agree.
    $oldBrowserBefore = Get-OldBrowserState
    for ($i = 0; $i -lt 10; $i++) {
        Start-Sleep -Milliseconds 500
        $again = Get-OldBrowserState
        if ($again.Key -eq $oldBrowserBefore.Key) { break }
        $oldBrowserBefore = $again
    }

    # The home window first: the app window then opens over it, and focus returns to it
    # whenever the app hides.
    try { Start-Target }
    catch {
        $script:Aborted = $true
        $script:SetupError = "не вдалося відкрити тестове вікно: $($_.Exception.Message)"
    }
    # Until the restart the test copy changes the real autostart values, as a user's copy does.
    [Environment]::SetEnvironmentVariable($TestRefusalVar, $null, 'Process')
    $script:AppProc = Start-Process $TestExe -PassThru

    $hotkeyShowsWindow = {
        # -Quiet: the first show after a start (see Wait-ShownQuietly).
        param([switch]$Quiet)
        Send-Keys 'Ctrl+Alt+Space'
        if ($Quiet) { $null = Wait-ShownQuietly 6 }
        $shown = $true
        try { $null = Wait-Until 'вікно програми' { Get-AppWindow } 6 }
        catch {
            Send-Keys 'Ctrl+Alt+Space'  # the app may still have been starting
            try { $null = Wait-Until 'вікно програми' { Get-AppWindow } 4 } catch { $shown = $false }
        }
        if (-not $shown) {
            if ($script:AppProc.HasExited) { throw "програма завершилась, код $($script:AppProc.ExitCode)" }
            $fg = Get-ForegroundProcessName
            # Open the window another way, so the remaining steps can still run.
            $script:HotkeyBroken = $true
            Start-Process $TestExe
            $null = Wait-Until 'вікно після повторного запуску exe' { Get-AppWindow } 8
            $warned = $false
            try { $warned = [bool](Wait-Until 'попередження про гарячу клавішу' { (Find-TextLike '*hotkey*') -or (Find-TextLike '*гаряч*') } 3) } catch { }
            if ($warned) { $script:SoftFail = 'Ctrl+Alt+Space не відкрила вікно: програма повідомила, що не змогла зареєструвати гарячу клавішу' }
            else { $script:SoftFail = "Ctrl+Alt+Space не відкрила вікно (клавіатура була в процесі $fg)" }
            $script:SoftFail += '; далі вікно відкривається повторним запуском exe'
        }
        Wait-Until 'фокус у полі пошуку' { Test-HasFocus (Get-SearchBox) }
    }
    # The first show after a start is read as any later show: the window and its document once,
    # then the search box once, with its states. When the web content gets the keyboard while
    # the embedded browser is still starting up, NVDA reads the window through UI Automation
    # instead (see DEVELOPMENT.md): it then names the browser pane («веб-вміст») or the document
    # address, says the search box twice or without its states, and keeps Escape for itself.
    $firstShowNoise = $SearchBoxNoise + 'tauri.localhost' + 'веб-вміст|web content|Webinhalt'
    $firstShowOnce = @{ ($UI.SearchPlaceholder) = 1; 'Snippet Manager' = 1 }
    $editable = 'можливо редагувати|editable|bearbeitbar'

    if ($StartInTray) {
        # NVDA says the bare window title when the app window takes the keyboard.
        Invoke-Step 'Запуск у треї: вікно не показується ні на мить, фокус лишається в тестовому вікні' {
            Wait-HiddenStart
        } -ForbidSaid 'QuickSnippets'

        # The window has never been on screen with the keyboard in it. NVDA must read the
        # search box at once, not only after the next key press.
        Invoke-Step 'Ctrl+Alt+Space вперше показує вікно: NVDA читає поле пошуку' {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            $null = & $hotkeyShowsWindow -Quiet
            $script:StepInfo = 'від Ctrl+Alt+Space до перевірки фокуса в полі пошуку {0} мс (з них 1500 мс тест чекав, доки NVDA прочитає вікно); клавіатура у вікні класу {1}' -f
                $clock.ElapsedMilliseconds, [QsSmokeNative]::ClassOf([QsSmokeNative]::KeyboardWindow())
        } -ExpectAny $Role.ComboBox, $editable -ExpectCount $firstShowOnce -Forbid $firstShowNoise
    } else {
        # The window opens by itself, once the page is ready and, with a screen reader running,
        # the embedded browser has settled (about a second and a half after the start). NVDA
        # must read it at once and the usual way, and the first Escape must hide it.
        Invoke-Step 'Запуск: вікно відкривається з фокусом у полі пошуку, NVDA читає його один раз, Escape його ховає' {
            $script:ShownAfterMs = $null
            $byItself = Wait-ShownQuietly
            $null = Wait-Until 'вікно програми після запуску' { Get-AppWindow } 20
            $script:StepInfo = if ($byItself) { "вікно з'явилося на передньому плані через $($script:ShownAfterMs) мс після запуску процесу" }
                               else { 'вікно не вийшло на передній план саме, його вивів тест' }
            if (-not (Test-AppReady)) {
                $w = Get-AppWindow
                $null = [QsSmokeNative]::Activate([IntPtr]$w.Current.NativeWindowHandle)
            }
            $null = Wait-Until 'фокус у полі пошуку' { Test-HasFocus (Get-SearchBox) }
            Send-Keys 'Esc'
            Wait-Until 'вікно сховалось' { -not (Get-AppWindow) } 3
        } -ExpectAny $Role.ComboBox, $editable -ExpectCount $firstShowOnce -Forbid $firstShowNoise

        Invoke-Step 'Ctrl+Alt+Space показує вікно, фокус у полі пошуку' $hotkeyShowsWindow -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1 } -Forbid $SearchBoxNoise
    }

    Invoke-Step 'Ctrl+N відкриває діалог створення, фокус у полі «Назва»' {
        Send-Keys 'Ctrl+N'
        Wait-Until 'фокус у полі «Назва»' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'create-title') }
    } -Expect $UI.CreateTitle, $UI.TitleLabel

    $plainItem = { Find-Element (Get-AppWindow) -Name $Data.PlainTitle -Type ([System.Windows.Automation.ControlType]::ListItem) }

    # Two saves less than a second apart, while the window stays open (a toast lives 2 s):
    # each must be announced once, so a stale toast read again shows up as a third «Збережено».
    Invoke-Step 'Ctrl+Enter зберігає новий сніпет; Ctrl+E і одразу Ctrl+Enter зберігають його ще раз' {
        Send-Text $Data.PlainTitle
        Send-Keys 'Tab'
        Send-Text $Data.PlainText
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'новий сніпет у списку з фокусом' { Test-HasFocus (& $plainItem) }
        Send-Keys 'Ctrl+E'
        Wait-Until 'фокус у полі «Назва» діалогу редагування' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'edit-title') }
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'діалог редагування закрито, фокус на сніпеті' {
            -not (Find-Element (Get-AppWindow) -Id 'edit-title') -and (Test-HasFocus (& $plainItem))
        }
    } -Expect $Data.PlainTitle, $UI.EditTitle -ExpectCount @{ ($UI.Saved) = 2 } -Forbid $FocusNoise

    Invoke-Step 'Ctrl+E змінює вміст сніпета' {
        Send-Keys 'Ctrl+E'
        Wait-Until 'фокус у полі «Назва» діалогу редагування' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'edit-title') }
        Send-Keys 'Tab', 'Ctrl+A'
        Send-Text $Data.PlainEdited
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'діалог редагування закрито, фокус на сніпеті' {
            -not (Find-Element (Get-AppWindow) -Id 'edit-title') -and (Test-HasFocus (& $plainItem))
        }
    } -Expect $UI.EditTitle -Forbid $FocusNoise

    # Validation errors: each message must be said once, with its text, and focus must
    # be on the invalid field. The dialogs are closed with Escape, so no snippet is added.
    $appWin = { Get-AppWindow }
    $hasFocus = { param($id) Test-HasFocus (Find-Element (& $appWin) -Id $id) }

    # For the steps with the settings dialog.
    $settingsFile = Join-Path $dataDir 'settings.json'
    $readSettings = { Get-Content -Raw -Encoding UTF8 $settingsFile | ConvertFrom-Json }
    $assertSaved = {
        param([string]$Theme, [string]$Language)
        $s = & $readSettings
        if ($s.theme -ne $Theme -or $s.language -ne $Language) {
            throw "у settings.json тема «$($s.theme)», мова «$($s.language)», а мали бути «$Theme» і «$Language»"
        }
    }
    $tabTo = {
        param([string]$Id, [string]$What)
        Send-Keys 'Tab'
        Wait-Until "фокус на «$What»" { & $hasFocus $Id }
    }
    $allowCopyState = {
        $box = Find-Element (& $appWin) -Id 'settings-allow-encrypted-copy'
        $box.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState.ToString()
    }

    Invoke-Step 'Створення, порожній вміст: повідомлення один раз, фокус у полі «Вміст»' {
        Send-Keys 'Ctrl+N'
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
        Send-Text $Data.PlainTitle
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.ContentEmpty }
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'create-content' }
    } -ExpectCount @{ ($UI.ContentEmpty) = 1 } -Forbid $UI.TitleInvalid

    Invoke-Step 'Створення, порожня назва: повідомлення один раз, фокус у полі «Назва»' {
        Send-Text $Data.PlainText
        Send-Keys 'Shift+Tab'
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
        Send-Keys 'Ctrl+A', 'Delete'
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.TitleEmpty }
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
    } -ExpectCount @{ ($UI.TitleEmpty) = 1 } -Forbid $UI.ContentEmpty

    # The field takes the whole pasted title; the dialog counts characters, not bytes.
    Invoke-Step 'Створення, назва з 51 літери: повідомлення з кількістю один раз, фокус у полі «Назва»' {
        Send-Text $Data.LongTitle
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.TitleTooLong }
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
    } -ExpectCount @{ ($UI.TitleTooLong) = 1 } -Forbid $UI.ContentEmpty, 'Title too long', 'CHECK constraint'

    # Focus is already in the confirmation field when the error appears.
    Invoke-Step 'Створення, паролі не збігаються: повідомлення один раз, фокус у полі підтвердження' {
        Send-Keys 'Ctrl+A'
        Send-Text $Data.SecretTitle
        Send-Keys 'Tab', 'Tab'
        Wait-Until 'фокус у полі пароля' { & $hasFocus 'create-password' }
        Send-Text $Data.Password
        Send-Keys 'Tab'
        Wait-Until 'фокус у полі підтвердження' { & $hasFocus 'create-confirm' }
        Send-Text $Data.WrongPassword
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.PasswordMismatch }
        Wait-Until 'фокус у полі підтвердження' { & $hasFocus 'create-confirm' }
    } -ExpectCount @{ ($UI.PasswordMismatch) = 1 } -Forbid $UI.TitleInvalid, $UI.ContentEmpty

    Invoke-Step 'Створення: задовгий текст у полі «Вміст», паролі однакові' {
        Send-Keys 'Ctrl+A'
        Send-Text $Data.Password
        Send-Keys 'Shift+Tab', 'Shift+Tab'
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'create-content' }
        Send-Keys 'Ctrl+A'
        Send-Text $Data.TooLongText
        Send-Keys 'Tab', 'Tab'
        Wait-Until 'фокус у полі підтвердження' { & $hasFocus 'create-confirm' }
    }

    # The backend refuses the text before anything is stored. Ctrl+Enter is pressed in the
    # confirmation field, so focus has to move to the content field with the message. NVDA
    # then reads the line at the cursor, not the whole text: twenty words in a row would not
    # fit on one line of the field.
    Invoke-Step 'Ctrl+Enter, задовгий зашифрований текст: повідомлення один раз, фокус у полі «Вміст»' {
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.SecretTooLong }
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'create-content' }
    } -ExpectCount @{ ($UI.SecretTooLong) = 1 } -Expect $UI.ContentLabel -Forbid $UI.TitleInvalid, $UI.PasswordMismatch, 'CHECK constraint', 'Content too long', ('секрет ' * 20).Trim()

    Invoke-Step 'Escape закриває діалог створення без збереження' {
        Send-Keys 'Esc'
        Wait-Until 'діалог створення закрито, фокус на сніпеті' {
            -not (Find-Element (& $appWin) -Id 'create-title') -and (Test-HasFocus (& $plainItem))
        }
    } -Forbid (@($UI.Saved) + $FocusNoise)

    Invoke-Step 'Редагування, порожня назва: повідомлення один раз, фокус у полі «Назва»' {
        Send-Keys 'Ctrl+E'
        Wait-Until 'фокус у полі «Назва» діалогу редагування' { & $hasFocus 'edit-title' }
        Send-Keys 'Ctrl+A', 'Delete'
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.TitleEmpty }
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'edit-title' }
    } -ExpectCount @{ ($UI.TitleEmpty) = 1 }

    # Focus is already in the content field when the error appears.
    Invoke-Step 'Редагування, порожній вміст: повідомлення один раз, фокус у полі «Вміст»' {
        Send-Text $Data.PlainTitle
        Send-Keys 'Tab'
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'edit-content' }
        Send-Keys 'Ctrl+A', 'Delete'
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'текст помилки' { Find-Element (& $appWin) -Name $UI.ContentEmpty }
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'edit-content' }
    } -ExpectCount @{ ($UI.ContentEmpty) = 1 } -Forbid $UI.TitleInvalid

    Invoke-Step 'Escape закриває діалог редагування без збереження' {
        Send-Keys 'Esc'
        Wait-Until 'діалог редагування закрито, фокус на сніпеті' {
            -not (Find-Element (& $appWin) -Id 'edit-title') -and (Test-HasFocus (& $plainItem))
        }
    } -Forbid (@($UI.Saved) + $FocusNoise)

    # Up to TASK-62 Ctrl+Enter and Alt+Enter copied the selected snippet, as Enter does. Now they do
    # nothing, so that a slip next to Ctrl+Shift+Enter, which types and presses Enter, does no harm.
    Invoke-Step 'Ctrl+Enter і Alt+Enter у головному вікні нічого не роблять: буфер обміну без змін, вікно лишається' {
        Set-ClipText $Data.Sentinel
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        foreach ($keys in 'Ctrl+Enter', 'Alt+Enter') {
            Send-Keys $keys
            # Time enough for a copy and the hide after it, if the keys still copied.
            Start-Sleep -Milliseconds 600
            if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw "$keys змінила буфер обміну" }
            if (-not (Test-AppReady)) { throw "після $keys вікно сховалося або фокус пішов з нього" }
            if (-not (Test-HasFocus (& $plainItem))) { throw "після $keys фокус пішов зі сніпета" }
        }
    } -Forbid (@($UI.Copied, $UI.EnterPassword) + $FocusNoise)

    # A plain snippet is copied as before TASK-58: without the marks of an encrypted one, so it
    # goes to clipboard history like any copy.
    Invoke-Step 'Enter копіює сніпет і ховає вікно; звичайний сніпет без позначок приватності' {
        Set-ClipText $Data.Sentinel
        Send-Keys 'Enter'
        Wait-Until 'текст сніпета в буфері обміну' { (Get-ClipText) -eq $Data.PlainEdited }
        Wait-Until 'вікно сховалось' { -not (Get-AppWindow) }
        $marks = (Get-ClipMarks).Present
        if ($marks.Count) { throw "звичайний сніпет скопійовано з позначками: $($marks -join ', ')" }
    } -Forbid $UI.Saved -Hope $UI.Copied

    # The settings of the test copy have no «Спосіб автодруку», as those of 0.3.8 and older: the
    # snippet is typed, and the clipboard, which holds the copy of the step before, stays as it is.
    Invoke-Step 'Shift+Enter друкує сніпет в інше вікно, буфер обміну не змінено' {
        Enter-Target
        Clear-TargetText
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Shift+Enter'
        Wait-Until 'текст надруковано в тестовому вікні' { (Get-TargetText) -eq $Data.PlainEdited }
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw 'буфер обміну змінився: сніпет вставлено, а не надруковано' }
    }

    # Ctrl+Shift+Enter (TASK-62) types the same way, then presses Enter in the window that took the
    # text, once the text is in. The home window records each Enter and what its field held then.
    Invoke-Step 'Ctrl+Shift+Enter друкує сніпет у тестове вікно й потім натискає там Enter, один раз; буфер обміну не змінено' {
        Enter-Target
        Clear-TargetText
        Clear-TargetEnters
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Ctrl+Shift+Enter'
        $null = Assert-OneEnterAfter $Data.PlainEdited
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw 'буфер обміну змінився: сніпет вставлено, а не надруковано' }
    } -Forbid $UI.Copied

    # «Спосіб автодруку» (TASK-59), from the keyboard: the seventh Tab stop from «Тема». The settings
    # of the test copy have no «Дозволити копіювати зашифровані сніпети» either, as those of 0.3.8
    # (TASK-60), so it must be off; the save in the next step writes both fields.
    Invoke-Step 'Ctrl+, і Tab до списку «Спосіб автодруку»: значення «Друкувати по символу»; копіювання зашифрованих не дозволено' {
        Show-App
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Tab', 'Tab', 'Tab', 'Tab', 'Tab', 'Tab', 'Tab'
        Wait-Until 'фокус на «Спосіб автодруку»' { & $hasFocus 'settings-autotype-method' }
        if ((& $allowCopyState) -ne 'Off') { throw 'прапорець «Дозволити копіювати зашифровані сніпети» позначено, хоча в settings.json такого налаштування немає' }
    } -Expect $UI.Settings, $UI.AutotypeMethod, $UI.AutotypeMethodType -ExpectAny $Role.ComboBox

    # Down in the list changes the choice at once, as in the theme list.
    Invoke-Step 'Стрілка вниз вибирає «Вставляти через буфер обміну», Ctrl+Enter зберігає: у settings.json спосіб «paste», решта як була' {
        Send-Keys 'Down'
        Start-Sleep -Milliseconds 300
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'спосіб «paste» у settings.json' { (& $readSettings).autotype_method -eq 'paste' }
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'dark' 'uk'
        $s = & $readSettings
        if ($s.autotype_delay_ms -ne 7 -or $s.allow_encrypted_copy -ne $false -or $s.clear_clipboard_after_secs -ne 60) { throw 'збереження змінило інші налаштування' }
    } -Expect $UI.AutotypeMethodPaste -Forbid $FocusNoise

    # A paste borrows the clipboard: the text goes through it, and the clipboard then gets back
    # what it held, with the four marks before it (so that clipboard history skips it too).
    Invoke-Step 'Вставка: Shift+Enter вставляє сніпет у тестове вікно, буфер обміну отримує назад свій вміст байт у байт, з чотирма позначками перед ним' {
        Enter-Target
        Clear-TargetText
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Shift+Enter'
        Wait-Until 'текст вставлено в тестовому вікні' { (Get-TargetText) -eq $Data.PlainEdited }
        Assert-ClipProbeBack $clip
    }

    # Ctrl+Shift+Enter with pasting (TASK-62): Enter once the field has taken the text, and the
    # clipboard gets back what it held, as with Shift+Enter. The app presses Enter before it puts the
    # clipboard back; the field handles that Enter a moment later, which may be after it.
    Invoke-Step 'Вставка: Ctrl+Shift+Enter вставляє сніпет у тестове вікно й потім натискає там Enter, один раз; буфер обміну отримує назад свій вміст' {
        Enter-Target
        Clear-TargetText
        Clear-TargetEnters
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Ctrl+Shift+Enter'
        $enter = Assert-OneEnterAfter $Data.PlainEdited
        Assert-ClipProbeBack $clip
        $script:StepInfo = if ($enter.Clip -eq [QsSmokeNative]::GetClipboardSequenceNumber()) { 'тестове вікно обробило Enter, коли буфер обміну вже отримав назад свій вміст' }
                           else { 'тестове вікно обробило Enter, поки сніпет ще був у буфері обміну' }
    }

    Invoke-Step 'Вставка з порожнім буфером обміну: сніпет вставлено, буфер обміну знову порожній' {
        Enter-Target
        Clear-TargetText
        if (-not [QsSmokeNative]::EmptyTheClipboard()) { throw 'не вдалося спорожнити буфер обміну' }
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Shift+Enter'
        Wait-Until 'текст вставлено в тестовому вікні' { (Get-TargetText) -eq $Data.PlainEdited }
        try { $null = Wait-Until 'буфер обміну знову порожній' { (Get-ClipFormats) -eq '' } 3 }
        catch { throw "буфер обміну не порожній: $(Get-ClipFormats)" }
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -eq $clip) { throw 'сніпет надруковано, а не вставлено: буфер обміну не змінювався' }
    }

    # A password manager marks what it copies and clears it after a while. A paste must neither
    # borrow such content nor put it back after that clearing: it types the snippet instead.
    Invoke-Step 'Вставка, у буфері обміну текст із позначками, як від менеджера паролів: сніпет надруковано, буфер обміну не змінено' {
        Enter-Target
        Clear-TargetText
        if (-not [QsSmokeNative]::CopyMarkedText($SecretMarks, $Data.Sentinel)) { throw 'не вдалося записати в буфер обміну тестовий текст' }
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Show-App
        Send-Keys 'Down', 'Shift+Enter'
        Wait-Until 'текст надруковано в тестовому вікні' { (Get-TargetText) -eq $Data.PlainEdited }
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw 'буфер обміну змінився' }
        if ((Get-ClipText) -ne $Data.Sentinel) { throw 'у буфері обміну інший текст' }
    }

    Invoke-Step 'Створення зашифрованого сніпета: діалог заповнено' {
        Show-App
        Send-Keys 'Ctrl+N'
        Wait-Until 'фокус у полі «Назва»' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'create-title') }
        Send-Text $Data.SecretTitle; Send-Keys 'Tab'
        Send-Text $Data.SecretText; Send-Keys 'Tab'
        Send-Text $Data.Password; Send-Keys 'Tab'
        Send-Text $Data.Password
        Wait-Until 'фокус у полі підтвердження' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'create-confirm') }
    } -Expect $UI.CreateTitle

    # The new snippet is the newest change, so it is first and selected. NVDA goes straight to
    # it: not through the document, and not first to the snippet selected before.
    Invoke-Step 'Ctrl+Enter зберігає зашифрований сніпет: «Збережено», потім NVDA одразу на ньому' {
        Send-Keys 'Ctrl+Enter'
        $name = '{0} ({1})' -f $Data.SecretTitle, $UI.Encrypted
        Wait-Until 'зашифрований сніпет у списку з фокусом' {
            Test-HasFocus (Find-Element (Get-AppWindow) -Name $name -Type ([System.Windows.Automation.ControlType]::ListItem))
        }
    } -ExpectCount @{ ($UI.Saved) = 1; ($Data.SecretTitle) = 1 } -Expect $UI.Encrypted -ExpectAny $Role.List -Forbid (@($Data.PlainTitle, $Role.Blank) + $FocusNoise)

    $secretItem = {
        Find-Element (& $appWin) -Name ('{0} ({1})' -f $Data.SecretTitle, $UI.Encrypted) -Type ([System.Windows.Automation.ControlType]::ListItem)
    }
    $secretSelected = {
        $item = & $secretItem
        $item -and $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
    }
    $copyOffNotice = { Find-TextLike "$($UI.EncryptedCopyOffStart)*" }

    # «Дозволити копіювати зашифровані сніпети» is off: the test copy started without such a field
    # in its settings, as those of 0.3.8 (TASK-60), and the save of the auto-type method above wrote
    # it as off. Enter asks for no password and copies nothing; a notice
    # without a button, read once, says that Shift+Enter types the snippet and where copying is
    # turned on. The window stays, with NVDA on the snippet.
    Invoke-Step 'Копіювання зашифрованих вимкнено: Enter не питає пароль, NVDA один раз читає повідомлення, буфер обміну без змін, вікно лишається' {
        Set-ClipText $Data.Sentinel
        Send-Keys 'Enter'
        Wait-Until 'повідомлення про вимкнене копіювання' { & $copyOffNotice }
        # Time enough for a password dialog to open, if Enter still asked for the password.
        Start-Sleep -Milliseconds 500
        $script:StepInfo = "повідомлення: $((& $copyOffNotice).Current.Name)"
        if (Find-Element (& $appWin) -Id 'pwd-input') { throw 'Enter відкрив діалог пароля' }
        if ((Get-ClipText) -ne $Data.Sentinel) { throw 'буфер обміну змінився' }
        if (-not (Test-AppReady)) { throw 'вікно сховалося або фокус пішов з нього' }
        if (-not (Test-HasFocus (& $secretItem))) { throw 'фокус пішов із зашифрованого сніпета' }
    } -ExpectCount @{ ($UI.EncryptedCopyOffStart) = 1 } -Expect $UI.EncryptedCopyOffTypes, $UI.EncryptedCopyOffWhere -Forbid (@($UI.EnterPassword, $UI.Copied, $UI.CopyFailedStart) + $FocusNoise)

    # What the notice offers: Shift+Enter types an encrypted snippet after its password whatever
    # the setting, without the clipboard; also with «Спосіб автодруку» on pasting since the steps
    # above, as an encrypted snippet is pasted only while copying it is allowed (TASK-59). The
    # clipboard holds the test's own format, which a paste would give back with the marks.
    Invoke-Step 'Shift+Enter друкує зашифрований сніпет в інше вікно, хоча вибрано вставку: копіювання вимкнено; буфер обміну без змін' {
        Enter-Target
        Clear-TargetText
        Show-App
        # The encrypted snippet, changed last, is the first one: selected at the show.
        Wait-Until 'вибрано зашифрований сніпет' { & $secretSelected }
        Send-Keys 'Shift+Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (& $appWin) -Id 'pwd-input') }
        Send-Text $Data.Password
        # Send-Text pastes through the clipboard: put the test's format there for the check below.
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Send-Keys 'Enter'
        Wait-Until 'текст надруковано в тестовому вікні' { (Get-TargetText) -eq $Data.SecretText }
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw "буфер обміну змінився: $(Get-ClipFormats)" }
    } -Expect $UI.EnterPassword -Forbid $UI.WrongPassword, $UI.EncryptedCopyOffStart

    # Ctrl+Shift+Enter on an encrypted snippet (TASK-62): the same password dialog, with a button of
    # its own, then typing as above and Enter.
    Invoke-Step 'Ctrl+Shift+Enter і пароль друкують зашифрований сніпет у тестове вікно й потім натискають там Enter; кнопка діалогу «Надрукувати й натиснути Enter»; буфер обміну без змін' {
        Enter-Target
        Clear-TargetText
        Clear-TargetEnters
        Show-App
        Wait-Until 'вибрано зашифрований сніпет' { & $secretSelected }
        Send-Keys 'Ctrl+Shift+Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (& $appWin) -Id 'pwd-input') }
        if (-not (Find-Element (& $appWin) -Name $UI.AutotypeEnter -Type ([System.Windows.Automation.ControlType]::Button))) {
            throw "у діалозі пароля немає кнопки «$($UI.AutotypeEnter)»"
        }
        Send-Text $Data.Password
        # Send-Text pastes through the clipboard: put the test's format there for the check below.
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Send-Keys 'Enter'
        $null = Assert-OneEnterAfter $Data.SecretText
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw "буфер обміну змінився: $(Get-ClipFormats)" }
    } -Expect $UI.EnterPassword -Forbid $UI.WrongPassword, $UI.EncryptedCopyOffStart

    # Copying is turned on from the keyboard, as a user does: a toggle through UI Automation may
    # move the keyboard inside WebView2 for a moment, and NVDA would then say "application".
    Invoke-Step 'Ctrl+, і Tab до прапорця «Питати перед закриттям програми»' {
        Show-App
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Tab', 'Tab', 'Tab', 'Tab'
        Wait-Until 'фокус на «Питати перед закриттям програми»' { & $hasFocus 'settings-confirm' }
    } -Expect $UI.Settings, $UI.ConfirmOnClose

    # The first control of the group «Буфер обміну».
    Invoke-Step 'Tab: прапорець «Дозволити копіювати зашифровані сніпети» з групою, не позначений, з підказкою' {
        & $tabTo 'settings-allow-encrypted-copy' $UI.AllowEncryptedCopy
        if ((& $allowCopyState) -ne 'Off') { throw 'прапорець позначено, хоча копіювання ще не вмикали' }
    } -Expect $UI.GroupClipboard, $UI.AllowEncryptedCopy, $UI.AllowEncryptedCopyHint -ExpectAny $Role.Grouping, $Role.CheckBox, $Role.NotChecked

    Invoke-Step 'Пробіл позначає прапорець, Ctrl+Enter зберігає: у settings.json копіювання зашифрованих дозволено, решта як була' {
        Send-Keys 'Space'
        Wait-Until 'прапорець позначено' { (& $allowCopyState) -eq 'On' }
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'копіювання зашифрованих дозволено в settings.json' { (& $readSettings).allow_encrypted_copy -eq $true }
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'dark' 'uk'
        $s = & $readSettings
        if ($s.autotype_delay_ms -ne 7 -or $s.clear_clipboard_after_secs -ne 60 -or $s.autotype_method -ne 'paste') { throw 'збереження змінило інші налаштування' }
    } -ExpectAny $Role.Checked -Forbid (@($Role.NotChecked) + $FocusNoise)

    Invoke-Step 'Копіювання дозволено: Enter на зашифрованому сніпеті питає пароль, буфер обміну без змін' {
        Wait-Until 'вибрано зашифрований сніпет' { & $secretSelected }
        Set-ClipText $Data.Sentinel
        Send-Keys 'Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (& $appWin) -Id 'pwd-input') }
        if ((Get-ClipText) -ne $Data.Sentinel) { throw 'буфер обміну змінився ще до введення пароля' }
    } -Expect $UI.EnterPassword -Forbid $UI.EncryptedCopyOffStart

    Invoke-Step 'Невірний пароль: помилка, фокус лишається в полі' {
        Send-Text $Data.WrongPassword
        Send-Keys 'Enter'
        Wait-Until 'текст помилки' { Find-Element (Get-AppWindow) -Name $UI.WrongPassword }
        Wait-Until 'фокус знову в полі пароля' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'pwd-input') }
    } -ExpectCount @{ ($UI.WrongPassword) = 1 }

    # The right password, but the database cannot be read: that is no wrong password. Up to 0.3.5
    # the dialog said «Невірний пароль» for every failure and emptied the field.
    Invoke-Step 'Правильний пароль, база тестової копії заблокована: повідомлення над кнопками один раз, не «Невірний пароль», фокус у полі, буфер обміну без змін' {
        Send-Keys 'Ctrl+A'
        Send-Text $Data.Password
        # Send-Text pastes through the clipboard: put the sentinel back for the check below.
        Set-ClipText $Data.Sentinel
        Lock-TestDatabase 'read'
        try {
            Send-Keys 'Enter'
            Wait-Until 'повідомлення над кнопками' { Find-TextLike "$($UI.CopyFailedStart)*" } 12
        } finally { Unlock-TestDatabase }
        $script:StepInfo = "повідомлення: $((Find-TextLike "$($UI.CopyFailedStart)*").Current.Name)"
        if (-not (Test-HasFocus (Find-Element (Get-AppWindow) -Id 'pwd-input'))) { throw 'фокус пішов з поля пароля' }
        if (Find-Element (Get-AppWindow) -Name $UI.WrongPassword) { throw 'діалог показує «Невірний пароль»' }
        if ((Get-ClipText) -ne $Data.Sentinel) { throw 'буфер обміну змінився' }
    } -ExpectCount @{ ($UI.CopyFailedStart) = 1; $Locked = 1 } -Forbid (@($UI.WrongPassword, $UI.Copied) + $FocusNoise)

    # The password stays in the field after such a failure: Enter alone tries again.
    # The copy of an encrypted snippet carries the four marks that keep it out of clipboard
    # history and the cloud clipboard, written before the text (TASK-58).
    Invoke-Step 'База знову вільна: Enter без повторного введення копіює розшифрований текст із чотирма позначками приватності перед текстом' {
        Send-Keys 'Enter'
        Wait-Until 'розшифрований текст у буфері обміну' { (Get-ClipText) -eq $Data.SecretText }
        Wait-Until 'вікно сховалось' { -not (Get-AppWindow) }
        $marks = Get-ClipMarks
        if ($marks.Present.Count -ne $SecretMarks.Count) { throw "позначки в буфері обміну: $($marks.Present -join ', ')" }
        if (-not $marks.BeforeText) { throw 'позначки записано не перед текстом' }
    } -Hope $UI.Copied -Forbid $UI.CopyFailedStart

    # With copying allowed, Shift+Enter pastes an encrypted snippet too (TASK-59), and the clipboard
    # gets back what it held: the decrypted text does not stay in it.
    Invoke-Step 'Копіювання дозволено: Shift+Enter і пароль вставляють зашифрований сніпет, буфер обміну отримує назад свій вміст' {
        Enter-Target
        Clear-TargetText
        Show-App
        Wait-Until 'вибрано зашифрований сніпет' { & $secretSelected }
        Send-Keys 'Shift+Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (& $appWin) -Id 'pwd-input') }
        Send-Text $Data.Password
        # Send-Text leaves its text in the clipboard, with marks, and a paste types over such
        # content: put the test's format there instead.
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Send-Keys 'Enter'
        Wait-Until 'текст вставлено в тестовому вікні' { (Get-TargetText) -eq $Data.SecretText }
        Assert-ClipProbeBack $clip
    } -Expect $UI.EnterPassword -Forbid $UI.WrongPassword, $UI.EncryptedCopyOffStart

    Invoke-Step 'Копіювання дозволено: Ctrl+Shift+Enter і пароль вставляють зашифрований сніпет і потім натискають Enter, один раз; буфер обміну отримує назад свій вміст' {
        Enter-Target
        Clear-TargetText
        Clear-TargetEnters
        Show-App
        Wait-Until 'вибрано зашифрований сніпет' { & $secretSelected }
        Send-Keys 'Ctrl+Shift+Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (& $appWin) -Id 'pwd-input') }
        Send-Text $Data.Password
        # As in the step before: the test's format instead of the text Send-Text left there.
        Set-ClipProbe
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Send-Keys 'Enter'
        $null = Assert-OneEnterAfter $Data.SecretText
        Assert-ClipProbeBack $clip
    } -Expect $UI.EnterPassword -Forbid $UI.WrongPassword, $UI.EncryptedCopyOffStart

    # The window opens with NVDA in the search box, so a query typed at once is read as in any
    # text field. NVDA then reads the first snippet once, as the newly selected option of the
    # list the search box controls (the secret one, changed last).
    Invoke-Step 'Ctrl+Alt+Space: NVDA у полі пошуку, потім один раз читає перший сніпет' {
        Show-App
        Wait-Until 'фокус у полі пошуку, сніпети в списку' {
            (Test-HasFocus (Get-SearchBox)) -and -not (Get-FocusedListItem) -and
            (Find-Element (Get-AppWindow) -Type ([System.Windows.Automation.ControlType]::ListItem))
        }
    } -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1; ($Data.SecretTitle) = 1 } -Forbid $SearchBoxNoise

    # Settings dialog: what NVDA says on opening and at every Tab stop, in the visual
    # order, and that Escape brings back the theme and language without saving.
    Invoke-Step 'Ctrl+, відкриває налаштування: назва, версія, група, список «Тема»' {
        Show-App
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
    } -Expect $UI.Settings, $UI.AppVersion, $UI.GroupAppearance, $UI.Theme, $UI.Dark -ExpectAny $Role.Dialog, $Role.Grouping, $Role.ComboBox

    Invoke-Step 'Tab: список «Мова»' {
        & $tabTo 'settings-lang' $UI.Language
    } -Expect $UI.Language, $UI.Ukrainian -ExpectAny $Role.ComboBox

    Invoke-Step 'Tab: прапорець «Запускати разом з Windows» з підказкою' {
        & $tabTo 'settings-autostart' $UI.Autostart
    } -Expect $UI.GroupStartup, $UI.Autostart, $UI.AutostartHint -ExpectAny $Role.Grouping, $Role.CheckBox, $Role.NotChecked

    $trayBoxState = if ($trayAtStart) { @{ ExpectAny = $Role.CheckBox, $Role.Checked; Forbid = $Role.NotChecked } }
                    else { @{ ExpectAny = $Role.CheckBox, $Role.NotChecked } }
    Invoke-Step 'Tab: прапорець «Запускати згорнутим у трей» з підказкою' {
        & $tabTo 'settings-tray' $UI.StartInTray
    } -Expect $UI.StartInTray, $UI.StartInTrayHint @trayBoxState

    Invoke-Step 'Tab: прапорець «Питати перед закриттям програми» з підказкою' {
        & $tabTo 'settings-confirm' $UI.ConfirmOnClose
    } -Expect $UI.ConfirmOnClose, $UI.ConfirmOnCloseHint -ExpectAny $Role.CheckBox, $Role.NotChecked

    # Turned on in the steps above. Its hint also says «позначено»: «не позначено» must not be said.
    Invoke-Step 'Tab: прапорець «Дозволити копіювати зашифровані сніпети» з групою, позначений, з підказкою' {
        & $tabTo 'settings-allow-encrypted-copy' $UI.AllowEncryptedCopy
        if ((& $allowCopyState) -ne 'On') { throw 'прапорець не позначено, хоча копіювання дозволено' }
    } -Expect $UI.GroupClipboard, $UI.AllowEncryptedCopy, $UI.AllowEncryptedCopyHint -ExpectAny $Role.Grouping, $Role.CheckBox, $Role.Checked -Forbid $Role.NotChecked

    # The same group, named at the check box above (up to TASK-60 it was named here).
    Invoke-Step 'Tab: список «Очищати буфер обміну…» зі значенням «Через 1 хвилину» і підказкою' {
        & $tabTo 'settings-clear-clipboard' $UI.ClearClipboard
    } -Expect $UI.ClearClipboard, $UI.ClearAfter1m, $UI.ClearClipboardHint -ExpectAny $Role.ComboBox

    # The first control of the group «Автодрук» (TASK-59), set to pasting in the steps above.
    Invoke-Step 'Tab: список «Спосіб автодруку» з групою, значенням «Вставляти через буфер обміну» і підказкою' {
        & $tabTo 'settings-autotype-method' $UI.AutotypeMethod
    } -Expect $UI.GroupAutotype, $UI.AutotypeMethod, $UI.AutotypeMethodPaste, $UI.AutotypeMethodHint, $UI.AutotypeMethodHintEncrypted -ExpectAny $Role.Grouping, $Role.ComboBox

    # The same group, named at the list above (up to TASK-59 it was named here).
    Invoke-Step 'Tab: поле «Затримка між символами» зі значенням і підказкою' {
        & $tabTo 'settings-autotype-delay' $UI.AutotypeDelay
    } -Expect $UI.AutotypeDelay, '7', $UI.AutotypeDelayHint -ExpectAny $Role.SpinButton

    Invoke-Step 'Tab: «Скасувати», «Зберегти», а потім знову список «Тема»' {
        & $tabTo 'settings-cancel' $UI.Cancel
        & $tabTo 'settings-save' $UI.Save
        & $tabTo 'settings-theme' $UI.Theme
    } -Expect $UI.Cancel, $UI.Save, $UI.Theme -ExpectAny $Role.Button

    Invoke-Step 'Escape скасовує: тема й мова повертаються, нічого не записано' {
        # The theme list has focus. Down shows the light theme at once.
        Send-Keys 'Down'
        # Down in the language list shows the interface in German at once.
        & $tabTo 'settings-lang' $UI.Language
        Send-Keys 'Down'
        $null = Wait-Until 'діалог німецькою' { Find-Element (Get-AppWindow) -Name $UI.SettingsGerman }
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' {
            -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady)
        }
        & $assertSaved 'dark' 'uk'
    } -Expect $UI.Light, $UI.German -Forbid (@($UI.Saved) + $FocusNoise)

    Invoke-Step 'Знову Ctrl+,: діалог українською, тема темна' {
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито' { -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'dark' 'uk'
    } -Expect $UI.Settings, $UI.Theme, $UI.Dark -Forbid (@($UI.SettingsGerman, $UI.Light) + $FocusNoise)

    # Keyboard shortcuts help: NVDA reads every row, keys and action, with the arrow keys
    # (the app root is role="application", so plain text would stay silent here).
    $helpItem = { param([int]$i) Find-Element (& $appWin) -Id "help-item-$i" }

    Invoke-Step 'F1 відкриває довідку: назва один раз, список, група, перший рядок' {
        Send-Keys 'F1'
        Wait-Until 'фокус на першому рядку довідки' { Test-HasFocus (& $helpItem 0) }
    } -Expect $UI.HelpGroupGlobal, 'Ctrl+Alt+Space', $HelpActions[0] -ExpectAny $Role.Dialog, $Role.List, $Role.Grouping -ExpectCount @{ ($UI.HelpTitle) = 1 }

    Invoke-Step 'Стрілка вниз читає кожен рядок довідки з дією і назви груп' {
        for ($i = 1; $i -lt $HelpActions.Count; $i++) {
            Send-Keys 'Down'
            Wait-Until "фокус на рядку довідки $($i + 1)" { Test-HasFocus (& $helpItem $i) }
        }
        # The last row: Down stays there.
        Send-Keys 'Down'
        if (-not (Test-HasFocus (& $helpItem ($HelpActions.Count - 1)))) { throw 'Стрілка вниз пішла далі останнього рядка' }
    } -Expect (@($UI.HelpGroupMain, $UI.HelpGroupDialogs, 'F1', 'Ctrl+кома', 'Ctrl+Enter') + $HelpActions[1..($HelpActions.Count - 1)])

    Invoke-Step 'Home повертає на перший рядок довідки' {
        Send-Keys 'Home'
        Wait-Until 'фокус на першому рядку довідки' { Test-HasFocus (& $helpItem 0) }
    } -Expect $HelpActions[0]

    Invoke-Step 'Tab: кнопка «Закрити»' {
        & $tabTo 'help-close' $UI.Close
    } -Expect $UI.Close -ExpectAny $Role.Button

    Invoke-Step 'Escape закриває довідку, фокус повертається в головне вікно' {
        Send-Keys 'Esc'
        Wait-Until 'довідку закрито, фокус у головному вікні' {
            -not (& $helpItem 0) -and (Test-AppReady)
        }
    } -Forbid (@($UI.HelpTitle) + $FocusNoise)

    Invoke-Step 'F1 у діалозі створення нічого не робить' {
        Send-Keys 'Ctrl+N'
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
        Send-Keys 'F1'
        Start-Sleep -Milliseconds 600
        if (& $helpItem 0) { throw 'F1 відкрила довідку поверх діалогу створення' }
        if (-not (& $hasFocus 'create-title')) { throw 'після F1 фокус пішов з поля «Назва»' }
        Send-Keys 'Esc'
        Wait-Until 'діалог створення закрито' { -not (Find-Element (& $appWin) -Id 'create-title') -and (Test-AppReady) }
    } -Expect $UI.CreateTitle -Forbid (@($UI.HelpTitle) + $FocusNoise)

    $autostartSkip = ''
    if ($UserRunValue) { $autostartSkip = 'у вас увімкнено автозапуск QuickSnippets, тест його не чіпає' }

    # A check box toggled through UI Automation (Set-Toggle) makes WebView2 move the keyboard
    # between its internal windows, and now and then it does not come back to the content.
    # The app must then keep its window open (it is still the active one) and take the
    # keyboard back, so that Ctrl+Enter saves. Where things were if a save did not happen:
    $whereThingsAre = {
        $w = Get-AppWindow
        $state = if ($null -eq $w) { 'вікно програми сховане' } else { 'вікно програми видно' }
        if (Find-Element $w -Id 'settings-theme') { $state += ', налаштування ще відкрито' }
        return "$state, клавіатура в процесі $(Get-ForegroundProcessName)"
    }

    Invoke-Step 'Автозапуск вмикається в налаштуваннях: запис у лапках, з нього Windows запускає тестову копію; позначка «увімкнено» для Диспетчера завдань' {
        Show-App
        Send-Keys 'Ctrl+Comma'
        $box = Wait-Until 'налаштування відкрито' { Find-Element (Get-AppWindow) -Id 'settings-autostart' }
        Set-Toggle $box $true
        Send-Keys 'Ctrl+Enter'
        try {
            $null = Wait-Until 'запис автозапуску в реєстрі' {
                $v = Get-RunValue
                $v -and $v.IndexOf($TestExe, [StringComparison]::OrdinalIgnoreCase) -ge 0
            }
        } catch {
            throw "$($_.Exception.Message) ($(& $whereThingsAre))"
        }
        # The path in quotes and nothing else, as a string value: the path of the test copy has a
        # space, and without quotes the entry would be ambiguous (up to 0.3.4: the path and a space).
        $entry = Get-AutostartValue $RunKey
        if ("$($entry.Kind)" -ne 'String' -or $entry.Data -ne ('"' + $TestExe + '"')) {
            throw "запис автозапуску не є шляхом до тестової копії в лапках: $($entry.Text)"
        }
        # What Windows starts from it: the test copy, not $Decoy one folder up.
        $started = [QsSmokeNative]::ExeOfCommandLine($entry.Data)
        if ($started -ne $TestExe) { throw "з запису автозапуску Windows запускає $started, а не тестову копію" }
        $script:StepInfo = "запис автозапуску: $($entry.Data); Windows за ним бере $started"
        # Task Manager lists the entry as enabled.
        $null = Wait-Until 'позначка «увімкнено» для Диспетчера завдань' { (Format-Bytes (Get-AutostartMark)) -eq $MarkEnabled } 3
        # What the next start reads: the new value, and the other settings unchanged.
        $null = Wait-Until 'автозапуск у settings.json' { (& $readSettings).autostart -eq $true } 3
        & $assertSaved 'dark' 'uk'
        if ((& $readSettings).autotype_delay_ms -ne 7) { throw 'збереження змінило затримку автодруку' }
    } -Expect $UI.Settings -SkipReason $autostartSkip

    # Saving another setting must leave both values alone, also a mark that Task Manager set to
    # "Disabled". Up to 0.3.3 every save turned autostart on or off again: it overwrote that mark
    # with "enabled", and a copy with autostart off removed the entry of another copy.
    Invoke-Step 'Зміна теми не чіпає автозапуск: позначка «вимкнено» з Диспетчера завдань лишається' {
        Wait-Until 'налаштування закрито, фокус у головному вікні' { -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady) }
        # What Task Manager writes for "Disabled": 03 00 00 00 and the time it was set.
        $disabled = [byte[]](@(3, 0, 0, 0) + [BitConverter]::GetBytes([DateTime]::UtcNow.ToFileTimeUtc()))
        Set-ItemProperty -LiteralPath $MarkKey -Name 'QuickSnippets' -Value $disabled -Type Binary
        $entry = Get-RunValue
        Send-Keys 'Ctrl+Shift+T'
        $null = Wait-Until 'світла тема в settings.json' { (& $readSettings).theme -eq 'light' }
        Send-Keys 'Ctrl+Shift+T'
        $null = Wait-Until 'темна тема в settings.json' { (& $readSettings).theme -eq 'dark' }
        # The app writes settings.json first and the registry after it.
        Start-Sleep -Milliseconds 500
        if ((& $readSettings).autostart -ne $true) { throw 'зміна теми вимкнула автозапуск у settings.json' }
        if ((Get-RunValue) -ne $entry) { throw 'зміна теми змінила запис автозапуску' }
        $mark = Format-Bytes (Get-AutostartMark)
        if ($mark -ne (Format-Bytes $disabled)) { throw "зміна теми переписала позначку Диспетчера завдань: $mark" }
    } -SkipReason $autostartSkip

    Invoke-Step 'Автозапуск вимикається: запис і позначка Диспетчера завдань зникають' {
        Send-Keys 'Ctrl+Alt+Space'
        $null = Wait-Until 'вікно програми' { Get-AppWindow }
        Send-Keys 'Ctrl+Comma'
        $box = Wait-Until 'налаштування відкрито' { Find-Element (Get-AppWindow) -Id 'settings-autostart' }
        Set-Toggle $box $false
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'запис автозапуску зник' { -not (Get-RunValue) }
        Wait-Until 'позначка Диспетчера завдань зникла' { -not (Get-AutostartMark) } 3
        $null = Wait-Until 'автозапуск вимкнено в settings.json' { (& $readSettings).autostart -eq $false } 3
    } -SkipReason $autostartSkip

    # The same sequence as in the autostart steps, repeated, because the keyboard stays away
    # from the content only now and then (before the fix: in 2 of 7 repeats). An even number
    # of repeats leaves «Запускати згорнутим у трей» as it was for the restart near the end.
    Invoke-Step 'Вікно відкрите, Ctrl+Alt+Space, Ctrl+кома, зміна через UI Automation, Ctrl+Enter: шість разів поспіль зміну збережено' {
        for ($i = 1; $i -le 6; $i++) {
            $want = -not [bool](& $readSettings).start_in_tray
            Show-App
            Send-Keys 'Ctrl+Comma'
            $box = Wait-Until 'налаштування відкрито' { Find-Element (Get-AppWindow) -Id 'settings-tray' }
            Set-Toggle $box $want
            Send-Keys 'Ctrl+Enter'
            try {
                $null = Wait-Until 'зміну збережено в settings.json' { ([bool](& $readSettings).start_in_tray) -eq $want } 4
            } catch {
                throw "повтор $i з 6: $($_.Exception.Message) ($(& $whereThingsAre))"
            }
            $null = Wait-Until "повтор $i з 6: діалог закрито, фокус у головному вікні" {
                -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady)
            }
        }
        & $assertSaved 'dark' 'uk'
        $s = & $readSettings
        if ($s.start_in_tray -ne $trayAtStart -or $s.autotype_delay_ms -ne 7 -or $s.autotype_method -ne 'paste') { throw 'після шести змін інші налаштування не такі, як були' }
    } -Expect $UI.Settings, $UI.StartInTray

    # The same failure, made to happen every time: the keyboard is put on the internal WebView2
    # window that holds the accessibility tree, where a UI Automation action leaves it now and
    # then. Before the fix the app hid its window 0.2 s later, every time. Twice, so that
    # «Запускати згорнутим у трей» ends up as it was again.
    Invoke-Step 'Клавіатура на внутрішньому вікні WebView2, налаштування відкриті: вікно лишається, Ctrl+Enter зберігає' {
        foreach ($want in (-not $trayAtStart), $trayAtStart) {
            Show-App
            Send-Keys 'Ctrl+Comma'
            $box = Wait-Until 'налаштування відкрито' { Find-Element (Get-AppWindow) -Id 'settings-tray' }
            Set-Toggle $box $want
            $top = [IntPtr](Get-AppWindow).Current.NativeWindowHandle
            $inner = [QsSmokeNative]::FindDescendant($top, 'Chrome_RenderWidgetHostHWND')
            if ($inner -eq [IntPtr]::Zero) { throw 'не знайдено внутрішнє вікно WebView2 (Chrome_RenderWidgetHostHWND)' }
            if (-not [QsSmokeNative]::FocusWindow($inner)) { throw 'не вдалося перевести клавіатуру на внутрішнє вікно WebView2' }
            Start-Sleep -Milliseconds 500
            if (-not [QsSmokeNative]::IsWindowVisible($top)) { throw 'вікно програми сховалося, хоча лишалося активним' }
            Send-Keys 'Ctrl+Enter'
            try {
                $null = Wait-Until 'зміну збережено в settings.json' { ([bool](& $readSettings).start_in_tray) -eq $want } 4
            } catch {
                throw "$($_.Exception.Message) ($(& $whereThingsAre))"
            }
            $null = Wait-Until 'діалог закрито, фокус у головному вікні' {
                -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady)
            }
        }
        & $assertSaved 'dark' 'uk'
    } -Expect $UI.Settings, $UI.StartInTray

    # The other half of the same rule: the window does hide once another window is the active
    # one, also with a dialog open, and the dialog is there again when the window comes back.
    $leaveApp = {
        $null = [QsSmokeNative]::Activate($script:TargetSync.Handle)
        $null = Wait-Until 'вікно програми сховалось' { -not (Get-AppWindow) }
        Enter-Target
    }

    Invoke-Step 'Інше вікно стає активним: вікно програми ховається, Ctrl+Alt+Space повертає його' {
        & $leaveApp
        Show-App
    } -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1 } -Forbid $SearchBoxNoise

    Invoke-Step 'Те саме з відкритими налаштуваннями: після повернення діалог на місці, фокус у ньому' {
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        & $leaveApp
        if ($script:HotkeyBroken) { Start-Process $TestExe } else { Send-Keys 'Ctrl+Alt+Space' }
        Wait-Until 'вікно з діалогом, фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' {
            -not (Find-Element (Get-AppWindow) -Id 'settings-theme') -and (Test-AppReady)
        }
        & $assertSaved 'dark' 'uk'
    } -Expect $UI.Settings, $UI.Theme

    # ── Search, delete, sorting, quitting, theme after a restart ────────────────
    $secretName = '{0} ({1})' -f $Data.SecretTitle, $UI.Encrypted
    $listItemType = [System.Windows.Automation.ControlType]::ListItem
    # Snippet names in list order.
    $listNames = {
        $w = & $appWin
        if ($null -eq $w) { return @() }
        return @($w.FindAll($Scope::Descendants, (New-Condition $AE::ControlTypeProperty $listItemType)) | ForEach-Object { $_.Current.Name })
    }
    $listIs = { param([string[]]$Names) ((& $listNames) -join ' | ') -eq ($Names -join ' | ') }
    $searchValue = {
        $box = Get-SearchBox
        if ($null -eq $box) { return $null }
        return $box.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
    }
    $cancelButton = { Find-Element (& $appWin) -Name $UI.Cancel -Type ([System.Windows.Automation.ControlType]::Button) }
    # Moves the selection to the snippet with this name (Home, then Down).
    $selectSnippet = {
        param([string]$Name)
        Send-Keys 'Home'
        for ($i = 0; $i -lt 3; $i++) {
            $f = Get-FocusedListItem
            if ($f -and $f.Current.Name -eq $Name) { return }
            Send-Keys 'Down'
        }
        throw "не вдалося вибрати сніпет «$Name»"
    }
    $assertSort = {
        param([string]$Mode, [string]$Direction, [string[]]$Order)
        Wait-Until "сортування $Mode $Direction у settings.json" {
            $s = & $readSettings
            $s.sort_mode -eq $Mode -and $s.sort_direction -eq $Direction
        }
        Wait-Until "порядок у списку: $($Order -join ', ')" { & $listIs $Order }
    }

    Invoke-Step 'Пошук: запит лишає в списку лише знайдений сніпет' {
        Show-App
        Send-Keys 'Ctrl+F'
        Send-Text 'звич'
        Wait-Until 'у списку лише знайдений сніпет' { & $listIs @($Data.PlainTitle) }
        Wait-Until 'запит у полі пошуку' { (& $searchValue) -eq 'звич' }
    } -ExpectCount @{ ($Data.PlainTitle) = 1 } -Forbid $UI.NoResults

    # The keyboard is put on the internal WebView2 window, as an action through UI Automation now
    # and then leaves it. The window stays the active one, so nothing is reset: before the fix
    # the query was cleared at once and the list showed every snippet again.
    $keyboardToInnerWindow = {
        $top = [IntPtr](Get-AppWindow).Current.NativeWindowHandle
        $inner = [QsSmokeNative]::FindDescendant($top, 'Chrome_RenderWidgetHostHWND')
        if ($inner -eq [IntPtr]::Zero) { throw 'не знайдено внутрішнє вікно WebView2 (Chrome_RenderWidgetHostHWND)' }
        if (-not [QsSmokeNative]::FocusWindow($inner)) { throw 'не вдалося перевести клавіатуру на внутрішнє вікно WebView2' }
        Start-Sleep -Milliseconds 500
        if (-not [QsSmokeNative]::IsWindowVisible($top)) { throw 'вікно програми сховалося, хоча лишалося активним' }
    }

    Invoke-Step 'Клавіатура на внутрішньому вікні WebView2 із запитом: запит і знайдений сніпет лишаються' {
        & $keyboardToInnerWindow
        Wait-Until 'клавіатура знову в полі пошуку' { Test-AppReady }
        if ((& $searchValue) -ne 'звич') { throw "запит у полі пошуку «$(& $searchValue)», а мав лишитися «звич»" }
        if (-not (& $listIs @($Data.PlainTitle))) { throw "у списку «$((& $listNames) -join ' | ')», а мав лишитися лише знайдений сніпет" }
    } -Forbid $UI.NoResults

    Invoke-Step 'Пошук без збігів: список порожній, «Нічого не знайдено»' {
        Send-Keys 'Ctrl+A'
        Send-Text 'щщщ'
        Wait-Until 'порожній список' { (& $searchValue) -eq 'щщщ' -and (& $listNames).Count -eq 0 }
        Wait-Until 'текст «Нічого не знайдено»' { Find-TextLike $UI.NoResults }
    } -ExpectCount @{ ($UI.NoResults) = 1 } -Forbid $Data.PlainTitle

    Invoke-Step 'Escape очищає пошук, вікно лишається відкритим' {
        Send-Keys 'Esc'
        Wait-Until 'поле пошуку порожнє, у списку обидва сніпети' {
            (& $searchValue) -eq '' -and (& $listIs @($secretName, $Data.PlainTitle))
        }
        Start-Sleep -Milliseconds 400
        if (-not (Test-AppReady)) { throw 'після Escape вікно сховалося або фокус пішов з нього' }
    } -ExpectCount @{ ($Data.SecretTitle) = 1 } -Forbid $UI.NoResults

    # The same with the password dialog open and the password typed: before the fix the dialog
    # closed at once. Enter afterwards proves the typed password is still there.
    Invoke-Step 'Клавіатура на внутрішньому вікні WebView2 з діалогом пароля: діалог і пароль лишаються, Enter копіює' {
        Wait-Until 'вибрано зашифрований сніпет' {
            $item = Find-Element (& $appWin) -Name $secretName -Type $listItemType
            $item -and $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
        }
        Set-ClipText $Data.Sentinel
        Send-Keys 'Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'pwd-input') }
        Send-Text $Data.Password
        & $keyboardToInnerWindow
        Wait-Until 'діалог пароля на місці, фокус знову в полі' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'pwd-input') }
        Send-Keys 'Enter'
        Wait-Until 'розшифрований текст у буфері обміну' { (Get-ClipText) -eq $Data.SecretText }
        Wait-Until 'вікно сховалось' { -not (Get-AppWindow) }
        Show-App
    } -Expect $UI.EnterPassword -Forbid $UI.WrongPassword

    # Each press is announced once; the second press of the same shortcut reverses the order.
    # The secret snippet was created, changed and used after the plain one.
    Invoke-Step 'Ctrl+Shift+1: найновіші, ще раз — найстаріші' {
        Send-Keys 'Ctrl+Shift+1'
        & $assertSort 'created' 'desc' @($secretName, $Data.PlainTitle)
        Send-Keys 'Ctrl+Shift+1'
        & $assertSort 'created' 'asc' @($Data.PlainTitle, $secretName)
    } -ExpectCount @{ ($UI.SortPrefix + $UI.SortCreatedDesc) = 1; ($UI.SortPrefix + $UI.SortCreatedAsc) = 1 }

    Invoke-Step 'Ctrl+Shift+2: змінені спадно, ще раз — зростанням' {
        Send-Keys 'Ctrl+Shift+2'
        & $assertSort 'modified' 'desc' @($secretName, $Data.PlainTitle)
        Send-Keys 'Ctrl+Shift+2'
        & $assertSort 'modified' 'asc' @($Data.PlainTitle, $secretName)
    } -ExpectCount @{ ($UI.SortPrefix + $UI.SortModifiedDesc) = 1; ($UI.SortPrefix + $UI.SortModifiedAsc) = 1 }

    Invoke-Step 'Ctrl+Shift+3: А–Я, ще раз — Я–А' {
        Send-Keys 'Ctrl+Shift+3'
        & $assertSort 'alphabetical' 'asc' @($secretName, $Data.PlainTitle)
        Send-Keys 'Ctrl+Shift+3'
        & $assertSort 'alphabetical' 'desc' @($Data.PlainTitle, $secretName)
    } -ExpectCount @{ ($UI.SortPrefix + $UI.SortAlphaAsc) = 1; ($UI.SortPrefix + $UI.SortAlphaDesc) = 1 }

    Invoke-Step 'Ctrl+Shift+4: нещодавні, ще раз — найдавніші' {
        Send-Keys 'Ctrl+Shift+4'
        & $assertSort 'last_used' 'desc' @($secretName, $Data.PlainTitle)
        Send-Keys 'Ctrl+Shift+4'
        & $assertSort 'last_used' 'asc' @($Data.PlainTitle, $secretName)
    } -ExpectCount @{ ($UI.SortPrefix + $UI.SortLastUsedDesc) = 1; ($UI.SortPrefix + $UI.SortLastUsedAsc) = 1 }

    # NVDA is either on the selected snippet or in the search box. The arrow keys take it into
    # the list; keys that move the caret or edit the query bring it back, and the search box is
    # then read as any text field, while the snippet stays selected for Enter. The sort steps
    # above left NVDA on the first snippet. The query "smoke зв" finds both snippets.
    $inSearchBox = { (Test-HasFocus (Get-SearchBox)) -and -not (Get-FocusedListItem) }
    $focusedName = { $f = Get-FocusedListItem; if ($f) { $f.Current.Name } else { '' } }
    $isSelected = {
        param($Item)
        $Item -and $Item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
    }

    Invoke-Step 'Запит, поки NVDA на сніпеті: NVDA повертається в поле пошуку, потім читає перший знайдений сніпет' {
        Send-Text 'smoke зв'
        Wait-Until 'у списку обидва сніпети, спершу зашифрований' {
            (& $searchValue) -eq 'smoke зв' -and (& $listIs @($secretName, $Data.PlainTitle))
        }
        Wait-Until 'фокус у полі пошуку' { & $inSearchBox }
    } -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1; ($Data.SecretTitle) = 1 } -Forbid $SearchBoxNoise

    Invoke-Step 'Стрілка вниз з поля пошуку: NVDA читає вибраний сніпет' {
        Send-Keys 'Down'
        Wait-Until 'фокус на сніпеті «smoke звичайний»' { Test-HasFocus (& $plainItem) }
    } -Expect $Data.PlainTitle -ExpectAny $Role.List

    # NVDA handles this key while it is still on the snippet, so it says the search box once.
    Invoke-Step 'Стрілка вліво після стрілки вниз: NVDA у полі пошуку, сніпет лишається вибраним' {
        Send-Keys 'Left'
        Wait-Until 'фокус у полі пошуку' { & $inSearchBox }
        $selected = $false
        try { $selected = [bool](Wait-Until 'сніпет лишився вибраним' { & $isSelected (& $plainItem) } 3) } catch { }
        if (-not $selected) { $script:SoftFail = 'сніпет «smoke звичайний» більше не позначено вибраним' }
    } -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1 } -Forbid ($SearchBoxNoise + $Data.PlainTitle + $Data.SecretTitle)

    # "smoke зв" with the caret before "в": Left reads "з", Right reads "в".
    Invoke-Step 'Стрілки вліво й вправо в полі пошуку читають символ біля курсора' {
        Send-Keys 'Left', 'Right'
    } -ExpectSaid 'з', 'в' -Forbid $UI.SearchPlaceholder, $Data.PlainTitle, $Data.SecretTitle

    Invoke-Step 'Ctrl+стрілки в полі пошуку читають слово біля курсора' {
        Send-Keys 'Ctrl+Left', 'Ctrl+Left', 'Ctrl+Right'
    } -ExpectSaid 'зв', 'smoke' -Forbid $UI.SearchPlaceholder, $Data.PlainTitle, $Data.SecretTitle

    # The caret is before "зв": Backspace erases the space. "smokeзв" still finds both snippets.
    Invoke-Step 'Backspace читає стертий пробіл, потім перший знайдений сніпет' {
        Send-Keys 'Backspace'
        Wait-Until 'пробіл стерто, у списку обидва сніпети' { (& $searchValue) -eq 'smokeзв' -and (& $listNames).Count -eq 2 }
    } -ExpectSaid 'пробіл|space|Leerzeichen' -ExpectAny "$($Data.PlainTitle)|$($Data.SecretTitle)" -Forbid $UI.SearchPlaceholder

    Invoke-Step 'Стрілки вгору й униз з поля пошуку читають вибрані сніпети' {
        Send-Keys 'Up'
        Wait-Until 'фокус на першому сніпеті' { (& $focusedName) -eq (& $listNames)[0] }
        Send-Keys 'Down'
        Wait-Until 'фокус на другому сніпеті' { (& $focusedName) -eq (& $listNames)[1] }
    } -Expect $Data.PlainTitle, $Data.SecretTitle -ExpectAny $Role.List

    Invoke-Step 'Escape очищає запит: NVDA у полі пошуку, потім читає перший сніпет' {
        Send-Keys 'Esc'
        Wait-Until 'поле пошуку порожнє, у списку обидва сніпети' {
            (& $searchValue) -eq '' -and (& $listIs @($Data.PlainTitle, $secretName))
        }
        Wait-Until 'фокус у полі пошуку' { & $inSearchBox }
    } -ExpectAny $Role.ComboBox -ExpectCount @{ ($UI.SearchPlaceholder) = 1; ($Data.PlainTitle) = 1 } -Forbid $SearchBoxNoise

    # Delete in the search box erases text while there is text to erase; only with nothing to
    # erase does it ask to delete the selected snippet. "звч" and "зв" still find the plain snippet.
    Invoke-Step 'Запит «звич»: стрілки вліво читають символи' {
        Send-Text 'звич'
        Wait-Until 'у списку лише знайдений сніпет' { & $listIs @($Data.PlainTitle) }
        Send-Keys 'Left', 'Left'
    } -ExpectSaid 'ч', 'и'

    # NVDA reads the character that is now after the caret.
    Invoke-Step 'Delete посеред запиту стирає символ і читає наступний, підтвердження немає' {
        Send-Keys 'Delete'
        Wait-Until 'символ після курсора стерто' { (& $searchValue) -eq 'звч' }
        Start-Sleep -Milliseconds 400
        if (& $cancelButton) { throw 'Delete відкрив підтвердження видалення' }
    } -ExpectSaid 'ч' -Forbid $UI.DeleteTitle

    # With NVDA a held Delete reaches the app as separate presses: after erasing, more Delete
    # presses in a row only edit text, so at the end of the query nothing happens.
    Invoke-Step 'Delete поспіль після стирання: стирає останній символ, у кінці запиту нічого не питає' {
        Send-Keys 'Delete', 'Delete'
        Wait-Until 'останній символ стерто' { (& $searchValue) -eq 'зв' }
        Start-Sleep -Milliseconds 400
        if (& $cancelButton) { throw 'Delete відкрив підтвердження видалення' }
    } -ExpectSaid 'порожньо|blank|leer' -Forbid $UI.DeleteTitle

    Invoke-Step 'Після іншої клавіші Delete у кінці запиту питає підтвердження, фокус на «Скасувати»' {
        & $selectSnippet $Data.PlainTitle
        Send-Keys 'Delete'
        Wait-Until 'фокус на «Скасувати»' { Test-HasFocus (& $cancelButton) }
        if (-not (Find-TextLike "*$($Data.PlainTitle)*")) { throw 'у діалозі немає назви сніпета' }
    } -Expect $UI.DeleteTitle, $UI.Cancel -ExpectAny $Role.Dialog, $Role.Button

    Invoke-Step 'Escape закриває підтвердження, сніпет лишається; ще один Escape очищає пошук' {
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (& $cancelButton) -and (Test-AppReady) }
        if ((& $listNames) -notcontains $Data.PlainTitle) { throw "у списку: $((& $listNames) -join ', ')" }
        Send-Keys 'Esc'
        Wait-Until 'поле пошуку порожнє, у списку обидва сніпети' {
            (& $searchValue) -eq '' -and (& $listIs @($Data.PlainTitle, $secretName))
        }
    } -Forbid (@($UI.Deleted) + $FocusNoise)

    # A third snippet, to delete with the Delete key. It has never been used, so it comes last
    # (least recently used first, unused at the end) and the first snippet stays selected.
    $tempItem = { Find-Element (& $appWin) -Name $Data.TempTitle -Type $listItemType }

    Invoke-Step 'Ctrl+N: діалог створення ще одного сніпета заповнено' {
        Send-Keys 'Ctrl+N'
        Wait-Until 'фокус у полі «Назва»' { & $hasFocus 'create-title' }
        Send-Text $Data.TempTitle
        Send-Keys 'Tab'
        Send-Text $Data.TempText
        Wait-Until 'фокус у полі «Вміст»' { & $hasFocus 'create-content' }
    } -Expect $UI.CreateTitle

    # A save that fails for another reason than a field: the message above the buttons, focus
    # stays in «Вміст». Up to 0.3.5 the raw text stood under «Назва» and focus jumped there.
    Invoke-Step 'База тестової копії заблокована: Ctrl+Enter лишає діалог і фокус у полі «Вміст», NVDA один раз читає повідомлення над кнопками, сніпет не додано' {
        Lock-TestDatabase 'write'
        try {
            Send-Keys 'Ctrl+Enter'
            Wait-Until 'повідомлення над кнопками' { Find-TextLike "$($UI.SnippetSaveFailedStart)*" } 12
        } finally { Unlock-TestDatabase }
        $script:StepInfo = "повідомлення: $((Find-TextLike "$($UI.SnippetSaveFailedStart)*").Current.Name)"
        if (-not (& $hasFocus 'create-content')) { throw 'фокус пішов з поля «Вміст»' }
        if (-not (& $listIs @($Data.PlainTitle, $secretName))) { throw 'список змінився' }
    } -Expect $UI.NothingChanged -ExpectCount @{ ($UI.SnippetSaveFailedStart) = 1; $Locked = 1 } -Forbid (@($UI.Saved, $UI.TitleLabel) + $FocusNoise)

    Invoke-Step 'Ctrl+Enter зберігає: «Збережено» один раз, потім NVDA одразу на вибраному сніпеті' {
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'новий сніпет у списку' { & $listIs @($Data.PlainTitle, $secretName, $Data.TempTitle) }
        Wait-Until 'діалог закрито, фокус на першому сніпеті' {
            -not (Find-Element (& $appWin) -Id 'create-title') -and (Test-HasFocus (& $plainItem))
        }
    } -ExpectCount @{ ($UI.Saved) = 1; ($Data.PlainTitle) = 1 } -ExpectAny $Role.List -Forbid (@($Role.Blank) + $FocusNoise)

    # Ctrl+Shift+Enter is for one line only (TASK-62): on this snippet of two lines nothing is typed
    # and no Enter pressed. A notice without a button, read once, says that Shift+Enter types it.
    # The window stays, with NVDA on the snippet.
    Invoke-Step 'Ctrl+Shift+Enter на сніпеті з двох рядків: нічого не надруковано, NVDA один раз читає повідомлення, вікно лишається' {
        & $selectSnippet $Data.TempTitle
        $text = Get-TargetText
        Clear-TargetEnters
        $clip = [QsSmokeNative]::GetClipboardSequenceNumber()
        Send-Keys 'Ctrl+Shift+Enter'
        Wait-Until 'повідомлення про кілька рядків' { Find-TextLike "$($UI.MultiLineStart)*" }
        # Time enough for the window to hide and the typing to start, if the snippet were typed.
        Start-Sleep -Milliseconds 500
        $script:StepInfo = "повідомлення: $((Find-TextLike "$($UI.MultiLineStart)*").Current.Name)"
        if (-not (Test-AppReady)) { throw 'вікно сховалося або фокус пішов з нього' }
        if (-not (Test-HasFocus (& $tempItem))) { throw 'фокус пішов зі сніпета' }
        if ((Get-TargetText) -ne $text -or @(Get-TargetEnters).Count) { throw 'у тестове вікно щось надруковано' }
        if ([QsSmokeNative]::GetClipboardSequenceNumber() -ne $clip) { throw 'буфер обміну змінився' }
    } -ExpectCount @{ ($UI.MultiLineStart) = 1 } -Expect $UI.MultiLineTypes -Forbid (@($UI.EnterPassword) + $FocusNoise)

    Invoke-Step 'Delete питає підтвердження видалення нового сніпета' {
        & $selectSnippet $Data.TempTitle
        Send-Keys 'Delete'
        Wait-Until 'фокус на «Скасувати»' { Test-HasFocus (& $cancelButton) }
        if (-not (Find-TextLike "*$($Data.TempTitle)*")) { throw 'у діалозі немає назви сніпета' }
    } -Expect $UI.DeleteTitle, $UI.Cancel

    # Up to 0.3.5 a failed delete was a toast with the raw text outside the dialog, gone in 2 s.
    Invoke-Step 'База тестової копії заблокована: Ctrl+Enter лишає діалог і фокус на «Скасувати», NVDA один раз читає повідомлення над кнопками, сніпет лишився' {
        Lock-TestDatabase 'write'
        try {
            Send-Keys 'Ctrl+Enter'
            Wait-Until 'повідомлення над кнопками' { Find-TextLike "$($UI.DeleteFailedStart)*" } 12
        } finally { Unlock-TestDatabase }
        $script:StepInfo = "повідомлення: $((Find-TextLike "$($UI.DeleteFailedStart)*").Current.Name)"
        if (-not (Test-HasFocus (& $cancelButton))) { throw 'фокус пішов з «Скасувати»' }
        if (-not (& $listIs @($Data.PlainTitle, $secretName, $Data.TempTitle))) { throw 'список змінився' }
    } -ExpectCount @{ ($UI.DeleteFailedStart) = 1; $Locked = 1 } -Forbid (@($UI.Deleted, $UI.Cancel) + $FocusNoise)

    # NVDA says the deletion once, then where focus is: the first snippet, selected now. The
    # deleted snippet is not read again, and focus does not pass through the document.
    Invoke-Step 'Ctrl+Enter видаляє сніпет після Delete: «Видалено» один раз, потім NVDA одразу на першому сніпеті' {
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'сніпет зник зі списку' { & $listIs @($Data.PlainTitle, $secretName) }
        Wait-Until 'діалог закрито, фокус на першому сніпеті' { -not (& $cancelButton) -and (Test-HasFocus (& $plainItem)) }
    } -ExpectCount @{ ($UI.Deleted) = 1; ($Data.PlainTitle) = 1 } -ExpectAny $Role.List -Forbid (@($Data.TempTitle, $Role.Blank) + $FocusNoise)

    Invoke-Step 'Ctrl+D питає підтвердження видалення' {
        & $selectSnippet $Data.PlainTitle
        Send-Keys 'Ctrl+D'
        Wait-Until 'фокус на «Скасувати»' { Test-HasFocus (& $cancelButton) }
    } -Expect $UI.DeleteTitle, $UI.Cancel

    Invoke-Step 'Ctrl+Enter видаляє сніпет після Ctrl+D: «Видалено» один раз, потім NVDA одразу на сніпеті, що лишився' {
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'сніпет зник зі списку' { & $listIs @($secretName) }
        Wait-Until 'діалог закрито, фокус на сніпеті, що лишився' {
            -not (& $cancelButton) -and (Test-HasFocus (Find-Element (& $appWin) -Name $secretName -Type $listItemType))
        }
    } -ExpectCount @{ ($UI.Deleted) = 1; ($Data.SecretTitle) = 1 } -ExpectAny $Role.List -Forbid (@($Data.PlainTitle, $Role.Blank) + $FocusNoise)

    # From the keyboard: a toggle through UI Automation may move the keyboard inside WebView2
    # for a moment (see the steps above), and NVDA would then say "application" on its own.
    Invoke-Step 'Налаштування: Tab до «Питати перед закриттям програми», пробіл його вмикає' {
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Tab', 'Tab', 'Tab', 'Tab'
        Wait-Until 'фокус на «Питати перед закриттям програми»' { & $hasFocus 'settings-confirm' }
        $toggle = (Find-Element (& $appWin) -Id 'settings-confirm').GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
        if ($toggle.Current.ToggleState.ToString() -ne 'On') { Send-Keys 'Space' }
        Wait-Until 'прапорець позначено' { $toggle.Current.ToggleState.ToString() -eq 'On' }
    } -Expect $UI.Settings, $UI.ConfirmOnClose

    Invoke-Step 'Ctrl+Enter зберігає налаштування: NVDA одразу на вибраному сніпеті' {
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'підтвердження виходу в settings.json' { (& $readSettings).confirm_on_close -eq $true }
        Wait-Until 'діалог закрито' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'dark' 'uk'
    } -Expect $Data.SecretTitle -ExpectAny $Role.List -Forbid (@($Role.Blank) + $FocusNoise)

    Invoke-Step 'Ctrl+Shift+T вмикає світлу тему й записує її' {
        Send-Keys 'Ctrl+Shift+T'
        Wait-Until 'світла тема в settings.json' { (& $readSettings).theme -eq 'light' }
        $s = & $readSettings
        if ($s.confirm_on_close -ne $true -or $s.sort_mode -ne 'last_used') { throw 'зміна теми переписала інші налаштування' }
        if (-not (Test-AppReady)) { throw 'після Ctrl+Shift+T фокус пішов з головного вікна' }
    } -Forbid $UI.Settings

    # Copied just before quitting: its clearing (after 1 minute) still waits when the app quits,
    # and the quit must do it (TASK-58). Up to the quit the steps write nothing to the clipboard.
    # Copying encrypted snippets has been allowed since it was turned on in the steps above.
    Invoke-Step 'Enter на зашифрованому сніпеті перед виходом: розшифрований текст у буфері обміну' {
        Send-Keys 'Enter'
        Wait-Until 'фокус у полі пароля' { Test-HasFocus (Find-Element (Get-AppWindow) -Id 'pwd-input') }
        Send-Text $Data.Password
        Send-Keys 'Enter'
        Wait-Until 'розшифрований текст у буфері обміну' { (Get-ClipText) -eq $Data.SecretText }
        Wait-Until 'вікно сховалось' { -not (Get-AppWindow) }
        Show-App
    } -Expect $UI.EnterPassword -Hope $UI.Copied -Forbid $UI.CopyFailedStart

    Invoke-Step 'Alt+F4 питає підтвердження виходу, фокус на «Скасувати»' {
        Send-Keys 'Alt+F4'
        Wait-Until 'фокус на «Скасувати»' { Test-HasFocus (& $cancelButton) }
        if (-not (Find-TextLike $UI.ExitTitle)) { throw 'немає заголовка діалогу виходу' }
    } -Expect $UI.ExitTitle, $UI.Cancel -ExpectAny $Role.Dialog, $Role.Button

    Invoke-Step 'Escape: програма працює далі' {
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (& $cancelButton) -and (Test-AppReady) }
        Start-Sleep -Milliseconds 500  # a blur would hide the window after 200 ms
        if ($script:AppProc.HasExited) { throw 'програма завершилась' }
        if (-not (Test-AppReady)) { throw 'вікно сховалося після скасування виходу' }
    } -Forbid (@($UI.ExitTitle) + $FocusNoise)

    Invoke-Step 'Знову Alt+F4, Ctrl+Enter: програма завершується й очищає буфер обміну від зашифрованого тексту' {
        Send-Keys 'Alt+F4'
        Wait-Until 'фокус на «Скасувати»' { Test-HasFocus (& $cancelButton) }
        # The copy from two steps before is still there: only the quit can clear it now.
        if ((Get-ClipText) -ne $Data.SecretText) { throw 'зашифрованого тексту немає в буфері обміну ще до виходу' }
        # When the app is gone, Windows may activate one of your programs before the home
        # window gets focus back. What NVDA says from here on stays out of the report.
        $script:SpeechUntil = Get-LogLength
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'процес завершився' { $script:AppProc.HasExited }
        if ($script:AppProc.ExitCode -ne 0) { throw "код завершення $($script:AppProc.ExitCode)" }
        $left = [QsSmokeNative]::ClipboardFormatNames()
        if ($null -eq $left) { throw 'буфер обміну зайнятий іншою програмою' }
        if ($left.Count) { throw "після виходу буфер обміну не порожній: $($left -join ', ')" }
        Enter-Target
        Start-Sleep -Milliseconds 1500  # let NVDA finish with the windows it passed on the way
    } -Expect $UI.ExitTitle

    # The same exe and data folder: what a user gets after quitting and starting again. From here
    # on the copy runs with $TestRefusalVar, for the steps where Windows refuses autostart.
    if ($StartInTray) {
        Invoke-Step 'Перезапуск тестової копії в треї: вікно не показується ні на мить' {
            try { $null = Wait-Until 'Ctrl+Alt+Space вільна' { [QsSmokeNative]::HotkeyFree() } 10 } catch { }
            if (-not [bool](& $readSettings).start_in_tray) { throw 'перед перезапуском «Запускати згорнутим у трей» вимкнено в settings.json' }
            $script:AppProc = Start-RefusingCopy
            Wait-HiddenStart
        } -ForbidSaid 'QuickSnippets'

        # The first show after this start: the window, the search box and, once, the only
        # snippet, exactly as on every later show.
        Invoke-Step 'Ctrl+Alt+Space вперше після перезапуску: NVDA читає поле пошуку й перший сніпет; світла тема, видалений сніпет не повернувся' {
            $clock = [Diagnostics.Stopwatch]::StartNew()
            Show-App -Quiet
            $script:StepInfo = 'від Ctrl+Alt+Space до перевірки фокуса у вікні {0} мс (з них 1500 мс тест чекав, доки NVDA прочитає вікно); клавіатура у вікні класу {1}' -f
                $clock.ElapsedMilliseconds, [QsSmokeNative]::ClassOf([QsSmokeNative]::KeyboardWindow())
            Wait-Until 'у списку лише зашифрований сніпет' { & $listIs @($secretName) }
            if ((& $readSettings).theme -ne 'light') { throw 'тема в settings.json змінилася під час перезапуску' }
        } -ExpectAny $Role.ComboBox, $editable -ExpectCount ($firstShowOnce + @{ ($Data.SecretTitle) = 1 }) -Forbid $firstShowNoise
    } else {
        # The window opens by itself again, now with a snippet in the list: NVDA reads the
        # window, the search box and that snippet, each once.
        Invoke-Step 'Перезапуск тестової копії: NVDA читає вікно, поле пошуку й перший сніпет; світла тема, видалений сніпет не повернувся' {
            try { $null = Wait-Until 'Ctrl+Alt+Space вільна' { [QsSmokeNative]::HotkeyFree() } 10 } catch { }
            $script:AppProc = Start-RefusingCopy
            $script:ShownAfterMs = $null
            $byItself = Wait-ShownQuietly
            $null = Wait-Until 'вікно програми після перезапуску' { Get-AppWindow } 20
            $script:StepInfo = if ($byItself) { "вікно з'явилося на передньому плані через $($script:ShownAfterMs) мс після запуску процесу" }
                               else { 'вікно не вийшло на передній план саме, його вивів тест' }
            if (-not (Test-AppReady)) {
                $w = Get-AppWindow
                $null = [QsSmokeNative]::Activate([IntPtr]$w.Current.NativeWindowHandle)
            }
            Wait-Until 'вікно з фокусом' { Test-AppReady }
            Wait-Until 'у списку лише зашифрований сніпет' { & $listIs @($secretName) }
            if ((& $readSettings).theme -ne 'light') { throw 'тема в settings.json змінилася під час перезапуску' }
        } -ExpectAny $Role.ComboBox, $editable -ExpectCount ($firstShowOnce + @{ ($Data.SecretTitle) = 1 }) -Forbid $firstShowNoise
    }

    Invoke-Step 'Ctrl+, після перезапуску: тема світла' {
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'light' 'uk'
    } -Expect $UI.Settings, $UI.Theme, $UI.Light -Forbid (@($UI.Dark) + $FocusNoise)

    # Windows refuses «Запускати разом з Windows»: since the restart the test copy runs with
    # $TestRefusalVar, so it fails as when a policy or security software blocks the change, and the
    # registry stays as it is (the real values are shared by every copy and never broken for a
    # test). The dialog stays open, the box goes back, gets the focus, and NVDA reads the message
    # once; the other change of the same save is kept. All from the keyboard: a toggle through UI
    # Automation may move the keyboard inside WebView2 and make NVDA say "application".
    $autostartState = {
        $box = Find-Element (& $appWin) -Id 'settings-autostart'
        $box.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState.ToString()
    }
    $refusedMessage = { Find-Element (& $appWin) -Name $UI.AutostartOnFailed }
    $assertRegistryAsBefore = {
        if ((Get-AutostartState).Text -ne $script:AutostartBeforeRefusal) { throw 'тестова копія змінила значення автозапуску в реєстрі' }
    }

    Invoke-Step 'Налаштування: темна тема, пробіл позначає «Запускати разом з Windows», Shift+Tab до «Зберегти»' {
        $script:AutostartBeforeRefusal = (Get-AutostartState).Text
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        # Up in the theme list shows the dark theme at once.
        Send-Keys 'Up'
        & $tabTo 'settings-lang' $UI.Language
        & $tabTo 'settings-autostart' $UI.Autostart
        Send-Keys 'Space'
        Wait-Until 'прапорець позначено' { (& $autostartState) -eq 'On' }
        # Back to the theme list, and from the first control round to the last button.
        Send-Keys 'Shift+Tab', 'Shift+Tab', 'Shift+Tab'
        Wait-Until 'фокус на «Зберегти»' { & $hasFocus 'settings-save' }
    } -Expect $UI.Dark, $UI.Autostart, $UI.Save -ExpectAny $Role.Button

    Invoke-Step 'Windows не дозволяє ввімкнути автозапуск: Enter на «Зберегти» лишає діалог, фокус на знятому прапорці, NVDA один раз читає повідомлення' {
        Send-Keys 'Enter'
        Wait-Until 'повідомлення під прапорцем' { & $refusedMessage }
        Wait-Until 'фокус на «Запускати разом з Windows»' { & $hasFocus 'settings-autostart' }
        if ((& $autostartState) -ne 'Off') { throw 'прапорець «Запускати разом з Windows» лишився позначеним' }
        # Saved: the dark theme, and autostart off, as Windows has it.
        $null = Wait-Until 'темна тема в settings.json' { (& $readSettings).theme -eq 'dark' } 3
        if ((& $readSettings).autostart -ne $false) { throw 'автозапуск увімкнено в settings.json' }
        & $assertRegistryAsBefore
    } -Expect $UI.Autostart, $UI.OthersSaved -ExpectAny $Role.CheckBox, $Role.NotChecked -ExpectCount @{ ($UI.AutostartOnFailedStart) = 1 } -Forbid $FocusNoise

    # The message is emptied at every save, so the same message is read again.
    Invoke-Step 'Ще раз: пробіл і Ctrl+Enter на прапорці, NVDA знову один раз читає повідомлення' {
        Send-Keys 'Space'
        Wait-Until 'прапорець позначено' { (& $autostartState) -eq 'On' }
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'прапорець знову знято' { (& $autostartState) -eq 'Off' }
        Wait-Until 'повідомлення під прапорцем' { & $refusedMessage }
        if (-not (& $hasFocus 'settings-autostart')) { throw 'фокус пішов з прапорця «Запускати разом з Windows»' }
        if ((& $readSettings).autostart -ne $false) { throw 'автозапуск увімкнено в settings.json' }
        & $assertRegistryAsBefore
    } -ExpectAny $Role.NotChecked -ExpectCount @{ ($UI.AutostartOnFailedStart) = 1 } -Forbid $FocusNoise

    Invoke-Step 'Escape закриває налаштування: темна тема лишається збереженою, автозапуск вимкнено, реєстр не змінено' {
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSaved 'dark' 'uk'
        if ((& $readSettings).autostart -ne $false) { throw 'автозапуск увімкнено в settings.json' }
        & $assertRegistryAsBefore
    } -Forbid (@($UI.AutostartOnFailedStart) + $FocusNoise)

    # The settings file cannot be written (here: read-only; also a full disk, or a file another
    # program holds). Nothing is saved; the dialog stays open with the change in it, focus stays,
    # and NVDA reads the message above the buttons once, with the reason Windows gives. Rust ends
    # that reason with "(os error N)": said once, so the error is not also read from somewhere
    # else (up to 0.3.4 it was a toast outside the dialog, with only that reason).
    $settingsBytes = { [IO.File]::ReadAllBytes($settingsFile) }
    $saveFailedMessage = { Find-TextLike "$($UI.SaveFailedStart)*" }
    $assertSettingsAsBefore = {
        $now = & $settingsBytes
        if ([Convert]::ToBase64String($now) -ne [Convert]::ToBase64String($script:SettingsBeforeFailure)) { throw 'settings.json змінився' }
        # A refused save creates no temporary file (settings.rs checks the old file first).
        if (Test-Path -LiteralPath "$settingsFile.tmp") { throw 'лишився settings.json.tmp' }
    }

    Invoke-Step 'settings.json лише для читання: Ctrl+, і стрілка вниз показують світлу тему, Ctrl+Enter лишає діалог і фокус у списку «Тема», NVDA один раз читає повідомлення, файл не змінено' {
        $script:SettingsBeforeFailure = & $settingsBytes
        Send-Keys 'Ctrl+Comma'
        Wait-Until 'фокус у списку «Тема»' { & $hasFocus 'settings-theme' }
        # Down in the theme list shows the light theme at once.
        Send-Keys 'Down'
        Set-ItemProperty -LiteralPath $settingsFile -Name IsReadOnly -Value $true
        Send-Keys 'Ctrl+Enter'
        Wait-Until 'повідомлення над кнопками' { & $saveFailedMessage }
        if (-not (& $hasFocus 'settings-theme')) { throw 'фокус пішов зі списку «Тема»' }
        $script:StepInfo = "повідомлення: $((& $saveFailedMessage).Current.Name)"
        & $assertSettingsAsBefore
    } -Expect $UI.NothingChanged -ExpectCount @{ ($UI.SaveFailedStart) = 1; 'os error' = 1 } -Forbid $FocusNoise

    Invoke-Step 'Escape закриває налаштування: тема знову темна, файл не змінено; settings.json знову записується' {
        Send-Keys 'Esc'
        Wait-Until 'діалог закрито, фокус у головному вікні' { -not (Find-Element (& $appWin) -Id 'settings-theme') -and (Test-AppReady) }
        & $assertSettingsAsBefore
        & $assertSaved 'dark' 'uk'
        Set-ItemProperty -LiteralPath $settingsFile -Name IsReadOnly -Value $false
    } -Forbid (@($UI.SaveFailedStart, 'os error') + $FocusNoise)

    # The embedded browser keeps its data next to the exe, outside the user's data folder.
    # Up to 0.3.3 every copy kept it in AppData, shared with all other copies.
    Invoke-Step 'Дані браузера лише в quick-snippets-webview поруч із тестовою копією; %LOCALAPPDATA%\com.quicksnippets.app не змінено' {
        $webviewDir = Join-Path $Work 'quick-snippets-webview'
        if (-not (Test-Path -LiteralPath (Join-Path $webviewDir 'EBWebView'))) { throw 'поруч із тестовою копією немає quick-snippets-webview\EBWebView' }
        if (Test-Path -LiteralPath (Join-Path $dataDir 'EBWebView')) { throw 'дані браузера потрапили в quick-snippets-data' }
        $files = @(Get-ChildItem -LiteralPath $webviewDir -Recurse -Force -File -ErrorAction SilentlyContinue)
        $mb = ($files | Measure-Object Length -Sum).Sum / 1MB
        $after = Get-OldBrowserState
        $script:StepInfo = 'quick-snippets-webview: {0} файлів, {1:0.0} МБ; %LOCALAPPDATA%\com.quicksnippets.app: {2}' -f $files.Count, $mb, $after.Text
        if ($after.Key -ne $oldBrowserBefore.Key) {
            throw "тестова копія змінила %LOCALAPPDATA%\com.quicksnippets.app (до запуску: $($oldBrowserBefore.Text); тепер: $($after.Text))"
        }
    }
}
finally {
    # The steps with a failing delete, save or decryption lock the test copy's database.
    Unlock-TestDatabase
    # The settings steps make the test copy's settings.json read-only for a moment.
    $testSettings = Join-Path $Work 'quick-snippets-data\settings.json'
    if (Test-Path -LiteralPath $testSettings) {
        try { Set-ItemProperty -LiteralPath $testSettings -Name IsReadOnly -Value $false } catch { }
    }
    Stop-Target
    if ($script:AppProc -and -not $script:AppProc.HasExited) {
        Stop-Process -Id $script:AppProc.Id -Force -ErrorAction SilentlyContinue
        $null = $script:AppProc.WaitForExit(5000)
    }
    # Your autostart values exactly as they were before the run (see Get-AutostartValue).
    $AutostartAtEnd = Get-AutostartState
    try { Restore-AutostartState $AutostartBefore }
    catch { $Notes.Add("не вдалося відновити значення автозапуску: $($_.Exception.Message)") }
    $AutostartAfter = Get-AutostartState
    if ($null -ne $ClipBackup) { Set-ClipText $ClipBackup }
    elseif ($IsSta) { [System.Windows.Forms.Clipboard]::Clear() }
    for ($i = 0; $i -lt 10 -and (Test-Path -LiteralPath $Root); $i++) {
        try { Remove-Item -LiteralPath $Root -Recurse -Force } catch { Start-Sleep -Milliseconds 500 }
    }
}

# ── Report ───────────────────────────────────────────────────────────────────
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add(('Звіт перевірки QuickSnippets з NVDA, {0:dd.MM.yyyy HH:mm}' -f (Get-Date)))
$lines.Add(('Exe: {0}, зібрано {1:dd.MM.yyyy HH:mm}' -f $Exe, $exeTime))
if ($StartInTray) { $lines.Add("Режим: запуск у треї, перед першим Ctrl+Alt+Space програма $TrayIdleSec с лишається схованою") }
if ($script:LogPath) { $lines.Add("Лог NVDA: $script:LogPath") } else { $lines.Add('NVDA: мовлення не перевірялось') }
if ($script:SetupError) { $lines.Add("Підготовка: ПОМИЛКА ($script:SetupError)") }
# The autostart values before the run, as the test copy left them, and after restoring them.
$autostartRestored = $AutostartAfter -and $AutostartAfter.Text -eq $AutostartBefore.Text
# With the autostart steps skipped the test copy never changed the setting, so it must not
# have touched your values at all.
$autostartUntouched = (-not $autostartSkip) -or ($AutostartAtEnd -and $AutostartAtEnd.Text -eq $AutostartBefore.Text)
$lines.Add("Автозапуск у реєстрі до тесту: $($AutostartBefore.Text)")
if ($AutostartAtEnd) { $lines.Add("Наприкінці тесту: $($AutostartAtEnd.Text)") }
if ($autostartRestored) { $lines.Add('Після тесту відновлено як до тесту.') }
else {
    $afterText = if ($AutostartAfter) { $AutostartAfter.Text } else { 'не прочитано' }
    $lines.Add("ПОМИЛКА: після тесту значення автозапуску не такі, як до тесту ($afterText).")
}
if (-not $autostartUntouched) { $lines.Add('ПОМИЛКА: тестова копія змінила ваші значення автозапуску, хоча автозапуск не вмикала й не вимикала.') }
foreach ($note in $Notes) { $lines.Add("Увага: $note") }
$lines.Add('')

$appOk = 0; $appFail = 0; $skipped = 0; $nvdaOk = 0; $nvdaAll = 0; $anySpeech = $false
foreach ($r in $Results) {
    $line = 'Крок {0}. {1}: {2}' -f $r.N, $r.Title, $r.Status
    if ($r.Detail) { $line += " ($($r.Detail))" }
    $lines.Add($line)
    if ($r.Info) { $lines.Add("  Виміри: $($r.Info)") }
    switch ($r.Status) { 'OK' { $appOk++ } 'ПОМИЛКА' { $appFail++ } default { $skipped++ } }
    if ($r.Speech.Count) {
        $anySpeech = $true
        $said = $r.Speech -join ' | '
        if ($said.Length -gt 500) { $said = $said.Substring(0, 500) + '…' }
        $lines.Add("  NVDA сказав: $said")
    } elseif ($script:LogPath -and $r.Status -ne 'ПРОПУЩЕНО') {
        $lines.Add('  NVDA нічого не сказав')
    }
    foreach ($c in $r.Checks) {
        if ($c.Required) {
            $nvdaAll++
            if ($c.Ok) { $nvdaOk++ }
            $lines.Add(('  NVDA: {0}: {1}' -f $c.Text, $(if ($c.Ok) { 'OK' } else { 'ПОМИЛКА' })))
        } else {
            $lines.Add(('  NVDA: {0}: {1}' -f $c.Text, $(if ($c.Ok) { 'так' } else { 'ні (не помилка)' })))
        }
    }
}
$lines.Add('')
$summary = 'Підсумок: кроків OK {0}, з помилкою {1}, пропущено {2}' -f $appOk, $appFail, $skipped
if ($script:LogPath) { $summary += '; перевірок NVDA OK {0} з {1}' -f $nvdaOk, $nvdaAll }
$lines.Add($summary + '.')
if ($script:LogPath -and -not $anySpeech -and ($appOk + $appFail) -gt 0) {
    $lines.Add('NVDA нічого не записав у лог. Рівень журналювання NVDA має бути «введення/виведення».')
}
if ($script:NvdaErrors.Count) {
    $lines.Add("Помилки в лозі NVDA під час тесту: $($script:NvdaErrors.Count). Перша: $($script:NvdaErrors[0])")
}
# Hints and the app version in Settings reach NVDA as object descriptions.
$descriptionTexts = @($UI.AppVersion, $UI.AutostartHint, $UI.StartInTrayHint, $UI.ConfirmOnCloseHint, $UI.AllowEncryptedCopyHint, $UI.ClearClipboardHint, $UI.AutotypeMethodHint, $UI.AutotypeMethodHintEncrypted, $UI.AutotypeDelayHint)
$missedDescription = $false
foreach ($r in $Results) {
    foreach ($c in $r.Checks) {
        if (-not $c.Required -or $c.Ok) { continue }
        foreach ($d in $descriptionTexts) { if ($c.Text.Contains($d)) { $missedDescription = $true } }
    }
}
if ($missedDescription) {
    # Double quotes: PowerShell takes the Ukrainian apostrophe (U+2019) for a single quote.
    $lines.Add("NVDA не прочитав підказки чи версію в налаштуваннях: вони є описами об’єктів. Перевірте, що в NVDA увімкнено «Читати опис об’єкта» (Параметри, Налаштування, Представлення об’єкта).")
}
if (-not $ClipHadText) { $lines.Add('У буфері обміну до тесту був не текст, його не відновлено.') }
if ($UserApps.Count) { $lines.Add('Вашу копію QuickSnippets закрито для тесту.') }

[IO.File]::WriteAllLines($ReportPath, $lines, (New-Object Text.UTF8Encoding $true))
$lines | ForEach-Object { Write-Host $_ }
Write-Host "Звіт збережено: $ReportPath"
Write-Host 'Готово.'

if ($script:SetupError -or $appFail -gt 0 -or $nvdaOk -ne $nvdaAll -or -not $autostartRestored -or -not $autostartUntouched) { exit 1 } else { exit 0 }
