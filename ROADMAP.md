# Roadmap

Status of `0.1.0-alpha.4` (2026-12-03): **pre-alpha, partly usable**.
This is not yet a 1:1 copy of Thonny Desktop and not ready for lessons.
Public site for trying it out: <https://visoire.github.io/thonny/>.

This file lists what is done and what is **not yet done**, checked against the code. Details of what
works are in [README.md](README.md), what changed in [CHANGELOG.md](CHANGELOG.md), the reasons
behind the design in [docs/plan.md](docs/plan.md) (German). Reference for behaviour: Thonny 5.0.1.
Every item has to pass the five questions at the end of [PRINCIPLES.md](PRINCIPLES.md).

## Compared with Thonny 5.0.1

"Done" means built, covered by tests where the logic is in Rust or Python, and tried in Chromium on
Windows. Nothing here has been tried on a real iPad, Safari or Firefox.

| Thonny feature | State | What is missing |
| --- | --- | --- |
| Run, Stop/Restart, Interrupt, EOF | done | Interrupt during debugging |
| Shell with `input()`, several lines, history | done | object links |
| Debugger by expression, step back, run to cursor | done | steps compared with Thonny only for the ten sample programs, step into and step over |
| Breakpoints | done | an easier target than a line number for fingers (the Run menu has "Toggle breakpoint" for the caret's line) |
| "Faster" debugger, `breakpoint()` | done | no step back, as in Thonny |
| Stepping into your own modules | done | |
| A window per function call | done | one view at a time over the editor, chosen in a bar of calls; not movable windows |
| Variables, call stack | done | |
| Editor | partly | folding, error line while typing |
| Completion and call tips | partly | only what can be told without running the program; not in the desktop app; not at the shell's prompt |
| Several files, own modules, data files | partly | every file stays a tab; at most 100, other than text 5 MB each |
| Find and replace, go to line | done | regular expressions, whole words |
| Outline | done | folding, sorting |
| Assistant | partly | few warnings before a run (nothing about types, unused names or a missing `return`), more kinds of errors |
| `turtle` | partly | keyboard, mouse and timer events, `undo`, pictures, own shapes |
| Plotter | done | scrolling back through older values |
| Highlighting of matching names and local variables | partly | attributes; warnings for unclosed strings and brackets |
| Heap view, object inspector | done | links to objects from shell results; pictures of image objects |
| Program tree | missing | |
| Packages, `matplotlib` output | missing | |
| MicroPython devices | missing | |
| Files view | partly | a tree of the open files only; moving folders, drag and drop, the device's own folders |
| Notes, TODO | missing | |
| Options dialog | partly | tab width, line wrapping, line numbers, shell limit, choice of interpreter |
| Simple and regular mode, themes, languages | done | translations not checked by people |
| Native desktop app | partly | installer and downloads; rename, heap, object inspector, plotter, a view per function call, remembered panel sizes; tried on Windows only |

## Milestones

Priority: **A** = needed for a lesson, **B** = useful, **C** = rare or niche.

| Version | Goal | Done when |
| --- | --- | --- |
| 0.1.0-alpha.x | Dependable basics | the known gaps below that are marked A in section 1 are closed |
| 0.1.0 | First lesson-ready web version | a 45 minute lesson works on a real iPad and a school PC, offline after the first visit |
| 0.3.0 | Depth and desktop | native app with CPython |
| 0.5.0 | Everyday school use | MicroPython devices, packages, teacher guide |
| 1.0.0 | Stable and accessible | accessibility audit, at least 95 % identical debugger steps to Thonny |

## 1. Next: reliability and proof (before more features)

- **A** Try on a real iPad (Safari, on-screen keyboard, Magic Keyboard, Home Screen) and write down
  the results; same for an old school PC at 1366×768 and the real Firefox. Checklist:
  [docs/spikes/S1-S4-geraete.md](docs/spikes/S1-S4-geraete.md) (German).
- **A** Offline use: in Chromium all files are kept once Python has loaded, and the app then starts
  without its server. Test in flight mode on an iPad. Until then it is not promised.
- **A** The editor is CodeMirror 6 (since after 0.1.0-alpha.4), tried only in Chromium on Windows
  with mouse and keyboard. Try selecting, copying, the on-screen keyboard and dictation on an iPad,
  and German hardware keyboards.
- **B** Browser tests ([e2e/](e2e/README.md)) cover run, `input()`, debugging, Stop, files, reload,
  offline start and screen sizes. Missing: opening and saving files, two tabs, turtle, languages.
- **B** Automatic check that stored files survive reload, crash and update.
- **B** Content Security Policy: remove `'unsafe-inline'` for scripts.
- **B** Fonts: ship our own instead of relying on system fonts.
- **C** Measure start time, bundle size and memory, and set limits in CI.

## 2. Editor and files

- **B** Files a program wrote are lost when Stop has to end Python before they are handed back. A
  file the program deletes stays in the editor.
- **B** Try folders, files that are not text and opening a ZIP on a real iPad, in real Safari and in
  Firefox: so far only the test browsers.
- **B** Texts are still in `localStorage` (about 5 million characters for all of them), because it
  can be written while the page closes; move them to OPFS without losing that.
- **B** Files cannot be moved between folders except by renaming each one; no empty folders.
- **C** Closing the page within a moment after opening a large file that is not text may lose its
  content; the app then says which file is empty.
- **B** Mark an error line while typing.
- **B** Every key copies the whole program, colours it again (up to about 200 000 bytes) and
  rebuilds the outline: measure on an old PC and an iPad with long programs.
- **C** Minify the editor's modules (about 1.2 MB, 300 KB compressed) without adding Node to the
  build.
- **C** Undo history of a file is lost when it is closed or the page is reloaded.
- **B** Try completion and call tips on a real iPad with the on-screen keyboard.
- **B** Completion at the shell's prompt, and in the desktop app.
- **C** Completion knows a variable's type only from a literal or a few calls such as `str()`; not
  from the user's own functions and classes.
- **C** Cut, copy and paste in the Edit menu.
- **C** Share as link holds one program: not several files, and no QR code.

## 3. Running and shell

- **B** Interrupt while debugging.
- **B** Embedded pages (no shared memory): Interrupt cannot stop a computing program; only Stop,
  which loads Python again.
- **C** Make the length from which lines are folded (1000) and the output kept adjustable.
- **C** Stop in a plain run that is computing still loads a new Python; it could try an interrupt
  first.
- **B** `turtle`: events (keys, clicks, timer), `undo`, saving the picture. Step back should rewind
  the drawing too.
- **C** Plotter: show the values of older output when it is scrolled into view.
- **B** Packages (`micropip`), `matplotlib` output in a panel.

## 4. Understanding programs

- **A** Have the Assistant's hints read by a teacher.
- **C** Open a value from the shell's results in the object inspector.
- **B** More warnings before a run (unused names, a missing `return`, wrong types), checked with
  pupils' programs for false alarms.
- **B** Compare debugger steps with Thonny 5.0.1 on more programs, also generators, decorators,
  `async` and your own modules (today: the ten programs in `tests/corpus`).
- **C** Program tree, notes, TODO view.

## 5. Interface

- **B** Line numbers are 44 px wide on touch screens but only as high as a line of code: find a
  larger way to set breakpoints with a finger.
- **A** Keyboard and screen reader check; VoiceOver on iPad.
- **B** Menus without the ARIA menu roles and arrow keys.
- **C** Symbol bar: dedent, arrow keys, undo and Run, and history arrows while typing in the shell.
- **A** Check shortcuts on real iPad and Mac keyboards.
- **A** Have the translations checked by people who speak the languages; most were never read by one.
- **B** Find, go to line and outline in simple mode without a keyboard (today it has no menu).
- **B** Translate the remaining English messages that come from Python and the runtime.
- **B** Choose the language from the browser's setting on the first visit (today: German).
- **C** Adjustable sizes between the side panels, and in narrow windows.
- **B** High contrast theme.
- **C** Compare our translations with Thonny's (their licence has to be checked first).

## 6. Desktop, devices, distribution

- **B** Desktop app (craft-ui, real CPython): add what it lacks (rename, heap, object inspector,
  plotter, a view per function call, remembered panel sizes) and try it on macOS, Linux and with a
  screen reader.
- **B** Desktop app: an installer, or one that brings its own Python.
- **B** Try the school ZIP (`tools/package_school.py`) on a real Apache or XAMPP server and inside
  a real learning platform; so far only test servers and test browsers. Attach it to releases.
- **B** MicroPython boards (Pico, ESP32, micro:bit): native and Chromium browsers. Not possible in
  Safari on iPad, which offers no access to serial ports or USB.
- **C** Signed desktop releases.

## Project

- Name: settled. Thonny's maintainer, Aivar Annamaa, permits "Thonny" for this web version
  (recorded 2026-12-03). The project still says that it is not affiliated.
- **B** `SECURITY.md`, `CONTRIBUTING.md`, privacy page for schools.
- **B** Generate the colour tokens from `craft-theme` instead of copying them.
