# Browser tests

The release build in a real browser: run, `input()`, errors, debugging, Stop, files and the
app's dialogs, reload, offline start, screen sizes, the symbol bar and the Home Screen note. They serve `web/dist` themselves, without isolation headers, as
GitHub Pages does.

```sh
python tools/fetch_pyodide.py
python tools/fetch_codemirror.py
(cd web && trunk build --release)

python -m pip install -r e2e/requirements.txt
python -m playwright install chromium          # or firefox, webkit
python -B -m unittest discover -s e2e -v
```

| Variable | Meaning |
| --- | --- |
| `E2E_BROWSER` | `chromium` (default), `firefox` or `webkit` |
| `E2E_CHANNEL` | an installed browser instead of a downloaded one, for example `msedge` |
| `E2E_SITE` | the built site, default `web/dist` |
| `E2E_SHOTS` | a folder for screenshots of the screen sizes |

Playwright's Firefox and WebKit are not Firefox and Safari. What only real devices can show is
listed in [docs/spikes/S1-S4-geraete.md](../docs/spikes/S1-S4-geraete.md).
