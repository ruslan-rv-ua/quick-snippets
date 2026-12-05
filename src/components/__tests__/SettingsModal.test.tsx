import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, screen, fireEvent, waitFor, within } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { act } from 'react';
import { SettingsModal } from '../SettingsModal';
import { LanguageProvider } from '../../contexts/LanguageContext';
import { ThemeProvider } from '../../contexts/ThemeContext';
import { translations } from '../../i18n/translations';
import { settle } from '../../test/settle';
import type { Settings } from '../../types';

const mockInvoke = vi.mocked(invoke);

const defaultSettings: Settings = {
  theme: 'dark',
  start_in_tray: false,
  autostart: false,
  confirm_on_close: true,
  language: 'en',
  window_state: { x: 120, y: 80, width: 700, height: 540 },
  autotype_delay_ms: 1,
  autotype_method: 'type',
  sort_mode: 'alphabetical',
  sort_direction: 'asc',
  clear_clipboard_after_secs: 60,
  allow_encrypted_copy: false,
};

/**
 * A backend in memory: get_settings returns the stored settings and
 * save_settings replaces them. Returns every settings object sent to save_settings.
 *
 * With `refuseAutostart`, Windows refuses every change of "Start with Windows", and the
 * backend answers as save_settings_inner in commands.rs does: that setting keeps its stored
 * value, the rest is saved, and the result names the failed change.
 *
 * While `writeError` is set, the settings file cannot be written: save_settings fails with
 * that error and stores nothing, as save_settings_inner does when the write fails.
 */
let writeError: string | null = null;

function mockBackend(
  initial: Partial<Settings> = {},
  systemLanguage = 'en',
  refuseAutostart = false,
): Settings[] {
  let stored: Settings = { ...defaultSettings, ...initial };
  const saved: Settings[] = [];
  mockInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === 'get_settings') return { ...stored };
    if (cmd === 'get_system_language') return systemLanguage;
    if (cmd === 'save_settings') {
      const sent = (args as { settings: Settings }).settings;
      saved.push(sent);
      if (writeError !== null) throw writeError;
      if (refuseAutostart && sent.autostart !== stored.autostart) {
        const failed = sent.autostart ? 'cannot_turn_on' : 'cannot_turn_off';
        stored = { ...sent, autostart: stored.autostart };
        return { autostart_error: failed };
      }
      stored = sent;
      return { autostart_error: null };
    }
    return undefined;
  });
  return saved;
}

function Harness({
  open,
  onClose,
  onError,
}: {
  open: boolean;
  onClose: () => void;
  onError?: (msg: string) => void;
}) {
  return (
    <ThemeProvider>
      <LanguageProvider>
        <SettingsModal isOpen={open} onClose={onClose} onError={onError} />
      </LanguageProvider>
    </ThemeProvider>
  );
}

/**
 * Renders the app's providers, lets them load the saved theme and language
 * (as at app start), then opens the dialog, like Ctrl+, does. Returns once the
 * dialog has read the settings and set its first focus and its Escape and
 * Ctrl+Enter handlers (see settle).
 */
async function openSettings(
  initial: Partial<Settings> = {},
  systemLanguage = 'en',
  refuseAutostart = false,
) {
  const saved = mockBackend(initial, systemLanguage, refuseAutostart);
  const onClose = vi.fn();
  const onError = vi.fn();
  const utils = render(<Harness open={false} onClose={onClose} onError={onError} />);
  await settle();
  utils.rerender(<Harness open={true} onClose={onClose} onError={onError} />);
  await settle();
  const dialog = screen.getByRole('dialog');
  return { ...utils, dialog, saved, onClose, onError };
}

const isLight = () => document.documentElement.classList.contains('theme-light');

/** The label of "Clear the clipboard after copying an encrypted snippet", in English and German. */
const CLEAR_LABEL = translations.en.clearClipboardLabel;
const CLEAR_LABEL_DE = translations.de.clearClipboardLabel;
const clearList = (name = CLEAR_LABEL) =>
  screen.getByRole('combobox', { name }) as HTMLSelectElement;
/** The check box "Allow copying encrypted snippets" (TASK-60). */
const COPY_LABEL = translations.en.allowEncryptedCopyLabel;
const copyBox = (name = COPY_LABEL) => screen.getByRole('checkbox', { name }) as HTMLInputElement;
/** The list "Auto-type method" (TASK-59). */
const methodList = (name = translations.en.autotypeMethodLabel) =>
  screen.getByRole('combobox', { name }) as HTMLSelectElement;

