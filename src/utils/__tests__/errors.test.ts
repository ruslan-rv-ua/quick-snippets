import { describe, it, expect } from 'vitest';
import {
  asSentence,
  DAMAGE_TOAST_MS,
  DATABASE_DAMAGED,
  ENCRYPTED_COPY_OFF,
  failureMessage,
  failureToast,
  ipcErrorToString,
  isDamage,
  isDatabaseDamaged,
  isEncryptedCopyOff,
  isSnippetDamaged,
  isMultiLine,
  isWrongPassword,
  KEYS_HELD,
  MULTI_LINE,
  parseContentTooLong,
  parseTitleLength,
  PASTE_NO_ANSWER,
  PASTE_NOT_READ,
  PASTE_NOT_RESTORED,
  PASTE_TARGET_ELEVATED,
  SNIPPET_DAMAGED,
  TARGET_CHANGED,
  WRONG_PASSWORD,
} from '../errors';
import { translations } from '../../i18n/translations';

describe('ipcErrorToString', () => {
  it('keeps a string and turns anything else into one', () => {
    expect(ipcErrorToString('Title already exists')).toBe('Title already exists');
    expect(ipcErrorToString(new Error('boom'))).toBe('Error: boom');
  });
});

describe('asSentence', () => {
  it('adds a full stop after an error of Windows, which ends with its number', () => {
    expect(asSentence('Access is denied. (os error 5)')).toBe('Access is denied. (os error 5).');
  });

  it('keeps an error that already ends a sentence, and trims spaces', () => {
    expect(asSentence(' Disk full. ')).toBe('Disk full.');
    expect(asSentence('Wirklich?')).toBe('Wirklich?');
    expect(asSentence('Зачекайте…')).toBe('Зачекайте…');
  });

  it('leaves an empty text empty', () => {
    expect(asSentence('  ')).toBe('');
  });
});

// The backend writes these errors in content_too_long (src-tauri/src/commands.rs).
describe('parseContentTooLong', () => {
  it('reads the size and the limit of a plain snippet', () => {
    expect(parseContentTooLong('Content too long (70000 bytes, max 65536 bytes)')).toEqual({
      size: 70000,
      max: 65536,
      encrypted: false,
    });
  });

  it('reads the size and the limit of an encrypted snippet', () => {
    expect(
      parseContentTooLong('Content too long for an encrypted snippet (52300 bytes, max 49105 bytes)'),
    ).toEqual({ size: 52300, max: 49105, encrypted: true });
  });

  it('returns null for every other error', () => {
    for (const message of [
      'Title already exists',
      'Title too long (max 50 chars)',
      'Content too long (max 65536 bytes)',
      'CHECK constraint failed: length(content) <= 65536',
      '',
    ]) {
      expect(parseContentTooLong(message), message).toBeNull();
    }
  });
});

// The backend writes this error in check_title (src-tauri/src/commands.rs).
describe('parseTitleLength', () => {
  it('reads the number of characters of a title out of its limits', () => {
    expect(parseTitleLength('Title must be 3 to 50 characters (51 characters)')).toBe(51);
    expect(parseTitleLength('Title must be 3 to 50 characters (2 characters)')).toBe(2);
    expect(parseTitleLength('Title must be 3 to 50 characters (0 characters)')).toBe(0);
  });

  it('returns null for every other error', () => {
    for (const message of [
      'Title already exists',
      'Title too long (max 50 chars)',
      'Content too long (70000 bytes, max 65536 bytes)',
      'CHECK constraint failed: length(title) >= 3 AND length(title) <= 50',
      '',
    ]) {
      expect(parseTitleLength(message), message).toBeNull();
    }
  });
});

// WRONG_PASSWORD in src-tauri/src/crypto.rs: only that exact text is a wrong password.
describe('isWrongPassword', () => {
  it('is the text of the backend for a wrong password', () => {
    expect(WRONG_PASSWORD).toBe('Wrong password');
    expect(isWrongPassword('Wrong password')).toBe(true);
  });

  it.each([
    'database is locked',
    'Invalid data',
    'Query returned no rows',
    'Invalid UTF-8 content',
    'wrong password',
    'Wrong password.',
    'Error: Wrong password',
    '',
  ])('is not %j', (message) => {
    expect(isWrongPassword(message)).toBe(false);
  });
});

