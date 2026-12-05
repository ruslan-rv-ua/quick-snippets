import React, {
  useState,
  useEffect,
  useRef,
  useCallback,
} from 'react';
import { ModalOverlay } from './ModalOverlay';
import { FieldError } from './FieldError';
import { useLanguage } from '../hooks/useLanguage';
import { useModalKeyboard } from '../hooks/useModalKeyboard';
import { activateSnippet, autotypeSnippet, autotypeSnippetThenEnter } from '../hooks/useIpc';
import { failureMessage, ipcErrorToString, isWrongPassword } from '../utils/errors';
import type { TranslationMap } from '../i18n/translations';

/**
 * What the password is for: Enter copies, Shift+Enter types, Ctrl+Shift+Enter types and then
 * presses Enter (TASK-62). Also the key of the button's text.
 */
export type PasswordAction = 'copy' | 'autotype' | 'autotypeEnter';

/** The backend command of each action. */
const ACTION_CALLS: Record<PasswordAction, (id: number, password: string) => Promise<void>> = {
  copy: activateSnippet,
  autotype: autotypeSnippet,
  autotypeEnter: autotypeSnippetThenEnter,
};

/** What failed, for a failure of each action other than a wrong password. */
function failureFrame(action: PasswordAction, tf: TranslationMap): (reason: string) => string {
  switch (action) {
    case 'copy':
      return tf.snippetCopyFailed;
    case 'autotype':
      return tf.snippetAutotypeFailed;
    case 'autotypeEnter':
      return tf.snippetAutotypeEnterFailed;
  }
}

export interface PasswordModalProps {
  isOpen: boolean;
  onClose: () => void;
  snippetId: number;
  snippetTitle: string;
  onSuccess: () => void;
  action?: PasswordAction;
}

export function PasswordModal({
  isOpen,
  onClose,
  snippetId,
  snippetTitle,
  onSuccess,
  action = 'copy',
}: PasswordModalProps): React.ReactElement | null {
  const { t, tf } = useLanguage();
  const pwdRef = useRef<HTMLInputElement>(null);
  // Guards against a second submit while decryption runs; a ref, so the check
  // never sees a stale `loading` value captured by an older callback.
  const busyRef = useRef(false);

  const [password, setPassword] = useState('');
  const [errorMsg, setErrorMsg] = useState('');
  // The backend's error of the last attempt when it is not a wrong password (for example a
  // locked database): shown above the buttons, the password stays in the field.
  const [failure, setFailure] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (isOpen) {
      busyRef.current = false;
      setPassword('');
      setErrorMsg('');
      setFailure(null);
      setLoading(false);
      setTimeout(() => pwdRef.current?.focus(), 10);
    }
  }, [isOpen]);

  const handleSubmit = useCallback(async () => {
    if (busyRef.current) return;
    setFailure(null);
    if (!password) {
      setErrorMsg(t('enterPassword'));
      setTimeout(() => pwdRef.current?.focus(), 10);
      return;
    }
    busyRef.current = true;
    setLoading(true);
    // Empty the live region first, so the same message is announced again next time.
    setErrorMsg('');
    try {
      await ACTION_CALLS[action](snippetId, password);
      setLoading(false);
      onSuccess();
      onClose();
    } catch (err: unknown) {
      setLoading(false);
      const msg = ipcErrorToString(err);
      if (isWrongPassword(msg)) {
        setPassword('');
        setErrorMsg(t('wrongPassword'));
        // Focus stays in the field (it is never disabled); this only matters when the
        // password was submitted with the button.
        setTimeout(() => pwdRef.current?.focus(), 10);
      } else {
        // Not the password's fault (for example a locked database, a busy clipboard, or a
        // snippet of several lines for Ctrl+Shift+Enter): the password stays, so Enter tries
        // again, and the field is not marked invalid. Focus goes to the field before the message
        // is set, so the screen reader reads the message once.
        pwdRef.current?.focus();
        setFailure(msg);
      }
    } finally {
      busyRef.current = false;
    }
  }, [password, snippetId, onSuccess, onClose, t, action]);

  const handleEscape = useCallback(() => {
    setPassword('');
    onClose();
  }, [onClose]);

  useModalKeyboard(isOpen, { onEscape: handleEscape });

  if (!isOpen) return null;

  return (
    <ModalOverlay isOpen={isOpen} onClose={onClose} titleId="pwd-modal-title">
      <h2 id="pwd-modal-title">{t('enterPassword')}</h2>

      <div className="modal-snippet-name">
        {snippetTitle}
      </div>

      <div className="form-field">
        <label htmlFor="pwd-input">{t('passwordLabel')}</label>
        {/* Never disabled: a disabled field drops focus, and NVDA then says
            "unavailable" and re-reads the whole dialog. */}
        <input
          ref={pwdRef}
          id="pwd-input"
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') {
              e.preventDefault();
              void handleSubmit();
            }
          }}
          aria-invalid={!!errorMsg ? 'true' : undefined}
          // No aria-describedby to pwd-error: the live region below announces the message,
          // and a description change on the focused field made NVDA say it a second time.
        />
        {/* Always rendered, empty until an error: screen readers announce text changes
            in an existing live region. A newly inserted role="alert" was read by NVDA
            as just "alert", without its text, because the app root has role="application". */}
        <span
          id="pwd-error"
          aria-live="assertive"
          aria-atomic="true"
          className="field-error"
        >
          {errorMsg}
        </span>
      </div>

      {loading && (
        <p style={{ color: 'var(--color-text-muted)', fontSize: '13px' }}>
          {t('decrypting')}
        </p>
      )}

      <FieldError
        id="pwd-failure"
        message={
          failure === null
            ? undefined
            : failureMessage(failureFrame(action, tf), failure, tf)
        }
      />

      <div className="modal-actions">
        {/* aria-disabled instead of disabled: the buttons keep focus while decrypting. */}
        <button
          type="button"
          className="btn-secondary"
          aria-disabled={loading || undefined}
          onClick={() => { if (!busyRef.current) onClose(); }}
        >
          {t('cancel')}
        </button>
        <button
          type="button"
          className="btn-primary"
          aria-disabled={loading || undefined}
          onClick={() => void handleSubmit()}
        >
          {t(action)}
        </button>
      </div>
    </ModalOverlay>
  );
}
