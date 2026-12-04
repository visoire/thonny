# ADR 0001: Architecture

Status: accepted for Phase 0. E1, E4/E9 and E6 are confirmed or revised by spikes (see the end).

## Context

Thonny is a Tk desktop application. Schools need the same ideas, above all stepping through a
program expression by expression, on tablets and managed computers where installing is not
possible.

## Decisions

| | Decision | Why |
| --- | --- | --- |
| E1 | Web: Rust core with a DOM shell (Leptos), CodeMirror 6 as the only JavaScript component. No egui in the browser. | A canvas cannot give iPad Safari native selection handles, the loupe, dictation, per-field autocorrect control or screen reader support. |
| E2 | Native: craft-ui (egui). | Docking, accessibility and the Craft design where egui is strong. |
| E3 | Everything but drawing lives in crates that build natively and for `wasm32`. | Two thin shells over one model, not two apps. |
| E4 | Web Python: Pyodide (CPython) in a Web Worker, self-hosted. | Only CPython gives `ast`, `sys.settrace`, the real error messages and the standard library. |
| E5 | Native Python: a CPython subprocess, JSON over stdio. | Full compatibility, as Thonny does it. |
| E6 | Debugger: port Thonny's `NiceTracer` as the Python module `thonny_rt`; history, step back and the expression box live in Rust. | Proven behaviour, original line numbers, the same module on both platforms. |
| E7 | RustPython is not used as the engine. | Incomplete standard library, different error messages. |
| E8 | MicroPython devices over the raw-paste REPL: serial natively, WebSerial/WebUSB in Chromium. | Safari has neither (to verify per release); the UI must say so. |
| E9 | `input()` and stepping block on `SharedArrayBuffer` and `Atomics.wait`; where a host cannot send the isolation headers, a service worker adds them. | Works on static hosting. |
| E10 | Licence MIT OR Apache-2.0. | Compatible with Thonny and craft-libs. |
| E11 | The web version is called "Thonny", with the permission of Thonny's maintainer, Aivar Annamaa (D1, recorded 2026-12-03). It says that it is not affiliated. | Familiar to users; the disclaimer avoids confusion with the original. |

## How debugging works

The runtime knows one thing: how to advance to the next state (`debug_next`), and it reports every
state, before and after statements and expressions. `thonny_debugger::Debugger` records those
states and decides which to show for step into, over, out, resume, run to cursor and back. Step
back therefore never involves Python, and the rules are tested without a UI.

## Where this differs from the plan so far

- One service worker (`web/sw.js`) does both offline caching and the isolation headers, because
  two workers cannot share a scope. It is our own code rather than the upstream
  `coi-serviceworker` file.
- Without isolation there is no synchronous-XHR fallback yet: programs without `input()` run, and
  `input()` and debugging report why they cannot.
- CodeMirror 6 is reached through `web/editor-bridge.js`. It is not bundled: its published ES
  modules are served as they are, with the import paths rewritten by `tools/fetch_codemirror.py`,
  so the build needs no Node. Colours still come from the Rust tokenizer.
- `plan.md` lists F8 as "step out". In Thonny 5.0.1 F8 resumes and step out has no default key;
  the keymap follows Thonny.

## Open: spikes

Not done; each needs a written result in `docs/spikes/`.

- S1 Pyodide on a real iPad from GitHub Pages: isolation, `input()`, interrupt, load time, memory.
- S2 Identical traces for the corpus in CPython and Pyodide (CPython part done).
- S3 craft-ui on iPad Safari, to confirm or revise E1.
- S4 Leptos with CodeMirror 6, symbol bar and on-screen keyboard on iPad, German hardware
  keyboard, dictation, VoiceOver.
- S5 craft-ui desktop: docking with the standard layout, theme, keymap. The app draws egui panels
  with craft's theme, keymap and fonts; docking is not used.
