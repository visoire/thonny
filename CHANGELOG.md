# Changelog

All notable changes to this project are documented here.

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org); while the number ends in `-alpha.N`, the app is
**pre-alpha, partly usable**, and anything may change. These are the versions of this project,
not of Thonny Desktop. The reference for behaviour is Thonny 5.0.1.

## [Unreleased]

## [0.1.0-alpha.2] – 2026-12-03

New look and thirteen languages. Still pre-alpha; not tried on a real iPad, Safari or Firefox.

### Changed
- New look: a compact title bar with the menus, a grouped toolbar with line icons of our own in
  place of emoji, tab-like panel headers, menus with ticks and aligned shortcuts, a status line
  that shows the state and whether the program is saved, and clearer light and dark colours.
- The font size commands now change the code (editor, shell, variables), not the whole interface.
- The theme link is now an icon button, and the View menu offers the three themes directly.

### Added
- Thirteen languages, chosen from the globe button in both modes: English, German, French, Dutch,
  Luxembourgish, Spanish, Portuguese (Brazil), Italian, simplified and traditional Chinese, Czech,
  Russian and Polish (the set Structorizer Web offers). The translations are our own, made with AI
  help, and **have not been checked by native speakers**. Messages from Python stay in English.
- Syntax colours in the editor, for programs up to about 40 000 bytes.

### Fixed
- The optimised build (`trunk build --release`) failed in `wasm-opt`. It now builds and was tried
  in Chromium: run, `input()`, debugging, Stop, and starting again without the server after a
  second visit.
## [0.1.0-alpha.1] – 2026-12-03

First published state: the foundation (Rust core, web app, Python runtime). Not a 1:1 copy of
Thonny Desktop. Nothing has been tried on a real iPad or on a school PC, and only the development
build has been tried in a browser. Source only: no ready-built web app is attached to this version.

### Added
- Cargo workspace: `protocol` (messages between interface and Python), `debugger` (step commands,
  history, step back, expression box), `app` (commands, menus, shortcuts, settings, panel layout,
  translations, editing rules, shell log), `web` (Leptos), `desktop` (skeleton only).
- `python/thonny_rt`: run, shell, `input()` and Thonny's "nicer" debugging by expression, derived
  from Thonny 5.0.1's tracer; the same code runs under CPython and in Pyodide 0.29.5.
- Web app: editor with line numbers and breakpoints, shell, variables, call stack, error report,
  simple and regular mode, light, dark and system theme, German and English, symbol bar for touch
  screens, layouts for wide and narrow windows.
- Own service worker: cross-origin isolation on hosts that cannot send headers.
- `PRINCIPLES.md`, `ROADMAP.md`, `docs/plan.md`, `docs/adr/0001-architecture.md`,
  `THIRD-PARTY-NOTICES.md`; CI for Rust, Python, wasm32 and a desktop compile check.
- The status bar says that this is pre-alpha and not a 1:1 copy of Thonny, with the version.

### Reliability (found by testing every visible control before publishing)
- Opening a file or "New" asks first when that would lose changes that were not saved as a file.
- A warning appears, and leaving the page asks, when the browser refuses to keep the program.
- Endless printing no longer slows the page down: shell output is bounded (older output is dropped
  and the shell says so) and drawn at most about 30 times a second.
- After Python has crashed, Stop restarts it. Before, only reloading the page helped.
- Stop also clears the variables and error of the old Python.
- Tab on a selection of several lines indents them instead of replacing them; Shift+Tab dedents.
- Symbol bar buttons are disabled when nothing can be typed; while debugging the status bar says
  to stop before editing.
- The theme button names the current theme; the View menu ticks the visible panels.
- No `Ctrl+N` shortcut is advertised on Windows and Linux, where browsers keep it for themselves.
- `⌘/` works on German Apple keyboards.
- Saved files are not cut off in browsers that read the download late; files over 1 MB and files
  that cannot be read are refused with a message.
