# CodeMirror

The code editor is not part of the repository. Fetch the pinned version once, before building:

```
python tools/fetch_codemirror.py
```

It puts the modules here, where they are served from the same origin as the app. Without them the
build fails.

CodeMirror and the packages it needs are distributed under the MIT licence; each package's licence
lands beside its module.
