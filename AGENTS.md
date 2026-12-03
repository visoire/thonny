# Rules for agents and contributors

Adapted from the Craft app rules (storytold/craft-contrib, `standards/app-agents.md`).

## Binding principles

[PRINCIPLES.md](PRINCIPLES.md) comes before everything below. Read it first. Before a new feature,
dependency or interface change, answer its five questions; if one answer is no, drop the idea or
simplify it. Record the real state in `README.md`, `ROADMAP.md` and `CHANGELOG.md`, and call the app
pre-alpha for as long as that is true.

## Code

1. Rust first: logic, protocol, debugger and both user interfaces are Rust. No TypeScript, React,
   Vite, Electron or Tauri.
2. `unsafe_code = "forbid"`. Non-test code does not panic. Fix what a lint reports instead of
   silencing it.
3. The UI changes state only through the commands in `thonny-app`, so both shells behave alike.
4. Never present unfinished behaviour as working: say so in the UI.
5. User-facing text goes through `thonny_app::tr` with English as the key. German is the first
   translation. A new text needs all thirteen languages in `crates/app/src/i18n.rs`; write them
   yourself, never copy them from a GPL project.
6. Keyboard use without traps, visible focus, 4.5:1 text contrast, colour never the only signal.
7. Privacy: no telemetry, no third-party origins, no personal data in code, fixtures or logs.

## Licences and clean room

8. Everything here is MIT OR Apache-2.0. Code ported from Thonny (MIT) says so in the file and in
   `NOTICE`.
9. Do not copy code, assets or wording from GPL, LGPL, AGPL or MPL projects. In the original
   author's workspace this covers `references/pyide-main` (AGPL-3.0), `references/webtp-core-main`
   (MPL-2.0) and `Structorizer` (GPL-3.0): ideas only.
10. A new dependency needs a licence compatible with the above; record anything copied in `NOTICE`.

## Tests and changes

11. A test guards behaviour that a plausible change could break. Do not delete, weaken or skip a
    test to make a check pass.
12. Integration tests are one binary per crate: `tests/it/main.rs`.
13. Do not commit scratch files or agent tool folders (`.claude/`, `.cursor/`). Do not push,
    publish or release without the maintainer's go-ahead.

## This repository

Layout and commands: see `README.md`; decisions: `docs/adr/0001-architecture.md`.

Checks before a change is done:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p thonny-web --target wasm32-unknown-unknown -- -D warnings
cargo test --workspace
python -B -m unittest discover -s python/tests
```

Set `THONNY_REQUIRE_PYTHON=1` so the integration tests fail instead of skipping without Python.

Where JavaScript is allowed (browser APIs that cannot be reached otherwise): `web/sw.js`,
`web/worker-bootstrap.js` and `web/editor-bridge.js` (CodeMirror). No logic belongs there.

The `craft-libs` crates stay at one `rev`; the egui and winit forks in `[patch.crates-io]` are
copied from that revision's `Cargo.toml` and move with it, in a change of their own.

`PROTOCOL_VERSION` is defined twice, in `crates/protocol` and `python/thonny_rt`; change both.
The `SharedArrayBuffer` layout is defined in `crates/web/src/runtime.rs` and
`web/worker-bootstrap.js`; change both.
