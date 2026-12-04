# Architektur- und Entwicklungsplan: Thonny-Neuimplementierung (`visoire/thonny`)

> Stand: 2026-12-03 · Status: Phase 0 weitgehend umgesetzt, erste Teile aus Phase 1 und 2 (`0.1.0-alpha.4`, **teilweise produktiv / pre-alpha**) · Repo: `https://github.com/visoire/thonny`
>
> Verbindlich für jede Änderung: [`PRINCIPLES.md`](../PRINCIPLES.md). Der offene Arbeitsstand steht in [`ROADMAP.md`](../ROADMAP.md), Änderungen in [`CHANGELOG.md`](../CHANGELOG.md). Dieser Plan beschreibt das Ziel und die Gründe, nicht den Ist-Stand (Abschnitt „Ist-Stand“ unten).
>
> Grundlage: gelesene Quellen in diesem Workspace (Thonny 5.0.1 Quellcode, Annamaa-Paper, `craft-libs-main`, `Structorizer`, `references/*`). Wo eine Aussage nicht aus diesen Dateien stammt, sondern aus allgemeinem Plattformwissen, ist sie mit **(verifizieren)** markiert und einem Spike in Phase 0 zugeordnet.

---

## Ist-Stand (0.1.0-alpha.4, 2026-12-03)

„Umgesetzt“ heißt: gebaut und in Chromium unter Windows ausprobiert (auch in Handy- und Tablet-Breite). **Nichts davon wurde auf einem echten iPad, in Safari oder in Firefox getestet.**

**Umgesetzt in `0.1.0-alpha.1`/`.2`:** Cargo-Workspace mit `protocol`, `debugger`, `app`, `web` (Leptos), `desktop` (Gerüst); `thonny_rt` mit NiceTracer-Port, `input()` und Shell; Pyodide 0.29.5 im Worker; eigener Service Worker für Cross-Origin-Isolation; Editor (noch Textfeld), Shell, Variablen, Aufrufstapel, Fehleranzeige; Debuggen mit Ausdrucks-Box, Drüber/Hinein/Heraus/Weiter/Bis zum Cursor/Schritt zurück/Haltepunkte; Simple/Regular, Hell/Dunkel, 13 Sprachen (KI-Übersetzungen, nicht muttersprachlich geprüft), Syntaxfarben, neues Design; CI.

**Neu in `0.1.0-alpha.3`:**
- Mehrere Dateien in Tabs; eigene Module importieren, Textdateien lesen und schreiben.
- Suchen/Ersetzen, Gehe zu Zeile.
- Mehrzeilige Eingabe in der Shell; Unterbrechen (`Ctrl+C`) über den Interrupt-Puffer, ohne den Python-Zustand zu verlieren.
- Assistent mit Hinweisen zu häufigen Fehlern (eigene Texte, kein Port der Thonny-Helfer).
- Gliederung (Outline), Hilfe-Dialog mit Tastenkürzeln.
- `turtle` im Panel (eigene Implementierung in `thonny_rt`, Zeichenbefehle über das Protokoll, Version 2).
- Debuggen springt in eigene Module (Import-Hook für `.py`-Dateien neben dem Programm); der Editor folgt der laufenden Datei, „Bis zum Cursor“ wirkt auch dort.
- Alle Dateien als ZIP herunterladen (eigener kleiner Schreiber ohne Kompression, keine neue Abhängigkeit).
- Haltepunkte bleiben erhalten und wandern mit ihren Zeilen.
- Warnung und Wahl, wenn ein zweiter Tab andere Dateien gespeichert hat.
- Der Service Worker speichert nach dem Laden von Python alle Dateien und entfernt alte Build-Stände.

**Neu in `0.1.0-alpha.4`:**
- Öffentliche Seite <https://visoire.github.io/thonny/> (Job `site` in `ci.yml`, nur nach bestandenen Prüfungen), mit Lizenztexten.
- Stopp beim Debuggen oder bei wartendem `input()` beendet das Programm, ohne Python neu zu laden.
- Der Editor scrollt zur Stelle, an der der Debugger steht.
- Service Worker: Pyodide und Dateien mit Hash kommen zuerst aus dem Cache.
- Kleinigkeiten: `turtle`-Canvas wird nicht bei jedem Zeichnen neu angelegt, PNG-Icon für iOS, Link zu Quellcode und Lizenzen.

**Seit `0.1.0-alpha.4`, noch ohne neue Version (auf der öffentlichen Seite seit 2026-12-04):**
- Editor ist CodeMirror 6 (Brücke `web/editor-bridge.js`, ohne Node und ohne Bundler; `tools/fetch_codemirror.py` holt gepinnte Pakete mit Hash-Prüfung). Klammerpaare, Rückgängig je Datei, Farben bis ca. 200 000 Bytes, Befehl „Haltepunkt umschalten“.
- Gliederung bremst lange Programme nicht mehr (zählte die Zeilen für jede Definition neu).
- Beim Debuggen hat jeder Funktionsaufruf eine eigene Ansicht (Quelltext der Funktion, Ausdrucks-Box, lokale Variablen) und eine Leiste der Aufrufe; eine Ansicht zur Zeit, keine beweglichen Fenster.
- Fehlerstellen in der Shell anklickbar, sehr lange Ausgabezeilen gefaltet, Teiler zwischen Editor, Shell und Seitenbereichen (nur breite Fenster).
- Eigene Dialoge statt `prompt`/`confirm`, Speichern erst kurz nach dem Tippen, mehr Zeichen in der Symbolleiste, Home-Bildschirm-Hinweis auf iPad/iPhone; Binärdateien und Ordner bleiben bis zum Neustart von Python.
- In Chromium unter Windows ausprobiert (Maus und Tastatur, Release-Build auch ohne Server); **nicht** mit dem Finger auf einem echten Gerät.
- Ordner (`/` im Namen), Binärdateien (OPFS, sonst IndexedDB), ZIP öffnen, Files-Panel (Baum der offenen Dateien) und Einstellungsdialog. Texte liegen weiter in `localStorage`, weil nur das beim Schließen der Seite noch geschrieben werden kann. Eigener ZIP-Leser, Entpacken mit `miniz_oxide`. Protokoll Version 5.
- Erste native Desktop-App (`crates/desktop`, Feature `gui`): Fenster auf craft-ui/egui, CPython des Rechners als Unterprozess (`thonny_rt` über stdin/stdout). Nur unter Windows im Fenster geprüft; ohne Installer, Heap, Object inspector, Plotter, Ansicht je Aufruf und Umbenennen.
- Browser-Tests (`e2e/`, Playwright für Python) in Chromium, Firefox und WebKit, auch in der CI vor der Veröffentlichung (in CI erstmals grün am 2026-12-04). Geräte-Checkliste: [`spikes/S1-S4-geraete.md`](spikes/S1-S4-geraete.md).

**Wichtigste Lücken gegenüber Thonny:**
- Vervollständigung und Aufruf-Hinweise nur ohne Ausführen des Programms ermittelt; nicht in der Desktop-App und nicht am Shell-Prompt.
- Program tree, Notes/TODO.
- `turtle`-Ereignisse (Tasten, Maus, Timer), `undo`, Bilder, eigene Formen.
- Pakete (`micropip`), `matplotlib`, MicroPython-Geräte.
- Dateiansicht nur für offene Dateien; Einstellungsdialog ohne Tabbreite, Zeilenumbruch und Wahl des Interpreters.

Vollständige Gegenüberstellung: Tabelle „Compared with Thonny 5.0.1“ in [`ROADMAP.md`](../ROADMAP.md).

**Abweichungen vom Plan:**
- CodeMirror wird nicht mit esbuild gebündelt, sondern als einzelne, nicht minifizierte ESM-Module ausgeliefert (ca. 1,2 MB, komprimiert ca. 300 KB).
- Statt `coi-serviceworker` eine eigene, unabhängige Implementierung in `web/sw.js` (Technik wie dort).
- Die Crates `assist`, `analysis`, `plotter`, `project`, `i18n`, `device`, `instrument`, `runtime-*` und `xtask` gibt es noch nicht; Fehlerhinweise, Gliederung, Dateien und Übersetzungen liegen als Module in `app`.
- Texte liegen in `localStorage`, nur Dateien, die kein Text sind, in OPFS (Ersatz: IndexedDB).
- Stopp beendet bei einem rechnenden Programm außerhalb des Debuggers weiterhin den Worker; beim Debuggen und bei `input()` endet nur das Programm (`debug_stop`, dann `reset`). „Unterbrechen“ wirkt nicht während des Debuggens.
- Die Pages-Veröffentlichung ist ein Job in `ci.yml` bei Push auf `main`, kein eigenes `pages.yml` nur für Tags.
- Offline-Start: in Chromium geprüft (Release-Build; alle Dateien werden nach dem Laden von Python gespeichert), nicht auf iPad; wird noch nicht versprochen.

**Offen aus Phase 0:** Spikes S1, S3, S4, S5 (brauchen ein echtes iPad bzw. ein Desktop-Fenster). S2 ist unter CPython und im Browser (Pyodide) geprüft, aber noch ohne automatischen Event-Vergleich beider Engines.

---

## 0. Kurzfassung der Entscheidungen

