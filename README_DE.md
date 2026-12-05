<div align="center">
	<img src="logo-vector.svg" alt="QuickSnippets logo" width="120" />
	<h1>QuickSnippets</h1>
	<p><strong>Ein portabler Windows-Launcher für Ihre Textschnipsel — immer nur einen Tastendruck entfernt.</strong></p>
	<p>
		<a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="Lizenz: MIT"></a>
		<a href="https://github.com/ruslan-rv-ua/quick-snippets/releases"><img src="https://img.shields.io/badge/Platform-Windows-0078D4.svg" alt="Plattform: Windows"></a>
	</p>
</div>

---

## Was ist QuickSnippets?

QuickSnippets ist eine kleine, portable Desktop-Anwendung, mit der Sie eine persönliche Bibliothek von Textschnipseln verwalten und diese innerhalb von Sekunden in jede beliebige Anwendung einfügen können.

Drücken Sie **Strg+Alt+Space** von überall auf Ihrem Desktop. Das Fenster erscheint, Sie tippen ein paar Buchstaben ein, um den gewünschten Schnipsel zu finden, drücken **Enter**, und schon befindet er sich in Ihrer Zwischenablage. Keine Cloud, keine Telemetrie, keine Installation erforderlich.

Vertrauliche Schnipsel können lokal mit AES-256-GCM verschlüsselt werden, sodass nur Sie — mit dem richtigen Passwort — Zugriff darauf haben.

---

## Funktionen

- **Sofortiger Zugriff** — globaler Hotkey zeigt das Fenster aus jeder Anwendung
- **Schnelle Suche** — unscharfe Suche (Fuzzy Search) filtert Ihre Schnipsel während der Eingabe, auch wenn Sie im falschen Tastaturlayout tippen
- **Verschlüsselte Schnipsel** — schützen Sie vertrauliche Inhalte mit einem Passwort (AES-256-GCM-Verschlüsselung; der Schlüssel wird mit PBKDF2-HMAC-SHA256 und 600.000 Iterationen aus dem Passwort abgeleitet; Schlüssel verlassen nie Ihr Gerät)
- **Verschlüsselte Schnipsel bleiben aus der Zwischenablage** — `Enter` kopiert einen verschlüsselten Schnipsel nur, wenn Sie es in den Einstellungen erlauben (standardmäßig aus; `Umschalt+Enter` tippt ihn stattdessen). Eine erlaubte Kopie landet weder im Zwischenablageverlauf von Windows (`Win+V`) noch in der Cloud-Zwischenablage und wird nach 1 Minute aus der Zwischenablage entfernt; die Zeit lässt sich in den Einstellungen ändern oder das Leeren ausschalten
- **Vollständige Tastatursteuerung** — jede Aktion hat ein Tastenkürzel; die Maus ist optional
- **Screenreader-Unterstützung** — entwickelt für NVDA, JAWS und Windows Narrator
- **Portabel** — kein Installer, kein `AppData` und keine Registry-Einträge, solange „Mit Windows starten“ aus ist; die gesamte App befindet sich in einem Ordner
- **System-Tray** — bleibt im Hintergrund, wenn nicht in Gebrauch; Rechtsklick auf das Tray-Icon für schnelle Aktionen
- **Helles und dunkles Design** — Wechsel mit einem einzigen Tastenkürzel oder über die Einstellungen
- **Drei Sprachen** — Englisch, Ukrainisch und Deutsch; Sprache wird automatisch vom System erkannt
- **Einzelinstanz** — erneutes Starten der App bringt einfach das bestehende Fenster in den Fokus
- **Automatisches Ausblenden** — das Fenster verschwindet, wenn Sie zu einer anderen Anwendung wechseln, genau wie ein Launcher
- **Automatisches Tippen** — drücken Sie `Umschalt+Enter`, um einen Schnipsel direkt in das aktive Fenster zu bringen: Zeichen für Zeichen getippt, ohne die Zwischenablage, oder, wenn Sie es in den Einstellungen wählen, sofort eingefügt, wonach die Zwischenablage ihren vorherigen Inhalt zurückbekommt
- **Tippen und Enter drücken** — drücken Sie `Strg+Umschalt+Enter`, um einen einzeiligen Schnipsel automatisch zu tippen und danach im aktiven Fenster Enter zu drücken, zum Beispiel um ihn in einem Chat-Programm als Nachricht zu senden
- **Schnipsel sortieren** — nach Erstellungsdatum, Änderungsdatum, alphabetisch oder nach letzter Verwendung sortieren; mit `Strg+Umschalt+1`–`Strg+Umschalt+4` umschalten; Einstellung wird zwischen Neustarts gespeichert

