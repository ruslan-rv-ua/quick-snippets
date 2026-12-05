import type { LangCode } from '../types';

/** One row of the keyboard shortcuts help (F1). */
export interface HelpShortcut {
  /** The keys as shown, e.g. "Ctrl+N or Insert". */
  keys: string;
  /**
   * The keys as screen readers should read them, when `keys` holds a sign that
   * NVDA skips at its default punctuation level (the comma, the slash).
   */
  spokenKeys?: string;
  action: string;
}

/** The rows of the help, in the groups of the README's Keyboard Shortcuts tables. */
export interface HelpShortcuts {
  global: HelpShortcut[];
  main: HelpShortcut[];
  dialogs: HelpShortcut[];
}

/** Shape of a single locale's translations. */
export interface TranslationMap {
  // ── Search ───────────────────────────────────────────────────────────────
  searchPlaceholder: string;
  noResults: string;
  nothingSelected: string;

  // ── Actions ──────────────────────────────────────────────────────────────
  copy: string;
  autotype: string;
  /** The button of the password dialog for Ctrl+Shift+Enter: auto-type, then Enter (TASK-62). */
  autotypeEnter: string;
  save: string;
  cancel: string;
  delete: string;
  quit: string;

  // ── Feedback toasts ──────────────────────────────────────────────────────
  copySuccess: string;
  autotypeSuccess: string;
  autotypeError: string;
  autotypeErrorNoEvents: string;
  saveSuccess: string;
  deleteSuccess: string;
  /**
   * A notice in the main window when Enter, or a click, on an encrypted snippet copies nothing
   * because "Allow copying encrypted snippets" is off (TASK-60): what to do instead, and where to
   * turn copying on. Ctrl+Comma in words: screen readers skip a bare comma.
   */
  encryptedCopyOff: string;
  /**
   * Ctrl+Shift+Enter refused a snippet of more than one line (the backend's MULTI_LINE; TASK-62):
   * a notice in the main window, or above the buttons of the password dialog. Says what to do
   * instead.
   */
  autotypeEnterMultiLine: string;

  // ── Snippet form labels ──────────────────────────────────────────────────
  titleLabel: string;
  contentLabel: string;
  passwordLabel: string;
  confirmPasswordLabel: string;
  encrypted: string;

  // ── Validation messages ──────────────────────────────────────────────────
  /**
   * A title out of its limits (3 to 50 characters); `count` is its current number of
   * characters as the database counts them (Unicode code points), so that a user sees
   * how much to shorten, also when an emoji counts as more than one character.
   */
  titleLength: (count: number) => string;
  titleDuplicate: string;
  contentValidation: string;
  /**
   * Content over its size limit: `size` and `max` in bytes of UTF-8, written
   * without digit grouping so that screen readers say each one as one number.
   * `encrypted` names the lower limit of encrypted snippets.
   */
  contentTooLong: (size: number, max: number, encrypted: boolean) => string;
  passwordMismatch: string;
  wrongPassword: string;
  /**
   * Above the buttons of a dialog when the backend fails for another reason than the user's input
   * (for example the database is locked). `reason` is the backend's error, ended as a sentence.
   */
  snippetSaveFailed: (reason: string) => string;
  snippetDeleteFailed: (reason: string) => string;
  /**
   * Copying or typing a snippet failed: in the password dialog for any failure but a wrong
   * password, and as a toast in the main window for a snippet without a password.
   */
  snippetCopyFailed: (reason: string) => string;
  snippetAutotypeFailed: (reason: string) => string;
  /** The same for Ctrl+Shift+Enter, auto-type and then Enter (TASK-62). */
  snippetAutotypeEnterFailed: (reason: string) => string;
  /** A toast in the main window when a snippet cannot be loaded for editing. */
  snippetOpenFailed: (reason: string) => string;
  /**
   * The reason in those messages when the snippet database is damaged (the backend's
   * DATABASE_DAMAGED), ended as a sentence; `restartToRepair` follows the whole message.
   */
  databaseDamaged: string;
  /** What to do about a damaged database: the check at start-up offers to save what can be read. */
  restartToRepair: string;
  /** The reason when one snippet is damaged (the backend's SNIPPET_DAMAGED). */
  snippetDamaged: string;
  /**
   * The reason when the backend refuses to copy an encrypted snippet because copying them is
   * turned off (its ENCRYPTED_COPY_OFF), ended as a sentence.
   */
  encryptedCopyOffReason: string;
  /**
   * The reasons when a paste of auto-type failed after the window had hidden (the backend's
   * TARGET_ELEVATED, NOT_READ, NOT_RESTORED and NO_ANSWER in src-tauri/src/paste.rs), ended as
   * sentences. The Windows error sound has told the user already. `pasteNotRead` names the wait
   * of `Limits::APP.read` there, 2 seconds: change them together.
   */
  pasteTargetElevated: string;
  pasteNotRead: string;
  pasteNotRestored: string;
  pasteNoAnswer: string;
  /**
   * The reasons when Ctrl+Shift+Enter left the Enter out after the window had hidden (the
   * backend's KEYS_HELD and TARGET_CHANGED in src-tauri/src/autotype.rs; TASK-62), ended as
   * sentences. The Windows error sound has told the user already. `keysHeld` names the wait of
   * `KEYS_RELEASE_LIMIT` there, 2 seconds: change them together.
   */
  keysHeld: string;
  targetChanged: string;
  /**
   * Above the list when damage of the database cut it short. Replaces "no snippets yet" and
   * "no results", which would not be true.
   */
  listDamaged: string;
  decryptError: string;
  enterPassword: string;

  // ── CRUD headings ────────────────────────────────────────────────────────
  createSnippet: string;
  editSnippet: string;
  deleteSnippet: string;

  // ── Empty states ──────────────────────────────────────────────────────────
  noSnippets: string;

