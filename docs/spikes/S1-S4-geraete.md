# S1 und S4: iPad, Firefox und Schul-PC

Stand: 2026-12-03. **Die Prüfung auf echten Geräten steht aus.** Bis die Tabellen unten
ausgefüllt sind, verspricht das Projekt weder iPad noch Safari noch Offline-Betrieb.

## Automatisch geprüft (kein Ersatz für Geräte)

`e2e/test_app.py` gegen den Release-Build, auf einem Windows-PC:

| Engine | Womit | Ergebnis |
| --- | --- | --- |
| Chromium | installiertes Edge | alle Tests bestanden |
| Firefox | Playwright-Firefox 159 (nicht das normale Firefox) | alle Tests bestanden |
| WebKit | Playwright-WebKit 27.2 unter Windows (nicht Safari) | alle Tests bestanden |

Darin: Run, `input()`, Debuggen mit Schritt zurück und Haltepunkt, Stopp, mehrere Dateien,
Neuladen, Start ohne Server, die Größen 1366×768, 1366×657, 820×1180, 1180×820 und 375×667,
die Ansicht je Funktionsaufruf, Fehlerlinks, gefaltete Ausgaben, die Teiler, die eigenen Dialoge, der Home-Bildschirm-Hinweis sowie die Symbolleiste mit simulierter Berührung.

Nicht prüfbar auf diesem Weg: Bildschirmtastatur, Textauswahl mit dem Finger, Diktat,
Magic Keyboard, Home-Bildschirm-App, Flugmodus, VoiceOver, Speicher und Tempo alter Geräte,
das Löschen von Website-Daten durch Safari.

## Noch zu prüfen

Seite: die veröffentlichte Version oder ein eigener Server mit dem Stand, der geprüft werden
soll. Gerät, System und Datum dazuschreiben. Ergebnis: ✅, ❌ (mit Beschreibung) oder „nicht
möglich“.

### iPad (Safari)

Gerät: ______ iPadOS: ______ Datum: ______

| # | Schritt | Erwartet | Ergebnis |
| --- | --- | --- | --- |
| 1 | Seite öffnen, bis „Bereit“ messen (erster Besuch, zweiter Besuch) | Sekunden notieren | |
| 2 | Programm mit `input()` ausführen | Eingabe in der Kommandozeile möglich | |
| 3 | Debuggen, Schritt zurück, Haltepunkt durch Tippen auf die Zeilennummer | wie am PC; keine Bildschirmtastatur beim Haltepunkt | |
| 4 | Text mit dem Finger auswählen, kopieren, einfügen | Griffe und Menü von iPadOS | |
| 5 | Tippen mit Bildschirmtastatur, Symbolleiste benutzen | Editor bleibt sichtbar, Tastatur bleibt offen | |
| 6 | Diktat in den Editor | Text erscheint einmal | |
| 7 | Magic Keyboard: `⌃5` bis `⌃8`, `⌘S`, `⌘Z`, eckige Klammern (`⌥5`/`⌥6`) | Kürzel wirken, Klammern tippbar | |
| 8 | „Zum Home-Bildschirm“, App von dort öffnen | startet; die Dateien aus Safari sind dort **nicht** (bitte bestätigen) | |
| 9 | Nach einmaligem Laden: Flugmodus, App neu starten, Programm ausführen | läuft ohne Netz | |
| 10 | Langes Programm (500 Zeilen) tippen | keine spürbare Verzögerung | |
| 11 | VoiceOver: Ausführen finden, Ausgabe hören, Editor verlassen | ohne Falle | |
| 12 | Nach 8 Tagen ohne Besuch erneut öffnen (Safari, nicht Home-Bildschirm) | Dateien noch da? | |
| 13 | Erster Besuch in Safari: Hinweis zum Home-Bildschirm, „OK“, neu laden | Hinweis erscheint einmal, nicht in der Home-Bildschirm-App | |
| 14 | Datei umbenennen und eine ungespeicherte Datei schließen | Tastatur erscheint beim Namen, Dialog bleibt sichtbar | |
| 15 | Rekursive Funktion debuggen, in der Leiste der Aufrufe einen früheren antippen | dessen Quelltext und Werte erscheinen, die Marke ist sichtbar | |
| 16 | Querformat: Teiler zwischen Editor und Kommandozeile mit dem Finger ziehen | folgt dem Finger, Seite scrollt nicht mit | |

### Schul-PC (1366×768) und Firefox

Gerät: ______ Browser: ______ Datum: ______

| # | Schritt | Erwartet | Ergebnis |
| --- | --- | --- | --- |
| 1 | Bis „Bereit“ messen (erster und zweiter Besuch) | Sekunden notieren | |
| 2 | Ausführen, `input()`, Debuggen, Stopp in Endlosschleife | wie oben | |
| 3 | `F5`, `Ctrl+F5`, `F6`, `F7`, `F8`, `Ctrl+S`, `Ctrl+F2` | wirken in der App, nicht im Browser | |
| 4 | Deutsche Tastatur: `[]{}|@\~` im Editor | tippbar | |
| 5 | Datei speichern und wieder öffnen | Inhalt gleich | |
| 6 | Netzwerkkabel ziehen, Seite neu laden | läuft weiter | |
