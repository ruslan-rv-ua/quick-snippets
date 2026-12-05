import type { TranslationMap } from '../i18n/translations';

/**
 * Converts an unknown IPC error value to a plain string.
 * Tauri IPC errors arrive either as `string` or as objects coerced via String().
 */
export function ipcErrorToString(err: unknown): string {
  return typeof err === 'string' ? err : String(err);
}

/**
 * Ends an error text taken from the backend as a sentence, so that a message can go on after
 * it: "Access is denied. (os error 5)" becomes "Access is denied. (os error 5)."
 */
export function asSentence(text: string): string {
  const trimmed = text.trim();
  return trimmed === '' || /[.!?…]$/.test(trimmed) ? trimmed : `${trimmed}.`;
}

/** `WRONG_PASSWORD` in src-tauri/src/crypto.rs: change the two together. */
export const WRONG_PASSWORD = 'Wrong password';

/**
 * Whether an error of activate_snippet, autotype_snippet or autotype_snippet_then_enter means a
 * wrong password. Any other
 * error (a locked database, damaged content, the clipboard) is not one, whatever its text.
 */
export function isWrongPassword(message: string): boolean {
  return message === WRONG_PASSWORD;
}

/**
 * `DATABASE_DAMAGED` in src-tauri/src/db.rs: change the two together. The backend gives exactly
 * this text when SQLite finds the snippet database damaged.
 */
export const DATABASE_DAMAGED = 'The snippet database is damaged';

/**
 * `SNIPPET_DAMAGED` in src-tauri/src/db.rs: change the two together. One snippet holds values the
 * app never writes (a text that is not UTF-8); the check at start-up does not see that.
 */
export const SNIPPET_DAMAGED = 'This snippet is damaged';

/** Whether a backend error means a damaged snippet database (exact match). */
export function isDatabaseDamaged(message: string): boolean {
  return message === DATABASE_DAMAGED;
}

/** Whether a backend error means one damaged snippet (exact match). */
export function isSnippetDamaged(message: string): boolean {
  return message === SNIPPET_DAMAGED;
}

/** How long a notice about damage stays: it holds a sentence of advice to be read. */
export const DAMAGE_TOAST_MS = 8000;

/**
 * `ENCRYPTED_COPY_OFF` in src-tauri/src/commands.rs: change the two together. The backend's answer
 * to a copy of an encrypted snippet while "Allow copying encrypted snippets" is off (TASK-60).
 */
export const ENCRYPTED_COPY_OFF = 'Copying encrypted snippets is turned off';

/** Whether a backend error means that copying encrypted snippets is turned off (exact match). */
export function isEncryptedCopyOff(message: string): boolean {
  return message === ENCRYPTED_COPY_OFF;
}

/**
 * The failures of a paste of auto-type after the window has hidden (TASK-59): `TARGET_ELEVATED`,
 * `NOT_READ`, `NOT_RESTORED` and `NO_ANSWER` in src-tauri/src/paste.rs; change them together.
 */
export const PASTE_TARGET_ELEVATED =
  'The program runs as administrator and takes no keys from QuickSnippets';
export const PASTE_NOT_READ = 'The program did not take the pasted text';
export const PASTE_NOT_RESTORED = 'The clipboard could not be put back after the paste';
export const PASTE_NO_ANSWER = 'The paste did not finish';

/**
 * The failures of the Enter of Ctrl+Shift+Enter after the window has hidden (TASK-62):
 * `KEYS_HELD` and `TARGET_CHANGED` in src-tauri/src/autotype.rs; change them together.
 */
export const KEYS_HELD = 'Shift, Ctrl, Alt or the Windows key stayed down';
export const TARGET_CHANGED = 'The keyboard moved to another window or field before Enter';

/**
 * `MULTI_LINE` in src-tauri/src/commands.rs: change the two together. Ctrl+Shift+Enter refuses a
 * snippet of more than one line, before the window hides (TASK-62).
 */
export const MULTI_LINE = 'The snippet has more than one line';

/** Whether a backend error means that Ctrl+Shift+Enter refused a snippet of several lines. */
export function isMultiLine(message: string): boolean {
  return message === MULTI_LINE;
}