  // ── Settings ─────────────────────────────────────────────────────────────
  settingsTitle: string;
  /** Group names in the settings dialog. */
  settingsAppearanceGroup: string;
  settingsStartupGroup: string;
  settingsClipboardGroup: string;
  settingsAutotypeGroup: string;
  themeLabel: string;
  languageLabel: string;
  startInTrayLabel: string;
  autostartLabel: string;
  confirmOnCloseLabel: string;
  allowEncryptedCopyLabel: string;
  clearClipboardLabel: string;
  autotypeMethodLabel: string;
  autotypeDelayLabel: string;
  /** Hints shown under a setting and read after it by screen readers. */
  autostartHint: string;
  startInTrayHint: string;
  confirmOnCloseHint: string;
  allowEncryptedCopyHint: string;
  /** Also says that the clearing applies only while copying encrypted snippets is allowed. */
  clearClipboardHint: string;
  /** Also says that encrypted snippets are pasted only while copying them is allowed. */
  autotypeMethodHint: string;
  /** Also says that the delay is for typing character by character. */
  autotypeDelayHint: string;
  /** The choices of "Auto-type method" (TASK-59). */
  autotypeMethodType: string;
  autotypeMethodPaste: string;
  /** The choices of "Clear the clipboard after copying an encrypted snippet". */
  clearClipboardNever: string;
  clearClipboardAfter30s: string;
  clearClipboardAfter1m: string;
  clearClipboardAfter5m: string;
  /**
   * Said under "Start with Windows" when Windows refused to turn it on or off. The setting
   * then keeps its previous value, and the other settings of the dialog are saved.
   */
  autostartTurnOnFailed: string;
  autostartTurnOffFailed: string;
  /**
   * Said above Cancel and Save when the settings could not be saved (settings.json could not
   * be written). `reason` is the error as Windows gives it, in the language of Windows.
   * Nothing was saved.
   */
  settingsSaveFailed: (reason: string) => string;
  /**
   * A toast in the main window when the settings could not be read as the settings dialog opens;
   * the dialog then does not open. `reason` is the backend's error, ended as a sentence.
   */
  settingsOpenFailed: (reason: string) => string;
  darkTheme: string;
  lightTheme: string;
  autoLanguage: string;
  appVersion: (version: string) => string;

  // ── Keyboard shortcuts help (F1) ─────────────────────────────────────────
  helpTitle: string;
  helpGroupGlobal: string;
  helpGroupMain: string;
  helpGroupDialogs: string;
  close: string;
  helpShortcuts: HelpShortcuts;

  // ── Exit / close dialog ──────────────────────────────────────────────────
  exitConfirmTitle: string;
  exitConfirmMessage: string;
  cannotUndo: string;

  // ── Warnings / errors ────────────────────────────────────────────────────
  hotkeyWarning: string;
  decrypting: string;
  corruptedDb: string;
  corruptedSettings: string;

  // ── Sorting ─────────────────────────────────────────────────────────────
  sortCreatedDesc: string;
  sortCreatedAsc: string;
  sortModifiedDesc: string;
  sortModifiedAsc: string;
  sortAlphaAsc: string;
  sortAlphaDesc: string;
  sortLastUsedDesc: string;
  sortLastUsedAsc: string;
  sortToast: (label: string) => string;

  // ── Parametrized strings ─────────────────────────────────────────────────
  /** `n` — number of results, `query` — search query. */
  searchResults: (n: number, query: string) => string;
  /** Pluralised count, e.g. "1 snippet" / "5 snippets". */
  snippetCount: (n: number) => string;
  /** Accessible label for a snippet row. */
  snippetLabel: (title: string, encrypted: boolean) => string;
}