| # | Frage | Entscheidung | Begründung in einem Satz |
|---|---|---|---|
| E1 | UI im Web | **Rust-Kern + DOM-Web-Shell** (Leptos, CodeMirror 6 als einziger JS-Baustein). Kein egui im Browser. | Ein Canvas-UI (egui) kann auf iPad-Safari keine nativen Selektions-Griffe, Lupe, Diktat, Autokorrektur-Unterdrückung pro Feld und Screenreader liefern; das ist für eine Schul-IDE der Kernpfad, nicht ein Randfall. |
| E2 | UI nativ (Windows/macOS/Linux) | **craft-ui / egui** (Craft-Shell, Docking, AccessKit) | Dort spielt egui seine Stärken aus und erfüllt das Craft-Design 1:1. |
| E3 | Gemeinsamer Code | Alles außer dem Rendern liegt in Rust-Crates, die für `wasm32-unknown-unknown` **und** nativ bauen: Protokoll, Debugger-Zustandsmaschine inkl. Verlauf/Step-back, Befehle/Menüs/Shortcuts, Assistant, Plotter, Outline, Einrückung, Projekt-/Dateimodell, Einstellungen, i18n, Theme-Tokens. | Zwei dünne Schalen über einem gemeinsamen View-Model statt zwei Apps. |
| E4 | Python im Web | **Pyodide (CPython in WASM)** in einem Web Worker, selbst gehostet. | Nur echtes CPython liefert `ast`, `sys.settrace`, identische Fehlermeldungen (Basis des Assistant) und die Standardbibliothek; das ist für Thonny-Parität nicht verhandelbar. |
| E5 | Python nativ | **Echtes CPython** als Subprozess (System-Python oder mitgeliefertes python-build-standalone), JSON über stdio – wie Thonny. | Volle Kompatibilität, `pip`, echte Dateien. |
| E6 | AST-Debugger | **Port von Thonnys `NiceTracer` (MIT) als Python-Laufzeitmodul `thonny_rt`**, das in CPython und Pyodide identisch läuft. Der Rust-Kern hält Zustände, Verlauf, Step-back und das Modell der Ausdrucks-Box. | Bewährte Semantik, Original-Zeilennummern bleiben erhalten (AST wird mit Originalpositionen kompiliert), schnellster Weg zu echter Parität. |
| E7 | RustPython | **Nicht** als Engine. Höchstens Parser-Bausteine aus dem Ruff-Ökosystem (`ruff_python_parser`, MIT) für Outline/Analyse in Rust. | Unvollständige Stdlib, abweichende Fehlermeldungen, keine Pakete; widerspricht Ziel 1 (Vertrautheit). |
| E8 | MicroPython | Geräte (Pico/ESP32/micro:bit) per **Raw-Paste-REPL**: nativ über serielle Schnittstelle, im Web über WebSerial/WebUSB (nur Chromium). Optionale **MicroPython-WASM-„Lite“-Engine** erst ab v1.0. | Safari/iPadOS hat weder WebSerial noch WebUSB noch WebBluetooth **(verifizieren, Stand iPadOS 26)**; das muss offen kommuniziert werden. |
| E9 | `input()`/Stepping blockierend | `SharedArrayBuffer` + `Atomics.wait` im Worker; COI ohne Server-Header über den eigenen Service Worker (Technik von `coi-serviceworker`, MIT). Fallback ohne COI (synchrones XHR, `sync-message`-Muster): eigene Umsetzung in `web/sw.js`; Interrupt geht dort nicht, nur Stop. Ohne HTTPS/`localhost` gehen `input()` und Debuggen nicht, die App sagt das. | Beides in WebTigerPython produktiv erprobt (`src/pyodide/pyodideStore.ts`, `src/file_system/fileWorkerSyncMessageProxy.ts`). |
| E10 | Lizenz | **MIT OR Apache-2.0** (wie craft-libs); aus Thonny portierte Dateien tragen zusätzlich Thonnys MIT-Hinweis. Kein Code aus pyide (AGPL-3.0), WebTigerPython (MPL-2.0) oder Structorizer (GPL-3.0) kopieren. | Kompatibel mit Thonny (MIT) und craft-libs (MIT/Apache-2.0); Copyleft-Referenzen nur als Ideenquelle. |
| E11 | Name | **„Thonny“** für die Web-Version, mit Erlaubnis von Aivar Annamaa (D1 geklärt, festgehalten am 2026-12-03). | Vertraut für die Nutzer; der Hinweis „nicht verbunden mit dem Thonny-Projekt“ bleibt. |

---

## 1. Executive Summary & Produktvision

**Was wir bauen:** Eine freie Neuimplementierung von Thonny, die sich für jemanden, der Thonny Desktop kennt, sofort „richtig“ anfühlt – gleiche Panels (Editor, Shell, Variables, Stack, Assistant, Plotter, Files, Outline, Heap, Object inspector), gleiche Shortcuts (F5 Run, Ctrl+F5 Debug, F6/F7 Step over/into, F8 Resume (Step out hat in Thonny 5.0.1 kein Kürzel), Ctrl+F8 Run to cursor, Ctrl+B Step back, Ctrl+F2 Stop/Restart, Ctrl+D EOF), gleicher Simple/Regular-Modus, gleiche Ausdrucks-für-Ausdrucks-Auswertung – aber:

1. **im Browser ohne Installation**, offline als PWA, auf dem iPad als First-Class-Ziel (Touch, Bildschirmtastatur, Magic Keyboard, Pencil),
2. **ohne Server und ohne Datenabfluss** (Privacy by Design, GitHub-Pages-fähig, CSP ohne Fremd-Origins),
3. **im modernen Craft-Look** (Tokens aus `craft-theme`, Light/Dark),
4. **nativ schnell** auf dem Desktop (Rust + egui/craft-ui, echtes CPython).

**Was „Rust-Geschwindigkeit“ ehrlich bedeutet:** Python-Code wird nicht schneller, weil die IDE in Rust geschrieben ist – er läuft in CPython bzw. Pyodide. Rust macht schnell: Start der IDE, Editor-Latenz, Analyse (Outline, Einrückung, Plotter-Parsing), Debugger-Verlauf/Step-back über Tausende Zustände, Rendering der Panels. Der Tracer selbst läuft in Python (wie in Thonny); seine Kosten sind für Schulprogramme akzeptabel und durch einen „faster“-Modus (zeilenweise, wie Thonnys `FastTracer`) abfederbar.

**Pädagogischer Kern (aus dem Paper):** Thonny macht Programmvisualisierung zum natürlichen Teil des Arbeitsflusses: Schritt für Schritt durch Anweisungen und (Teil-)Ausdrücke, eine kleine Box über dem Ausdruck ersetzt jeden Teilausdruck durch seinen Wert, beim *Step into* öffnet sich pro Funktionsaufruf ein eigenes Fenster mit Quelltext und lokalen Variablen (wichtig für Rekursion), und ein Heap-Modus zeigt IDs statt Werte, um Referenzen zu erklären. Diese vier Visualisierungen sind die Messlatte für „Thonny-Parität“ – nicht die Menüvollständigkeit.

---

## 2. Befund aus den Quellen

### 2.1 Thonny 5.0.1 (MIT, © 2026 Aivar Annamaa – `LICENSE.txt`)

Hinweis: Das Paper (2015) nennt noch GPLv3; die vorliegende 5.0.1 ist MIT. Für uns gilt die Lizenz des Codes, den wir lesen: MIT.