// TASK-33: the fixed texts of src-tauri/src/db.rs (DATABASE_DAMAGED, SNIPPET_DAMAGED).
describe('damage', () => {
  it('knows the exact texts of the backend', () => {
    expect(DATABASE_DAMAGED).toBe('The snippet database is damaged');
    expect(SNIPPET_DAMAGED).toBe('This snippet is damaged');
    expect(isDatabaseDamaged(DATABASE_DAMAGED)).toBe(true);
    expect(isSnippetDamaged(SNIPPET_DAMAGED)).toBe(true);
    expect(isDamage(DATABASE_DAMAGED) && isDamage(SNIPPET_DAMAGED)).toBe(true);
  });

  it.each([
    ['the own text of SQLite', 'database disk image is malformed'],
    ['a locked database', 'database is locked'],
    ['other letters', 'the snippet database is damaged'],
    ['more text', 'The snippet database is damaged.'],
    ['a wrong password', WRONG_PASSWORD],
  ])('%s is no damage the app recognises', (_, text) => {
    expect(isDamage(text)).toBe(false);
  });

  it('builds the message: damage in words of the app, any other error as the backend gives it', () => {
    const tf = translations.en;
    expect(failureMessage(tf.snippetSaveFailed, DATABASE_DAMAGED, tf)).toBe(
      'Could not save the snippet. Reason: the snippet database is damaged. Nothing was changed. ' +
        'Restart QuickSnippets: at start-up it checks the database and offers to save the snippets that can still be read.',
    );
    expect(failureMessage(tf.snippetCopyFailed, SNIPPET_DAMAGED, tf)).toBe(
      'Could not copy the snippet. Reason: this snippet is damaged and cannot be read.',
    );
    expect(failureMessage(tf.snippetDeleteFailed, 'database is locked', tf)).toBe(
      'Could not delete the snippet. Reason: database is locked.',
    );
  });

  it('has the words in every language', () => {
    for (const lang of ['en', 'uk', 'de'] as const) {
      const tf = translations[lang];
      for (const text of [tf.databaseDamaged, tf.restartToRepair, tf.snippetDamaged, tf.listDamaged]) {
        expect(text.trim()).not.toBe('');
        expect(text).toMatch(/[.!?]$/);
      }
    }
    expect(translations.uk.listDamaged).not.toBe(translations.en.listDamaged);
    expect(translations.de.listDamaged).not.toBe(translations.en.listDamaged);
  });
});

// TASK-60: the fixed text of src-tauri/src/commands.rs (ENCRYPTED_COPY_OFF).
describe('copying encrypted snippets turned off', () => {
  it('knows the exact text of the backend', () => {
    expect(ENCRYPTED_COPY_OFF).toBe('Copying encrypted snippets is turned off');
    expect(isEncryptedCopyOff(ENCRYPTED_COPY_OFF)).toBe(true);
  });

  it.each([
    ['other letters', 'copying encrypted snippets is turned off'],
    ['more text', 'Copying encrypted snippets is turned off.'],
    ['a wrong password', WRONG_PASSWORD],
    ['damage', DATABASE_DAMAGED],
  ])('%s is not that answer', (_, text) => {
    expect(isEncryptedCopyOff(text)).toBe(false);
  });

  it('gives the reason in words of the app, in every language, for as long as any toast', () => {
    const reasons = {
      en: 'Could not copy the snippet. Reason: copying encrypted snippets is turned off in the settings.',
      uk: 'Не вдалося скопіювати сніпет. Причина: копіювання зашифрованих сніпетів вимкнено в налаштуваннях.',
      de: 'Das Snippet ließ sich nicht kopieren. Grund: Das Kopieren verschlüsselter Snippets ist in den Einstellungen ausgeschaltet.',
    };
    for (const lang of ['en', 'uk', 'de'] as const) {
      const tf = translations[lang];
      expect(failureMessage(tf.snippetCopyFailed, ENCRYPTED_COPY_OFF, tf)).toBe(reasons[lang]);
      expect(failureToast(tf.snippetCopyFailed, ENCRYPTED_COPY_OFF, tf)).toEqual({
        message: reasons[lang],
        duration: undefined,
      });
    }
  });

  it('has the notice of the main window in every language, with Shift+Enter and the way to the setting', () => {
    const words = {
      en: ['Shift+Enter', 'Ctrl+Comma', 'Clipboard'],
      uk: ['Shift+Enter', 'Ctrl+кома', 'Буфер обміну'],
      de: ['Umschalt+Enter', 'Strg+Komma', 'Zwischenablage'],
    };
    for (const lang of ['en', 'uk', 'de'] as const) {
      const notice = translations[lang].encryptedCopyOff;
      for (const word of words[lang]) expect(notice).toContain(word);
      // Said in words: screen readers skip a bare comma.
      expect(notice).not.toContain('+,');
    }
  });
});

