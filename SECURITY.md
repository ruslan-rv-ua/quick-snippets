# Security Policy

## Overview

QuickSnippets prioritizes the security and privacy of your snippets. This document explains our security approach and how to report vulnerabilities responsibly.

### Security Principles

- **No cloud, no telemetry** — all data stays on your device
- **Encrypted by default (optional)** — sensitive snippets can be protected with AES-256-GCM encryption
- **Local storage only** — the database lives in the `quick-snippets-data` folder next to the executable; no AppData directories
- **Keys never transmitted** — encryption keys are derived locally and never leave your device
- **Portable and auditable** — the application is small and self-contained, making it easy to verify

---

## Security Model

### Data Encryption

Sensitive snippets can be encrypted with AES-256-GCM using PBKDF2-HMAC-SHA256:

- **Cipher**: AES-256 in Galois/Counter Mode (GCM) with 128-bit authentication tag
- **Key derivation**: PBKDF2-HMAC-SHA256 with 600,000 iterations, the [OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html) minimum for this algorithm (checked in November 2026)
- **Salt**: 16 random bytes (unique per encryption)
- **Nonce**: 12 random bytes (unique per encryption)

Each encryption produces a unique ciphertext even with the same plaintext and password, due to random salt and nonce.

### Stored Format and Older Versions

Since version 0.3.0 an encrypted snippet is stored as the text `v2:` followed by base64 of `salt || nonce || ciphertext + tag`. The marker `v2:` stands for the parameters above. It is also passed to AES-GCM as associated data, so the authentication tag covers it. The iteration count is fixed by the marker and is not read from the database.

Versions 0.1.0 to 0.2.1 stored the same base64 data without a marker and derived the key with 100,000 iterations.

- **Old snippets still open.** Data without the marker is decrypted with the old parameters. The marker contains `:`, which is not a base64 character, so old and new data cannot be confused.
- **Old snippets are upgraded when you use them.** The first time you copy or auto-type an old snippet with its password, it is re-encrypted in the new format. The new data is decrypted again and compared before it replaces the old data; if anything fails, the old data stays as it is. A snippet you never open stays in the old format, because re-encryption needs your password. Renaming a snippet does not re-encrypt it.
- **Going back to a version before 0.3.0.** Those versions cannot read the new format: a re-encrypted or newly created encrypted snippet shows "Wrong password" there, even with the right password. Nothing is damaged, and version 0.3.0 or later opens it again. Snippets still in the old format, and all unencrypted snippets, keep working in older versions. If you might go back, back up the `quick-snippets-data` folder before upgrading.
- **Time per password check.** One key derivation takes roughly 0.1 second on a recent desktop CPU and up to about half a second on old ones. This delay is what slows down password guessing.

### What Is Encrypted

- Snippet **content** is encrypted *if you provide a password*
- Encryption is per-snippet — each snippet has its own password
- You control which snippets are encrypted

### What Is NOT Encrypted

- Snippet **title** — used for indexing and searching, stored as plaintext
- Metadata — creation/modification timestamps are stored in plaintext
- Settings (`settings.json`) — window geometry, language preference, theme

### Data Storage

- **Location**: The database file (`snippets.db`) and settings (`settings.json`) are stored in the `quick-snippets-data` folder next to `quick-snippets.exe`
- **No registry**: Unlike traditional Windows applications, QuickSnippets does not use `HKEY_LOCAL_MACHINE` or `HKEY_CURRENT_USER`
- **No AppData**: Data is not stored in `%APPDATA%`, `%LOCALAPPDATA%`, or other system directories
- **Portability**: You can back up, move, or transfer the entire application folder as-is

### Key Management

- Encryption keys are **derived on-demand** when you decrypt a snippet
- Keys are never cached; they are derived fresh each time using the password you provide
- Session keys are held in memory only during decryption and immediately zeroized after use
- The session key (32 bytes) is overwritten with zeros before being released

### Clipboard