/**
 * The reason for a failure of auto-type after the window has hidden (a paste, or the Enter of
 * Ctrl+Shift+Enter) in the language of the app; `null` for any other error.
 */
function autotypeFailureReason(message: string, tf: TranslationMap): string | null {
  switch (message) {
    case PASTE_TARGET_ELEVATED:
      return tf.pasteTargetElevated;
    case PASTE_NOT_READ:
      return tf.pasteNotRead;
    case PASTE_NOT_RESTORED:
      return tf.pasteNotRestored;
    case PASTE_NO_ANSWER:
      return tf.pasteNoAnswer;
    case KEYS_HELD:
      return tf.keysHeld;
    case TARGET_CHANGED:
      return tf.targetChanged;
    default:
      return null;
  }
}

/** Either kind of damage. */
export function isDamage(message: string): boolean {
  return isDatabaseDamaged(message) || isSnippetDamaged(message);
}

/**
 * The message for a failure of the backend, built with `frame` (for example
 * `tf.snippetSaveFailed`). Damage, a copy refused because copying encrypted snippets is turned
 * off, and the failures of auto-type after the window has hidden get their reason in the
 * language of the app; a damaged database also gets the advice to restart, whose check at
 * start-up offers to save what can be read. A snippet of several lines refused by
 * Ctrl+Shift+Enter gets its notice alone, as nothing failed. Any other error keeps the backend's
 * own text as the reason.
 */
export function failureMessage(
  frame: (reason: string) => string,
  failure: string,
  tf: TranslationMap,
): string {
  if (isDatabaseDamaged(failure)) return `${frame(tf.databaseDamaged)} ${tf.restartToRepair}`;
  if (isSnippetDamaged(failure)) return frame(tf.snippetDamaged);
  if (isEncryptedCopyOff(failure)) return frame(tf.encryptedCopyOffReason);
  if (isMultiLine(failure)) return tf.autotypeEnterMultiLine;
  return frame(autotypeFailureReason(failure, tf) ?? asSentence(failure));
}

/** A toast: its text and how long it stays (`undefined`: as long as any toast). */
export interface FailureToast {
  message: string;
  duration?: number;
}

/**
 * The toast for an action of the main window that failed (copying, typing, opening a snippet for
 * editing): what failed in the language of the app, and the reason as `failureMessage` gives it.
 * It stays as long as any toast; a notice about damage stays longer, as it holds advice.
 */
export function failureToast(
  frame: (reason: string) => string,
  failure: string,
  tf: TranslationMap,
): FailureToast {
  return {
    message: failureMessage(frame, failure, tf),
    duration: isDamage(failure) ? DAMAGE_TOAST_MS : undefined,
  };
}

/** Content over its size limit, as the backend reports it. */
export interface ContentTooLong {
  /** Size of the text in bytes of UTF-8. */
  size: number;
  /** Most that can be saved, in bytes of UTF-8. */
  max: number;
  /** The limit is the lower one of encrypted snippets. */
  encrypted: boolean;
}

/** The text of `content_too_long` in src-tauri/src/commands.rs: change the two together. */
const CONTENT_TOO_LONG =
  /^Content too long( for an encrypted snippet)? \((\d+) bytes, max (\d+) bytes\)$/;

/**
 * Reads the size and the limit from a "content too long" error of the backend,
 * so that the dialogs can say it in the user's language. `null` for any other error.
 */
export function parseContentTooLong(message: string): ContentTooLong | null {
  const match = CONTENT_TOO_LONG.exec(message);
  if (!match) return null;
  return {
    size: Number(match[2]),
    max: Number(match[3]),
    encrypted: match[1] !== undefined,
  };
}

/** The text of `check_title` in src-tauri/src/commands.rs: change the two together. */
const TITLE_LENGTH = /^Title must be \d+ to \d+ characters \((\d+) characters\)$/;

/**
 * Reads the number of characters from a "title out of its limits" error of the backend,
 * so that the dialogs can say it in the user's language. `null` for any other error.
 */
export function parseTitleLength(message: string): number | null {
  const match = TITLE_LENGTH.exec(message);
  return match ? Number(match[1]) : null;
}