| Bereich | Datei(en) | Relevanz für uns |
|---|---|---|
| Workbench, Views, Modi | `workbench.py` (99 KB) | `add_view(cls, label, default_location)` mit Positionen `nw/ne/s/se/e`; `general.ui_mode` = `simple` (Standard auf Raspberry Pi) / `regular` / `expert`; `SIMPLE_MODE_VIEWS = ["ShellView"]`; im Simple-Modus Toolbar mit Beschriftung unter Icons (`compound="top"`). |
| Views | `plugins/*.py` | Shell `s`, Variables `ne`, Files `nw`, Outline `ne`, Notes `ne`, Help `ne`, Stack `se`, Exception `s`, Assistant `se` (unsichtbar per Default), Heap `e`, Object inspector `se`, Program tree (AST) `s`, TODO `s`, Events `se`. |
| Ausführung | `running.py` (58 KB), `backend.py` | Runner/Proxy-Architektur: Frontend schickt Befehle, Backend-Prozess antwortet mit Events (`ToplevelResponse`, `DebuggerResponse`). Run = F5 (+ Ctrl+R), Stop/Restart = Ctrl+F2, EOF/Soft-Reboot = Ctrl+D, Run in Terminal = Ctrl+T. |
| Debugger-Frontend | `plugins/debugger.py` | Befehle `runresume`, `debug_nicer` (Ctrl+F5), `debug_faster` (Shift+F5), `step_over` (F6), `step_into` (F7), `step_out` (ohne Kürzel; `runresume` liegt auf F8), `run_to_cursor` (Ctrl+F8), `step_back` (Ctrl+B). Im Simple-Modus wird Run zu Run/Resume. |
| **AST-Tracer** | `plugins/cpython_backend/cp_tracers.py` | `NiceTracer`: parst den Code, taggt Knoten, fügt Marker-Aufrufe ein (`_thonny_hidden_before_stmt`, `…_after_stmt`, `…_before_expr`, `…_after_expr`), installiert sie als Builtins, kompiliert den **modifizierten AST mit Originalpositionen**. `sys.settrace` sieht Aufrufe der Marker-Funktionen als `call`-Events → Events `before_statement`, `after_expression` (mit Wert) usw. Eigener „custom stack“ aus `call`/`return`-Events; jeder Zustand wird in `_saved_states` gespeichert (Grundlage für Step back). `FastTracer` arbeitet zeilenweise. Importierte Nutzer-Module werden über einen eigenen `SourceFileLoader` ebenfalls instrumentiert. |
| Positionen | `ast_utils.py` | `mark_text_ranges` nutzt noch `asttokens`. Seit Python 3.8 liefert `ast` selbst `end_lineno/end_col_offset` → für uns überflüssig. **Falle:** `col_offset` ist ein **UTF-8-Byte-Offset**, Editoren rechnen in Zeichen/UTF-16 → Umrechnung im Kern. |
| Assistant | `assistance.py`, `plugins/stdlib_error_helpers.py` | `ErrorHelper`-Klassen je Fehlertyp (`SyntaxError`, `NameError` mit Namensähnlichkeit, `AttributeError`, `OSError`, `TypeError`), `ProgramAnalyzer` (pylint/mypy-Plugins). |
| Shell & Plotter | `shell.py` (80 KB) | `ShellView`, `ShellText`, `PlotterCanvas` (Plotter liest Zahlenreihen aus der Shell-Ausgabe). |
| Editor-Logik | `editors.py`, `roughparse.py`, `codeview.py`, `tktextext.py` | Einrückungslogik (roughparse, aus IDLE abgeleitet) – in Rust neu schreiben, nicht 1:1 portieren. |
| Geräte | `plugins/micropython`, `rpi_pico`, `esp`, `microbit`, `circuitpython` | Raw-REPL/Paste-Mode-Protokoll, Dateioperationen auf dem Gerät – Protokolllogik ist MIT und portierbar. |
| i18n | `locale/` | ~40 Sprachen inkl. `de_DE` als `.po` → Import-Skript in unser Katalogformat. |

### 2.2 craft-libs (`craft-libs-main`, MIT OR Apache-2.0)

Fakten aus `README.md`, `CHANGELOG.md`, `Cargo.toml`, `docs/`:

- **Zwei Stände:** Release-Tag `v0.1.0` (2026-10-12) enthält nur fünf Crates (`craft-ui` mit Docking/Tabs/Splits/Toolbar-Overflow, `craft-settings`, `craft-quit`, `craft-atomic`, `craft-print`) auf **egui 0.36**. `main` ist deutlich weiter: ~157 Crates, `craft-ui` als Fassade über sechs Crates (`contract`, `widgets`, `panels` inkl. Docking/Dialogen, `canvas`, `patterns`, `shell` mit eframe-Einstieg), auf einem **egui-0.37-Fork** (`storytold/egui`, fester `rev`). Rust **1.95+**, Edition 2024, resolver 3.
- **WASM-Status:** Der CHANGELOG sagt „`craft-ui` supports native and WASM use“, der UI-Gate prüft einen wasm-Build der Fassade. `craft-settings` hat auf `main` `LocalStorageFiles` für wasm (in v0.1.0 nur native Persistenz). Es gibt Web-Bausteine: `craft-web-host` (Host-Nachrichten Seite↔App), `craft-web-api` (`window.<app>`-Befehls-API), `craft-platform` Feature `browser` (Downloads, Dateiwahl über `rfd`), `craft-quit` `web::hold_leave` (`beforeunload`).
- **Eingabe/A11y:** Eigene IME-Engine (Preedit, Commit, Surrounding Text, Caret-Rect für das OS), `PointerKind { Mouse, Pen, Touch }`, `MultiTouch` (Pan/Zoom/Rotation), AccessKit-Rollen und -Bäume in Tests. Bekannte Grenze laut CHANGELOG: Font-Abdeckung, BiDi und Screenreader „hängen von App und Upstream ab“ (Issue #17).
- **GPU:** `craft-ui-shell` nutzt eframe mit `wgpu`-Feature; `craft-gpu-wgpu` → WebGPU im Web. Hinweis in `contract-api.md`: Texturgrenze 2048 auf manchen älteren GPUs und WebGL.
- **Agenten-/Repo-Regeln (`AGENTS.md`):** u. a. Regel 11 „Apps SHOULD be Rust only: no handwritten JavaScript or TypeScript“, Regel 14 „Panels ändern Zustand nur über registrierte Befehle; jede Funktion auch ohne GUI über die Automations-Schnittstelle“, Regel 16 „UI-Text über Übersetzungssystem, Englisch als Schlüssel“, Regel 21 Barrierefreiheit (Fokus, Rollen, 4.5:1), Regel 23 Clean-Room (kein GPL/LGPL/AGPL-Quelltext lesen).

**Bewertung craft-libs für dieses Projekt:**

| Ziel | Eignung | Grenze |
|---|---|---|
| Native Desktop-Shell | **Sehr gut**: Docking, Dialoge, Keymap, Themes, Settings, Quit-Handling, AccessKit. | Pin auf `main`-`rev` nötig (v0.1.0 zu dünn); egui-Fork statt crates.io-egui. |
| Web (Desktop-Browser, Maus/Tastatur) | **Gut**, technisch lauffähig. | Canvas-Rendering: keine Browser-Suche, keine native Textauswahl, Screenreader im Web praktisch nicht versorgt **(verifizieren: AccessKit-Web-Backend in eframe)**. |
| Web auf iPad (Touch + Bildschirmtastatur) | **Riskant** für Texteditor und Shell. | Keine nativen Selektions-Griffe/Lupe/Kontextmenü (Kopieren/Einsetzen), Bildschirmtastatur hängt an einem versteckten Eingabefeld, Autokorrektur/Autocapitalize/Diktat schwer steuerbar, WebGPU erst ab Safari 26, ältere iPads brauchen WebGL-Fallback **(verifizieren)**. |
| Gemeinsame Nicht-UI-Crates (Theme, i18n, Keymap, Settings, Sniff, Zip) | **Gut**, viele sind wasm-sicher. | `craft-keymap` mit Feature `egui` nur nativ nötig. |

### 2.3 Structorizer Web (`School-dev/Structorizer`, GPL-3.0-or-later, React/TS)

Übernehmbare **Muster** (keine Code-Übernahme ins MIT-Repo, außer Dateien, die nachweislich vollständig eigene Arbeit des Rechteinhabers sind und von ihm neu lizenziert werden):

- **Zwei Auslieferungen:** Web-Version (`index.html` + `assets/`) und Single-File-Edition. Für uns: Web-Version + **Offline-ZIP**; eine Single-File-Edition ist mit Pyodide (mehrere MB WASM + Stdlib) nicht sinnvoll.
- **Privacy-CSP** im Build (`vite.config.ts`): `default-src 'self'`, `connect-src 'none'`, `object-src 'none'`, `form-action 'none'`, `referrer no-referrer`. Für uns: `connect-src 'self'` (Pyodide-Pakete vom eigenen Origin), plus `'wasm-unsafe-eval'` **(verifizieren, ob Pyodide mehr braucht)**.
- **PWA:** eigener Precache-Service-Worker, der nur Build-Assets cacht, keine Fremd-Origins.
- **iPad (`src/ui/ipad.ts`, `docs/ipados-native-guide.md`):** Pointer Events Level 3 (Druck, Neigung), `TouchArbitrator` (Handballen-Erkennung), 2-Finger-Tipp = Undo, 3-Finger-Tipp = Redo, `bindVisualViewport()` zur Anpassung an die Bildschirmtastatur, „Zum Home-Bildschirm“-Hinweis einmalig in Safari, Magic-Keyboard-Ersatz für F-Tasten, optionaler Capacitor-Wrapper.
- **Craft-Design im Browser** über CSS, nicht egui.
- **Schul-Deployment:** `packaging/HOSTING.md` (Schulserver, XAMPP, Nextcloud, GitHub Pages), Release-Skript, Pages-Workflow.

### 2.4 Python-im-Browser-Referenzen

| Referenz | Lizenz | Was wir lernen | Was wir nicht tun |
|---|---|---|---|
| `webtp-core-main` (WebTigerPython 1.9.1) | **MPL-2.0** | Pyodide (`^0.29.0`) im Worker, `setInterruptBuffer` für Stop, Synclink über `SharedArrayBuffer` wenn `crossOriginIsolated`, sonst `sync-message`-Kanal über Service Worker (synchrones XHR); eigene Turtle-/Grafikmodule; micro:bit/ESP32/Calliope über WebSerial/WebUSB; Playwright-Tests. Sein Debugger (`python/debugger/debugger_module.py`) ist ein **`bdb.Bdb`-Zeilendebugger** – keine Ausdrucksauswertung. | Keine Dateien kopieren (MPL ist dateibezogenes Copyleft). |
| `pyide-main` | **AGPL-3.0** | `coi-serviceworker` (v0.1.7, Guido Zuidhof, **MIT**) für `SharedArrayBuffer` auf GitHub Pages; `input()` über SAB. | Nichts aus pyide kopieren; `coi-serviceworker` direkt von Upstream/npm beziehen. Pyodide/CodeMirror werden dort vom CDN geladen – widerspricht unserer Privacy-Linie. |
| `wede-0.1.3` | MIT OR Apache-2.0 | Repo-Hygiene (CHANGELOG, ROADMAP, SECURITY, THIRD-PARTY-NOTICES, Playwright e2e), Brand-Ordner. | Server-Architektur (Go-Binary) ist für uns irrelevant. |
| `Pterocos-main` (+ `docs/a.txt` → Issue #3) | Apache-2.0 | Versionsauswahl Python ↔ Pyodide-Version, Inline-stdin-Prompt. | CDN-Laden (jsDelivr) und PHP-Server – nicht unser Modell. |

**Kernlücke aller Referenzen:** Keine bietet Thonnys ausdrucksgenaues Stepping. Genau das ist unser Alleinstellungsmerkmal im Web.

---

## 3. Architekturentscheidung

### 3.1 UI-Layer: reines egui vs. Hybrid

Bewertet für die Web-Variante (nativ ist egui unstrittig):

| Kriterium | A: egui/craft-ui auch im Web (Canvas) | B: Rust-Kern + DOM-Shell (Leptos) + CodeMirror 6 |
|---|---|---|
| iPad-Bildschirmtastatur | Versteckter Input-Proxy; Ein-/Ausblenden, Scroll-in-View, Caret-Position, Shortcut-Leiste von iPadOS fehleranfällig | Nativ: echtes `contenteditable`/Textfeld, `visualViewport` wie Structorizer |
| IME / Diktat / Autokorrektur | craft-libs hat eine IME-Engine; Diktat und `autocorrect=off`/`autocapitalize=off` pro Feld sind über Proxy schwer kontrollierbar | Nativ, pro Feld steuerbar |
| Touch-Selektion (Griffe, Lupe, Kopieren/Einsetzen-Menü) | Muss nachgebaut werden, fühlt sich nie wie iPadOS an | Nativ (CodeMirror nutzt die native Auswahl auf Touch) |
| Font-Rendering | eigenes Glyph-Atlas-Rendering, auf Retina ok, aber nicht „Safari-scharf“; Emoji/Fallback-Fonts müssen mitgeliefert werden | System-Text-Rendering |
| Screenreader / BITV / EN 301 549 | Web: schwach bis nicht vorhanden **(verifizieren)** | DOM + ARIA, CodeMirror mit A11y-Basis |
| Browser-Suche, Zoom, Übersetzen, Vorlesen | nicht verfügbar | verfügbar |
| Bundle-Größe | egui-App-WASM einige MB **(messen)** | Leptos-WASM klein (≪ 1 MB) + CodeMirror (~ einige 100 KB) **(messen)**; dominiert wird beides von Pyodide |
| Performance | sehr gut, aber Dauer-Repaints kosten Akku auf dem iPad | gut; Editor-Performance von CodeMirror ist für Schulgrößen mehr als ausreichend |
| craft-libs-Integration | maximal (eine UI-Codebasis) | Tokens (`craft-theme`) → generierte CSS-Variablen; Keymap, i18n, Settings, Befehle aus dem Rust-Kern; Rendering doppelt |
| Craft-Regel 11 („Rust only“) | erfüllt | **weitgehend** erfüllt: UI in Rust (Leptos); einziges JS sind CodeMirror (Abhängigkeit, nicht handgeschrieben), Pyodide-Bootstrap im Worker, `coi-serviceworker`. Bewusste, dokumentierte Abweichung im minimalen Glue-Code. |
| Wartungsaufwand | 1 UI | 2 Render-Schalen über **einem** View-Model |

**Empfehlung: B für das Web, egui/craft-ui für nativ.** Die iPad-Texteingabe ist der Kernpfad einer Schul-IDE; ein Canvas-Editor riskiert genau dort das Produktversprechen. Die Kosten von B (zweite Render-Schale) werden dadurch begrenzt, dass alles außer Widgets im Rust-Kern liegt (siehe 3.3): Befehle, Menüstruktur, Shortcut-Tabellen, Panel-Zustände, Debugger-Präsentation, Übersetzungen, Theme-Tokens.

**Warum Leptos statt TypeScript/React für die Web-Shell:** Typen des Kerns direkt nutzbar (keine Serialisierungsgrenze im UI), ein Sprach-Stack, nah an Craft-Regel 11. Gegenargument: Structorizer-Erfahrung und Beitragende sind TS/React; Playwright testet beides gleich gut. → **Offene Entscheidung D3** (Empfehlung Leptos; Alternative: TS + Solid/React mit `wasm-bindgen`-Kern).

**Fallback-Strategie / Revisionspunkt:**
- Spike **S3** misst Option A trotzdem auf einem echten iPad (Kriterien unten). Fällt S3 überraschend vollständig grün aus **und** existiert ein AccessKit-Web-Backend, kann die Web-Shell später auf egui migrieren – der View-Model-Schnitt macht das möglich, ohne den Kern anzufassen.
- Umgekehrt: Sollte Leptos+CodeMirror Probleme machen, ist der Rückfall TS-Shell auf denselben `wasm-bindgen`-Kern.

**S3-Kriterien (alle müssen grün sein, um A im Web zu wählen):** (1) Tastatur erscheint/verschwindet zuverlässig bei Tap in Editor und Shell; (2) Auswahl per Doppeltipp/Ziehen mit Griffen; (3) Kopieren/Einsetzen über iPadOS-Menü; (4) Diktat fügt Text korrekt ein; (5) Autokorrektur und Großschreibung bleiben aus; (6) Hardware-Tastatur mit deutschem Layout liefert `[ ] { } | \` korrekt; (7) VoiceOver liest Editorzeile und Shell-Ausgabe; (8) 60 fps beim Scrollen von 500 Zeilen auf einem iPad (9. Gen.).

### 3.2 Python-Ausführung: Engine-Vergleich

| Kriterium | RustPython (WASM) | **Pyodide** | MicroPython (WASM) | **Lokales CPython (nativ)** | MicroPython auf Gerät |
|---|---|---|---|---|---|
| Sprachtreue / Fehlermeldungen wie CPython | mittel, Meldungen weichen ab | **identisch** | MicroPython-Dialekt, knappe Meldungen | **identisch** | MicroPython |
| `ast`-Modul (für NiceTracer) | teilweise | **ja** | **nein** | **ja** | nein |
| `sys.settrace` | teilweise **(verifizieren)** | **ja** | optional (`MICROPY_PY_SYS_SETTRACE`, zeilenbasiert) **(verifizieren)** | **ja** (+ `sys.monitoring` ab 3.12) | Firmware-abhängig, meist nein |
| Stdlib | lückenhaft | **fast vollständig** (ohne `tkinter`, Threads eingeschränkt) | minimal | vollständig | minimal |
| Schulpakete (numpy, matplotlib, pandas) | nein | **ja** (vorgebaute Pakete, `micropip`) | nein | ja (`pip`) | nein |
| `turtle` | nein | eigener Shim nötig (kein Tk) | eigener Shim | ja (Tk) – wir nutzen trotzdem unseren Shim für einheitliche Darstellung im Panel | nein |
| `input()` blockierend | via Host-Callback | via SAB+`Atomics.wait` bzw. Sync-XHR | via Host-Callback | stdin | REPL |
| Downloadgröße | mehrere MB | **mehrere MB** Kern + Stdlib, Pakete einzeln **(messen, mit Brotli)** | **sehr klein** (100er KB) | 0 (lokal) | 0 |
| Kaltstart | mittel | 1–4 s je Gerät **(messen)** | sehr schnell | sofort | sofort |
| Ausführungsgeschwindigkeit | langsamer als CPython | ~CPython in WASM | schnell für kleine Programme | nativ | Gerät |

**Entscheidung:**
- **Web:** Pyodide in einem dedizierten Worker, Assets selbst gehostet (gleiches Origin, im Service Worker gecacht), Version fest gepinnt (aktuell 0.29.x, CPython 3.13 **(verifizieren beim Pinnen)**).
- **Nativ:** CPython-Subprozess. Standard: mitgeliefertes python-build-standalone (wie Thonny ein eigenes Python bündelt); optional „Interpreter wählen“ (System/venv) wie Thonny.
- **Geräte:** MicroPython über Raw-Paste-Mode (Thonny-Protokoll portiert, MIT). Debugging auf Geräten: wie Thonny nur eingeschränkt (Ausgabe, Dateien, REPL); kein AST-Stepping auf dem Gerät.
- **Später (v1.0, optional):** MicroPython-WASM als „Lite“-Engine für sehr schwache Geräte oder als Simulator für Mikrocontroller-Kurse. Da MicroPython kein `ast` hat, braucht diese Engine einen **Rust-Instrumentierer** (siehe 3.4, Stufe 2).

### 3.3 Gesamtarchitektur

```
┌──────────────────────────── Native Desktop ────────────────────────────┐   ┌──────────────────────────── Web / iPad (PWA) ─────────────────────────────┐
│ thonny-desktop (bin)                                                    │   │ thonny-web (cdylib, Leptos DOM-Shell) + CodeMirror 6                       │
│  craft-ui shell, Docking, AccessKit, craft-quit, craft-settings          │   │  CSS aus craft-theme-Tokens, visualViewport, Symbolleiste, Gesten         │
└───────────────┬─────────────────────────────────────────────────────────┘   └───────────────┬───────────────────────────────────────────────────────────┘
                │                         gemeinsamer Rust-Kern (nativ + wasm32)               │
                ▼                                                                               ▼
   thonny-app (View-Model: Befehle, Menüs, Keymaps, Panel-Zustände, Modi, Layout-Presets, Settings-Schema)
   thonny-debugger (Zustandsmaschine, Verlauf, Step back, Run-to-cursor, Ausdrucks-Box-Modell, Call-Fenster)
   thonny-assist (Fehlererklärungen de/en)   thonny-plotter   thonny-analysis (Outline, Einrückung, Tokens, einfache Vervollständigung)
   thonny-project (Dateimodell, VFS-Trait)   thonny-protocol (serde-Typen Kern ↔ Laufzeit)   thonny-i18n (Kataloge, Thonny-.po-Import)
                │                                                                               │
                ▼                                                                               ▼
   thonny-runtime-native                                                          thonny-runtime-web
   CPython-Subprozess, JSON-Lines über stdio,                                     Worker-Orchestrierung, SAB-Steuerkanal,
   serielle Geräte (serialport)                                                   OPFS-VFS, WebSerial/WebUSB (Chromium)
                │                                                                               │
                └──────────────────────► python/thonny_rt (identisch in CPython und Pyodide) ◄──┘
                                         Marker-Builtins, NiceTracer-Port, FastTracer, Wertexport (IDs für Heap),
                                         turtle-Shim, input/stdout-Bridge, Plotter-freundliche Ausgabe
```

Regeln:
- **Ein Befehlsregister** (`thonny-app`): jede Aktion (Run, Step over, Panel öffnen, Simple-Modus) ist ein Befehl mit ID, Label-Schlüssel, Shortcut-Tabellen je Plattform und `enabled`-Prädikat. Beide Schalen rendern Menüs/Toolbar daraus. Erfüllt Craft-Regel 14 und macht Automatisierung/Tests ohne GUI möglich (z. B. `craft-web-api`-ähnliches `window.thonny`).
- **Protokoll** ist versioniert (`thonny-protocol`), JSON-Lines nativ, `postMessage` + SAB im Web.
- **Keine Netzwerkzugriffe** außer auf das eigene Origin (Pyodide-Pakete); keine Telemetrie. Thonnys „Events“-Logging (`event_logging.py`) nur lokal und optional für Lehrkräfte-Export.

### 3.4 Der AST-Step-by-Step-Debugger im Detail

**Stufe 1 (v0.1, CPython & Pyodide): Port des `NiceTracer` nach `thonny_rt`.**

1. Kern schickt `debug(program, mode="nicer"|"faster")` an die Laufzeit.
2. `thonny_rt` parst mit `ast`, taggt Knoten, fügt Marker ein (Logik aus `cp_tracers.py`: `_tag_nodes`, `_insert_expression_markers`, `_insert_statement_markers`, `_insert_for_target_markers`), kompiliert den AST **mit Originalpositionen** → Tracebacks zeigen echte Zeilen.
3. Benutzermodule, die das Programm importiert, werden über einen Import-Hook ebenfalls instrumentiert (wie `FancySourceFileLoader`); im Web liegen sie im Pyodide-FS.
4. Jeder Marker-Aufruf erzeugt ein Event `{event, focus(lineno,col,end_lineno,end_col), value?, frame_id, stack, globals/locals-Export}` und **blockiert**, bis ein Befehl kommt:
   - nativ: Lesen von stdin,
   - Web: `Atomics.wait` auf einem Steuerwort im `SharedArrayBuffer`; Befehl liegt im SAB-Puffer (ohne COI: synchrones XHR an den Service Worker).
5. **Rust-Kern (`thonny-debugger`)** speichert jeden Zustand (strukturelles Teilen wie Thonnys „share something with previous state“), berechnet: aktuelles Statement, Wurzelausdruck, Liste der bereits ausgewerteten Teilausdrücke (`current_evaluations`) → daraus rendern die Schalen die **Ausdrucks-Box**; Stack → **ein Fenster/Panel pro Call** (Step into); Step back = Navigation im gespeicherten Verlauf **ohne** Neuausführung (wie `is_in_past`).
6. Step over / into / out / Resume / Run to cursor werden **im Kern** in eine Folge von „weiter bis Event X“-Befehlen übersetzt; die Laufzeit kennt nur „nächstes Event“ und „bis Bedingung“. Damit sind die Semantiken für alle Engines identisch und im Kern testbar.
7. Werte werden mit IDs exportiert (`repr` gekürzt + Typ + ID) → Heap-Modus und Object inspector ohne Zusatzaufwand.

**Fallen, die von Anfang an behandelt werden:**
- `col_offset` ist UTF-8-Byte-basiert → Umrechnung in Zeichenspalten im Kern (Umlaute in Strings/Kommentaren!).
- `asttokens`/`astroid` werden nicht mitgeschleppt; nur Standard-`ast`.
- Tracing in Pyodide ist langsamer als nativ → „faster“-Modus (Zeilenereignisse, Breakpoints) für längere Schleifen; ab CPython 3.12 optional `sys.monitoring` statt `settrace` für den Fast-Modus **(verifizieren in Pyodide)**.
- Rekursionstiefe: Marker-Funktionen erhöhen die Stacktiefe nicht dauerhaft, aber Pyodide hat eine kleinere Stackgrenze als natives CPython **(messen)**; Assistant erklärt `RecursionError` explizit.
- Stop während blockierendem Marker: Steuerwort „abort“ → `KeyboardInterrupt` im Worker; ohne COI Worker beenden und neu starten (Shell-Zustand geht verloren; UI sagt das).

**Stufe 2 (v1.0, MicroPython-WASM): Rust-Instrumentierer `thonny-instrument`.**
`ruff_python_parser` (MIT) parst, ein Rewriter fügt Marker **zeilenerhaltend** ein (Marker inline auf derselben Zeile, Funktionskörper mit Enter/Exit-Markern statt `settrace`-Call/Return), ein Positions-Mapping übersetzt Tracebacks zurück. Gleiches Eventformat → gleicher Kern-Debugger.

**Paritäts-Orakel:** Für ein Korpus von Schulprogrammen werden die Fokus-Sequenzen von Thonny 5.0.1 (headless Backend) aufgezeichnet und gegen unsere Traces verglichen (Golden-Tests, siehe 6.3).

### 3.5 `input()`, Ausgabe, Interrupt, Turtle, Plotter, Dateien

| Thema | Web | Nativ |
|---|---|---|
| `input()` | `pyodide.setStdin` mit synchronem Callback → `Atomics.wait`; Shell-Eingabezeile schreibt in SAB und weckt den Worker | stdin des Subprozesses |
| stdout/stderr | gepuffert, in Blöcken an UI (Drosselung, sonst friert die Shell bei `while True: print()` ein); „Squeezed text“ wie Thonny | Pipe, gleiche Drosselung |
| Stop | `setInterruptBuffer` (SAB) → `KeyboardInterrupt`; ohne COI: Worker neu starten | Signal/Prozess-Neustart (Ctrl+F2) |
| `turtle` | eigenes `turtle`-Modul mit der stdlib-API (Thonny-Nutzer erwarten `import turtle`), Zeichenbefehle als Batch an das Turtle-Panel (Canvas 2D über `web-sys`), Animationstempo steuerbar | gleicher Shim → gleiches Panel (statt Tk-Fenster) |
| Plotter | Kern-Crate `thonny-plotter` parst Zahlen in Ausgabezeilen (Logik von Thonnys `PlotterCanvas`), Darstellung im Panel | gleich |
| matplotlib | Pyodide-Paket, Backend auf PNG/SVG-Ausgabe ins Panel; lazy nachgeladen | echtes matplotlib |
| Dateien | Projektdateien in **OPFS**; vor dem Lauf werden Editorpuffer ins Pyodide-FS geschrieben, nach dem Lauf neue/geänderte Dateien zurück synchronisiert (v0.1). Ab v0.5 Live-Brücke (OPFS-SyncAccessHandle im Worker). Öffnen/Speichern zusätzlich über `<input type=file>` und Download, weil `showOpenFilePicker` in Safari fehlt **(verifizieren)**. | echtes Dateisystem, `craft-atomic` für sicheres Speichern |
| Persistenz-Risiko | Safari kann Website-Daten nach 7 Tagen ohne Nutzung löschen; Home-Screen-PWAs sind ausgenommen **(verifizieren)** → `navigator.storage.persist()`, deutlicher Hinweis „Zum Home-Bildschirm“, Projekt-Export als ZIP | – |

### 3.6 COI/SharedArrayBuffer-Strategie für GitHub Pages

- GitHub Pages kann keine Header setzen → `coi-serviceworker` (MIT, Upstream) registriert einen SW, der `Cross-Origin-Opener-Policy: same-origin` und `Cross-Origin-Embedder-Policy: require-corp` injiziert; erster Besuch lädt einmal neu.
- `require-corp` statt `credentialless`, weil Safari `credentialless` nicht unterstützt **(verifizieren)**; da alle Assets selbst gehostet sind, ist `require-corp` unproblematisch.
- Unser PWA-Service-Worker und der COI-SW werden **zu einem** SW zusammengeführt (zwei SWs auf einem Scope kollidieren).
- Schulserver/XAMPP: `.htaccess`/nginx-Snippet setzt COOP/COEP direkt; dann entfällt der Reload.
- Fallback ohne COI (z. B. eingebettet in Moodle-iframe ohne kooperierendes Elternfenster): Sync-XHR-Kanal über den SW; Interrupt nur per Worker-Neustart; UI zeigt einen dezenten Hinweis.

---

## 4. Thonny-Feature-Paritätsmatrix

Legende: ✅ enthalten · ◐ eingeschränkt · – nicht geplant in dieser Stufe · W = Web, N = Nativ

| Funktion (Thonny-Bezug) | v0.1 (Web-MVP) | v0.5 | v1.0 | Hinweise |
|---|---|---|---|---|
| Editor mit Python-Hervorhebung, Tabs, Zeilennummern | ✅ W | ✅ W+N | ✅ | W: CodeMirror 6; N: craft-ui-Editor mit Ruff-Tokenizer |
| Auto-Einrückung, Kommentieren (Alt+3/Alt+4), Klammerpaare | ✅ | ✅ | ✅ | Einrückung im Kern (Rust), nicht roughparse-Port |
| Suchen/Ersetzen (Ctrl+F) | ◐ | ✅ | ✅ | |
| Shell/REPL mit Verlauf, `input()`, Squeeze | ✅ W | ✅ | ✅ | |
| Run F5 / Stop-Restart Ctrl+F2 / EOF Ctrl+D | ✅ | ✅ | ✅ | iPad-Ersatzkürzel siehe 5.4 |
| Debug „nicer“ (Ctrl+F5) mit **Ausdrucks-Box** | ✅ W | ✅ W+N | ✅ | Herzstück, Stufe 1 aus 3.4 |
| Step over F6 / into F7 / out (ohne Kürzel), Resume F8 | ✅ | ✅ | ✅ | |
| Call-Fenster pro Funktionsaufruf (Step into) | ✅ als gestapelte Panels | ✅ | ✅ | Desktop: schwebende Fenster wie Thonny; iPad: Stapel-Karten |
| Run to cursor (Ctrl+F8), Breakpoints | ◐ (Breakpoints) | ✅ | ✅ | |
| Step back (Ctrl+B) | – | ✅ | ✅ | Verlauf im Kern |
| Debug „faster“ (Shift+F5) | – | ✅ | ✅ | |
| Variables | ✅ | ✅ | ✅ | |
| Stack, Exception | ✅ Stack | ✅ | ✅ | |
| Heap-Modus, Object inspector | – | ✅ | ✅ | IDs aus Wertexport |
| Assistant (verständliche Fehler, de/en) | ◐ (SyntaxError, NameError, TypeError, IndentationError, ZeroDivisionError) | ✅ alle Thonny-Helfer | ✅ + statische Hinweise | v1.0 optional Ruff-/ty-basierte Analyse in WASM (evaluieren) |
| Plotter | – | ✅ | ✅ | |
| Turtle-Canvas | ◐ (Grundbefehle) | ✅ | ✅ inkl. Export PNG/SVG | |
| Outline | – | ✅ | ✅ | |
| Files (OPFS / lokales FS) | ✅ | ✅ | ✅ + Gerätedateien | |
| Simple / Regular Mode | ✅ Simple + Regular | ✅ | ✅ + Expert | Simple: Toolbar mit Beschriftungen, nur Shell + Variables |
| Vervollständigung (Ctrl+Space), Calltips | ◐ (Schlüsselwörter, Builtins, Namen im Puffer) | ✅ (jedi im Analyse-Worker) | ✅ | Speicherbudget auf iPad prüfen |
| Pakete (micropip / pip-GUI) | – | ✅ | ✅ | Web nur reine Python-Wheels + Pyodide-Pakete |
| MicroPython-Geräte (Pico/ESP32/micro:bit) | – | ◐ N + Chromium-Web | ✅ | iPad: nicht möglich (kein WebSerial/WebUSB) |
| Themes Light/Dark, Schriftgröße (Ctrl+/Ctrl−) | ✅ | ✅ | ✅ + High Contrast | Craft-Tokens |
| Sprachen | de, en | + Import aller Thonny-`.po` | alle | |
| Notes, TODO, Program tree, Events | – | ◐ | ✅ | niedrige Priorität |
| Lehrkräfte: Teilen per Link (Code im URL-Fragment), ZIP-Export | ◐ ZIP | ✅ | ✅ | Fragment wird nicht an Server gesendet |
| Offline-PWA | ✅ | ✅ | ✅ | |
| Native Desktop-App | – (Spike) | ✅ Beta | ✅ | |

---

## 5. UX/UI-Konzept

### 5.1 Grundsätze
- **Thonny-Platzierung bleibt:** Editor oben links, Shell unten, Variables rechts oben, Stack/Assistant rechts unten, Files links. Wer Thonny kennt, findet alles am gewohnten Ort; Craft liefert Typografie, Abstände, Farben, Icons.
- **Simple Mode ist Standard für neue Nutzer:innen im Web** (wie auf dem Raspberry Pi in Thonny): große beschriftete Toolbar (Neu, Öffnen, Speichern, Ausführen, Debuggen, Drüber, Hinein, Heraus, Weiter, Stopp), kein Menü, Link „Zum normalen Modus wechseln“.
- **Touch-Ziele ≥ 44 × 44 pt**, auf Desktop dichter (Craft-Größen-Tokens je Eingabeart: `pointer: coarse` → große Variante).
- **Craft-Theme Light/Dark/System**, High-Contrast ab v1.0; Farben nie einziges Signal (Fehler: Farbe + Icon + Text).

### 5.2 Layouts

**Desktop (≥ 1200 px, Maus/Tastatur):**
```
┌ Menü (Regular) / große Toolbar (Simple) ─────────────────────────────────────┐
│ Files │ Editor-Tabs                                    │ Variables / Outline │
│       │                                                │                     │
│       ├────────────────────────────────────────────────┼─────────────────────┤
│       │ Shell (+ Plotter-Split)                        │ Stack / Assistant   │
└──────────────────────────────────────────────────────────────────────────────┘
```
Docking frei (nativ: craft-ui `DockArea`; Web: Split-Panels mit gespeicherten Größen).

**iPad Landscape (~1180–1366 pt):** wie Desktop ohne Files-Spalte (Files als Popover links), rechte Spalte 320 pt, Toolbar immer sichtbar (auch im Regular-Modus, weil F-Tasten fehlen), Debug-Steuerung als schwebende Leiste über dem Editor während einer Debug-Sitzung.

**iPad Portrait (~820–1024 pt):** eine Spalte: Editor (oben, ~60 %), darunter Segment-Umschalter `Shell | Variablen | Stack | Assistent | Turtle`. Bei offener Bildschirmtastatur schrumpft der Editor über `visualViewport`, die Shell klappt auf eine Zeile + Eingabe zusammen.

**Split View / Stage Manager:** Breakpoints der Layouts per Container-Breite, nicht Gerätetyp.

### 5.3 Bildschirmtastatur & Symbolleiste
- Leiste direkt über der Tastatur (an `visualViewport.height` ausgerichtet): `Tab` `⇤` `:` `(` `)` `[` `]` `{` `}` `=` `_` `"` `'` `#` `<` `>` `+` `-` `*` `/` `←` `→` `↶` `↷` und `▶ Ausführen`. Horizontal scrollbar, Belegung je Kontext (Editor vs. Shell: in der Shell `↑/↓` für Verlauf).
- Editor-Felder: `autocorrect=off`, `autocapitalize=off`, `spellcheck=false`, `inputmode=text`, `enterkeyhint` passend.
- Gesten (aus Structorizer übernommen): 2-Finger-Tipp = Rückgängig, 3-Finger-Tipp = Wiederholen, zusätzlich die iPadOS-Systemgesten (3-Finger-Wischen) nicht blockieren.
- Pencil: Scribble in Editor-Feldern zulassen (System), Hover (M2+) zeigt Werte im Debugger als Tooltip. Keine Zeichenwerkzeuge – das ist kein Zeichenprogramm.
- „Zum Home-Bildschirm“-Hinweis einmalig in Safari (Structorizer-Muster) – begründet mit Offline und Datensicherheit.

### 5.4 Shortcuts (Thonny-Tabelle + iPad-Ersatz)

| Aktion | Thonny (Win/Linux) | Thonny macOS | iPad/Magic Keyboard (Vorschlag, im Gerätetest validieren) |
|---|---|---|---|
| Ausführen | F5, Ctrl+R | F5, ⌘R | ⌃5 (und ⌘R nur in der installierten PWA) |
| Debuggen (nicer) | Ctrl+F5 | Ctrl+F5 | ⌃⇧5 |
| Step over / into / Resume (Step out ohne Kürzel) | F6 / F7 / F8 | F6 / F7 / F8 | ⌃6 / ⌃7 / ⌃8 |
| Run to cursor | Ctrl+F8 | Ctrl+F8 | ⌃⇧8 |
| Step back | Ctrl+B | ⌘B | ⌃B |
| Stop/Restart | Ctrl+F2 | Ctrl+F2 | ⌃2 |
| EOF / Soft-Reboot | Ctrl+D | Ctrl+D | ⌃D |
| Neu / Öffnen / Speichern | Ctrl+O/S (Ctrl+N gehört im Browser dem Fenster) | ⌘N/O/S | ⌘N nur in PWA; sonst ⌃N/⌃O/⌘S **(Safari-reservierte Kürzel prüfen)** |
| Kommentar an/aus | Alt+3 / Alt+4 | – | ⌘/ |
| Vervollständigen | Ctrl+Space | Ctrl+Space | ⌃Space (kollidiert ggf. mit Eingabequellen-Umschaltung → Alternative Tab) |

**Wichtige Falle:** Structorizer nutzt ⌥+Ziffer als F-Tasten-Ersatz. Auf dem **deutschen** Mac/iPad-Layout erzeugen ⌥5–⌥9 aber `[ ] | { }` – in einem Code-Editor unbrauchbar. Darum ⌃+Ziffer (Ziffer = F-Taste). ⌃ wird auf Apple-Layouts nicht für Zeichen verwendet.

---

## 6. Repository, Workspace, Lizenz, CI, Tests

### 6.1 Struktur von `visoire/thonny`

```
thonny/
├─ Cargo.toml                 # workspace: edition 2024, resolver 3, rust-version 1.95, [workspace.lints]
├─ rust-toolchain.toml        # 1.95+, targets: wasm32-unknown-unknown
├─ crates/
│  ├─ protocol/               # thonny-protocol: serde-Typen Kern↔Laufzeit (Befehle, Events, Werte), Versionsfeld
│  ├─ debugger/               # thonny-debugger: Zustände, Verlauf, Step-Semantik, Ausdrucks-Box-Modell, Spaltenumrechnung
│  ├─ app/                    # thonny-app: Befehlsregister, Menüs, Keymaps je Plattform, Panels, Modi, Settings-Schema
│  ├─ assist/                 # thonny-assist: Fehlererklärer (Port der Thonny-Helper), de/en
│  ├─ analysis/               # thonny-analysis: Outline, Einrückung, Tokens, einfache Vervollständigung (ruff_python_parser)
│  ├─ plotter/                # thonny-plotter: Zahlenreihen aus Ausgabe, Skalierung
│  ├─ project/                # thonny-project: Dateimodell, VFS-Trait (std::fs | OPFS), ZIP-Import/-Export (craft-zip)
│  ├─ i18n/                   # thonny-i18n: Kataloge (Englisch als Schlüssel), .po-Import aus Thonny
│  ├─ device/                 # thonny-device: MicroPython Raw-Paste-REPL, Transport-Trait (ab v0.5)
│  ├─ instrument/             # thonny-instrument: Rust-Instrumentierer für MicroPython-WASM (ab v1.0)
│  ├─ runtime-native/         # CPython-Subprozess, JSON-Lines, serialport
│  ├─ runtime-web/            # wasm-bindgen: Worker-Steuerung, SAB-Kanal, OPFS
│  ├─ desktop/                # bin: craft-ui-Shell
│  └─ web/                    # cdylib: Leptos-Shell, CodeMirror-Bindings
├─ python/thonny_rt/          # Laufzeitmodul: tracer.py (NiceTracer-Port), fast.py, values.py, turtle/, io.py
├─ web/                       # statisch: index.html, manifest, sw.js (PWA+COI), worker-bootstrap.js, Icons, Fonts (OFL, selbst gehostet)
│  └─ vendor/                 # gepinnte CodeMirror-Module und Pyodide-Assets (Build-Schritt, nicht eingecheckt)
├─ tests/
│  ├─ corpus/                 # Schulprogramme (eigene Werke) für Debugger-Golden-Tests
│  ├─ golden/                 # erwartete Event-Sequenzen (insta-Snapshots)
│  └─ e2e/                    # Playwright (Chromium, WebKit, iPad-Viewport)
├─ xtask/                     # cargo xtask: build-web, tokens→CSS, i18n-import, pyodide-fetch, package, gate
├─ docs/  (adr/, architecture.md, hosting.md, privacy.md, teacher-guide.md)
├─ LICENSE-MIT, LICENSE-APACHE, NOTICE (Thonny-MIT-Hinweis), THIRD-PARTY-NOTICES.md, ATTRIBUTION.md (Assets)
├─ CHANGELOG.md, ROADMAP.md, SECURITY.md, CONTRIBUTING.md, AGENTS.md (Craft-Regeln + „## This repository“)
└─ .github/workflows/ (ci.yml, pages.yml, release.yml)
```

**craft-libs-Einbindung:** alle Crates an **einem** `rev` von `storytold/craft-libs` `main` (README: „use either tag or rev“; v0.1.0 ist für Docking/IME/Shell zu dünn). `Cargo.lock` eingecheckt, `cargo build --locked`. Genutzt: `craft-ui` (+ `app`), `craft-theme`, `craft-settings`, `craft-keymap`, `craft-i18n`, `craft-quit`, `craft-atomic`, `craft-platform`, `craft-dialogs`, `craft-zip`; im Web nur die wasm-sicheren Nicht-UI-Crates (`craft-theme` für Token-Export, `craft-i18n`, `craft-keymap` ohne `egui`, `craft-settings` mit `LocalStorageFiles`).

### 6.2 Lizenzen

| Komponente | Lizenz | Umgang |
|---|---|---|
| Unser Code | **MIT OR Apache-2.0** | wie craft-libs |
| Thonny-Port (`thonny_rt`, Assistant-Logik, Geräteprotokoll, Übersetzungen) | MIT | Hinweis in `NOTICE` + Dateikopf „derived from Thonny 5.0.1, MIT, © Aivar Annamaa“; Übersetzungs-Lizenz der `.po`-Dateien vor Import prüfen |
| craft-libs | MIT OR Apache-2.0 | Git-Abhängigkeit |
| Pyodide | MPL-2.0 | unverändert ausgeliefert, Lizenztext beilegen |
| CodeMirror 6 | MIT | Abhängigkeit |
| Leptos, wasm-bindgen, ruff_python_parser, serde, insta | MIT/Apache | Abhängigkeiten |
| `coi-serviceworker` | MIT | von Upstream, **nicht** aus `pyide-main` (AGPL) |
| `serialport` (Rust) | MPL-2.0 **(verifizieren)** | nur nativ; ggf. Craft-Lizenzliste prüfen |
| WebTigerPython / pyide / Structorizer | MPL-2.0 / AGPL-3.0 / GPL-3.0 | **nur Ideen**, kein Code |

### 6.3 Teststrategie

1. **Unit-Tests (Kern, nativ + `wasm-bindgen-test`):** Step-Semantik (over/into/out/run-to-cursor) gegen synthetische Event-Folgen; Spaltenumrechnung UTF-8→Zeichen; Plotter-Parsing; Einrückung; Assistant-Erklärungen. Nach Craft-Regeln: Beziehungen prüfen, keine gewählten Konstanten.
2. **Debugger-Trace-Golden-Tests:** Korpus (`tests/corpus/*.py`: Schleifen, Rekursion, Listen-Aliasing, Ausnahmen, `input()` mit Skript-Eingaben, Generatoren, Klassen) wird unter **CPython nativ** und **Pyodide unter Node** ausgeführt; Event-Sequenzen als `insta`-Snapshots; beide Engines müssen identische Fokus-Sequenzen liefern.
3. **Paritäts-Orakel (ab v0.5):** dieselben Programme durch Thonny 5.0.1s `NiceTracer` (headless) → Abweichungsbericht; Ziel v1.0: ≥ 95 % identische Fokus-Folgen, Rest dokumentiert.
4. **Playwright e2e:** Projekte Chromium, Firefox, WebKit, plus iPad-Viewport/Touch-Emulation; Flows: erster Start offline, Run mit `input()`, Debug-Durchlauf mit Ausdrucks-Box, Stop in Endlosschleife, Datei speichern/neu laden, COI-Fallback (Header aus).
5. **Echte Geräte:** Playwright-WebKit auf Windows/Linux ist **nicht** Safari auf iPadOS. Pro Release eine manuelle Checkliste auf mindestens einem echten iPad (ältestes unterstütztes + aktuelles), optional Cloud-Gerätefarm. Ergebnisse im Release vermerken; ungetestetes nicht als getestet ausweisen.
6. **Barrierefreiheit:** axe-core in Playwright (Web), AccessKit-Baum in craft-ui-Tests (nativ), VoiceOver-Checkliste manuell.
7. **Performance-Budgets (CI misst, Gerät bestätigt):** Shell interaktiv < 1,5 s aus Cache; Python bereit < 4 s warm auf iPad 9. Gen.; Tipp-Latenz < 16 ms; Debug-Schritt Rundlauf < 50 ms; Speicher < 400 MB mit numpy geladen **(Zielwerte, in S1 kalibrieren)**.

### 6.4 CI/CD

- `ci.yml`: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (Linux/macOS/Windows), `cargo build --target wasm32-unknown-unknown -p thonny-web`, Golden-Tests (CPython + Pyodide/Node), Playwright (Chromium + WebKit), Lizenzprüfung (`cargo deny`).
- `pages.yml`: xtask build-web (inkl. Pyodide-Assets, Token-CSS, CSP-Injection, SW-Precache-Manifest mit Hashes) → GitHub Pages. Nur auf `main`-Tags bzw. manuell.
- `release.yml`: native Binaries (Windows MSI/ZIP, macOS signiert/notarisiert – Zertifikat ist offene Entscheidung, Linux AppImage/Flatpak) + `thonny-web-<version>.zip` für Schulserver + `HOSTING.md`. Veröffentlichung nur nach ausdrücklicher Freigabe.

---

## 7. Phasen-Roadmap

### Phase 0 – Bootstrap & Spikes (Wochen 1–3)

**Erster Commit in das leere Repo (genau das, nicht mehr):**
1. Cargo-Workspace mit leeren Crates `protocol`, `debugger`, `app`, `web`, `desktop`; `rust-toolchain.toml`; Workspace-Lints (`unsafe_code = "forbid"`).
2. Lizenzdateien (MIT, Apache-2.0, NOTICE mit Thonny-Hinweis), README (Vision, Status „pre-alpha“, Privacy-Versprechen), `AGENTS.md` (Craft-Regeln + Repo-Abschnitt), `docs/adr/0001-architecture.md` (Entscheidungen E1–E11 aus diesem Plan).
3. `ci.yml` mit fmt/clippy/test + wasm-Build.
4. `python/thonny_rt/` leer mit Lizenzkopf; `tests/corpus/` mit 10 eigenen Beispielprogrammen.

**Spikes (je mit schriftlichem Ergebnis in `docs/spikes/`):**
- **S1 – Pyodide auf iPad über GitHub Pages:** Worker + `coi-serviceworker` + SAB-`input()` + Interrupt + OPFS-Schreiben; gemessen: Kaltstart, Warmstart, Speicher, CSP-Anforderungen. Gleiches ohne COI (Sync-XHR-Fallback). *Go/No-Go für E4/E9.*
- **S2 – NiceTracer-Port:** `thonny_rt` mit Statement- und Ausdrucksmarkern, Events für 10 Korpusprogramme in CPython und Pyodide identisch. *Go/No-Go für E6.*
- **S3 – egui/craft-ui auf iPad-Safari:** Mini-Editor + Shell aus craft-ui im Web, Kriterien (1)–(8) aus 3.1. *Bestätigt oder revidiert E1.*
- **S4 – Leptos + CodeMirror 6 + Symbolleiste + visualViewport** auf iPad, deutsche Hardware-Tastatur, Diktat, VoiceOver.
- **S5 – craft-ui-Desktop-Skelett:** Docking mit Thonny-Standardlayout, Theme, Keymap aus `thonny-app`.

### Phase 1 – v0.1 „Web-MVP für den Unterricht“ (Wochen 4–12)
Editor, Shell mit `input()`, Run/Stop, Debug „nicer“ mit Ausdrucks-Box, Step over/into/out, Call-Panels, Variables, Stack, Assistant-Basis (de/en), Files in OPFS + ZIP-Export, Simple/Regular Mode, Light/Dark, Symbolleiste, Shortcuts inkl. iPad-Ersatz, PWA offline, GitHub Pages + Schulserver-ZIP, Datenschutzseite.
**Abnahme:** 20 Korpusprogramme Golden-grün; Unterrichtsstunde (45 min) auf iPad ohne Netz nach Erstinstallation durchführbar; manuelle iPad-Checkliste grün.

### Phase 2 – v0.3 „Desktop + Tiefe“ (Wochen 13–22)
Native craft-ui-App mit CPython; Step back, Run to cursor, Breakpoints, Debug „faster“; Heap-Modus, Object inspector; Outline; Plotter; Turtle vollständig; Suchen/Ersetzen; vollständige Menüs im Regular-Modus; Einstellungsdialog.

### Phase 3 – v0.5 „Schule im Alltag“ (Wochen 23–34)
MicroPython-Geräte nativ + Chromium-Web (Pico, ESP32, micro:bit), Dateimanager für Geräte; Pakete (micropip/pip-Dialog); jedi-Vervollständigung im Analyse-Worker; Teilen per Link (Code im URL-Fragment); alle Thonny-Übersetzungen importiert; Paritäts-Orakel im CI; Lehrkräfte-Leitfaden.

### Phase 4 – v1.0 „Stabil & barrierefrei“ (Wochen 35–48)
Barrierefreiheits-Audit (BITV/EN 301 549-Prüfschritte), High Contrast; ≥ 95 % Trace-Parität; MicroPython-WASM-Lite-Engine + Rust-Instrumentierer (optional, falls Bedarf bestätigt); Evaluierung ty/Ruff-WASM für statische Hinweise; optional Capacitor-Wrapper (Structorizer-Leitfaden) für App-Store/MDM-Verteilung; signierte Desktop-Releases.

---

## 8. Offene Entscheidungen (mit Empfehlung)

| ID | Frage | Empfehlung | Wer/wann |
|---|---|---|---|
| D1 | Produktname/Branding: „Thonny“ verwenden? | **Geklärt (2026-12-03):** Aivar Annamaa (Thonny-Maintainer) erlaubt den Namen für die Web-Version. Eigenes Icon statt Thonny-Logo; der Hinweis „nicht verbunden“ bleibt. | erledigt |
| D2 | craft-libs-Pin | `rev` auf `main` (alle Crates gleich), Update als eigener PR | Phase 0 |
| D3 | Web-Shell-Technik | Leptos (Rust) mit CodeMirror 6; Alternative TS-Shell | nach S4 |
| D4 | Mindestgeräte | iPadOS 17+ und iPad 9. Gen. als Untergrenze **(nach S1 bestätigen)** | nach S1 |
| D5 | Gebündeltes Python nativ | python-build-standalone 3.13; „Interpreter wählen“ in Regular/Expert | Phase 2 |
| D6 | Code-Signing (macOS/Windows) | Kosten/Träger klären; bis dahin unsignierte Betas klar kennzeichnen | vor v0.3 |
| D7 | Übersetzungslizenz der Thonny-`.po` | prüfen, ob gleiche MIT-Lizenz; sonst nur Englisch-Schlüssel übernehmen und neu übersetzen | Phase 3 |
| D8 | Event-Logging für Lehrkräfte (Replay wie `replayer.py`) | nur lokal, opt-in, Export als Datei; kein Upload | Phase 3 |
| D9 | Capacitor/App Store | erst nach v1.0 und nur, wenn Schulen MDM-Verteilung brauchen | nach v1.0 |

---

## 9. Risiken

| Risiko | Wirkung | Gegenmaßnahme |
|---|---|---|
| Pyodide-Download/Speicher auf alten iPads | langsamer Start, Tab-Abstürze | Precache nach erster Installation, Pakete lazy, Speicherbudget, Hinweis auf unterstützte Geräte; v1.0 Lite-Engine |
| Safari-Datenlöschung (ITP) | Schülerprojekte weg | Home-Screen-PWA empfehlen, `storage.persist()`, ZIP-Export, Hinweis beim Start |
| COI-Probleme in Einbettungen (Moodle, LMS-iframes) | kein `input()`-Blocking per SAB | Sync-XHR-Fallback, Anleitung „in neuem Tab öffnen“ |
| Zwei UI-Schalen driften auseinander | Inkonsistenz | Befehlsregister + View-Model im Kern, gemeinsame Snapshot-Tests der Menüs/Toolbar aus `thonny-app` |
| Tracer-Performance in Pyodide | zähes Debuggen großer Schleifen | „faster“-Modus, `sys.monitoring` prüfen, Hinweis „Run statt Debug für lange Läufe“ |
| craft-libs bewegt sich schnell (egui-Fork) | Bruch bei Updates | fester `rev`, Update-PRs mit vollem Testlauf |
| Erwartung „Geräte auf dem iPad“ | Enttäuschung im MicroPython-Unterricht | früh und klar kommunizieren; Desktop/Chromebook für Gerätekurse; v1.0-Simulator |
| Name/Marke | Verwechslung mit Original-Projekt | Erlaubnis liegt vor (D1); Hinweis „nicht verbunden“ beibehalten |

---

## 10. Nächste konkrete Schritte

1. Echtes iPad und einen älteren Schul-PC testen (Spikes S1 und S4), Ergebnisse in `docs/spikes/`.
2. Offline-Betrieb vollständig machen und im Flugmodus prüfen.
3. Schulserver-ZIP auf echtem Apache/XAMPP und die Einbettung in einer echten Lernplattform
   prüfen; die Desktop-App unter macOS und Linux und mit Screenreader ausprobieren. (Debug
   „faster“, `breakpoint()`, der Vergleich der Debug-Schritte mit Thonny 5.0.1, Heap-Ansicht,
   Object inspector, Plotter, Hervorhebung von Namen, COI-Fallback, Link-Sharing, die
   Schulserver-ZIP und eine erste Desktop-App sind gebaut.)

Vollständige Liste mit Prioritäten: [`ROADMAP.md`](../ROADMAP.md).