// TASK-59: the failures of a paste, the fixed texts of src-tauri/src/paste.rs.
describe('failures of a paste', () => {
  it('knows the exact texts of the backend', () => {
    expect(PASTE_TARGET_ELEVATED).toBe(
      'The program runs as administrator and takes no keys from QuickSnippets',
    );
    expect(PASTE_NOT_READ).toBe('The program did not take the pasted text');
    expect(PASTE_NOT_RESTORED).toBe('The clipboard could not be put back after the paste');
    expect(PASTE_NO_ANSWER).toBe('The paste did not finish');
  });

  it('gives the reason in words of the app, in every language, for as long as any toast', () => {
    const reasons = {
      en: [
        'Could not type the snippet. Reason: the program runs as administrator, so Windows does not let QuickSnippets press keys in it.',
        'Could not type the snippet. Reason: the program did not take the pasted text within 2 seconds.',
        'Could not type the snippet. Reason: what the clipboard held before could not be put back after the paste.',
        'Could not type the snippet. Reason: the paste did not finish in time.',
      ],
      uk: [
        'Не вдалося надрукувати сніпет. Причина: програма працює від імені адміністратора, тож Windows не дає QuickSnippets натискати в ній клавіші.',
        'Не вдалося надрукувати сніпет. Причина: програма не взяла вставлений текст за 2 секунди.',
        'Не вдалося надрукувати сніпет. Причина: після вставки не вдалося повернути в буфер обміну те, що в ньому було.',
        'Не вдалося надрукувати сніпет. Причина: вставка не завершилася вчасно.',
      ],
      de: [
        'Das Snippet ließ sich nicht automatisch tippen. Grund: Das Programm läuft als Administrator, daher lässt Windows QuickSnippets darin keine Tasten drücken.',
        'Das Snippet ließ sich nicht automatisch tippen. Grund: Das Programm hat den eingefügten Text nicht innerhalb von 2 Sekunden übernommen.',
        'Das Snippet ließ sich nicht automatisch tippen. Grund: Der vorherige Inhalt der Zwischenablage ließ sich nach dem Einfügen nicht wiederherstellen.',
        'Das Snippet ließ sich nicht automatisch tippen. Grund: Das Einfügen wurde nicht rechtzeitig fertig.',
      ],
    };
    const failures = [PASTE_TARGET_ELEVATED, PASTE_NOT_READ, PASTE_NOT_RESTORED, PASTE_NO_ANSWER];
    for (const lang of ['en', 'uk', 'de'] as const) {
      const tf = translations[lang];
      expect(failures.map((f) => failureMessage(tf.snippetAutotypeFailed, f, tf))).toEqual(reasons[lang]);
      for (const failure of failures) {
        expect(failureToast(tf.snippetAutotypeFailed, failure, tf).duration).toBeUndefined();
      }
    }
  });

  it('keeps any other text of the backend as it is, a paste error of Ctrl+V too', () => {
    const tf = translations.en;
    expect(
      failureMessage(tf.snippetAutotypeFailed, 'Ctrl+V could not be pressed (0 of 4 key events sent): Access is denied. (os error 5)', tf),
    ).toBe('Could not type the snippet. Reason: Ctrl+V could not be pressed (0 of 4 key events sent): Access is denied. (os error 5).');
    expect(failureMessage(tf.snippetAutotypeFailed, `${PASTE_NOT_READ}.`, tf)).toBe(
      'Could not type the snippet. Reason: The program did not take the pasted text.',
    );
  });
});