const en: TranslationMap = {
  // Search
  searchPlaceholder: 'Search',
  noResults: 'No results found',
  nothingSelected: 'Select a snippet to preview',

  // Actions
  copy: 'Copy',
  autotype: 'Auto-type',
  autotypeEnter: 'Auto-type and press Enter',
  save: 'Save',
  cancel: 'Cancel',
  delete: 'Delete',
  quit: 'Quit',

  // Toasts
  copySuccess: 'Copied',
  autotypeSuccess: 'Typed',
  autotypeError: 'Auto-type failed',
  autotypeErrorNoEvents: 'Auto-type failed: no events were sent. Target app may require elevation',
  saveSuccess: 'Saved',
  deleteSuccess: 'Deleted',
  encryptedCopyOff:
    'Copying encrypted snippets is turned off. Shift+Enter types the snippet. You can turn copying on in Settings (Ctrl+Comma), in the Clipboard group.',
  autotypeEnterMultiLine:
    'This snippet has more than one line, and Ctrl+Shift+Enter is for single-line snippets only. Shift+Enter types it without pressing Enter.',

  // Form labels
  titleLabel: 'Title',
  contentLabel: 'Content',
  passwordLabel: 'Password',
  confirmPasswordLabel: 'Confirm password',
  encrypted: 'Encrypted',


  // Validation
  titleLength: (count) => `Title must be 3–50 characters, now ${count}`,
  titleDuplicate: 'A snippet with this title already exists',
  contentValidation: 'Content must not be empty',
  contentTooLong: (size, max, encrypted) =>
    `Text too long${encrypted ? ' for an encrypted snippet' : ''}: ${size} bytes, at most ${max} allowed`,
  passwordMismatch: 'Passwords do not match',
  wrongPassword: 'Wrong password',
  snippetSaveFailed: (reason) => `Could not save the snippet. Reason: ${reason} Nothing was changed.`,
  snippetDeleteFailed: (reason) => `Could not delete the snippet. Reason: ${reason}`,
  snippetCopyFailed: (reason) => `Could not copy the snippet. Reason: ${reason}`,
  snippetOpenFailed: (reason) => `Could not open the snippet. Reason: ${reason}`,
  databaseDamaged: 'the snippet database is damaged.',
  restartToRepair:
    'Restart QuickSnippets: at start-up it checks the database and offers to save the snippets that can still be read.',
  snippetDamaged: 'this snippet is damaged and cannot be read.',
  encryptedCopyOffReason: 'copying encrypted snippets is turned off in the settings.',
  pasteTargetElevated:
    'the program runs as administrator, so Windows does not let QuickSnippets press keys in it.',
  pasteNotRead: 'the program did not take the pasted text within 2 seconds.',
  pasteNotRestored: 'what the clipboard held before could not be put back after the paste.',
  pasteNoAnswer: 'the paste did not finish in time.',
  keysHeld: 'Shift, Ctrl, Alt or the Windows key was still held after 2 seconds.',
  targetChanged:
    'the keyboard moved to another window or field before Enter, so Enter was not pressed.',
  listDamaged:
    'Not all snippets are shown: the snippet database is damaged. Restart QuickSnippets: at start-up it checks the database and offers to save the snippets that can still be read.',
  snippetAutotypeFailed: (reason) => `Could not type the snippet. Reason: ${reason}`,
  snippetAutotypeEnterFailed: (reason) =>
    `Could not type the snippet and press Enter. Reason: ${reason}`,
  decryptError: 'Failed to decrypt snippet',
  enterPassword: 'Enter password to decrypt',

  // CRUD headings
  createSnippet: 'Create snippet',
  editSnippet: 'Edit snippet',
  deleteSnippet: 'Delete snippet',

  // Empty states
  noSnippets: 'No snippets yet — create one!',

  // Settings
  settingsTitle: 'Settings',
  settingsAppearanceGroup: 'Appearance and language',
  settingsStartupGroup: 'Startup and closing',
  settingsClipboardGroup: 'Clipboard',
  settingsAutotypeGroup: 'Auto-type',
  themeLabel: 'Theme',
  languageLabel: 'Language',
  startInTrayLabel: 'Start minimized to the tray',
  autostartLabel: 'Start with Windows',
  confirmOnCloseLabel: 'Ask before closing the app',
  allowEncryptedCopyLabel: 'Allow copying encrypted snippets',
  clearClipboardLabel: 'Clear the clipboard after copying an encrypted snippet',
  autotypeMethodLabel: 'Auto-type method',
  autotypeDelayLabel: 'Delay between characters, ms',
  autostartHint: 'Takes effect the next time you sign in to Windows.',
  startInTrayHint: 'Takes effect at the next start. Open the window with Ctrl+Alt+Space.',
  confirmOnCloseHint: "Applies to Alt+F4 and the window's close button.",
  allowEncryptedCopyHint:
    'With this on, Enter copies the decrypted text to the clipboard, where other programs can read it until it is cleared. While it is off, Shift+Enter types encrypted snippets without the clipboard, whatever the auto-type method.',
  clearClipboardHint:
    'Applies to encrypted snippets copied with Enter, so only while copying them is allowed. Anything you copy in the meantime is left alone.',
  autotypeMethodHint:
    'Pasting is instant and keeps the text exactly as it is; the clipboard then gets back what it held. Encrypted snippets are pasted only while copying them is allowed (Clipboard group), otherwise typed.',
  autotypeDelayHint: 'For typing character by character. 0 is the fastest; if characters go missing, try 10–50.',
  autotypeMethodType: 'Type character by character',
  autotypeMethodPaste: 'Paste through the clipboard',
  clearClipboardNever: 'Never',
  clearClipboardAfter30s: 'After 30 seconds',
  clearClipboardAfter1m: 'After 1 minute',
  clearClipboardAfter5m: 'After 5 minutes',
  autostartTurnOnFailed:
    'Could not turn on "Start with Windows": the change was blocked, for example by a policy or security software. The other settings are saved.',
  autostartTurnOffFailed:
    'Could not turn off "Start with Windows": the change was blocked, for example by a policy or security software. QuickSnippets will still start with Windows. The other settings are saved.',
  settingsSaveFailed: (reason) =>
    `Could not save the settings: the file settings.json in the quick-snippets-data folder next to the program cannot be written. Reason: ${reason} Nothing was changed.`,
  settingsOpenFailed: (reason) => `Could not open the settings. Reason: ${reason}`,
  darkTheme: 'Dark',
  lightTheme: 'Light',
  autoLanguage: 'Same as Windows',
  appVersion: (v) => `QuickSnippets version ${v}`,

  // Keyboard shortcuts help
  helpTitle: 'Keyboard shortcuts',
  helpGroupGlobal: 'Global (from any application)',
  helpGroupMain: 'Main window',
  helpGroupDialogs: 'Forms and dialogs',
  close: 'Close',
  helpShortcuts: {
    global: [
      { keys: 'Ctrl+Alt+Space', action: 'Show the QuickSnippets window' },
    ],
    main: [
      { keys: 'Arrow Up / Down', action: 'Move the selection in the snippet list' },
      { keys: 'Home / End', action: 'Jump to the first / last snippet' },
      { keys: 'Enter', action: 'Copy the selected snippet to the clipboard; an encrypted one only if copying it is allowed in Settings' },
      { keys: 'Shift+Enter', action: 'Auto-type the selected snippet into the active application: typed, or pasted if chosen in Settings' },
      { keys: 'Ctrl+Shift+Enter', action: 'Auto-type the selected snippet, then press Enter in the active application (in chat programs this sends the message); single-line snippets only' },
      { keys: 'Ctrl+N or Insert', action: 'Create a new snippet' },
      { keys: 'Ctrl+E', action: 'Edit the selected snippet' },
      { keys: 'Ctrl+D or Delete', action: 'Delete the selected snippet; Delete does this only when no text follows the cursor in the search box' },
      { keys: 'Ctrl+F or /', spokenKeys: 'Ctrl+F or Slash', action: 'Go to the search box' },
      { keys: 'Ctrl+,', spokenKeys: 'Ctrl+Comma', action: 'Open Settings' },
      { keys: 'Ctrl+Shift+T', action: 'Switch between the light and dark theme' },
      { keys: 'Ctrl+Shift+1', action: 'Sort by creation date; press again to reverse the order' },
      { keys: 'Ctrl+Shift+2', action: 'Sort by modification date; press again to reverse the order' },
      { keys: 'Ctrl+Shift+3', action: 'Sort alphabetically; press again to reverse the order' },
      { keys: 'Ctrl+Shift+4', action: 'Sort by last use; press again to reverse the order' },
      { keys: 'F1', action: 'Show this list of keyboard shortcuts' },
      { keys: 'Escape', action: 'Clear the search; if it is empty, hide the window' },
      { keys: 'Alt+F4', action: 'Quit the application' },
    ],
    dialogs: [
      { keys: 'Ctrl+Enter', action: 'Confirm or save, in every dialog' },
      { keys: 'Escape', action: 'Cancel and close the dialog' },
    ],
  },

  // Exit dialog
  exitConfirmTitle: 'Quit QuickSnippets?',
  exitConfirmMessage: 'The application will close.',
  cannotUndo: 'This action cannot be undone',

  // Warnings / errors
  hotkeyWarning: 'Global hotkey could not be registered',
  decrypting: 'Decrypting…',
  corruptedDb: 'Database appears corrupted — back it up before continuing',
  corruptedSettings: 'Settings file is invalid — defaults have been applied',

  // Sorting
  sortCreatedDesc: 'Newest',
  sortCreatedAsc: 'Oldest',
  sortModifiedDesc: 'Modified ↓',
  sortModifiedAsc: 'Modified ↑',
  sortAlphaAsc: 'A–Z',
  sortAlphaDesc: 'Z–A',
  sortLastUsedDesc: 'Recent',
  sortLastUsedAsc: 'Least used',
  sortToast: (label) => `Sorted: ${label}`,

  // Parametrized
  searchResults: (n, query) =>
    n === 1 ? `1 result for "${query}"` : `${n} results for "${query}"`,
  snippetCount: (n) => (n === 1 ? '1 snippet' : `${n} snippets`),
  snippetLabel: (title, encrypted) =>
    encrypted ? `${title} (encrypted)` : title,
};

