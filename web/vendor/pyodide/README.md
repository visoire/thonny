# Pyodide

Python for the browser is not part of the repository. Fetch the pinned version once:

```
python tools/fetch_pyodide.py
```

It puts the files here, where they are served from the same origin as the app. Without them the
app starts and says that Python is not available.

Pyodide is distributed under the Mozilla Public License 2.0.
