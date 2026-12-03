# PRINCIPLES.md — Verbindliche Kernprinzipien für School-dev (Thonny, Structorizer & Schul-Apps)

> **Geltungsbereich & Ehrlichkeit:** Diese Datei beschreibt die **verbindlichen Leitprinzipien** für alle Projekte in `C:\xampp\htdocs\School-dev\` (u. a. `visoire/thonny`, `visoire/Structorizer`).
> - Den **exakten aktuellen Ist-Stand** (was tatsächlich funktioniert vs. was noch pre-alpha / unvollständig ist) dokumentieren jederzeit `README.md`, `ROADMAP.md` und der echte Code.
> - **Ehrlicher Reifegrad:** Eine frühe Version darf nur als **teilweise produktiv / pre-alpha** bezeichnet werden, solange Features aus dem Original noch nicht 1:1 übernommen und auf echten Geräten verifiziert wurden. Keine übertriebenen Versprechen.

---

## 1. Local First & Datensouveränität

- Jede App muss **vollständig offline und lokal** laufen können (auf dem eigenen Gerät, im Schulnetz/XAMPP, auf iPads im Flugmodus nach Erstinstallation als PWA oder als native Desktop-App).
- Alle Schüler-Dateien, Projekte und Einstellungen bleiben **vollständig lokal** auf dem Gerät (OPFS / lokales Dateisystem / ZIP-Export).
- Cloud-Features oder Accounts sind **niemals Pflicht** für den Kernbetrieb.
- **Keine externen Abhängigkeiten zur Laufzeit:** keine Font-CDNs, keine Icon-CDNs, keine externen Skripte, keine Telemetrie, keine Tracker (`connect-src 'none'` / strikte CSP im Web-Build).

---

## 2. Reliability (Zuverlässigkeit & Qualität) steht vor allem

- **Stabilität und Korrektheit haben absolute Priorität** vor Feature-Masse, optischen Spielereien und Entwicklungsgeschwindigkeit.
- **Lieber weniger Grundlagen, die jedes Mal zuverlässig funktionieren**, als viele halbfertige Features.
- **Fail-Closed & klare Fehlerbehandlung:** Fehler werden explizit, verständlich (für Schüler/Lehrkräfte) und reproduzierbar behandelt — keine stillen Fehler, keine „wird schon irgendwie gehen“-Workarounds.
- **Datenintegrität zuerst:** Schülercode darf niemals verloren gehen (sauberes Speichern, Undo/Redo, robuste Projekt-/ZIP-Exporte).
- **Regressionsschutz:** Jede Änderung muss die bestehenden Checks und Tests grün halten (`cargo fmt --check`, `cargo clippy`, `cargo test`, `wasm32`-Build / E2E-Checks mit Exit-Code `0`).

---

## 3. Optimization & Multi-Device-Fähigkeit (inkl. ältere Schul-PCs & iPads)

- **Performance ist Pflicht, kein Nice-to-have:** Rust-first Architektur für maximale Geschwindigkeit, schnelle Ladezeiten, geringer RAM- und Akkuverbrauch.
- **Läuft zuverlässig auf den meisten Geräten:** Muss nicht nur auf High-End-Rechnern flüssig laufen, sondern auch auf **älteren Schul-PCs, Laptops (`1280×720`, `1366×768`), Tablets/iPads (Safari, Touch ≥ 44 px, Bildschirmtastatur, Magic Keyboard, Apple Pencil) und großen Desktop-Monitoren**.
- **Kein Bloat, keine unnötigen Dependencies:** Jedes neue Crate oder Paket muss einen klaren, nicht trivial selbst abbildbaren Nutzen liefern.
- **Messbar halten:** Startzeit (Kalt-/Warmstart), Bundle-Größe, Speicherverbrauch und Build-Zeiten aktiv im Blick behalten.

---

## 4. Less is More (Thonny-vertraut & Craft-ruhig)

- **Weniger Elemente, weniger visuelle Ablenkung, weniger Komplexität** — besonders im Unterricht (Simple Mode für Einsteiger, Regular Mode für Fortgeschrittene).
- **Klare Hierarchie, ruhige Flächen, starke Typografie** (lokal gehostete Fonts, präzise Monospace-Darstellung für Code & Werte, Craft-Designsprache).
- **Jedes UI-Element muss eine klare pädagogische oder funktionale Aufgabe erfüllen** — sonst gehört es entfernt.
- Das Design wirkt **ruhig, vertraut (Thonny-Stil), modern und professionell** — kein überladener Effekthascherei-Look.
- **Komplexität gehört in den Rust-Kern, nicht in die Oberfläche.**

---

## 5. Datenschutz, Lizenzsauberkeit & Ehrliche Transparenz (DSGVO / Schule)

- **Privacy by Design & by Default (DSGVO):** Keine Schülerdaten verlassen das Gerät, keine Cookies, kein Tracking, keine versteckten Server-Aufrufe.
- **Strikte Lizenzsauberkeit:** Keine Code-Übernahme aus inkompatibel lizenzierten Referenzen (z. B. AGPL/GPL/MPL bei MIT/Apache-2.0-Projekten). Alle übernommenen MIT-Quellen (z. B. Thonny 5.0.1) und Bibliotheken werden offen in `NOTICE` und `THIRD-PARTY-NOTICES.md` dokumentiert.
- **Ehrliche Kommunikation von Grenzen:** Bekannte Einschränkungen (z. B. kein WebSerial auf iPadOS-Safari, noch fehlende Thonny-Features in v0.1) werden klar und transparent dokumentiert.
- **Offene Transparenz zur KI-Entwicklung:** Mitwirkung von KI-Modellen sowie genutzte Referenzen und Werkzeuge werden offen und ehrlich dokumentiert.

---

## Abgeleitete Entscheidungsregeln (Pflicht-Gate vor jeder Änderung)

Vor jedem neuen Feature, jeder Abhängigkeit und jedem UI-Umbau fünf Fragen stellen:

1. **Ist es Local First?** *(Läuft es vollständig offline/lokal ohne externe Pflichtdienste und ohne CDN-Abhängigkeiten?)*
2. **Erhöht es die Zuverlässigkeit — oder gefährdet es sie?** *(Bleiben Kern-Flows, Speichern und Debugging rock-solid?)*
3. **Macht es das System schneller/effizienter und bleibt es auf Schul-PCs & iPads flüssig?** *(Kein Bloat, geringe Last, sauberes Touch-/Keyboard-Layout?)*
4. **Entspricht es „Less is More“ & Thonny-Vertrautheit?** *(Hat jedes Element eine klare Funktion und bleibt die Oberfläche ruhig und sofort verständlich?)*
5. **Bleibt es datenschutz-, lizenz- und status-ehrlich?** *(Keine Datenlecks, keine Lizenzverstöße, keine falschen „100% fertig“-Versprechen?)*

> **Regel:** Wenn eine Idee gegen eines dieser fünf Prinzipien verstößt → **ablehnen oder radikal vereinfachen.**