/** The Ukrainian form of "байт" after `n`: 1 байт, 2 байти, 5 байтів, 11 байтів, 21 байт. */
function ukBytes(n: number): string {
  const last = n % 10;
  const lastTwo = n % 100;
  if (last === 1 && lastTwo !== 11) return 'байт';
  if (last >= 2 && last <= 4 && (lastTwo < 12 || lastTwo > 14)) return 'байти';
  return 'байтів';
}

const uk: TranslationMap = {
  // Search
  searchPlaceholder: 'Пошук',
  noResults: 'Нічого не знайдено',
  nothingSelected: 'Виберіть сніпет для перегляду',

  // Actions
  copy: 'Копіювати',
  autotype: 'Автодрук',
  autotypeEnter: 'Надрукувати й натиснути Enter',
  save: 'Зберегти',
  cancel: 'Скасувати',
  delete: 'Видалити',
  quit: 'Вийти',

  // Toasts
  copySuccess: 'Скопійовано',
  autotypeSuccess: 'Надруковано',
  autotypeError: 'Помилка автодруку',
  autotypeErrorNoEvents: 'Помилка автодруку: жодна подія не надіслана. Цільовий застосунок може вимагати прав адміністратора',
  saveSuccess: 'Збережено',
  deleteSuccess: 'Видалено',
  encryptedCopyOff:
    'Копіювання зашифрованих сніпетів вимкнено. Shift+Enter надрукує сніпет. Увімкнути копіювання можна в налаштуваннях (Ctrl+кома), у групі «Буфер обміну».',
  autotypeEnterMultiLine:
    'Цей сніпет має кілька рядків, а Ctrl+Shift+Enter — лише для однорядкових. Shift+Enter надрукує його без натискання Enter.',

  // Form labels
  titleLabel: 'Назва',
  contentLabel: 'Вміст',
  passwordLabel: 'Пароль',
  confirmPasswordLabel: 'Підтвердити пароль',
  encrypted: 'Зашифровано',


  // Validation
  titleLength: (count) => `Назва має бути від 3 до 50 символів, зараз ${count}`,
  titleDuplicate: 'Сніпет з такою назвою вже існує',
  contentValidation: 'Вміст не може бути порожнім',
  contentTooLong: (size, max, encrypted) =>
    `Текст задовгий${encrypted ? ' для зашифрованого сніпета' : ''}: ${size} ${ukBytes(size)}, можна до ${max}`,
  passwordMismatch: 'Паролі не збігаються',
  wrongPassword: 'Невірний пароль',
  snippetSaveFailed: (reason) => `Не вдалося зберегти сніпет. Причина: ${reason} Нічого не змінено.`,
  snippetDeleteFailed: (reason) => `Не вдалося видалити сніпет. Причина: ${reason}`,
  snippetCopyFailed: (reason) => `Не вдалося скопіювати сніпет. Причина: ${reason}`,
  snippetOpenFailed: (reason) => `Не вдалося відкрити сніпет. Причина: ${reason}`,
  databaseDamaged: 'база сніпетів пошкоджена.',
  restartToRepair:
    'Перезапустіть QuickSnippets: під час запуску програма перевірить базу й запропонує зберегти сніпети, які ще вдається прочитати.',
  snippetDamaged: 'цей сніпет пошкоджений, його не вдається прочитати.',
  encryptedCopyOffReason: 'копіювання зашифрованих сніпетів вимкнено в налаштуваннях.',
  pasteTargetElevated:
    'програма працює від імені адміністратора, тож Windows не дає QuickSnippets натискати в ній клавіші.',
  pasteNotRead: 'програма не взяла вставлений текст за 2 секунди.',
  pasteNotRestored: 'після вставки не вдалося повернути в буфер обміну те, що в ньому було.',
  pasteNoAnswer: 'вставка не завершилася вчасно.',
  keysHeld: 'Shift, Ctrl, Alt або клавішу Windows не відпустили за 2 секунди.',
  targetChanged: 'клавіатура перейшла до іншого вікна чи поля ще до Enter, тож Enter не натиснуто.',
  listDamaged:
    'Показано не всі сніпети: база сніпетів пошкоджена. Перезапустіть QuickSnippets: під час запуску програма перевірить базу й запропонує зберегти сніпети, які ще вдається прочитати.',
  snippetAutotypeFailed: (reason) => `Не вдалося надрукувати сніпет. Причина: ${reason}`,
  snippetAutotypeEnterFailed: (reason) =>
    `Не вдалося надрукувати сніпет і натиснути Enter. Причина: ${reason}`,
  decryptError: 'Помилка розшифрування сніпета',
  enterPassword: 'Введіть пароль для розшифрування',

  // CRUD headings
  createSnippet: 'Створити сніпет',
  editSnippet: 'Редагувати сніпет',
  deleteSnippet: 'Видалити сніпет',

  // Empty states
  noSnippets: 'Сніпетів ще немає — створіть перший!',

  // Settings
  settingsTitle: 'Налаштування',
  settingsAppearanceGroup: 'Вигляд і мова',
  settingsStartupGroup: 'Запуск і закриття',
  settingsClipboardGroup: 'Буфер обміну',
  settingsAutotypeGroup: 'Автодрук',
  themeLabel: 'Тема',
  languageLabel: 'Мова',
  startInTrayLabel: 'Запускати згорнутим у трей',
  autostartLabel: 'Запускати разом з Windows',
  confirmOnCloseLabel: 'Питати перед закриттям програми',
  allowEncryptedCopyLabel: 'Дозволити копіювати зашифровані сніпети',
  clearClipboardLabel: 'Очищати буфер обміну після копіювання зашифрованого сніпета',
  autotypeMethodLabel: 'Спосіб автодруку',
  autotypeDelayLabel: 'Затримка між символами, мс',
  autostartHint: 'Діє з наступного входу в Windows.',
  startInTrayHint: 'Діє з наступного запуску. Вікно відкривається клавішами Ctrl+Alt+Space.',
  confirmOnCloseHint: 'Стосується Alt+F4 і кнопки закриття вікна.',
  allowEncryptedCopyHint:
    'Якщо позначено, Enter копіює розшифрований текст у буфер обміну, де його можуть прочитати інші програми, доки буфер не очищено. Інакше Shift+Enter друкує зашифровані сніпети без буфера обміну, хоч який спосіб автодруку вибрано.',
  clearClipboardHint:
    'Стосується зашифрованих сніпетів, скопійованих клавішею Enter, тож діє лише тоді, коли їх копіювання дозволено. Те, що ви скопіюєте тим часом, лишиться.',
  autotypeMethodHint:
    'Вставка миттєва й зберігає текст точно таким, як він є; потім буфер обміну отримує назад те, що в ньому було. Зашифровані сніпети вставляються, лише поки їх копіювання дозволено (група «Буфер обміну»), інакше друкуються.',
  autotypeDelayHint: 'Для друку по символу. 0 — найшвидше; якщо символи губляться, спробуйте 10–50.',
  autotypeMethodType: 'Друкувати по символу',
  autotypeMethodPaste: 'Вставляти через буфер обміну',
  clearClipboardNever: 'Ніколи',
  clearClipboardAfter30s: 'Через 30 секунд',
  clearClipboardAfter1m: 'Через 1 хвилину',
  clearClipboardAfter5m: 'Через 5 хвилин',
  autostartTurnOnFailed:
    'Не вдалося ввімкнути «Запускати разом з Windows»: зміну заблоковано, наприклад політикою чи захисною програмою. Інші налаштування збережено.',
  autostartTurnOffFailed:
    'Не вдалося вимкнути «Запускати разом з Windows»: зміну заблоковано, наприклад політикою чи захисною програмою. QuickSnippets і далі запускатиметься разом з Windows. Інші налаштування збережено.',
  settingsSaveFailed: (reason) =>
    `Не вдалося зберегти налаштування: файл settings.json у теці quick-snippets-data поруч із програмою не записується. Причина: ${reason} Нічого не змінено.`,
  settingsOpenFailed: (reason) => `Не вдалося відкрити налаштування. Причина: ${reason}`,
  darkTheme: 'Темна',
  lightTheme: 'Світла',
  autoLanguage: 'Як у Windows',
  appVersion: (v) => `QuickSnippets версія ${v}`,

  // Keyboard shortcuts help
  helpTitle: 'Гарячі клавіші',
  helpGroupGlobal: 'Глобальні (з будь-якої програми)',
  helpGroupMain: 'Головне вікно',
  helpGroupDialogs: 'Форми й діалоги',
  close: 'Закрити',
  helpShortcuts: {
    global: [
      { keys: 'Ctrl+Alt+Space', action: 'Показати вікно QuickSnippets' },
    ],
    main: [
      { keys: 'Стрілка Вгору / Вниз', action: 'Рухатися списком сніпетів' },
      { keys: 'Home / End', action: 'Перейти до першого / останнього сніпета' },
      { keys: 'Enter', action: 'Скопіювати вибраний сніпет у буфер обміну; зашифрований — лише якщо його копіювання дозволено в налаштуваннях' },
      { keys: 'Shift+Enter', action: 'Надрукувати вибраний сніпет в активній програмі (автодрук): по символу або вставкою, якщо її вибрано в налаштуваннях' },
      { keys: 'Ctrl+Shift+Enter', action: 'Надрукувати вибраний сніпет в активній програмі й потім натиснути там Enter (у програмах для спілкування це надсилає повідомлення); лише однорядкові сніпети' },
      { keys: 'Ctrl+N або Insert', action: 'Створити новий сніпет' },
      { keys: 'Ctrl+E', action: 'Редагувати вибраний сніпет' },
      { keys: 'Ctrl+D або Delete', action: 'Видалити вибраний сніпет; Delete робить це, лише коли в полі пошуку після курсора немає тексту' },
      { keys: 'Ctrl+F або /', spokenKeys: 'Ctrl+F або слеш', action: 'Перейти до поля пошуку' },
      { keys: 'Ctrl+,', spokenKeys: 'Ctrl+кома', action: 'Відкрити налаштування' },
      { keys: 'Ctrl+Shift+T', action: 'Перемкнути світлу й темну тему' },
      { keys: 'Ctrl+Shift+1', action: 'Сортувати за датою створення; повторне натискання змінює напрямок' },
      { keys: 'Ctrl+Shift+2', action: 'Сортувати за датою зміни; повторне натискання змінює напрямок' },
      { keys: 'Ctrl+Shift+3', action: 'Сортувати за алфавітом; повторне натискання змінює напрямок' },
      { keys: 'Ctrl+Shift+4', action: 'Сортувати за часом останнього використання; повторне натискання змінює напрямок' },
      { keys: 'F1', action: 'Показати цей список гарячих клавіш' },
      { keys: 'Escape', action: 'Очистити пошук; якщо він порожній, сховати вікно' },
      { keys: 'Alt+F4', action: 'Вийти з програми' },
    ],
    dialogs: [
      { keys: 'Ctrl+Enter', action: 'Підтвердити або зберегти, у будь-якому діалозі' },
      { keys: 'Escape', action: 'Скасувати й закрити діалог' },
    ],
  },

  // Exit dialog
  exitConfirmTitle: 'Вийти з QuickSnippets?',
  exitConfirmMessage: 'Застосунок буде закрито.',
  cannotUndo: 'Цю дію неможливо скасувати',

  // Warnings / errors
  hotkeyWarning: 'Не вдалося зареєструвати глобальне гарячу клавішу',
  decrypting: 'Розшифрування…',
  corruptedDb: 'База даних пошкоджена — зробіть резервну копію перед продовженням',
  corruptedSettings: 'Файл налаштувань некоректний — застосовано стандартні значення',

  // Sorting
  sortCreatedDesc: 'Найновіші',
  sortCreatedAsc: 'Найстаріші',
  sortModifiedDesc: 'Змінені ↓',
  sortModifiedAsc: 'Змінені ↑',
  sortAlphaAsc: 'А–Я',
  sortAlphaDesc: 'Я–А',
  sortLastUsedDesc: 'Нещодавні',
  sortLastUsedAsc: 'Найдавніші',
  sortToast: (label) => `Сортування: ${label}`,

  // Parametrized
  searchResults: (n, query) =>
    n === 1 ? `1 результат для «${query}»` : `${n} результатів для «${query}»`,
  snippetCount: (n) => {
    if (n === 1) return '1 сніпет';
    if (n >= 2 && n <= 4) return `${n} сніпети`;
    return `${n} сніпетів`;
  },
  snippetLabel: (title, encrypted) =>
    encrypted ? `${title} (зашифровано)` : title,
};

