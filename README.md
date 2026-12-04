# thonny (web) — pre-alpha

A re-implementation of the ideas of [Thonny](https://thonny.org), the Python IDE for beginners,
as a web app that also runs on tablets, with a first native desktop app beside it.

*Deutsch: Eine Neuimplementierung der Ideen von Thonny als Web-App, die auch auf Tablets läuft.
Stand: **teilweise produktiv / pre-alpha**. Ein frühes Fundament, **keine 1:1-Kopie** von Thonny
Desktop und noch nicht für den Unterricht freigegeben.*

**This is not the Thonny project** and is not affiliated with or endorsed by it. The name
"Thonny" is used for this web version with the permission of Thonny's maintainer, Aivar Annamaa.

**Try it:** <https://visoire.github.io/thonny/> — pre-alpha, for looking and testing, not yet for
lessons.

Version `0.1.0-alpha.4` ·
[Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Principles](PRINCIPLES.md) ·
[Plan (German)](docs/plan.md)

## Principles

[PRINCIPLES.md](PRINCIPLES.md) (German) is binding for every change: local first, reliability
before features, efficient on old school PCs and iPads, less is more, honest about privacy,
licences and status.

## Status

### Works

Tried in a Chromium browser on Windows, covered by unit tests where the logic is in Rust or
Python, and the main paths by [browser tests](e2e/README.md) in Chromium, Firefox and WebKit
(Playwright's builds on Windows, which are not the real Firefox and Safari):

- A code editor (CodeMirror 6): line numbers that set breakpoints, matching and self-closing
  brackets, undo that survives changing files while they stay open, syntax colours for programs up
  to about 200 000 bytes.
- Writing a program, Run (`F5`), output, error report, Stop (also in an endless loop; during
  debugging and at `input()` without loading Python again), Interrupt (`Ctrl+C`), which keeps what
  Python knows.
- `input()`, end of input (`Ctrl+D`), the `>>>` prompt (also several lines), variables.
- Debugging by expression: over, into, out, resume, run to cursor, step back, breakpoints, call
  stack, also inside your own modules. Each function call has its own view with its local
  variables, so a recursion can be followed call by call. The steps match what Thonny 5.0.1 shows
  for the ten sample programs.
- Debug "faster" (`Shift+F5`): line by line, up to breakpoints, for longer programs.
  `breakpoint()` stops both debuggers.
- Heap view and object inspector (View menu): ids and the values behind them, the contents and
  attributes of an object. Unlike Thonny, an object no variable leads to any more is not listed
  unless the inspector has opened it.
- Plotter (View menu): lines through the numbers a program prints. Unlike Thonny it always shows the
  newest output, also while older lines are scrolled into view.
- The name at the caret is marked wherever it means the same variable; local variables can be set
  apart in italics. Attributes are not marked.
- Several files in tabs, kept in the browser between visits; new, open, save, rename, close,
  download all as a ZIP. Two tabs of the app do not silently overwrite each other.
- Programs import your other files, and read and write them, also files that are not text. A name
  may hold folders (`data/values.csv`); View → Files shows them as a tree. Opening a ZIP unpacks it.
  Up to 100 files: text up to 1 MB each, other files up to 5 MB each and 20 MB together. Texts are
  kept in `localStorage`, which has room for about 5 million characters; other files go into the
  browser's own file system (OPFS), or its database where that cannot be written.
- Tools → Options (or the button at the top): language, mode, theme, code font size and which
  panels are shown.
- Find and replace, go to line, outline of classes and functions.
- Hints for common errors. The places a traceback names lead to their line; very long output lines
  are folded; panel sizes can be changed in wide windows.
- `turtle` graphics in a panel (drawing only: no keyboard or mouse events).
- Indent, dedent, comment on and off, automatic indentation after `:`.
- Simple and regular mode, light and dark theme, code font size.
- Thirteen interface languages: English, German, French, Dutch, Luxembourgish, Spanish, Portuguese
  (Brazil), Italian, Chinese (simplified and traditional), Czech, Russian, Polish. Made with AI help
  and not yet checked by native speakers; Python's own messages stay in English.
- File → Share as link: a link that holds the program itself, up to 20 000 bytes. Nothing is
  uploaded, and opening a link does not run it.
- Embedded in another page (an `<iframe>`, as in a learning platform): `input()` and debugging work
  through the service worker; Interrupt cannot stop a computing program there. Test browsers only.
- Completion (`Tab` after a name or a dot, or `Ctrl+Space`) and the parameters of a call while you
  type it (`Ctrl+Shift+Space`), worked out by Python without running your program.
- Warnings in the Assistant when a program is run: a name that never gets a value, a lone `==`, a
  function named but not called, a built-in used as a name, a file that hides a module.
- A ZIP for school servers with a [hosting guide](packaging/HOSTING.md). Not yet tried on a real
  Apache server or learning platform.
- Narrow windows (phone and tablet sizes) and touch screens with a bar of symbols above the keyboard.
- The optimised build, including a start without the server once Python has loaded (Chromium).

### Desktop app (early)

A native window on [craft-ui](https://github.com/storytold/craft-libs), run by the CPython installed
on the computer (3.10 or newer; `THONNY_PYTHON` chooses one). It has the editor (tabs, highlighting,
breakpoints, find and replace, undo), the shell with `input()` and history, both debuggers with step
back and the expression box, variables, outline, stack, assistant, simple and regular mode, themes,
the same shortcuts and the thirteen languages. Chinese characters come from the computer's installed
fonts.

Still missing there: renaming files, heap view, object inspector, plotter, a view of its own for each
function call, the Files panel, folders and files that are not text, the options dialog, completion
and call tips (it does show the warnings before a run), remembered
panel sizes, an installer. `turtle` draws in Python's own window. Tried on
Windows only, not on macOS or Linux, and not with a screen reader. There is no download yet: build it
yourself.

```sh
cargo run -p thonny-desktop --features gui -- program.py
```

### Not there yet

Packages, MicroPython devices. Offline use is not promised
yet. **Nothing has been tried on a real iPad, on Safari or on Firefox**, so
neither has selecting and typing in the editor with a finger.
The full list is in [ROADMAP.md](ROADMAP.md).

## Privacy

The app is a set of static files. Your programs run in your browser and stay there (browser
storage, its file system or database, and the files you save). No account, no telemetry, no cookies, no requests to other
servers; the Content Security Policy allows connections to the app's own server only (it needs
them to load Python).

Whoever hosts the files sees the usual server logs, such as the visitor's address. For the public
site that is GitHub (GitHub Pages).

## Layout

```
crates/protocol   messages between UI and Python (serde)
crates/debugger   stepping, history, step back, expression box
crates/app        commands, menus, shortcuts, settings, panel layout, texts, shell log
crates/web        browser shell (Leptos, WebAssembly)
crates/desktop    desktop app (craft-ui), the window behind feature "gui"
python/thonny_rt  the code that runs inside Python (CPython and Pyodide)
web/              page, service worker, Pyodide worker, editor bridge, styles
packaging/        what the ZIP for school servers adds: .htaccess, HOSTING.md
tests/corpus      sample programs used by the tests
tests/golden      the debugger's steps for them, recorded from Thonny 5.0.1
e2e/              browser tests of the built app
tools/            fetch Pyodide and CodeMirror, pack the school ZIP, third-party notices, Thonny's steps
```

## Build and test

Needs [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` is installed automatically),
Python 3.10 or newer, and [Trunk](https://trunkrs.dev) for the web app.

```sh
cargo test --workspace
python -B -m unittest discover -s python/tests
cargo check -p thonny-web --target wasm32-unknown-unknown
cargo test -p thonny-desktop --features gui
```

The browser tests need a release build and Playwright: see [e2e/README.md](e2e/README.md).

Run the web app:

```sh
python tools/fetch_pyodide.py     # once: Python for the browser, about 13 MB
python tools/fetch_codemirror.py  # once, and after changing a version there: the editor, under 1 MB
cd web
trunk serve                       # http://127.0.0.1:8765
```

On its first build Trunk downloads the `wasm-bindgen` tool that matches the locked version, and on
its first release build also `wasm-opt`. Without Pyodide the app starts and says that Python is not
available; without CodeMirror the build stops. No Node and no bundler is needed: the script takes
pinned packages from the npm registry, checks their hashes and keeps one module and the licence of
each in `web/vendor/codemirror/`. The modules are served as published, not minified: about 1.2 MB,
300 KB compressed.

`trunk build --release` writes the static site to `web/dist`. It can be served from any folder
over HTTPS or from `localhost`. `input()` and debugging use cross-origin isolation: send
`Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp`, or let
the included service worker add them (it takes effect after one reload). Where a page cannot be
isolated, the service worker carries the answers instead. Opening `index.html` from disk does not
work.

For a school server, `python tools/package_school.py` then packs `target/thonny-web-…-school.zip`;
see [packaging/HOSTING.md](packaging/HOSTING.md).

The public site is published by the `site` job in `.github/workflows/ci.yml` on every push to
`main`, after the checks and the browser tests.

## Keyboard

Thonny's desktop keys work (`F5` run, `Ctrl+F5` debug, `F6` step over, `F7` step into, `F8` resume,
`Ctrl+F8` run to cursor, `Ctrl+B` step back, `Ctrl+F2` stop). Also `Ctrl+F` find, `Ctrl+G` go to
line, `Shift+F5` debug "faster", `Ctrl+Shift+S` save as (`⌘` on Apple keyboards) and `Ctrl+C` interrupt. In the editor, `Tab`
indents; press `Escape` first to move on with `Tab`. On iPad and Mac,
`⌃5`–`⌃8` stand in for the function keys, because on a German Apple keyboard `⌥5`–`⌥9` type
`[ ] | { }`. The menus and the Help dialog show the shortcuts.

## Development

Much of the code and documentation was written with the help of an AI model (Anthropic's Claude),
directed and published by the maintainer. It has not had an independent human code review.

References: Thonny 5.0.1 (behaviour; the tracer is derived from it, see [NOTICE](NOTICE)),
craft-libs (design tokens, rules, desktop widgets), and for ideas only, without copying code,
WebTigerPython, pyide and Structorizer Web. Tools: Rust, Leptos, Trunk, CodeMirror, Pyodide,
Python.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. See [NOTICE](NOTICE) and
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for the work this builds on. Contributions are
accepted under the same terms.
