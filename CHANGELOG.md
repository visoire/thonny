# Changelog

All notable changes to this project are documented here.

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org); while the number ends in `-alpha.N`, the app is
**pre-alpha, partly usable**, and anything may change. These are the versions of this project,
not of Thonny Desktop. The reference for behaviour is Thonny 5.0.1.

## [Unreleased]

Not tried on a real iPad, Safari or Firefox. The desktop app was run on Windows only.

### Added
- Completion in the editor: `Tab` after a name or a dot, `Ctrl+Space`, or Edit → Auto-complete. It
  offers keywords, built-ins, the program's names, the names of the last program run, your other
  files and the standard library. Python works them out without running your program.
- The parameters of a call, with the first line of its documentation, appear after `(` and `,`
  (`Ctrl+Shift+Space` shows them again).
- Warnings in the Assistant when a program is run or debugged: a name that is never given a value, a
  line that only compares with `==`, a function named but not called, a built-in used as a name, and
  your own file hiding a module. A warning does not stop the program.
- Folders: a file name may hold `/` (`data/values.csv`), Python finds and writes files in them and
  imports from them, and both debuggers step into their modules.
- Files that are not text can be opened, are kept in the browser (its file system, or its database
  where that cannot be written), read and written by programs, and downloaded. Up to 5 MB each and
  20 MB together.
- Opening a ZIP unpacks it, with its folders; it asks before replacing work. Encrypted archives are
  refused.
- View → Files: a tree of the files with buttons to add, rename, download and delete.
- Tools → Options, also a button at the top: language, mode, theme, code font size and which panels
  are shown.
- A first desktop app (`cargo run -p thonny-desktop --features gui`), run by the computer's own
  Python 3.10 or newer: editor with tabs, highlighting, breakpoints, find and replace; shell with
  `input()` and history; both debuggers with step back; variables, outline, stack and assistant;
  menus, shortcuts and the thirteen languages. Characters such as Chinese ones are drawn with the
  computer's installed fonts. Pre-alpha: no installer, not yet built by anyone as a download, no
  rename, heap, object inspector, plotter or separate view per function call; `turtle` opens
  Python's own window.
- Browser tests of the built app (`e2e/`) in Chromium, Firefox and WebKit. CI runs them, and the
  public site is published only when they pass.
- A checklist for the tests that need real devices (`docs/spikes/S1-S4-geraete.md`).
- Debug "faster" (`Shift+F5`): line by line, without the expression box and without step back, for
  longer programs. It stops at breakpoints and steps over, into and out of calls.
- `breakpoint()` in a program stops both debuggers at that line.
- View → Object inspector: what a value holds (items, keys and values, text, a function's source,
  a number in other bases) and its attributes, with back and forward. Also while debugging.
- View → Heap: the variables show ids, and the heap view the value behind each id, so that two names
  for one object can be seen.
- View → Plotter: the numbers a program prints, drawn as lines beside the shell (the newest 30
  lines of output), with a value axis and a legend; a click fits the range anew.
- All places of the name at the caret are marked, following Python's scopes (View → Highlight
  matching names, on by default). View → Highlight local variables sets local names apart in italics.
  Attributes (the name after a dot) are not marked.
- The steps of the "nicer" debugger are compared with what Thonny 5.0.1 shows for the ten sample
  programs (`tests/golden/`, recorded with `tools/golden_thonny.py`).
- The places a traceback names in the shell can be clicked and lead to the line.
- Output lines longer than 1000 characters are folded; a click shows them.
- In wide windows the lines between editor, shell and side panels can be dragged or moved with the
  arrow keys; the sizes are remembered, a double click restores them.
- While debugging, each function call has a view of its own, as Thonny's windows: the function with
  its marked place and expression box, and its local variables. A bar above it shows the chain of
  calls; any of them can be looked at, and the module level code stays in the editor. The cards of
  the Stack panel lead there too.
- Matching brackets are marked, and an opening bracket or quote brings its partner.
- "Toggle breakpoint" in the Run menu, for the line with the caret.
- The symbol bar for touch screens also has `"`, `'`, `#`, `+`, `-`, `*`, `/`, `<` and `>`, with
  `Tab` first.
- In a browser tab on an iPad or iPhone, a note says once that Safari may delete the stored files,
  and that the app on the Home Screen starts without them. Not seen on a real device.
- File → Share as link: the program travels in the part of the address after `#`, which browsers do
  not send to a server. Opening such a link never runs it. Programs up to 20 000 bytes.
- `input()` and both debuggers also work where the page cannot be cross-origin isolated, such as
  embedded in a learning platform: the answers go through the service worker. There Interrupt cannot
  stop a program that is busy computing; Stop can. Tried in the test browsers only.
- `tools/package_school.py` packs a ZIP for a school server, with an `.htaccess` for Apache, a
  hosting guide (`HOSTING.md`) and the licences. Not yet tried on a real Apache server.

### Changed
- Up to 100 files can be open (before: 50). Files a program writes that are not text are now taken
  over and kept, instead of lasting until Python restarts.
- The messages between interface and Python are version 5: files may be in folders and may carry
  bytes.
