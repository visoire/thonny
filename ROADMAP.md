# Roadmap

Status of `0.1.0-alpha.2` (2026-12-03): **pre-alpha, partly usable**. This is not yet a 1:1 copy of
Thonny Desktop and not ready for lessons.

This file lists what is **not yet done**, checked against the code. What works is listed in
[README.md](README.md), what changed in [CHANGELOG.md](CHANGELOG.md), the reasons behind the design
in [docs/plan.md](docs/plan.md) (German). Reference for behaviour: Thonny 5.0.1.
Every item has to pass the five questions at the end of [PRINCIPLES.md](PRINCIPLES.md).

Priority: **A** = needed for a lesson, **B** = useful, **C** = rare or niche.

## Milestones

| Version | Goal | Done when |
| --- | --- | --- |
| 0.1.0-alpha.x | Dependable basics | the known gaps below that are marked A in section 1 are closed |
| 0.1.0 | First lesson-ready web version | a 45 minute lesson works on a real iPad and a school PC, offline after the first visit |
| 0.3.0 | Depth and desktop | native app with CPython; heap, outline, plotter, turtle, search and replace |
| 0.5.0 | Everyday school use | MicroPython devices, packages, completion, sharing, teacher guide |
| 1.0.0 | Stable and accessible | accessibility audit, at least 95 % identical debugger steps to Thonny |

## 1. Next: reliability and proof (before new features)

- **A** Try on a real iPad (Safari, on-screen keyboard, Magic Keyboard, Home Screen) and write down
  the results; same for an old school PC at 1366×768.
- **A** Offline use: in Chromium the app starts without its server after a second visit, but not
  after the first one, and old versions stay in the cache. Cache all files on install, including
  Pyodide, drop old ones, then test in flight mode on an iPad. Until then it is not promised.
- **A** Replace the plain text area by CodeMirror 6 (reliable touch selection, undo that survives
  opening a file, colours for large files). Needs a small JavaScript bridge. Until then, check that
  the colours stay exactly under the text on Safari.
- **A** Two open tabs overwrite each other's stored program. Detect and warn, or keep one per tab.
- **A** Browser tests (Chromium and WebKit) in CI for run, `input()`, debugging, Stop and data safety.
- **B** Automatic check that the stored program survives reload, crash and update.
- **B** Content Security Policy: remove `'unsafe-inline'` for scripts.
- **B** Fonts: ship our own instead of relying on system fonts.
- **C** Measure start time, bundle size and memory, and set limits in CI.

## 2. Editor and files

- **A** Several files in tabs, with project export as ZIP.
- **A** Files kept in the browser's own file system (OPFS), visible to the running program.
- **A** Find and replace.
- **B** Auto-closing brackets, matching bracket highlight, error line while typing.
- **B** Completion (`Ctrl+Space`) and call tips.
- **B** Breakpoints move with the lines they belong to when text above them changes.
- **C** Sharing a program as a link (the code stays in the part of the address that is not sent).

## 3. Running and shell

- **A** Multi-line input at the `>>>` prompt (today: one line at a time).
- **A** Stop without losing the Python state (interrupt buffer instead of restarting the worker).
- **A** Importing your own modules and reading your own files.
- **B** Debug "faster" (listed in the menu as planned and disabled).
- **B** Step into functions of your own imported modules.
- **B** Output limit and "squeeze" like Thonny, adjustable.
- **B** `turtle` graphics in a panel.
- **B** Plotter.
- **B** Packages (`micropip`), `matplotlib` output in a panel.

## 4. Understanding programs

- **A** Assistant: explanations for common errors in German and English (today it shows the error
  as Python reports it).
- **A** One window per function call, as Thonny does (today: cards in the Stack panel).
- **B** Heap view and object inspector.
- **B** Outline.
- **B** Compare debugger steps with Thonny 5.0.1 on a set of school programs (golden tests).
- **C** Program tree, notes, TODO view.

## 5. Interface

- **A** Touch targets of at least 44 px for the line numbers (breakpoints).
- **A** Keyboard and screen reader check; VoiceOver on iPad.
- **A** Check shortcuts on real iPad and Mac keyboards.
- **A** Have the translations checked by people who speak the languages; most were never read by one.
- **B** Translate the remaining English messages that come from Python and the runtime.
- **B** Choose the language from the browser's setting on the first visit (today: German).
- **B** Adjustable panel sizes.
- **B** High contrast theme.
- **C** Compare our translations with Thonny's (their licence has to be checked first).

## 6. Desktop, devices, distribution

- **B** Native app (craft-ui) with real CPython. Today it opens empty panels.

- **B** Release ZIP of the web app and a hosting guide for school servers, XAMPP and GitHub Pages.
- **B** MicroPython boards (Pico, ESP32, micro:bit): native and Chromium browsers. Not possible in
  Safari on iPad, which offers no access to serial ports or USB.
- **C** Signed desktop releases.

## Project

- **A** Name: "Thonny" needs the agreement of its maintainer, Aivar Annamaa, or the project gets
  its own name. Until then it stays pre-alpha and says it is not affiliated.
- **B** `SECURITY.md`, `CONTRIBUTING.md`, privacy page for schools.
- **B** Generate the colour tokens from `craft-theme` instead of copying them.
