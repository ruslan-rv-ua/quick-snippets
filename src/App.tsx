import React, { useEffect, useState, useCallback, useRef } from 'react';

import { useAppModals } from './hooks/useAppModals';
import { useWindowHiding } from './hooks/useWindowHiding';

import { ThemeProvider } from './contexts/ThemeContext';
import { LanguageProvider } from './contexts/LanguageContext';
import { useLanguage } from './hooks/useLanguage';
import { useSearchLogic } from './hooks/useSearchLogic';
import { useToast } from './hooks/useToast';
import { useKeyboard } from './hooks/useKeyboard';
import {
  activateSnippet,
  autotypeSnippet,
  autotypeSnippetThenEnter,
  getPendingNotification,
  cancelClose,
  frontendReady,
  getSettings,
  updateSettings,
} from './hooks/useIpc';

import { SearchBox } from './components/SearchBox';
import type { SearchBoxHandle } from './components/SearchBox';
import { SnippetList } from './components/SnippetList';
import { CreateSnippetModal } from './components/CreateSnippetModal';
import { EditSnippetModal } from './components/EditSnippetModal';
import { DeleteConfirmModal } from './components/DeleteConfirmModal';
import { PasswordModal } from './components/PasswordModal';
import type { PasswordAction } from './components/PasswordModal';
import { SettingsModal } from './components/SettingsModal';
import { ExitConfirmModal } from './components/ExitConfirmModal';
import { KeyboardHelpModal } from './components/KeyboardHelpModal';
import { ToastContainer } from './components/ToastContainer';

import type { SearchResult } from './types';
import { asSentence, failureToast, ipcErrorToString, isMultiLine } from './utils/errors';
import './styles/theme.css';

function getSortLabelKey(mode: string, direction: string): string {
  const map: Record<string, string> = {
    'created_desc': 'sortCreatedDesc',
    'created_asc': 'sortCreatedAsc',
    'modified_desc': 'sortModifiedDesc',
    'modified_asc': 'sortModifiedAsc',
    'alphabetical_asc': 'sortAlphaAsc',
    'alphabetical_desc': 'sortAlphaDesc',
    'last_used_desc': 'sortLastUsedDesc',
    'last_used_asc': 'sortLastUsedAsc',
  };
  return map[`${mode}_${direction}`] ?? 'sortModifiedDesc';
}

const DEFAULT_DIRECTIONS: Record<string, string> = {
  created: 'desc',
  modified: 'desc',
  alphabetical: 'asc',
  last_used: 'desc',
};

/**
 * How long a notice with advice to be read stays, as a notice about damage does: copying
 * encrypted snippets is turned off, or Ctrl+Shift+Enter refused a snippet of several lines.
 */
const ADVICE_TOAST_MS = 8000;

/**
 * Main application component (inside theme/language providers).
 *
 * ## State Management
 *
 * - Snippets list & search: useSearchLogic() hook
 * - Modal dialogs: useModalState() hook
 * - Window events (blur/show): useWindowEvents() hook
 * - Keyboard shortcuts: useKeyboard() hook
 *
 * ## Key Behaviors
 *
 * - Search is debounced (100ms) to reduce Rust backend load
 * - Blur (window loses focus) → hide + partial reset (clear password modal, keep other modals)
 * - Exit dialog confirmation → blur does NOT hide (so user can click Cancel)
 * - Search input auto-focus when modals close
 *
 * ## Future Improvements
 *
 * Consider splitting into sub-hooks to reduce component complexity:
 * - useSearchLogic() — search debouncing, IPC calls
 * - useAppModals() — modal state + all handlers
 * - useWindowHiding() — hide/reset logic
 */