- The licence texts of Pyodide and CPython lie in `licenses/`; publishing no longer downloads them.
- Names, line numbers and "are you sure?" are asked in a dialog of the app instead of the browser's
  boxes. In a question that would lose work, Enter means "Cancel".
- Files are stored in the browser a moment after typing stops (0.4 seconds), and at once when the
  page is left or hidden, instead of after every key.
- The editor is CodeMirror 6 instead of a plain text area. Each open file keeps its own undo history
  and scroll position while you change between files.
- Syntax colours for programs up to about 200 000 bytes (before: 40 000).
- The first visit loads the editor's modules, about 300 KB compressed. Building needs
  `python tools/fetch_codemirror.py`.
- On a page loaded over plain `http://` from another machine, the app says that `input()` and
  debugging need HTTPS or `localhost`, instead of advising a reload that cannot help.
- README and NOTICE say that the name "Thonny" is used with the permission of Thonny's maintainer,
  Aivar Annamaa. The project remains unaffiliated.

### Fixed
- Embedded in another page, Python did not load in the WebKit test browser once the server had
  answered "not changed". 0.1.0-alpha.4 has this too. Not checked in real Safari.
- Found by the comparison with Thonny: a docstring is now a step of its own, slices such as
  `a[1:3]` show their value, a generator that goes on no longer shows the expression it stopped at,
  and stepping over a decorated function starts at its first decorator.
- Binary files, large files and folders that a program made are no longer deleted by the next
  command. What the editor cannot keep (too large or too many) stays until Python restarts.
- The Outline panel made typing very slow in long programs: it counted the lines from the start of
  the file again for every class and function.

## [0.1.0-alpha.4] – 2026-12-03

The app is on the web, and fixes from a review of 0.1.0-alpha.3 against Thonny. Still pre-alpha.
Tried only in Chromium on Windows, not on a real iPad, Safari or Firefox.

### Added
- A public site, <https://visoire.github.io/thonny/>, published after every check has passed on
  `main`, together with the licences of what it hands out. It is unofficial and not made or
  endorsed by the Thonny project.
- A PNG icon for the iOS home screen.
- Help dialog: a link to the source code and licences.

### Changed
- Stop during debugging, or while a program waits for `input()`, ends the program and keeps the
  loaded Python, so there is no wait for a new one. Variables and your own imported modules are
  forgotten as before. A program that catches the request, or does not answer within two seconds,
  still gets a new Python, and so does Stop at any other time. Files the program had written come
  back.
- Pyodide and the files with a hash in their name are taken from the browser's cache without asking
  the server, so a later start does not wait for them. Everything else is asked for first.

### Fixed
- The editor scrolls to the part the debugger has reached.
- `turtle` graphics no longer set up the canvas anew at every repaint.

## [0.1.0-alpha.3] – 2026-12-03

The basics that people who know Thonny reach for first. Still pre-alpha. Tried only in Chromium on
Windows (also at phone and tablet sizes), not on a real iPad, Safari or Firefox.

### Added
- Several files in tabs: new, open, close (asks first when work would be lost), rename, save as.
  The browser keeps all of them. The program an earlier version kept moves into the first tab.
- Programs can import your other files, and read and write them. A file a program writes appears
  in a tab; a tab you changed while the program ran keeps your text. Text files only, at most
  50 files of 1 MB each, no folders.
- Find and replace (`Ctrl+F`) and go to line (`Ctrl+G`).
- The `>>>` prompt takes several lines: an unfinished statement, such as a loop, continues on the
  next line instead of being sent.
- Interrupt (`Ctrl+C` without a selection) ends the running program and keeps what Python knows.
  Needs cross-origin isolation; during debugging use Stop.
- Assistant: hints for common errors in the thirteen languages, and a link to the line. The hints
  are our own wording and are suggestions, not a diagnosis.
- Outline of the classes and functions of a file (View menu); choosing one goes to its line.
- `turtle` graphics: `import turtle` draws in a panel. It is an implementation of our own, not Tk:
  no keyboard, mouse or timer events, no `undo`, background pictures or own shapes (these raise an
  error), at most 20 000 steps of a drawing.
- Help menu and `?` button: status, privacy, licence and the keyboard shortcuts.
- Debugging steps into your own modules; the editor follows to the file that is running, and
  breakpoints and run to cursor work there too.
- File menu: download all files as one ZIP.
- When another tab of the app has stored different files, this tab says so and stops storing until
  you choose which version stays.
- Offline: once Python has loaded, every file of the app is kept, and files of earlier builds are
  removed. Still not promised, as it has not been tried on an iPad.

### Changed
- The messages between interface and Python are version 2: they carry the files, interrupts,
  written files and drawing steps.
- A syntax error or traceback now names the file it is in, also when it is one of your modules.
- Breakpoints are kept between visits and stay with their lines while the text changes.
- Messages about a file that cannot be opened name the file.
- On touch screens the line numbers, which set breakpoints, are 44 px wide. They stay as high as a
  line of code.
- On narrow screens the five menus fit on one line, a drawing takes no more room than the program,
  and the editor grows while the find bar is open, so that the code stays in sight.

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