---

## Installation

QuickSnippets ist eine portable Anwendung — kein Installer erforderlich.

1. Gehen Sie zur [Releases-Seite](https://github.com/ruslan-rv-ua/quick-snippets/releases).
2. Laden Sie die neueste `quick-snippets-X.Y.Z-windows-x64.zip` herunter.
3. Entpacken Sie die ZIP-Datei in einen beliebigen Ordner (z. B. `C:\Tools\QuickSnippets\`).
4. Starten Sie `quick-snippets.exe`.

### Installation über Scoop

Wenn Sie [Scoop](https://scoop.sh/) verwenden, können Sie QuickSnippets aus dem Bucket des Autors installieren:

```powershell
scoop bucket add ruslan-rv-ua https://github.com/ruslan-rv-ua/scoop-bucket
scoop install quick-snippets
```

Ihre Schnipsel-Datenbank (`snippets.db`) und Einstellungen (`settings.json`) werden im Ordner `quick-snippets-data` neben der ausführbaren Datei gespeichert. Um die App zu verschieben oder zu sichern, kopieren Sie den gesamten Ordner. Wenn „Mit Windows starten“ eingeschaltet ist, schalten Sie es aus, bevor Sie den Ordner verschieben oder löschen (und nach dem Verschieben wieder ein): Windows speichert den Pfad zur exe in seinem Autostart-Eintrag. Außer diesem Eintrag und der Ein/Aus-Markierung für den Task-Manager schreibt die App nichts in die Registry, und beide ändert sie nur, wenn Sie die Einstellung ein- oder ausschalten. Beim Ausschalten werden Eintrag und Markierung entfernt.

Bei Scoop bleibt dieser Ordner über Updates hinweg in `~\scoop\persist\quick-snippets\quick-snippets-data` erhalten — sichern Sie diesen Ordner.

Der eingebaute Browser, der das Fenster darstellt (Microsoft Edge WebView2), legt seinen Cache in einem eigenen Ordner `quick-snippets-webview` neben der ausführbaren Datei ab (bei Scoop im Ordner der jeweiligen Version). Er enthält keine Ihrer Daten und muss daher nicht gesichert werden; wenn Sie ihn löschen, während QuickSnippets geschlossen ist, legt die App ihn neu an.

> **Update von Version 0.3.3 oder älter** — ältere Versionen legten den Browser-Cache in `%LOCALAPPDATA%\com.quicksnippets.app` ab. Diese Version verwendet diesen Ordner nicht und löscht ihn auch nicht, sodass eine ältere Kopie weiter funktioniert. Wenn Sie Version 0.3.3 oder älter nicht mehr verwenden, können Sie ihn löschen.

> **Update von Version 0.2.1 oder älter** — Ihre verschlüsselten Schnipsel lassen sich weiterhin öffnen. Jeder von ihnen wird mit stärkeren Parametern (PBKDF2-HMAC-SHA256, 600.000 statt 100.000 Iterationen) neu verschlüsselt, sobald Sie ihn zum ersten Mal mit seinem Passwort kopieren oder automatisch tippen lassen. Danach können Versionen vor 0.3.0 diesen Schnipsel nicht mehr öffnen (sie melden „Falsches Passwort“); die Daten werden dabei nicht beschädigt, und Version 0.3.0 oder neuer öffnet ihn wieder. Falls Sie zu einer älteren Version zurückkehren könnten, sichern Sie vor dem Update den Ordner `quick-snippets-data`.

> **SHA-256-Prüfsumme** — eine `.sha256`-Datei ist jedem Release zur Überprüfung beigefügt.

---

## Erste Schritte

### Erster Start

Beim ersten Start ist die Schnipsel-Liste leer. Drücken Sie **Strg+N** (oder **Einfügen**), um Ihren ersten Schnipsel zu erstellen.

Geben Sie ihm einen kurzen, einprägsamen Titel — danach werden Sie suchen. Fügen Sie den Inhalt ein oder tippen Sie ihn ein. Optional können Sie ihn mit einem Passwort schützen. Drücken Sie **Strg+Enter** oder klicken Sie auf **Speichern**.

### Einen Schnipsel finden und kopieren

1. Drücken Sie **Strg+Alt+Space** aus jeder beliebigen Anwendung.
2. Beginnen Sie, den Titel des Schnipsels einzutippen. Die Liste filtert in Echtzeit.
3. Verwenden Sie **Pfeil hoch / runter**, um durch die Ergebnisse zu navigieren.
4. Drücken Sie **Enter**, um den ausgewählten Schnipsel in die Zwischenablage zu kopieren.
5. Wechseln Sie zu Ihrer Zielanwendung und fügen Sie ihn ein (**Strg+V**).

Den Titel im falschen Tastaturlayout getippt? Die Suche liest Ihre Eingabe auch so, als wäre sie auf denselben Tasten in jedem anderen in Windows installierten Tastaturlayout getippt. Ist zum Beispiel auch das englische Layout (USA) installiert, findet `yoo`, im deutschen Layout auf den Tasten von `zoo` getippt, trotzdem „zoo“; ebenso findet `іуфкср`, im ukrainischen Layout auf den Tasten von `search` getippt, „search“. Solche Treffer stehen nach den Schnipseln, die Ihre Eingabe so findet, wie Sie sie getippt haben. Das Suchfeld behält die getippten Zeichen, und Screenreader lesen sie so vor, wie Sie sie getippt haben; das Tastaturlayout selbst ändert sich nicht.

Verschlüsselte Schnipsel werden nur kopiert, wenn Sie es erlauben. Solange **Kopieren verschlüsselter Snippets erlauben** in den Einstellungen aus ist (so ist es voreingestellt), fragt **Enter** bei einem verschlüsselten Schnipsel nicht nach dem Passwort und kopiert nichts. Eine kurze Meldung sagt das und dass **Umschalt+Enter** den Schnipsel tippt; sie nennt auch, wo sich das Kopieren einschalten lässt. Screenreader lesen sie einmal vor. Ist das Kopieren erlaubt, fragt **Enter** zuerst nach dem Passwort. Der entschlüsselte Text kommt dann mit Markierungen in die Zwischenablage, durch die Windows ihn nicht in den Zwischenablageverlauf (`Win+V`) aufnimmt und nicht mit anderen Geräten synchronisiert. QuickSnippets entfernt ihn nach 1 Minute wieder aus der Zwischenablage, oder beim Beenden, falls Sie die App früher beenden. Entfernt wird nur diese Kopie: Kopieren Sie oder ein anderes Programm in der Zwischenzeit etwas anderes, bleibt es erhalten. Die Zeit lässt sich in den Einstellungen in der Gruppe „Zwischenablage“ ändern, dort lässt sich das Leeren auch ausschalten. Unverschlüsselte Schnipsel werden wie bisher kopiert, landen im Zwischenablageverlauf und bleiben in der Zwischenablage, bis etwas anderes kopiert wird.

Alternativ können Sie **Umschalt+Enter** (statt **Enter**) drücken, um den Schnipsel direkt in das zuvor aktive Fenster einzutippen — ohne Zwischenablage. Das Fenster wird ausgeblendet, der Fokus kehrt zur Zielanwendung zurück, und der Text wird Zeichen für Zeichen eingegeben. Wenn Sie in den Einstellungen **Methode für automatisches Tippen** auf **Über die Zwischenablage einfügen** stellen, wird der Text stattdessen eingefügt, sofort und genau so, wie er ist, und die Zwischenablage bekommt danach ihren vorherigen Inhalt zurück (siehe [Automatisch tippen](#automatisch-tippen) in den Einstellungen).

Drücken Sie **Strg+Umschalt+Enter**, um den Schnipsel ebenso zu tippen und danach in der Zielanwendung **Enter** zu drücken: In einem Chat-Programm sendet das den Schnipsel zum Beispiel als Nachricht. Das funktioniert nur bei einzeiligen Schnipseln; Zeilenumbrüche ganz am Ende werden weggelassen. Bei einem Schnipsel mit mehreren Zeilen passiert nichts, und eine kurze Meldung sagt, dass **Umschalt+Enter** ihn tippt; Screenreader lesen sie einmal vor. **Enter** wird erst gedrückt, wenn der Text in der Anwendung angekommen ist, **Umschalt**, **Strg**, **Alt** und die **Windows**-Taste losgelassen sind und die Tastatur noch in dem Fenster und Feld ist, in das der Text ging. Sonst drückt QuickSnippets kein **Enter** und spielt den Windows-Fehlerton: Der Text bleibt ungesendet in der Zielanwendung. Ein verschlüsselter Schnipsel fragt zuerst nach dem Passwort, wie bei **Umschalt+Enter**. **Strg+Enter** und **Alt+Enter** tun im Hauptfenster nichts.

Das QuickSnippets-Fenster blendet sich automatisch aus, wenn Sie zu einer anderen Anwendung wechseln.

### System-Tray

Das Anwendungssymbol befindet sich im System-Tray. Klicken Sie mit der rechten Maustaste darauf für schnellen Zugriff auf **Anzeigen**, **Neuer Schnipsel**, **Einstellungen** und **Beenden**.

---

## Tastenkürzel

### Global (funktioniert aus jeder Anwendung)

| Kürzel | Aktion |
|---|---|
| Strg+Alt+Space | QuickSnippets-Fenster anzeigen |

### Im Hauptfenster

> Alle Buchstabenkürzel (Strg+N, Strg+E, Strg+D, Strg+F usw.) verwenden die physische Tastenposition, sodass sie unabhängig vom aktiven Tastaturlayout des Betriebssystems funktionieren.

| Kürzel | Aktion |
|---|---|
| Pfeil hoch / runter | Auswahl in der Schnipsel-Liste bewegen |
| Pos1 / Ende | Zum ersten / letzten Schnipsel springen |
| Enter | Ausgewählten Schnipsel in die Zwischenablage kopieren (einen verschlüsselten nur, wenn sein Kopieren in den Einstellungen erlaubt ist) |
| Umschalt+Enter | Ausgewählten Schnipsel automatisch in die aktive Anwendung tippen, oder einfügen, wenn das in den Einstellungen gewählt ist |
| Strg+Umschalt+Enter | Ausgewählten Schnipsel automatisch in die aktive Anwendung tippen und danach dort Enter drücken (in Chat-Programmen sendet das die Nachricht); nur einzeilige Schnipsel |
| Strg+N oder Einfügen | Neuen Schnipsel erstellen |
| Strg+E | Ausgewählten Schnipsel bearbeiten |
| Strg+D oder Entf | Ausgewählten Schnipsel löschen (Entf nur, wenn im Suchfeld kein Text nach dem Cursor steht) |
| Strg+F oder / | Suchfeld fokussieren |
| Strg+, | Einstellungen öffnen |
| Strg+Umschalt+T | Helles / dunkles Design umschalten |
| Strg+Umschalt+1 | Nach Erstellungsdatum sortieren (erneut drücken für Richtungswechsel) |
| Strg+Umschalt+2 | Nach Änderungsdatum sortieren (erneut drücken für Richtungswechsel) |
| Strg+Umschalt+3 | Alphabetisch sortieren (erneut drücken für Richtungswechsel) |
| Strg+Umschalt+4 | Nach letzter Verwendung sortieren (erneut drücken für Richtungswechsel) |
| F1 | Hilfe zu den Tastenkürzeln anzeigen |
| Esc | Modal schließen / Suche leeren |
| Alt+F4 | Anwendung beenden |

> Im Suchfeld löscht Entf wie in jedem Textfeld Text, solange nach dem Cursor Text steht oder
> Text markiert ist. Steht nach dem Cursor kein Text, fragt Entf, ob der ausgewählte Schnipsel
> gelöscht werden soll. Hat Entf gerade Text gelöscht, drücken Sie zuerst eine andere Taste, zum
> Beispiel eine Pfeiltaste: So öffnet ein gedrücktes Entf nie die Löschbestätigung.

### In Formularen und Dialogen

| Kürzel | Aktion |
|---|---|
| Strg+Enter | Bestätigen / Speichern (funktioniert in allen Dialogen, einschließlich Beenden- und Löschbestätigung) |
| Esc | Abbrechen und Modal schließen |

---

## Einstellungen

Öffnen Sie die Einstellungen mit **Strg+,** oder über das Tray-Menü. Die Einstellungen sind in vier Gruppen aufgeteilt; unten stehen sie in derselben Reihenfolge wie im Dialog. Design und Sprache ändern sich sofort bei der Auswahl, sodass Sie sie ausprobieren können. **Speichern** (oder **Strg+Enter**) übernimmt alle Änderungen; **Abbrechen**, **Esc** oder ein Klick neben den Dialog stellt das vorherige Design und die vorherige Sprache wieder her und verwirft die übrigen Änderungen. Unten im Dialog steht die Programmversion; Screenreader lesen sie nach dem Dialogtitel vor.

### Darstellung und Sprache

- **Design**: Dunkel oder Hell.
- **Sprache**: Wie in Windows, English, Українська oder Deutsch.

### Start und Beenden

- **Mit Windows starten**: QuickSnippets startet bei der Anmeldung bei Windows. Gilt ab der nächsten Anmeldung. Lässt Windows die Änderung nicht zu (zum Beispiel, weil eine Richtlinie oder Sicherheitssoftware sie blockiert), bleibt der Einstellungsdialog offen und meldet das unter der Einstellung: Die Einstellung behält ihren bisherigen Wert, Ihre anderen Änderungen werden gespeichert.
- **Minimiert im Infobereich starten**: Beim Start ist nur das Symbol im Infobereich zu sehen. Gilt ab dem nächsten Start; das Fenster öffnet sich mit **Strg+Alt+Space**.
- **Vor dem Beenden nachfragen**: Alt+F4 und die Schließen-Schaltfläche des Fensters fragen zuerst nach. **Esc** blendet das Fenster nur aus, und **Beenden** im Tray-Menü schließt die App ohne Nachfrage.

### Zwischenablage

- **Kopieren verschlüsselter Snippets erlauben**: standardmäßig aus. Solange es aus ist, fragt **Enter** oder ein Klick auf einen verschlüsselten Schnipsel nicht nach dem Passwort und kopiert nichts; eine kurze Meldung sagt das und dass **Umschalt+Enter** den Schnipsel tippt. Schalten Sie es ein, wenn Sie einen verschlüsselten Schnipsel dort brauchen, wo das automatische Tippen nicht funktioniert, zum Beispiel in einem Fenster, das als Administrator läuft: Dort fügen Sie ihn dann mit **Strg+V** ein. Unverschlüsselte Schnipsel werden unabhängig von dieser Einstellung kopiert.
- **Zwischenablage nach dem Kopieren eines verschlüsselten Snippets leeren**: Nie, Nach 30 Sekunden, Nach 1 Minute (Standard) oder Nach 5 Minuten. Gilt für verschlüsselte Schnipsel, die mit **Enter** kopiert wurden, also nur, wenn ihr Kopieren erlaubt ist; die Zeit lässt sich auch vorher wählen. Ist die Zeit um, leert QuickSnippets die Zwischenablage, aber nur, wenn sie noch diese Kopie enthält; was Sie oder ein anderes Programm in der Zwischenzeit kopiert haben, bleibt erhalten. Beenden Sie QuickSnippets vorher, entfernt es die Kopie beim Beenden. Kopien unverschlüsselter Schnipsel entfernt es nie.

### Automatisch tippen

- **Methode für automatisches Tippen**: **Zeichen für Zeichen tippen** (Standard) oder **Über die Zwischenablage einfügen**. Tippen sendet den Schnipsel als Tastendrücke und berührt die Zwischenablage nie. Einfügen legt den Schnipsel kurz in die Zwischenablage, drückt **Strg+V** in der Zielanwendung und gibt der Zwischenablage danach ihren vorherigen Inhalt zurück: Text, formatierten Text, ein Bild, kopierte Dateien oder nichts. Es geht sofort, auch bei langen Schnipseln, und lässt den Text genau so, wie er ist; Zeilenumbrüche kommen als Windows-Zeilenumbrüche an. Weder der Schnipsel noch der zurückgegebene Inhalt landet im Zwischenablageverlauf (`Win+V`) oder in der Cloud-Zwischenablage, und wenn Sie während des Einfügens etwas anderes kopieren, bleibt Ihre Kopie erhalten. Der Schnipsel wird stattdessen getippt und die Zwischenablage bleibt, wie sie ist, wenn sie eine Kopie enthält, die ein Passwort-Manager als privat markiert hat, mehr als 64 MB oder Inhalt, der sich nicht zurückgeben lässt, oder wenn ein anderes Programm sie belegt hält; ebenso in PuTTY, KiTTY und mintty (Git Bash), wo **Strg+V** nicht einfügt, und wenn **Umschalt**, **Strg**, **Alt** oder die **Windows**-Taste 2 Sekunden nach **Umschalt+Enter** noch gedrückt ist. Mit **Strg+Umschalt+Enter** wird **Enter** gedrückt, sobald die Zielanwendung den Text übernommen hat, solange er noch in der Zwischenablage ist; ist eine Taste 2 Sekunden nach **Strg+Umschalt+Enter** noch gedrückt, wird nichts eingefügt oder getippt, und der Windows-Fehlerton ertönt. Verschlüsselte Schnipsel werden nur eingefügt, solange **Kopieren verschlüsselter Snippets erlauben** an ist, sonst getippt. Übernimmt die Zielanwendung den Text nicht innerhalb von 2 Sekunden oder lässt sich die Zwischenablage nicht zurückgeben, ertönt der Windows-Fehlerton. Was QuickSnippets zurückgibt, trägt dieselben privaten Markierungen; nach einem Neustart von QuickSnippets tippt das nächste Einfügen darüber deshalb, bis Sie etwas anderes kopieren.
- **Verzögerung zwischen Zeichen, ms**: für das Tippen Zeichen für Zeichen, von 0 bis 1000 (Standard: 1). `0` ist am schnellsten. Wenn Zeichen im Zielprogramm fehlen oder in falscher Reihenfolge erscheinen, versuchen Sie 10–50. **Hinweis:** Automatisches Tippen, getippt oder eingefügt, funktioniert nicht in Anwendungen mit erhöhten Berechtigungen (Als Administrator ausführen); QuickSnippets spielt dann den Windows-Fehlerton.

---

## Lizenz

[MIT](LICENSE) — Copyright (c) 2026 Ruslan Iskov
