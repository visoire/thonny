# thonny (web) — pre-alpha

A re-implementation of the ideas of [Thonny](https://thonny.org), the Python IDE for beginners,
as a web app that also runs on tablets, with a native shell planned.

*Deutsch: Eine Neuimplementierung der Ideen von Thonny als Web-App, die auch auf Tablets läuft.
Stand: **teilweise produktiv / pre-alpha**. Ein frühes Fundament, **keine 1:1-Kopie** von Thonny
Desktop und noch nicht für den Unterricht freigegeben.*

**This is not the Thonny project** and is not affiliated with or endorsed by it. The name is
provisional and will be agreed with Thonny's maintainer, or changed.

Version `0.1.0-alpha.2` · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) ·
[Principles](PRINCIPLES.md) · [Plan (German)](docs/plan.md)

## Principles

[PRINCIPLES.md](PRINCIPLES.md) (German) is binding for every change: local first, reliability
before features, efficient on old school PCs and iPads, less is more, honest about privacy,
licences and status.

## Status

### Works

Tried in a Chromium browser on Windows, and covered by unit tests where the logic is in Rust or
Python:

- Writing a program, Run (`F5`), output, error report, Stop (also in an endless loop).
- `input()`, end of input (`Ctrl+D`), the `>>>` prompt, variables.
- Debugging by expression: over, into, out, resume, run to cursor, step back, breakpoints, call
  stack.
- New, Open, Save as a `.py` file; the program is kept in the browser between visits.
- Indent, dedent, comment on and off, automatic indentation after `:`.
- Simple and regular mode, light and dark theme, code font size, syntax colours.
- Thirteen interface languages: English, German, French, Dutch, Luxembourgish, Spanish, Portuguese
  (Brazil), Italian, Chinese (simplified and traditional), Czech, Russian, Polish. Made with AI help
  and not yet checked by native speakers; Python's own messages stay in English.
- Narrow windows (phone and tablet sizes) with a symbol bar.
- The optimised build, including a start without the server after a second visit (Chromium).

### Not there yet

A real code editor (it is still a plain text area with colours laid under it), explanations of
errors, several files, find and replace, "faster" debugging, stepping into your own modules,
multi-line input at the prompt, heap view, plots, turtle graphics, packages, MicroPython devices, a
usable desktop app. Offline use is not promised yet. **Nothing has been tried on a real iPad, on
Safari or on Firefox.**
The full list is in [ROADMAP.md](ROADMAP.md).

## Privacy

The app is a set of static files. Your programs run in your browser and stay there (browser
storage and the files you save). No account, no telemetry, no cookies, no requests to other
servers; the Content Security Policy allows connections to the app's own server only (it needs
them to load Python).

## Layout

```
crates/protocol   messages between UI and Python (serde)
crates/debugger   stepping, history, step back, expression box
crates/app        commands, menus, shortcuts, settings, panel layout, texts, shell log
crates/web        browser shell (Leptos, WebAssembly)
crates/desktop    native shell (craft-ui), feature "gui"
python/thonny_rt  the code that runs inside Python (CPython and Pyodide)
web/              page, service worker, Pyodide worker, styles
tests/corpus      sample programs used by the tests
tools/            fetch Pyodide, write third-party notices
```

## Build and test

Needs [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` is installed automatically),
Python 3.10 or newer, and [Trunk](https://trunkrs.dev) for the web app.

```sh
cargo test --workspace
python -B -m unittest discover -s python/tests
cargo check -p thonny-web --target wasm32-unknown-unknown
cargo check -p thonny-desktop --features gui
```

Run the web app:

```sh
python tools/fetch_pyodide.py   # once: Python for the browser, about 13 MB
cd web
trunk serve                     # http://127.0.0.1:8765
```

On its first build Trunk downloads the `wasm-bindgen` tool that matches the locked version, and on
its first release build also `wasm-opt`. Without Pyodide the app starts and says that Python is not
available.

`trunk build --release` writes the static site to `web/dist`. It can be served from any folder
over HTTPS or from `localhost`. `input()` and debugging need cross-origin isolation: send
`Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`, or let
the included service worker add them (it takes effect after one reload). Opening `index.html`
from disk does not work.

## Keyboard

Thonny's desktop keys work (`F5` run, `Ctrl+F5` debug, `F6` step over, `F7` step into, `F8` resume,
`Ctrl+F8` run to cursor, `Ctrl+B` step back, `Ctrl+F2` stop). On iPad and Mac, `⌃5`–`⌃8` stand in
for the function keys, because on a German Apple keyboard `⌥5`–`⌥9` type `[ ] | { }`. The menus
show every shortcut.

## Development

Much of the code and documentation was written with the help of an AI model (Anthropic's Claude),
directed and published by the maintainer. It has not had an independent human code review.

References: Thonny 5.0.1 (behaviour; the tracer is derived from it, see [NOTICE](NOTICE)),
craft-libs (design tokens, rules, desktop widgets), and for ideas only, without copying code,
WebTigerPython, pyide and Structorizer Web. Tools: Rust, Leptos, Trunk, Pyodide, Python.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. See [NOTICE](NOTICE) and
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for the work this builds on. Contributions are
accepted under the same terms.