describe('SettingsModal', () => {
  beforeEach(() => {
    mockInvoke.mockReset();
    writeError = null;
  });

  afterEach(() => {
    document.documentElement.classList.remove('theme-light');
    document.documentElement.lang = '';
  });

  // ── Opening ─────────────────────────────────────────────────────────────

  it('shows nothing until the settings are loaded, then the dialog', async () => {
    const pending: Array<(s: Settings) => void> = [];
    mockInvoke.mockImplementation(() => new Promise<Settings>((r) => { pending.push(r); }));
    render(<Harness open={true} onClose={vi.fn()} />);
    await act(async () => {});
    expect(screen.queryByRole('dialog')).toBeNull();
    await act(async () => { pending.forEach((resolve) => resolve(defaultSettings)); });
    expect(await screen.findByRole('dialog', { name: 'Settings' })).toBeInTheDocument();
  });

  it('puts the focus on the theme list when it opens', async () => {
    await openSettings();
    expect(document.activeElement).toBe(screen.getByRole('combobox', { name: 'Theme' }));
  });

  it('is described by the app version, so screen readers read it after the title', async () => {
    const { dialog } = await openSettings();
    expect(dialog).toHaveAccessibleDescription('QuickSnippets version 0.1.2');
  });

  it('has no description when the version is unknown', async () => {
    vi.mocked(getVersion).mockRejectedValueOnce(new Error('no version'));
    const { dialog } = await openSettings();
    expect(dialog).not.toHaveAttribute('aria-describedby');
    expect(screen.queryByText(/QuickSnippets version/)).toBeNull();
  });

  it('reports a load error and closes', async () => {
    mockInvoke.mockRejectedValue('settings are broken');
    const onClose = vi.fn();
    const onError = vi.fn();
    render(<Harness open={true} onClose={onClose} onError={onError} />);
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(onError).toHaveBeenCalledWith('settings are broken');
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  // ── Structure ───────────────────────────────────────────────────────────

  it('has four named groups in order', async () => {
    await openSettings();
    const names = screen.getAllByRole('group').map((g) => g.querySelector('legend')?.textContent);
    expect(names).toEqual(['Appearance and language', 'Startup and closing', 'Clipboard', 'Auto-type']);
  });

  it('puts each control in its group, with its label and role', async () => {
    await openSettings();
    const appearance = screen.getByRole('group', { name: 'Appearance and language' });
    expect(within(appearance).getByRole('combobox', { name: 'Theme' })).toBeInTheDocument();
    expect(within(appearance).getByRole('combobox', { name: 'Language' })).toBeInTheDocument();

    const startup = screen.getByRole('group', { name: 'Startup and closing' });
    expect(within(startup).getByRole('checkbox', { name: 'Start with Windows' })).toBeInTheDocument();
    expect(within(startup).getByRole('checkbox', { name: 'Start minimized to the tray' })).toBeInTheDocument();
    expect(within(startup).getByRole('checkbox', { name: 'Ask before closing the app' })).toBeInTheDocument();

    const clipboard = screen.getByRole('group', { name: 'Clipboard' });
    expect(within(clipboard).getByRole('checkbox', { name: 'Allow copying encrypted snippets' })).toBeInTheDocument();
    expect(within(clipboard).getByRole('combobox', { name: CLEAR_LABEL })).toBeInTheDocument();

    const autotype = screen.getByRole('group', { name: 'Auto-type' });
    expect(within(autotype).getByRole('combobox', { name: 'Auto-type method' })).toBeInTheDocument();
    expect(within(autotype).getByRole('spinbutton', { name: 'Delay between characters, ms' })).toBeInTheDocument();
  });

  it('lists the controls in Tab order: groups top to bottom, then Cancel and Save', async () => {
    const { dialog } = await openSettings();
    const order = Array.from(
      dialog.querySelectorAll<HTMLElement>('select, input, button'),
    ).map((el) => el.id);
    expect(order).toEqual([
      'settings-theme',
      'settings-lang',
      'settings-autostart',
      'settings-tray',
      'settings-confirm',
      'settings-allow-encrypted-copy',
      'settings-clear-clipboard',
      'settings-autotype-method',
      'settings-autotype-delay',
      'settings-cancel',
      'settings-save',
    ]);
    expect(dialog.querySelector('[tabindex]:not([tabindex="-1"])')).toBeNull();
  });

  it('links each hint to its setting, so it is read with the setting', async () => {
    await openSettings();
    expect(screen.getByRole('checkbox', { name: 'Start with Windows' }))
      .toHaveAccessibleDescription('Takes effect the next time you sign in to Windows.');
    expect(screen.getByRole('checkbox', { name: 'Start minimized to the tray' }))
      .toHaveAccessibleDescription('Takes effect at the next start. Open the window with Ctrl+Alt+Space.');
    expect(screen.getByRole('checkbox', { name: 'Ask before closing the app' }))
      .toHaveAccessibleDescription("Applies to Alt+F4 and the window's close button.");
    expect(copyBox()).toHaveAccessibleDescription(
      'With this on, Enter copies the decrypted text to the clipboard, where other programs can read it until it is cleared. While it is off, Shift+Enter types encrypted snippets without the clipboard, whatever the auto-type method.',
    );
    expect(clearList()).toHaveAccessibleDescription(
      'Applies to encrypted snippets copied with Enter, so only while copying them is allowed. Anything you copy in the meantime is left alone.',
    );
    expect(methodList()).toHaveAccessibleDescription(
      'Pasting is instant and keeps the text exactly as it is; the clipboard then gets back what it held. Encrypted snippets are pasted only while copying them is allowed (Clipboard group), otherwise typed.',
    );
    expect(screen.getByRole('spinbutton', { name: 'Delay between characters, ms' }))
      .toHaveAccessibleDescription('For typing character by character. 0 is the fastest; if characters go missing, try 10–50.');
    expect(screen.getByRole('combobox', { name: 'Theme' })).not.toHaveAttribute('aria-describedby');
    expect(screen.getByRole('combobox', { name: 'Language' })).not.toHaveAttribute('aria-describedby');
  });

  it('no longer shows a general restart hint', async () => {
    await openSettings();
    expect(screen.queryByText(/after restart/i)).toBeNull();
  });

  it('shows the saved values', async () => {
    await openSettings({
      theme: 'light',
      language: 'de',
      autostart: true,
      start_in_tray: true,
      confirm_on_close: false,
      allow_encrypted_copy: true,
      clear_clipboard_after_secs: 300,
      autotype_method: 'paste',
      autotype_delay_ms: 30,
    });
    // The dialog is in German now: the saved language is German.
    expect(screen.getByRole('combobox', { name: 'Design' })).toHaveValue('light');
    expect(screen.getByRole('combobox', { name: 'Sprache' })).toHaveValue('de');
    expect(screen.getByRole('checkbox', { name: 'Mit Windows starten' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Minimiert im Infobereich starten' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Vor dem Beenden nachfragen' })).not.toBeChecked();
    expect(copyBox('Kopieren verschlüsselter Snippets erlauben')).toBeChecked();
    expect(clearList(CLEAR_LABEL_DE)).toHaveValue('300');
    expect(methodList('Methode für automatisches Tippen')).toHaveValue('paste');
    expect(screen.getByRole('spinbutton', { name: 'Verzögerung zwischen Zeichen, ms' })).toHaveValue(30);
  });

  it('labels the language options, with "Same as Windows" first', async () => {
    await openSettings();
    const list = screen.getByRole('combobox', { name: 'Language' }) as HTMLSelectElement;
    expect(Array.from(list.options).map((o) => [o.value, o.text])).toEqual([
      ['', 'Same as Windows'],
      ['en', 'English'],
      ['uk', 'Українська'],
      ['de', 'Deutsch'],
    ]);
  });

  it('shows "Same as Windows" when the saved language is empty', async () => {
    await openSettings({ language: '' });
    expect(screen.getByRole('combobox', { name: 'Language' })).toHaveValue('');
  });

  // ── Preview ─────────────────────────────────────────────────────────────

  it('shows a theme chosen in the list at once, without saving it', async () => {
    const { saved } = await openSettings();
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), { target: { value: 'light' } });
    expect(isLight()).toBe(true);
    expect(saved).toHaveLength(0);
  });

  it('shows a language chosen in the list at once, without saving it', async () => {
    const { saved } = await openSettings();
    fireEvent.change(screen.getByRole('combobox', { name: 'Language' }), { target: { value: 'uk' } });
    expect(screen.getByRole('dialog', { name: 'Налаштування' })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('uk');
    expect(saved).toHaveLength(0);
  });

  it('"Same as Windows" shows the Windows language and keeps the dialog working', async () => {
    await openSettings({ language: 'uk' }, 'en');
    fireEvent.change(screen.getByRole('combobox', { name: 'Мова' }), { target: { value: '' } });
    expect(screen.getByRole('dialog', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Language' })).toHaveValue('');
    expect(document.documentElement.lang).toBe('en');
  });

  it('"Same as Windows" uses the language the backend detects, also German', async () => {
    // The tray menu gets its language from the same backend function.
    await openSettings({ language: 'uk' }, 'de');
    fireEvent.change(screen.getByRole('combobox', { name: 'Мова' }), { target: { value: '' } });
    expect(screen.getByRole('dialog', { name: 'Einstellungen' })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('de');
  });

  // ── Cancel ──────────────────────────────────────────────────────────────

  async function changeEverything() {
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), { target: { value: 'light' } });
    fireEvent.click(screen.getByRole('checkbox', { name: 'Start with Windows' }));
    fireEvent.click(copyBox());
    fireEvent.change(clearList(), { target: { value: '300' } });
    fireEvent.change(screen.getByRole('spinbutton', { name: 'Delay between characters, ms' }), { target: { value: '40' } });
    // Last: the labels turn German.
    fireEvent.change(screen.getByRole('combobox', { name: 'Language' }), { target: { value: 'de' } });
    expect(isLight()).toBe(true);
    expect(document.documentElement.lang).toBe('de');
  }

  it('Cancel brings back the theme and language from before and saves nothing', async () => {
    const { saved, onClose } = await openSettings();
    await changeEverything();
    fireEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(isLight()).toBe(false);
    expect(document.documentElement.lang).toBe('en');
    expect(saved).toHaveLength(0);
  });

  it('Escape brings back the theme and language from before and saves nothing', async () => {
    const { saved, onClose } = await openSettings();
    await changeEverything();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(isLight()).toBe(false);
    expect(document.documentElement.lang).toBe('en');
    expect(saved).toHaveLength(0);
  });

  it('a click outside the dialog cancels like Escape', async () => {
    const { container, saved, onClose } = await openSettings();
    await changeEverything();
    fireEvent.click(container.ownerDocument.querySelector('.modal-overlay')!);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(isLight()).toBe(false);
    expect(document.documentElement.lang).toBe('en');
    expect(saved).toHaveLength(0);
  });

  it('Cancel restores a light theme and a German interface too', async () => {
    await openSettings({ theme: 'light', language: 'de' });
    expect(isLight()).toBe(true);
    fireEvent.change(screen.getByRole('combobox', { name: 'Design' }), { target: { value: 'dark' } });
    fireEvent.change(screen.getByRole('combobox', { name: 'Sprache' }), { target: { value: 'uk' } });
    fireEvent.click(screen.getByRole('button', { name: 'Скасувати' }));
    expect(isLight()).toBe(true);
    expect(document.documentElement.lang).toBe('de');
  });

  it('opening again shows the saved values, not the cancelled ones', async () => {
    const { rerender, onClose } = await openSettings();
    await changeEverything();
    fireEvent.keyDown(document, { key: 'Escape' });
    rerender(<Harness open={false} onClose={onClose} />);
    rerender(<Harness open={true} onClose={onClose} />);
    await screen.findByRole('dialog');
    expect(screen.getByRole('combobox', { name: 'Theme' })).toHaveValue('dark');
    expect(screen.getByRole('combobox', { name: 'Language' })).toHaveValue('en');
    expect(screen.getByRole('checkbox', { name: 'Start with Windows' })).not.toBeChecked();
    expect(copyBox()).not.toBeChecked();
    expect(clearList()).toHaveValue('60');
    expect(screen.getByRole('spinbutton', { name: 'Delay between characters, ms' })).toHaveValue(1);
  });

  // ── Save ────────────────────────────────────────────────────────────────

  it('Save writes the dialog fields and keeps the other settings', async () => {
    const { saved, onClose } = await openSettings();
    await changeEverything();
    fireEvent.click(screen.getByRole('checkbox', { name: 'Minimiert im Infobereich starten' }));
    fireEvent.click(screen.getByRole('checkbox', { name: 'Vor dem Beenden nachfragen' }));
    fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([
      {
        ...defaultSettings,
        theme: 'light',
        language: 'de',
        autostart: true,
        start_in_tray: true,
        confirm_on_close: false,
        allow_encrypted_copy: true,
        clear_clipboard_after_secs: 300,
        autotype_delay_ms: 40,
      },
    ]);
    // What was shown stays: it is now saved.
    expect(isLight()).toBe(true);
    expect(document.documentElement.lang).toBe('de');
  });

  it('Save keeps "Same as Windows" as an empty language', async () => {
    const { saved } = await openSettings({ language: 'uk' });
    fireEvent.change(screen.getByRole('combobox', { name: 'Мова' }), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saved).toHaveLength(1));
    expect(saved[0].language).toBe('');
  });

  it('Save keeps "Same as Windows" when nothing was changed', async () => {
    const { saved } = await openSettings({ language: '' });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saved).toHaveLength(1));
    expect(saved[0]).toEqual({ ...defaultSettings, language: '' });
  });

  it('Ctrl+Enter saves from any control', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.click(screen.getByRole('checkbox', { name: 'Ask before closing the app' }));
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved[0].confirm_on_close).toBe(false);
  });

  it('marks Save as unavailable while saving and saves once', async () => {
    const { onClose } = await openSettings();
    let finish!: () => void;
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'get_settings') return { ...defaultSettings };
      if (cmd === 'save_settings') return new Promise<void>((r) => { finish = r; });
      return undefined;
    });
    const save = screen.getByRole('button', { name: 'Save' });
    fireEvent.click(save);
    await waitFor(() => expect(save).toHaveAttribute('aria-disabled', 'true'));
    // Still focusable, so focus stays in the dialog.
    expect(save).not.toBeDisabled();
    fireEvent.click(save);
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await act(async () => { finish(); });
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(mockInvoke.mock.calls.filter(([cmd]) => cmd === 'save_settings')).toHaveLength(1);
  });

  it('ignores Escape while saving, so what is shown matches what is saved', async () => {
    const { onClose } = await openSettings();
    let finish!: () => void;
    mockInvoke.mockImplementation(async (cmd: string) => {
      if (cmd === 'get_settings') return { ...defaultSettings };
      if (cmd === 'save_settings') return new Promise<void>((r) => { finish = r; });
      return undefined;
    });
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), { target: { value: 'light' } });
    const save = screen.getByRole('button', { name: 'Save' });
    fireEvent.click(save);
    await waitFor(() => expect(save).toHaveAttribute('aria-disabled', 'true'));
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).not.toHaveBeenCalled();
    expect(isLight()).toBe(true);
    await act(async () => { finish(); });
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(isLight()).toBe(true);
  });

  it('keeps the delay between 0 and 1000', async () => {
    await openSettings();
    const delay = screen.getByRole('spinbutton', { name: 'Delay between characters, ms' });
    fireEvent.change(delay, { target: { value: '5000' } });
    expect(delay).toHaveValue(1000);
    fireEvent.change(delay, { target: { value: '-3' } });
    expect(delay).toHaveValue(0);
    fireEvent.change(delay, { target: { value: '12.7' } });
    expect(delay).toHaveValue(12);
  });

  // ── Clearing the clipboard after copying an encrypted snippet (TASK-58) ──

  it('offers Never, 30 seconds, 1 minute and 5 minutes for clearing the clipboard', async () => {
    await openSettings();
    expect(Array.from(clearList().options).map((o) => [o.value, o.text])).toEqual([
      ['0', 'Never'],
      ['30', 'After 30 seconds'],
      ['60', 'After 1 minute'],
      ['300', 'After 5 minutes'],
    ]);
  });

  it('shows 1 minute when the saved time is not one of the choices, as the backend counts it', async () => {
    await openSettings({ clear_clipboard_after_secs: 45 });
    expect(clearList()).toHaveValue('60');
  });

  it('shows 1 minute when the settings have no saved time', async () => {
    await openSettings({ clear_clipboard_after_secs: undefined });
    expect(clearList()).toHaveValue('60');
  });

  it('Save sends the chosen time in seconds, Never as 0', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.change(clearList(), { target: { value: '0' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, clear_clipboard_after_secs: 0 }]);
  });

  it('Save keeps a saved Never', async () => {
    const { saved } = await openSettings({ clear_clipboard_after_secs: 0 });
    expect(clearList()).toHaveValue('0');
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saved).toHaveLength(1));
    expect(saved[0].clear_clipboard_after_secs).toBe(0);
  });

  it('says it in Ukrainian in a Ukrainian interface', async () => {
    await openSettings({ language: 'uk' });
    const group = screen.getByRole('group', { name: 'Буфер обміну' });
    const box = within(group).getByRole('checkbox', { name: 'Дозволити копіювати зашифровані сніпети' });
    expect(box).not.toBeChecked();
    expect(box).toHaveAccessibleDescription(
      'Якщо позначено, Enter копіює розшифрований текст у буфер обміну, де його можуть прочитати інші програми, доки буфер не очищено. Інакше Shift+Enter друкує зашифровані сніпети без буфера обміну, хоч який спосіб автодруку вибрано.',
    );
    const list = within(group).getByRole('combobox', {
      name: 'Очищати буфер обміну після копіювання зашифрованого сніпета',
    }) as HTMLSelectElement;
    expect(Array.from(list.options).map((o) => o.text)).toEqual([
      'Ніколи',
      'Через 30 секунд',
      'Через 1 хвилину',
      'Через 5 хвилин',
    ]);
    expect(list).toHaveAccessibleDescription(
      'Стосується зашифрованих сніпетів, скопійованих клавішею Enter, тож діє лише тоді, коли їх копіювання дозволено. Те, що ви скопіюєте тим часом, лишиться.',
    );
  });

  // ── Copying encrypted snippets with Enter: a choice, off by default (TASK-60) ──

  it('puts "Allow copying encrypted snippets" first in the Clipboard group, before the clearing', async () => {
    await openSettings();
    const group = screen.getByRole('group', { name: 'Clipboard' });
    const controls = Array.from(group.querySelectorAll<HTMLElement>('select, input')).map((el) => el.id);
    expect(controls).toEqual(['settings-allow-encrypted-copy', 'settings-clear-clipboard']);
  });

  it('shows copying encrypted snippets off when it is saved off', async () => {
    await openSettings({ allow_encrypted_copy: false });
    expect(copyBox()).not.toBeChecked();
  });

  it('shows copying encrypted snippets off when the settings do not have it', async () => {
    await openSettings({ allow_encrypted_copy: undefined });
    expect(copyBox()).not.toBeChecked();
  });

  it('shows copying encrypted snippets on when it is saved on', async () => {
    await openSettings({ allow_encrypted_copy: true });
    expect(copyBox()).toBeChecked();
  });

  it('Save turns copying encrypted snippets on, and keeps the other settings', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.click(copyBox());
    expect(copyBox()).toBeChecked();
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, allow_encrypted_copy: true }]);
  });

  it('Save turns it off again', async () => {
    const { saved, onClose } = await openSettings({ allow_encrypted_copy: true });
    fireEvent.click(copyBox());
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, allow_encrypted_copy: false }]);
  });

  it('Cancel drops a change of it', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.click(copyBox());
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(saved).toHaveLength(0);
  });

  // The user's choice (2026-12-04): the clearing stays where it is and can be changed while
  // copying is off; its hint says when it applies. A disabled control is hard to reach with a
  // screen reader.
  it('keeps the clearing usable while copying is off, and saves a change of it', async () => {
    const { saved, onClose } = await openSettings({ allow_encrypted_copy: false });
    expect(clearList()).toBeEnabled();
    expect(clearList()).not.toHaveAttribute('aria-disabled');
    expect(clearList()).toHaveAccessibleDescription(/only while copying them is allowed/);
    fireEvent.change(clearList(), { target: { value: '30' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, allow_encrypted_copy: false, clear_clipboard_after_secs: 30 }]);
  });

  it('says it in German in a German interface', async () => {
    await openSettings({ language: 'de' });
    const group = screen.getByRole('group', { name: 'Zwischenablage' });
    const box = within(group).getByRole('checkbox', { name: 'Kopieren verschlüsselter Snippets erlauben' });
    expect(box).toHaveAccessibleDescription(
      'Ist dies eingeschaltet, kopiert Enter den entschlüsselten Text in die Zwischenablage, wo andere Programme ihn lesen können, bis sie geleert wird. Solange es aus ist, tippt Umschalt+Enter verschlüsselte Snippets ohne Zwischenablage, egal welche Methode für automatisches Tippen gewählt ist.',
    );
    expect(clearList(CLEAR_LABEL_DE)).toHaveAccessibleDescription(
      'Gilt für verschlüsselte Snippets, die mit Enter kopiert wurden, also nur, wenn ihr Kopieren erlaubt ist. Was Sie zwischendurch kopieren, bleibt erhalten.',
    );
  });

  // ── Auto-type method: typing by default, pasting on choice (TASK-59) ──────

  it('puts "Auto-type method" first in the Auto-type group, before the delay', async () => {
    await openSettings();
    const group = screen.getByRole('group', { name: 'Auto-type' });
    const controls = Array.from(group.querySelectorAll<HTMLElement>('select, input')).map((el) => el.id);
    expect(controls).toEqual(['settings-autotype-method', 'settings-autotype-delay']);
  });

  it('offers typing, then pasting, and shows typing as saved', async () => {
    await openSettings();
    expect(Array.from(methodList().options).map((o) => [o.value, o.text])).toEqual([
      ['type', 'Type character by character'],
      ['paste', 'Paste through the clipboard'],
    ]);
    expect(methodList()).toHaveValue('type');
  });

  it('shows typing when the settings do not have a method, or one the app never writes', async () => {
    for (const autotype_method of [undefined, '', 'clipboard', 'Paste']) {
      const { unmount } = await openSettings({ autotype_method });
      expect(methodList()).toHaveValue('type');
      unmount();
    }
  });

  it('Save sends pasting, and keeps the other settings', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.change(methodList(), { target: { value: 'paste' } });
    expect(methodList()).toHaveValue('paste');
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, autotype_method: 'paste' }]);
  });

  it('Save turns pasting back into typing', async () => {
    const { saved, onClose } = await openSettings({ autotype_method: 'paste' });
    expect(methodList()).toHaveValue('paste');
    fireEvent.change(methodList(), { target: { value: 'type' } });
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(saved).toEqual([{ ...defaultSettings, autotype_method: 'type' }]);
  });

  it('Cancel drops a change of the method', async () => {
    const { saved, onClose } = await openSettings();
    fireEvent.change(methodList(), { target: { value: 'paste' } });
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(saved).toHaveLength(0);
  });

  it('says the method in Ukrainian and German', async () => {
    const { unmount } = await openSettings({ language: 'uk' });
    const uk = within(screen.getByRole('group', { name: 'Автодрук' }));
    const ukList = uk.getByRole('combobox', { name: 'Спосіб автодруку' }) as HTMLSelectElement;
    expect(Array.from(ukList.options).map((o) => o.text)).toEqual([
      'Друкувати по символу',
      'Вставляти через буфер обміну',
    ]);
    expect(ukList).toHaveAccessibleDescription(
      'Вставка миттєва й зберігає текст точно таким, як він є; потім буфер обміну отримує назад те, що в ньому було. Зашифровані сніпети вставляються, лише поки їх копіювання дозволено (група «Буфер обміну»), інакше друкуються.',
    );
    expect(uk.getByRole('spinbutton', { name: 'Затримка між символами, мс' })).toHaveAccessibleDescription(
      'Для друку по символу. 0 — найшвидше; якщо символи губляться, спробуйте 10–50.',
    );
    unmount();

    await openSettings({ language: 'de' });
    const de = within(screen.getByRole('group', { name: 'Automatisch tippen' }));
    const deList = de.getByRole('combobox', { name: 'Methode für automatisches Tippen' }) as HTMLSelectElement;
    expect(Array.from(deList.options).map((o) => o.text)).toEqual([
      'Zeichen für Zeichen tippen',
      'Über die Zwischenablage einfügen',
    ]);
    expect(deList).toHaveAccessibleDescription(
      'Einfügen geht sofort und lässt den Text genau so, wie er ist; danach bekommt die Zwischenablage ihren vorherigen Inhalt zurück. Verschlüsselte Snippets werden nur eingefügt, solange ihr Kopieren erlaubt ist (Gruppe „Zwischenablage“), sonst getippt.',
    );
  });

  // ── "Start with Windows" refused by Windows ───────────────────────────────
  // The backend keeps the previous value and saves the rest (save_settings_inner in
  // commands.rs); the dialog stays open and says so under the check box.

  const autostartMessage = () => document.getElementById('settings-autostart-error')!;
  const autostartBox = (name = 'Start with Windows') => screen.getByRole('checkbox', { name });

  it('has an empty live region under "Start with Windows" before any save', async () => {
    await openSettings();
    const region = autostartMessage();
    expect(region).toHaveAttribute('aria-live', 'assertive');
    expect(region).toHaveAttribute('aria-atomic', 'true');
    expect(region).toBeEmptyDOMElement();
    // Within the row of the setting, and not its description: NVDA said a described message twice.
    expect(region.closest('.settings-row')).toContainElement(autostartBox());
    expect(autostartBox()).toHaveAttribute('aria-describedby', 'settings-autostart-hint');
  });

  it('a refused turn-on: the dialog stays open, the box is clear and has the focus, the message says so', async () => {
    const { saved, onClose } = await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(autostartMessage()).toHaveTextContent(translations.en.autostartTurnOnFailed));
    expect(autostartBox()).not.toBeChecked();
    expect(document.activeElement).toBe(autostartBox());
    expect(onClose).not.toHaveBeenCalled();
    expect(saved.map((s) => s.autostart)).toEqual([true]);
    expect(screen.getByRole('button', { name: 'Save' })).not.toHaveAttribute('aria-disabled');
  });

  it('a refused turn-off: the box stays ticked and the message says QuickSnippets still starts with Windows', async () => {
    const { onClose } = await openSettings({ autostart: true }, 'en', true);
    fireEvent.click(autostartBox());
    expect(autostartBox()).not.toBeChecked();
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });

    await waitFor(() => expect(autostartMessage()).toHaveTextContent(translations.en.autostartTurnOffFailed));
    expect(autostartMessage()).toHaveTextContent('QuickSnippets will still start with Windows');
    expect(autostartBox()).toBeChecked();
    expect(document.activeElement).toBe(autostartBox());
    expect(onClose).not.toHaveBeenCalled();
  });

  it('the box shows the saved value when it gets the focus, and the message comes after it', async () => {
    // The screen reader then reads the new state once, and the message after the focus.
    await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    const box = autostartBox() as HTMLInputElement;
    const atFocus: Array<{ checked: boolean; message: string }> = [];
    box.addEventListener('focus', () => {
      atFocus.push({ checked: box.checked, message: autostartMessage().textContent ?? '' });
    });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));

    await waitFor(() => expect(autostartMessage()).not.toBeEmptyDOMElement());
    expect(atFocus).toEqual([{ checked: false, message: '' }]);
  });

  it('the other settings are saved, and Cancel no longer brings back the theme and language', async () => {
    const { onClose } = await openSettings({}, 'en', true);
    await changeEverything();
    fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));

    // In the language now shown and saved.
    await waitFor(() => expect(autostartMessage()).toHaveTextContent(translations.de.autostartTurnOnFailed));
    expect(await invoke<Settings>('get_settings')).toEqual({
      ...defaultSettings,
      theme: 'light',
      language: 'de',
      allow_encrypted_copy: true,
      clear_clipboard_after_secs: 300,
      autotype_delay_ms: 40,
      autostart: false,
    });

    fireEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(isLight()).toBe(true);
    expect(document.documentElement.lang).toBe('de');
  });

  it('Save after the message closes the dialog and sends the value Windows kept', async () => {
    const { saved, onClose } = await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(autostartMessage()).not.toBeEmptyDOMElement());

    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(saved.map((s) => s.autostart)).toEqual([true, false]);
  });

  it('a second refusal empties the message first, so that it is announced again', async () => {
    await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(autostartMessage()).not.toBeEmptyDOMElement());

    const region = autostartMessage();
    const texts: string[] = [];
    const observer = new MutationObserver(() => texts.push(region.textContent ?? ''));
    observer.observe(region, { childList: true, characterData: true, subtree: true });
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(texts[texts.length - 1]).toBe(translations.en.autostartTurnOnFailed));
    observer.disconnect();

    expect(texts).toContain('');
    expect(texts.indexOf('')).toBeLessThan(texts.length - 1);
    expect(autostartBox()).not.toBeChecked();
  });

  it('says it in Ukrainian in a Ukrainian interface', async () => {
    await openSettings({ language: 'uk', autostart: true }, 'en', true);
    const box = autostartBox('Запускати разом з Windows');
    fireEvent.click(box);
    fireEvent.click(screen.getByRole('button', { name: 'Зберегти' }));
    await waitFor(() => expect(autostartMessage()).toHaveTextContent(translations.uk.autostartTurnOffFailed));
    expect(box).toBeChecked();
  });

  it('opening the dialog again shows no old message', async () => {
    const { rerender, onClose } = await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await settle(); // Escape needs the dialog's handlers from after the answer.
    expect(autostartMessage()).not.toBeEmptyDOMElement();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);

    rerender(<Harness open={false} onClose={onClose} />);
    rerender(<Harness open={true} onClose={onClose} />);
    await screen.findByRole('dialog');
    expect(autostartMessage()).toBeEmptyDOMElement();
    expect(autostartBox()).not.toBeChecked();
  });

  it('a save Windows accepts closes the dialog without a message', async () => {
    const { onClose } = await openSettings();
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(autostartMessage()).toBeEmptyDOMElement();
  });

  // ── The settings file cannot be written ───────────────────────────────────
  // save_settings fails and nothing is saved. The dialog stays open with every change in it,
  // focus stays where it was, and a live region above the buttons says so.

  const ACCESS_DENIED = 'Access is denied. (os error 5)';
  const saveMessage = () => document.getElementById('settings-save-error')!;
  const failedText = (lang: 'en' | 'uk' | 'de') =>
    translations[lang].settingsSaveFailed(`${ACCESS_DENIED}.`);

  it('has an empty live region above Cancel and Save before any save', async () => {
    const { dialog } = await openSettings();
    const region = saveMessage();
    expect(region).toHaveAttribute('aria-live', 'assertive');
    expect(region).toHaveAttribute('aria-atomic', 'true');
    expect(region).toBeEmptyDOMElement();
    expect(dialog).toContainElement(region);
    // Above the footer, after the last group, and no control's description: NVDA said a
    // described message twice.
    const footer = dialog.querySelector('.settings-footer')!;
    expect(region.nextElementSibling).toBe(footer);
    expect(dialog.querySelector('[aria-describedby~="settings-save-error"]')).toBeNull();
  });

  it('a failed save: the dialog stays open, focus stays, the message says what failed and why', async () => {
    const { onClose, onError } = await openSettings();
    writeError = ACCESS_DENIED;
    const save = screen.getByRole('button', { name: 'Save' });
    save.focus();
    fireEvent.click(save);

    await waitFor(() => expect(saveMessage()).toHaveTextContent(failedText('en')));
    expect(saveMessage()).toHaveTextContent(
      'Could not save the settings: the file settings.json in the quick-snippets-data folder next to the program cannot be written. Reason: Access is denied. (os error 5). Nothing was changed.',
    );
    expect(onClose).not.toHaveBeenCalled();
    // Inside the dialog, not as a toast outside it.
    expect(onError).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(save);
    expect(save).not.toHaveAttribute('aria-disabled');
    // The other message stays empty.
    expect(autostartMessage()).toBeEmptyDOMElement();
  });

  it('Ctrl+Enter from a control: focus stays on that control', async () => {
    await openSettings();
    writeError = ACCESS_DENIED;
    const delay = screen.getByRole('spinbutton', { name: 'Delay between characters, ms' });
    delay.focus();
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(saveMessage()).not.toBeEmptyDOMElement());
    expect(document.activeElement).toBe(delay);
  });

  it('nothing is saved; the changes stay in the dialog, and Cancel brings back the theme and language from before', async () => {
    const { onClose } = await openSettings();
    writeError = ACCESS_DENIED;
    await changeEverything();
    fireEvent.click(screen.getByRole('button', { name: 'Speichern' }));

    // In the language now shown.
    await waitFor(() => expect(saveMessage()).toHaveTextContent(failedText('de')));
    expect(await invoke<Settings>('get_settings')).toEqual(defaultSettings);
    expect(screen.getByRole('combobox', { name: 'Design' })).toHaveValue('light');
    expect(screen.getByRole('combobox', { name: 'Sprache' })).toHaveValue('de');
    expect(screen.getByRole('checkbox', { name: 'Mit Windows starten' })).toBeChecked();
    expect(clearList(CLEAR_LABEL_DE)).toHaveValue('300');
    expect(screen.getByRole('spinbutton', { name: 'Verzögerung zwischen Zeichen, ms' })).toHaveValue(40);
    expect(isLight()).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(isLight()).toBe(false);
    expect(document.documentElement.lang).toBe('en');
  });

  it('Save again once the file can be written: the dialog closes and saves the changes', async () => {
    const { saved, onClose } = await openSettings();
    writeError = ACCESS_DENIED;
    fireEvent.change(screen.getByRole('combobox', { name: 'Theme' }), { target: { value: 'light' } });
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saveMessage()).not.toBeEmptyDOMElement());

    writeError = null;
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1));
    expect(saved.map((s) => s.theme)).toEqual(['light', 'light']);
    expect(await invoke<Settings>('get_settings')).toEqual({ ...defaultSettings, theme: 'light' });
    expect(isLight()).toBe(true);
  });

  it('a second failure empties the message first, so that it is announced again', async () => {
    await openSettings();
    writeError = ACCESS_DENIED;
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await settle(); // Ctrl+Enter needs the dialog's handlers from after the answer.
    expect(saveMessage()).not.toBeEmptyDOMElement();

    const region = saveMessage();
    const texts: string[] = [];
    const observer = new MutationObserver(() => texts.push(region.textContent ?? ''));
    observer.observe(region, { childList: true, characterData: true, subtree: true });
    fireEvent.keyDown(document, { key: 'Enter', ctrlKey: true });
    await waitFor(() => expect(texts[texts.length - 1]).toBe(failedText('en')));
    observer.disconnect();

    expect(texts).toContain('');
    expect(texts.indexOf('')).toBeLessThan(texts.length - 1);
  });

  it('says it in Ukrainian in a Ukrainian interface', async () => {
    await openSettings({ language: 'uk' });
    writeError = ACCESS_DENIED;
    fireEvent.click(screen.getByRole('button', { name: 'Зберегти' }));
    await waitFor(() => expect(saveMessage()).toHaveTextContent(failedText('uk')));
    expect(saveMessage()).toHaveTextContent(
      'Не вдалося зберегти налаштування: файл settings.json у теці quick-snippets-data поруч із програмою не записується. Причина: Access is denied. (os error 5). Нічого не змінено.',
    );
  });

  it('opening the dialog again shows no old message', async () => {
    const { rerender, onClose } = await openSettings();
    writeError = ACCESS_DENIED;
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await settle(); // Escape needs the dialog's handlers from after the answer.
    expect(saveMessage()).not.toBeEmptyDOMElement();
    fireEvent.keyDown(document, { key: 'Escape' });
    expect(onClose).toHaveBeenCalledTimes(1);

    rerender(<Harness open={false} onClose={onClose} />);
    rerender(<Harness open={true} onClose={onClose} />);
    await screen.findByRole('dialog');
    expect(saveMessage()).toBeEmptyDOMElement();
  });

  it('a successful save after a refused autostart change leaves the save message empty', async () => {
    await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(autostartMessage()).not.toBeEmptyDOMElement());
    expect(saveMessage()).toBeEmptyDOMElement();
  });

  it('a failed save after a refused autostart change empties the autostart message', async () => {
    await openSettings({}, 'en', true);
    fireEvent.click(autostartBox());
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(autostartMessage()).not.toBeEmptyDOMElement());

    writeError = ACCESS_DENIED;
    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => expect(saveMessage()).toHaveTextContent(failedText('en')));
    expect(autostartMessage()).toBeEmptyDOMElement();
  });
});