Enter copies an encrypted snippet only while **Allow copying encrypted snippets** is on (Settings → Clipboard). It is off by default, also for a settings file from an earlier version. While it is off, Enter on an encrypted snippet asks for no password, decrypts nothing and leaves the clipboard alone; the part of QuickSnippets that decrypts (the Rust backend) refuses such a copy too, whatever the window asks for. Auto-type (`Shift+Enter`, and `Ctrl+Shift+Enter`, which presses Enter after it) types encrypted snippets without the clipboard while this setting is off, whatever the auto-type method; the backend decides this too (see [Auto-type by pasting](#auto-type-by-pasting)).

When you allow copying, the decrypted text of an encrypted snippet copied with Enter has to pass through the Windows clipboard. QuickSnippets limits where it goes and how long it stays:

- **Kept out of clipboard history and the cloud clipboard.** The text is written together with the clipboard formats `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` (0), `CanUploadToCloudClipboard` (0) and `Clipboard Viewer Ignore`, in the same clipboard session and before the text. Windows then leaves the text out of clipboard history (`Win+V`) and does not sync it to your other devices; clipboard managers that respect these formats skip it too.
- **Cleared after a set time.** By default the clipboard is emptied 1 minute after the copy (Settings → Clipboard: Never, After 30 seconds, After 1 minute or After 5 minutes). It is emptied only while it still holds that copy, judged by the Windows clipboard sequence number: anything copied since, by you or another program, is left alone. If another program has the clipboard open at that moment, QuickSnippets tries again a little later. A clearing still waiting when you quit QuickSnippets is done as it quits.
- **Plain snippets** are copied as before, without these formats, and are never cleared.

### Auto-type by pasting

With **Auto-type method** set to **Paste through the clipboard** (Settings → Auto-type; the default is typing character by character), `Shift+Enter` and `Ctrl+Shift+Enter` borrow the clipboard for a moment:

- **Encrypted snippets only while copying them is allowed.** An encrypted snippet is pasted only while **Allow copying encrypted snippets** is on; otherwise it is typed and its text never reaches the clipboard.
- **Written with the same four formats** as a copy made with Enter (see above), before the text and in the same clipboard session, so the snippet stays out of clipboard history and the cloud clipboard. The text itself is written with delayed rendering: Windows asks QuickSnippets for it when a program reads it, so QuickSnippets knows when the target app has taken it.
- **In the clipboard only while the target app takes it.** QuickSnippets presses Ctrl+V, waits until the text has been read and 0.2 seconds more, at most 2 seconds, and then puts back what the clipboard held before, with the same four formats. With `Ctrl+Shift+Enter` it presses Enter first, so the text stays until that Enter: after those 0.2 seconds it waits up to 2 seconds more for Shift, Ctrl, Alt and the Windows key to be up, and presses Enter only if the keyboard is still in the window and field the text went to. Anything copied in the meantime, by you or another program, is left alone. The saved copy of the previous content and the snippet's text are overwritten in memory after use.
- **Content marked as private is never borrowed.** If the clipboard holds one of the four formats, for example a password manager's copy, QuickSnippets types the snippet instead and leaves the clipboard alone: putting such content back could bring a password back after the password manager has cleared it. The same holds for content that cannot be saved completely, more than 64 MB of it, or a clipboard that another program keeps busy.
- **A failed restore of an encrypted snippet is cleared.** If the clipboard cannot be put back and still holds the decrypted text, QuickSnippets empties it as soon as Windows lets it, as long as it still holds that text, the same way a copy made with Enter is cleared. A plain snippet's text then stays.
- **Programs run as administrator** take no simulated keys from QuickSnippets; a paste into one stops before the clipboard is touched and plays the Windows error sound.

---

## Known Limitations

### Timing Attacks on Password Verification

The current implementation does not use constant-time password comparison. An attacker with precise timing measurements *could theoretically* determine password length or structure. **Mitigation**: Passwords should be strong and random, not sequential words or patterns.

### Brute-Force at the UI Level

There is no rate limiting on password attempts at the UI level. If an attacker gains access to your device and knows the database exists, they could attempt many passwords in rapid succession. **Mitigation**: Use strong passwords (e.g., 12+ random characters with mixed case, numbers, and symbols).

### Memory Safety

Although Rust provides memory safety guarantees, the application stores decrypted plaintext in memory while it is being worked with. **Mitigation**: Decrypted text is never displayed on screen: it is typed (`Shift+Enter`) or, if you allow copying encrypted snippets, copied to the clipboard or pasted by auto-type, and the plaintext is zeroized after use.

### Decrypted Text in the Clipboard

If you allow copying encrypted snippets, the decrypted text of one copied with Enter is in the clipboard until it is cleared, where any program running in your Windows session can read it, and a clipboard manager that ignores the formats described under [Clipboard](#clipboard) may keep a copy. With the clearing set to Never, the text stays until something else replaces it. With copying allowed and the auto-type method set to pasting, `Shift+Enter` also puts the decrypted text in the clipboard, for the moment the target app takes to read it (at most about 2 seconds), and a program that reads the clipboard right then can read it too. **Mitigation**: Leave copying encrypted snippets off, as it is by default, and use auto-type (`Shift+Enter`), which then types encrypted snippets without the clipboard. If you need copying, keep the clearing on and pick the shortest time that works for you.

### No Perfect Forward Secrecy

If an attacker gains access to both the encrypted database and learns your password, they can decrypt all past and future snippets encrypted with that password. **Mitigation**: Use unique, strong passwords and keep your device physically secure.

---

## Responsible Disclosure

If you discover a security vulnerability in QuickSnippets, we appreciate your responsible disclosure.

### Reporting a Vulnerability

**Do not** open a public issue or pull request. Instead:

1. **Email**: Send a detailed report to **[security@example.com](mailto:security@example.com)** (replace with actual contact)
   - Include a description of the vulnerability
   - Steps to reproduce (if applicable)
   - Impact assessment
   - Potential fix (if you have one)

2. **PGP/GPG** (optional): If you prefer encrypted communication, include your public key or request ours

3. **Timeline**:
   - We will acknowledge receipt within **3 business days**
   - We will provide an initial assessment within **5 business days**
   - We aim to release a fix within **30 days** of confirmation (depending on severity)
   - Coordinated disclosure: We will notify you before public announcement

### Security Advisory Process

1. **Verification** — we reproduce and confirm the issue
2. **Assessment** — we evaluate severity and scope
3. **Fix** — we develop and test a patch
4. **Coordination** — we agree on a disclosure timeline with you
5. **Release** — we publish the fix and a security advisory
6. **Credit** — with your permission, we acknowledge your contribution

### Vulnerability Severity Levels

- **Critical**: Remote code execution, complete data compromise, cryptographic failure
- **High**: Unauthorized encryption/decryption, privilege escalation, significant data exposure
- **Medium**: Information disclosure, denial of service, UI bypass
- **Low**: Minor usability issues, non-critical data leaks

---

## Security Update Checklist

When a security update is released:

- [ ] Check the [Releases page](https://github.com/ruslan-rv-ua/quick-snippets/releases)
- [ ] Verify the SHA-256 checksum (included with each release)
- [ ] Back up your `quick-snippets-data` folder before upgrading
- [ ] Replace your existing `quick-snippets.exe` with the updated version
- [ ] Restart the application

---

## Dependencies

QuickSnippets relies on the following security-critical libraries. Regular audits are performed:

- **`aes-gcm`** — AES-256-GCM encryption (audited)
- **`pbkdf2`** — key derivation (audited)
- **`sha2`** — SHA-256 hashing (audited)
- **`zeroize`** — memory clearing (audited)

All cryptographic dependencies are from the `RustCrypto` ecosystem, which is well-maintained and regularly reviewed.

---

## Compliance and Standards

- **NIST SP 800-38D** — GCM mode specification
- **NIST SP 800-132** — PBKDF2 specification and recommendations
- **OWASP** — secure coding practices applied; the PBKDF2 iteration count follows the OWASP Password Storage Cheat Sheet

---

## Contact

For security inquiries:

- **Email**: [security@example.com](mailto:security@example.com) *(update with actual address)*
- **GitHub**: [ruslan-rv-ua/quick-snippets](https://github.com/ruslan-rv-ua/quick-snippets)

---

## Changelog

### Version 0.4.0

- Enter copies an encrypted snippet only if "Allow copying encrypted snippets" is on; it is off by default, also after an update, and the backend refuses such a copy while it is off
- A copy you allow is kept out of Windows clipboard history and the cloud clipboard
- That copy is cleared from the clipboard after 1 minute by default (configurable, and only while the clipboard still holds it), and at quit
- Auto-type can paste through the clipboard (off by default); it pastes an encrypted snippet only while copying encrypted snippets is allowed, writes the snippet and the content it puts back with the same four formats, never borrows content that carries one of them, and empties the clipboard if a failed restore left the decrypted text in it

### Version 0.3.0

- PBKDF2-HMAC-SHA256 raised from 100,000 to 600,000 iterations (OWASP minimum)
- New stored format with a `v2:` marker; the marker is authenticated by AES-GCM
- Snippets encrypted by 0.1.0 to 0.2.1 still open and are re-encrypted in the new format when used
- Versions before 0.3.0 cannot open snippets stored in the new format

### Version 0.1.0 (Initial Release)

- Initial security model with AES-256-GCM encryption
- PBKDF2 key derivation with 100,000 iterations
- Local-only storage with no cloud synchronization
- This Security Policy published

---

## Thank You

Thank you for helping us keep QuickSnippets secure. We take your concerns seriously and will work with you transparently to resolve any issues.