// TASK-62: Ctrl+Shift+Enter, the fixed texts of src-tauri/src/autotype.rs and commands.rs.
describe('auto-type, then Enter', () => {
  it('knows the exact texts of the backend', () => {
    expect(KEYS_HELD).toBe('Shift, Ctrl, Alt or the Windows key stayed down');
    expect(TARGET_CHANGED).toBe('The keyboard moved to another window or field before Enter');
    expect(MULTI_LINE).toBe('The snippet has more than one line');
    expect(isMultiLine(MULTI_LINE)).toBe(true);
    expect(isMultiLine(`${MULTI_LINE}.`)).toBe(false);
    expect(isMultiLine('database is locked')).toBe(false);
  });

  it('gives the reasons for a left-out Enter in words of the app, in every language, as long as any toast', () => {
    const reasons = {
      en: [
        'Could not type the snippet and press Enter. Reason: Shift, Ctrl, Alt or the Windows key was still held after 2 seconds.',
        'Could not type the snippet and press Enter. Reason: the keyboard moved to another window or field before Enter, so Enter was not pressed.',
      ],
      uk: [
        'Не вдалося надрукувати сніпет і натиснути Enter. Причина: Shift, Ctrl, Alt або клавішу Windows не відпустили за 2 секунди.',
        'Не вдалося надрукувати сніпет і натиснути Enter. Причина: клавіатура перейшла до іншого вікна чи поля ще до Enter, тож Enter не натиснуто.',
      ],
      de: [
        'Das Snippet konnte nicht automatisch getippt und mit Enter abgeschlossen werden. Grund: Umschalt, Strg, Alt oder die Windows-Taste war nach 2 Sekunden noch gedrückt.',
        'Das Snippet konnte nicht automatisch getippt und mit Enter abgeschlossen werden. Grund: Die Tastatur ist vor dem Enter in ein anderes Fenster oder Feld gewechselt, daher wurde Enter nicht gedrückt.',
      ],
    };
    for (const lang of ['en', 'uk', 'de'] as const) {
      const tf = translations[lang];
      const frame = tf.snippetAutotypeEnterFailed;
      expect([KEYS_HELD, TARGET_CHANGED].map((f) => failureMessage(frame, f, tf))).toEqual(reasons[lang]);
      expect(failureToast(frame, KEYS_HELD, tf).duration).toBeUndefined();
      // A paste of Ctrl+Shift+Enter fails as any paste.
      expect(failureMessage(frame, PASTE_NOT_READ, tf)).toBe(frame(tf.pasteNotRead));
    }
  });

  it('a snippet of several lines gets the notice alone, with Shift+Enter, in every language', () => {
    const words = {
      en: ['Ctrl+Shift+Enter', 'Shift+Enter'],
      uk: ['Ctrl+Shift+Enter', 'Shift+Enter'],
      de: ['Strg+Umschalt+Enter', 'Umschalt+Enter'],
    };
    for (const lang of ['en', 'uk', 'de'] as const) {
      const tf = translations[lang];
      expect(failureMessage(tf.snippetAutotypeEnterFailed, MULTI_LINE, tf)).toBe(tf.autotypeEnterMultiLine);
      for (const word of words[lang]) expect(tf.autotypeEnterMultiLine).toContain(word);
    }
  });
});

// TASK-42: the toast of a failed action in the main window.
describe('failureToast', () => {
  const tf = translations.en;

  it.each([
    ['a locked database', 'database is locked', 'Could not copy the snippet. Reason: database is locked.'],
    ['a snippet no longer in the database', 'Query returned no rows', 'Could not copy the snippet. Reason: Query returned no rows.'],
    [
      'a clipboard held by another program',
      'The native clipboard is not accessible due to being held by another party.',
      'Could not copy the snippet. Reason: The native clipboard is not accessible due to being held by another party.',
    ],
  ])('%s: what failed, with the reason as it is, as long as any toast', (_, failure, message) => {
    expect(failureToast(tf.snippetCopyFailed, failure, tf)).toEqual({ message, duration: undefined });
  });

  it('damage: in words of the app, and longer, for the advice', () => {
    expect(failureToast(tf.snippetOpenFailed, DATABASE_DAMAGED, tf)).toEqual({
      message: failureMessage(tf.snippetOpenFailed, DATABASE_DAMAGED, tf),
      duration: DAMAGE_TOAST_MS,
    });
    expect(failureToast(tf.snippetAutotypeFailed, SNIPPET_DAMAGED, tf)).toEqual({
      message: 'Could not type the snippet. Reason: this snippet is damaged and cannot be read.',
      duration: DAMAGE_TOAST_MS,
    });
  });

  it('every frame of the main window, in every language, starts with what failed and takes the reason', () => {
    const starts = {
      en: [
        'Could not copy',
        'Could not type',
        'Could not type the snippet and press Enter',
        'Could not open the snippet',
        'Could not open the settings',
      ],
      uk: [
        'Не вдалося скопіювати',
        'Не вдалося надрукувати',
        'Не вдалося надрукувати сніпет і натиснути Enter',
        'Не вдалося відкрити сніпет',
        'Не вдалося відкрити налаштування',
      ],
      de: [
        'Das Snippet ließ sich nicht kopieren',
        'Das Snippet ließ sich nicht automatisch tippen',
        'Das Snippet konnte nicht automatisch getippt und mit Enter abgeschlossen werden',
        'Das Snippet ließ sich nicht öffnen',
        'Die Einstellungen ließen sich nicht öffnen',
      ],
    };
    for (const lang of ['en', 'uk', 'de'] as const) {
      const t = translations[lang];
      const frames = [
        t.snippetCopyFailed,
        t.snippetAutotypeFailed,
        t.snippetAutotypeEnterFailed,
        t.snippetOpenFailed,
        t.settingsOpenFailed,
      ];
      frames.forEach((frame, i) => {
        const message = frame('REASON.');
        expect(message.startsWith(starts[lang][i])).toBe(true);
        expect(message.endsWith('REASON.')).toBe(true);
      });
    }
  });
});