function AppInner(): React.ReactElement {
  const { t, tf } = useLanguage();
  const { toasts, addToast, removeToast } = useToast();

  const [sortMode, setSortMode] = useState('modified');
  const [sortDirection, setSortDirection] = useState('desc');

  const {
    query,
    setQuery,
    snippets,
    listQuery,
    listDamaged,
    activeIndex,
    setActiveIndex,
    listFocused,
    setListFocused,
    setRefreshTick,
    reload,
    reset,
  } = useSearchLogic({ sortMode, sortDirection });

  const searchRef = useRef<SearchBoxHandle>(null);
  // What the password dialog does with the password: copy, type, or type and press Enter.
  const [passwordAction, setPasswordAction] = useState<PasswordAction>('copy');

  // ── Tell the backend when the page is ready to be seen ────────────────
  // The window is created hidden, and without "Start in tray" the backend shows it only after
  // this. Answers come back in the order the requests were sent. The first reload ends after
  // everything requested on mount (theme, language, sort order) has been answered; the second
  // one loads the list with the sort order those answers brought. The window then appears
  // complete: no theme switch and no list in another order a moment later.
  useEffect(() => {
    reload()
      .then(() => reload())
      .then(() => frontendReady())
      .catch(() => void 0);
  }, [reload]);

  // ── Nothing is marked as selected before the window is first shown ───────
  // A screen reader in the search box reads the first snippet only when it becomes the
  // selected one. The first list is loaded, and its first snippet selected, while the window
  // is still hidden after the start; marked as selected then, it would not become selected
  // when the window is shown, and nothing would be read. So the mark appears with the first
  // show, as it does on every later show (hiding clears the selection).
  const [shownOnce, setShownOnce] = useState(false);
  const markedIndex = shownOnce ? activeIndex : -1;
  // Each show of the window (see SnippetList: the notice about a damaged database).
  const [shownCount, setShownCount] = useState(0);

  // ── Pending notification on startup ──────────────────────────────────
  useEffect(() => {
    getPendingNotification()
      .then((msg) => {
        if (msg && typeof msg === 'string') addToast(msg, 'warning', 5000);
      })
      .catch(() => void 0);
  }, [addToast]);

  // ── Load sort settings on mount ────────────────────────────────────
  useEffect(() => {
    getSettings()
      .then((s) => {
        setSortMode(s.sort_mode || 'modified');
        setSortDirection(s.sort_direction || 'desc');
      })
      .catch(() => void 0);
  }, []);

  const {
    showCreate, setShowCreate,
    showEdit, setShowEdit,
    showDelete, setShowDelete,
    showPassword, setShowPassword,
    showSettings, setShowSettings,
    showExit, setShowExit,
    showHelp, setShowHelp,
    editSnippet,
    deleteId,
    deleteTitle,
    passwordSnippet, setPasswordSnippet,
    anyModalOpen,
    closeAll,
    openEdit,
    openDelete,
  } = useAppModals({
    snippets,
    activeIndex,
    addToast,
  });

  // ── Full reset + hide window ──────────────────────────────────────────
  const { hideWindow } = useWindowHiding({
    reset,
    closeAll,
    anyModalOpen,
    query,
    searchRef,
    setRefreshTick,
    setQuery,
    setActiveIndex,
    setListFocused,
    setShowPassword,
    setShowCreate,
    setShowSettings,
    setShowExit,
    setPasswordAction,
    onWindowShown: () => {
      setShownOnce(true);
      setShownCount((n) => n + 1);
    },
  });

  // A failure of copying or typing a plain snippet: what failed, in the language of the app, and
  // the reason the database or Windows gives, as it is (damage in words of the app). A typing
  // failure after the backend has hidden the window lands in the hidden window: the backend then
  // plays the Windows error sound (TASK-42).
  const showActionError = useCallback(
    (err: unknown, frame: (reason: string) => string) => {
      const { message, duration } = failureToast(frame, ipcErrorToString(err), tf);
      addToast(message, 'error', duration);
    },
    [addToast, tf],
  );

  // ── Snippet activation ────────────────────────────────────────────────
  // Enter, or a click. An encrypted snippet is copied only while "Allow copying encrypted
  // snippets" is on (TASK-60). The setting is read at each press, as the backend has it, so it is
  // never out of date; the backend refuses such a copy too. While it is off, no password is asked
  // and nothing is copied: a notice without a button (a toast, read once by screen readers) says
  // what to do instead, and the window stays, so Shift+Enter can follow at once.
  const handleActivate = useCallback(
    (snippet: SearchResult) => {
      if (snippet.is_encrypted) {
        getSettings()
          .then((s) => {
            if (s.allow_encrypted_copy === true) {
              setPasswordAction('copy');
              setPasswordSnippet(snippet);
              setShowPassword(true);
            } else {
              addToast(t('encryptedCopyOff'), 'info', ADVICE_TOAST_MS);
            }
          })
          .catch((err: unknown) => showActionError(err, tf.snippetCopyFailed));
      } else {
        activateSnippet(snippet.id, '')
          .then(() => {
            addToast(t('copySuccess'), 'success');
            hideWindow();
          })
          .catch((err: unknown) => showActionError(err, tf.snippetCopyFailed));
      }
    },
    [t, tf, addToast, hideWindow, setPasswordSnippet, setShowPassword, showActionError],
  );

  // ── Snippet auto-type ──────────────────────────────────────────────────
  const handleAutotype = useCallback(
    (snippet: SearchResult) => {
      if (snippet.is_encrypted) {
        setPasswordAction('autotype');
        setPasswordSnippet(snippet);
        setShowPassword(true);
      } else {
        autotypeSnippet(snippet.id, '')
          .then(() => {
            addToast(t('autotypeSuccess'), 'success');
            hideWindow();
          })
          .catch((err: unknown) => showActionError(err, tf.snippetAutotypeFailed));
      }
    },
    [t, tf, addToast, hideWindow, setPasswordSnippet, setShowPassword, showActionError],
  );

  // ── Auto-type, then Enter (Ctrl+Shift+Enter, TASK-62) ──────────────────
  // As Shift+Enter, then the backend presses Enter in the program. Only for a snippet of one
  // line, which the backend checks, after decryption: a snippet of several lines is refused before
  // the window hides, and a notice without a button (a toast, read once by screen readers) says
  // to use Shift+Enter. The window stays, so Shift+Enter can follow at once.
  const handleAutotypeEnter = useCallback(
    (snippet: SearchResult) => {
      if (snippet.is_encrypted) {
        setPasswordAction('autotypeEnter');
        setPasswordSnippet(snippet);
        setShowPassword(true);
      } else {
        autotypeSnippetThenEnter(snippet.id, '')
          .then(() => {
            addToast(t('autotypeSuccess'), 'success');
            hideWindow();
          })
          .catch((err: unknown) => {
            if (isMultiLine(ipcErrorToString(err))) {
              addToast(t('autotypeEnterMultiLine'), 'info', ADVICE_TOAST_MS);
            } else {
              showActionError(err, tf.snippetAutotypeEnterFailed);
            }
          });
      }
    },
    [t, tf, addToast, hideWindow, setPasswordSnippet, setShowPassword, showActionError],
  );

  // ── Sort handler ─────────────────────────────────────────────────────
  const handleSort = useCallback(
    (mode: string) => {
      let newDirection: string;
      if (mode === sortMode) {
        newDirection = sortDirection === 'asc' ? 'desc' : 'asc';
      } else {
        newDirection = DEFAULT_DIRECTIONS[mode] ?? 'desc';
      }
      setSortMode(mode);
      setSortDirection(newDirection);
      // The screen reader reads the first snippet of the sorted list.
      setListFocused(true);

      // Persist to settings
      updateSettings({ sort_mode: mode, sort_direction: newDirection }).catch(() => void 0);

      // Toast with translated label
      const labelKey = getSortLabelKey(mode, newDirection);
      const label = tf[labelKey as keyof typeof tf] as string;
      const toastMsg = tf.sortToast(label);
      addToast(toastMsg, 'info', 2000);
    },
    [sortMode, sortDirection, tf, addToast, setListFocused],
  );

  // ── Keyboard shortcuts ────────────────────────────────────────────────
  useKeyboard({
    activeIndex,
    disabled: anyModalOpen,
    onOpenCreate: () => setShowCreate(true),
    onOpenEdit: openEdit,
    onOpenDelete: openDelete,
    onOpenSettings: () => setShowSettings(true),
    onOpenHelp: () => setShowHelp(true),
    onFocusSearch: () => {
      setListFocused(false);
      searchRef.current?.focus();
    },
    onSelectFirst: () => setActiveIndex(snippets.length > 0 ? 0 : -1),
    onSelectLast: () => setActiveIndex(snippets.length > 0 ? snippets.length - 1 : -1),
    onSort: handleSort,
  });

  return (
    <div role="application" className="app" tabIndex={-1}>
      <SearchBox
        ref={searchRef}
        value={query}
        onChange={setQuery}
        snippets={snippets}
        activeIndex={markedIndex}
        onActiveIndexChange={setActiveIndex}
        onActivate={handleActivate}
        onAutotype={handleAutotype}
        onAutotypeEnter={handleAutotypeEnter}
        sortLabel={query ? undefined : `\u2195 ${tf[getSortLabelKey(sortMode, sortDirection) as keyof typeof tf] as string}`}
        listFocused={listFocused}
        onListFocusChange={setListFocused}
      />
      <SnippetList
        snippets={snippets}
        activeIndex={markedIndex}
        query={query}
        listQuery={listQuery}
        damaged={listDamaged}
        shownCount={shownCount}
        onActiveIndexChange={setActiveIndex}
        onActivate={handleActivate}
      />

      {/* After a change the dialogs close only once the list is loaded again (they await
          onSuccess): focus then comes back once, to the snippet selected in the new list. */}
      <CreateSnippetModal
        isOpen={showCreate}
        onClose={() => setShowCreate(false)}
        onSuccess={() => {
          addToast(t('saveSuccess'), 'success');
          return reload();
        }}
      />

      <EditSnippetModal
        isOpen={showEdit}
        onClose={() => setShowEdit(false)}
        snippet={editSnippet}
        onSuccess={() => {
          addToast(t('saveSuccess'), 'success');
          return reload();
        }}
      />

      <DeleteConfirmModal
        isOpen={showDelete}
        onClose={() => setShowDelete(false)}
        snippetTitle={deleteTitle}
        snippetId={deleteId}
        onSuccess={() => {
          addToast(t('deleteSuccess'), 'success');
          return reload();
        }}
      />

      {passwordSnippet && (
        <PasswordModal
          isOpen={showPassword}
          onClose={() => {
            setShowPassword(false);
            setPasswordAction('copy'); // RC-3: reset the action on modal close
          }}
          snippetId={passwordSnippet.id}
          snippetTitle={passwordSnippet.title}
          action={passwordAction}
          onSuccess={() => {
            addToast(t(passwordAction === 'copy' ? 'copySuccess' : 'autotypeSuccess'), 'success');
            hideWindow();
          }}
        />
      )}

      <SettingsModal
        isOpen={showSettings}
        onClose={() => setShowSettings(false)}
        onError={(msg) => addToast(tf.settingsOpenFailed(asSentence(msg)), 'error')}
      />

      <KeyboardHelpModal isOpen={showHelp} onClose={() => setShowHelp(false)} />

      <ExitConfirmModal
        isOpen={showExit}
        onClose={() => {
          setShowExit(false);
          cancelClose().catch(() => void 0);
        }}
      />

      <ToastContainer toasts={toasts} onRemove={removeToast} />
    </div>
  );
}

// ── Root App with providers ───────────────────────────────────────────────

export default function App(): React.ReactElement {
  return (
    <ThemeProvider>
      <LanguageProvider>
        <AppInner />
      </LanguageProvider>
    </ThemeProvider>
  );
}