const de: TranslationMap = {
  // Search
  searchPlaceholder: 'Suchen',
  noResults: 'Keine Ergebnisse gefunden',
  nothingSelected: 'Snippet auswählen, um eine Vorschau zu sehen',

  // Actions
  copy: 'Kopieren',
  autotype: 'Automatisch tippen',
  autotypeEnter: 'Tippen und Enter drücken',
  save: 'Speichern',
  cancel: 'Abbrechen',
  delete: 'Löschen',
  quit: 'Beenden',

  // Toasts
  copySuccess: 'Kopiert',
  autotypeSuccess: 'Eingegeben',
  autotypeError: 'Automatisches Tippen fehlgeschlagen',
  autotypeErrorNoEvents: 'Automatisches Tippen fehlgeschlagen: Keine Ereignisse gesendet. Zielprogramm erfordert möglicherweise erhöhte Rechte',
  saveSuccess: 'Gespeichert',
  deleteSuccess: 'Gelöscht',
  encryptedCopyOff:
    'Das Kopieren verschlüsselter Snippets ist ausgeschaltet. Umschalt+Enter tippt das Snippet. Einschalten können Sie es in den Einstellungen (Strg+Komma) in der Gruppe „Zwischenablage“.',
  autotypeEnterMultiLine:
    'Dieses Snippet hat mehrere Zeilen, und Strg+Umschalt+Enter ist nur für einzeilige Snippets. Umschalt+Enter tippt es, ohne Enter zu drücken.',

  // Form labels
  titleLabel: 'Titel',
  contentLabel: 'Inhalt',
  passwordLabel: 'Passwort',
  confirmPasswordLabel: 'Passwort bestätigen',
  encrypted: 'Verschlüsselt',


  // Validation
  titleLength: (count) => `Titel muss 3–50 Zeichen lang sein, jetzt ${count}`,
  titleDuplicate: 'Ein Snippet mit diesem Titel existiert bereits',
  contentValidation: 'Inhalt darf nicht leer sein',
  contentTooLong: (size, max, encrypted) =>
    `Text zu lang${encrypted ? ' für ein verschlüsseltes Snippet' : ''}: ${size} Bytes, höchstens ${max} erlaubt`,
  passwordMismatch: 'Passwörter stimmen nicht überein',
  wrongPassword: 'Falsches Passwort',
  snippetSaveFailed: (reason) => `Das Snippet ließ sich nicht speichern. Grund: ${reason} Es wurde nichts geändert.`,
  snippetDeleteFailed: (reason) => `Das Snippet ließ sich nicht löschen. Grund: ${reason}`,
  snippetCopyFailed: (reason) => `Das Snippet ließ sich nicht kopieren. Grund: ${reason}`,
  snippetOpenFailed: (reason) => `Das Snippet ließ sich nicht öffnen. Grund: ${reason}`,
  databaseDamaged: 'Die Snippet-Datenbank ist beschädigt.',
  restartToRepair:
    'Starten Sie QuickSnippets neu: Beim Start prüft es die Datenbank und bietet an, die noch lesbaren Snippets zu sichern.',
  snippetDamaged: 'Dieses Snippet ist beschädigt und kann nicht gelesen werden.',
  encryptedCopyOffReason: 'Das Kopieren verschlüsselter Snippets ist in den Einstellungen ausgeschaltet.',
  pasteTargetElevated:
    'Das Programm läuft als Administrator, daher lässt Windows QuickSnippets darin keine Tasten drücken.',
  pasteNotRead: 'Das Programm hat den eingefügten Text nicht innerhalb von 2 Sekunden übernommen.',
  pasteNotRestored:
    'Der vorherige Inhalt der Zwischenablage ließ sich nach dem Einfügen nicht wiederherstellen.',
  pasteNoAnswer: 'Das Einfügen wurde nicht rechtzeitig fertig.',
  keysHeld: 'Umschalt, Strg, Alt oder die Windows-Taste war nach 2 Sekunden noch gedrückt.',
  targetChanged:
    'Die Tastatur ist vor dem Enter in ein anderes Fenster oder Feld gewechselt, daher wurde Enter nicht gedrückt.',
  listDamaged:
    'Nicht alle Snippets werden angezeigt: Die Snippet-Datenbank ist beschädigt. Starten Sie QuickSnippets neu: Beim Start prüft es die Datenbank und bietet an, die noch lesbaren Snippets zu sichern.',
  snippetAutotypeFailed: (reason) => `Das Snippet ließ sich nicht automatisch tippen. Grund: ${reason}`,
  snippetAutotypeEnterFailed: (reason) =>
    `Das Snippet konnte nicht automatisch getippt und mit Enter abgeschlossen werden. Grund: ${reason}`,
  decryptError: 'Snippet konnte nicht entschlüsselt werden',
  enterPassword: 'Passwort zum Entschlüsseln eingeben',

  // CRUD headings
  createSnippet: 'Snippet erstellen',
  editSnippet: 'Snippet bearbeiten',
  deleteSnippet: 'Snippet löschen',

  // Empty states
  noSnippets: 'Noch keine Snippets — erstellen Sie das erste!',

  // Settings
  settingsTitle: 'Einstellungen',
  settingsAppearanceGroup: 'Darstellung und Sprache',
  settingsStartupGroup: 'Start und Beenden',
  settingsClipboardGroup: 'Zwischenablage',
  settingsAutotypeGroup: 'Automatisch tippen',
  themeLabel: 'Design',
  languageLabel: 'Sprache',
  startInTrayLabel: 'Minimiert im Infobereich starten',
  autostartLabel: 'Mit Windows starten',
  confirmOnCloseLabel: 'Vor dem Beenden nachfragen',
  allowEncryptedCopyLabel: 'Kopieren verschlüsselter Snippets erlauben',
  clearClipboardLabel: 'Zwischenablage nach dem Kopieren eines verschlüsselten Snippets leeren',
  autotypeMethodLabel: 'Methode für automatisches Tippen',
  autotypeDelayLabel: 'Verzögerung zwischen Zeichen, ms',
  autostartHint: 'Gilt ab der nächsten Anmeldung bei Windows.',
  startInTrayHint: 'Gilt ab dem nächsten Start. Das Fenster öffnet sich mit Strg+Alt+Space.',
  confirmOnCloseHint: 'Gilt für Alt+F4 und die Schließen-Schaltfläche des Fensters.',
  allowEncryptedCopyHint:
    'Ist dies eingeschaltet, kopiert Enter den entschlüsselten Text in die Zwischenablage, wo andere Programme ihn lesen können, bis sie geleert wird. Solange es aus ist, tippt Umschalt+Enter verschlüsselte Snippets ohne Zwischenablage, egal welche Methode für automatisches Tippen gewählt ist.',
  clearClipboardHint:
    'Gilt für verschlüsselte Snippets, die mit Enter kopiert wurden, also nur, wenn ihr Kopieren erlaubt ist. Was Sie zwischendurch kopieren, bleibt erhalten.',
  autotypeMethodHint:
    'Einfügen geht sofort und lässt den Text genau so, wie er ist; danach bekommt die Zwischenablage ihren vorherigen Inhalt zurück. Verschlüsselte Snippets werden nur eingefügt, solange ihr Kopieren erlaubt ist (Gruppe „Zwischenablage“), sonst getippt.',
  autotypeDelayHint: 'Für das Tippen Zeichen für Zeichen. 0 ist am schnellsten; wenn Zeichen fehlen, 10–50 versuchen.',
  autotypeMethodType: 'Zeichen für Zeichen tippen',
  autotypeMethodPaste: 'Über die Zwischenablage einfügen',
  clearClipboardNever: 'Nie',
  clearClipboardAfter30s: 'Nach 30 Sekunden',
  clearClipboardAfter1m: 'Nach 1 Minute',
  clearClipboardAfter5m: 'Nach 5 Minuten',
  autostartTurnOnFailed:
    '„Mit Windows starten“ ließ sich nicht einschalten: Die Änderung wurde blockiert, zum Beispiel durch eine Richtlinie oder Sicherheitssoftware. Die anderen Einstellungen sind gespeichert.',
  autostartTurnOffFailed:
    '„Mit Windows starten“ ließ sich nicht ausschalten: Die Änderung wurde blockiert, zum Beispiel durch eine Richtlinie oder Sicherheitssoftware. QuickSnippets startet weiterhin mit Windows. Die anderen Einstellungen sind gespeichert.',
  settingsSaveFailed: (reason) =>
    `Die Einstellungen ließen sich nicht speichern: Die Datei settings.json im Ordner quick-snippets-data neben dem Programm kann nicht geschrieben werden. Grund: ${reason} Es wurde nichts geändert.`,
  settingsOpenFailed: (reason) => `Die Einstellungen ließen sich nicht öffnen. Grund: ${reason}`,
  darkTheme: 'Dunkel',
  lightTheme: 'Hell',
  autoLanguage: 'Wie in Windows',
  appVersion: (v) => `QuickSnippets Version ${v}`,

  // Keyboard shortcuts help
  helpTitle: 'Tastenkürzel',
  helpGroupGlobal: 'Global (aus jeder Anwendung)',
  helpGroupMain: 'Hauptfenster',
  helpGroupDialogs: 'Formulare und Dialoge',
  close: 'Schließen',
  helpShortcuts: {
    global: [
      { keys: 'Strg+Alt+Space', action: 'QuickSnippets-Fenster anzeigen' },
    ],
    main: [
      { keys: 'Pfeil hoch / runter', action: 'Auswahl in der Schnipsel-Liste bewegen' },
      { keys: 'Pos1 / Ende', action: 'Zum ersten / letzten Schnipsel springen' },
      { keys: 'Enter', action: 'Ausgewählten Schnipsel in die Zwischenablage kopieren; einen verschlüsselten nur, wenn sein Kopieren in den Einstellungen erlaubt ist' },
      { keys: 'Umschalt+Enter', action: 'Ausgewählten Schnipsel automatisch in die aktive Anwendung tippen, oder einfügen, wenn das in den Einstellungen gewählt ist' },
      { keys: 'Strg+Umschalt+Enter', action: 'Ausgewählten Schnipsel automatisch in die aktive Anwendung tippen und danach dort Enter drücken (in Chat-Programmen sendet das die Nachricht); nur einzeilige Schnipsel' },
      { keys: 'Strg+N oder Einfügen', action: 'Neuen Schnipsel erstellen' },
      { keys: 'Strg+E', action: 'Ausgewählten Schnipsel bearbeiten' },
      { keys: 'Strg+D oder Entf', action: 'Ausgewählten Schnipsel löschen; Entf tut das nur, wenn im Suchfeld kein Text nach dem Cursor steht' },
      { keys: 'Strg+F oder /', spokenKeys: 'Strg+F oder Schrägstrich', action: 'Zum Suchfeld wechseln' },
      { keys: 'Strg+,', spokenKeys: 'Strg+Komma', action: 'Einstellungen öffnen' },
      { keys: 'Strg+Umschalt+T', action: 'Zwischen hellem und dunklem Design wechseln' },
      { keys: 'Strg+Umschalt+1', action: 'Nach Erstellungsdatum sortieren; erneut drücken kehrt die Richtung um' },
      { keys: 'Strg+Umschalt+2', action: 'Nach Änderungsdatum sortieren; erneut drücken kehrt die Richtung um' },
      { keys: 'Strg+Umschalt+3', action: 'Alphabetisch sortieren; erneut drücken kehrt die Richtung um' },
      { keys: 'Strg+Umschalt+4', action: 'Nach letzter Verwendung sortieren; erneut drücken kehrt die Richtung um' },
      { keys: 'F1', action: 'Diese Liste der Tastenkürzel anzeigen' },
      { keys: 'Esc', action: 'Suche leeren; ist sie leer, Fenster ausblenden' },
      { keys: 'Alt+F4', action: 'Anwendung beenden' },
    ],
    dialogs: [
      { keys: 'Strg+Enter', action: 'Bestätigen oder speichern, in jedem Dialog' },
      { keys: 'Esc', action: 'Abbrechen und Dialog schließen' },
    ],
  },

  // Exit dialog
  exitConfirmTitle: 'QuickSnippets beenden?',
  exitConfirmMessage: 'Die Anwendung wird geschlossen.',
  cannotUndo: 'Diese Aktion kann nicht rückgängig gemacht werden',

  // Warnings / errors
  hotkeyWarning: 'Globale Tastenkombination konnte nicht registriert werden',
  decrypting: 'Entschlüsseln…',
  corruptedDb: 'Datenbank scheint beschädigt — bitte sichern Sie sie, bevor Sie fortfahren',
  corruptedSettings: 'Einstellungsdatei ist ungültig — Standardwerte wurden angewendet',

  // Sorting
  sortCreatedDesc: 'Neueste',
  sortCreatedAsc: 'Älteste',
  sortModifiedDesc: 'Geändert ↓',
  sortModifiedAsc: 'Geändert ↑',
  sortAlphaAsc: 'A–Z',
  sortAlphaDesc: 'Z–A',
  sortLastUsedDesc: 'Zuletzt',
  sortLastUsedAsc: 'Älteste Nutzung',
  sortToast: (label) => `Sortiert: ${label}`,

  // Parametrized
  searchResults: (n, query) =>
    n === 1 ? `1 Ergebnis für „${query}"` : `${n} Ergebnisse für „${query}"`,
  snippetCount: (n) => (n === 1 ? '1 Snippet' : `${n} Snippets`),
  snippetLabel: (title, encrypted) =>
    encrypted ? `${title} (verschlüsselt)` : title,
};

export const translations: Record<LangCode, TranslationMap> = { en, uk, de };
