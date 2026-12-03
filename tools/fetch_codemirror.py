#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Fetches the pinned CodeMirror into web/vendor/codemirror/, so the app serves it itself.

Downloads 15 archives from the npm registry (about 0.8 MB, all MIT), checks each against the
checksum below, and keeps one module and the licence of each. The only change to a module is that
the names it imports are turned into the neighbouring file names, so that a browser finds them
without a bundler. Nothing is executed.
"""

import base64
import hashlib
import io
import pathlib
import re
import sys
import tarfile
import urllib.request

# name, version, module inside the archive, file written here, sha512 (`npm view <name>@<version>
# dist.integrity`). web/sw.js lists the files written here; a test compares the two.
PACKAGES = [
    ("@codemirror/state", "6.7.6", "dist/index.js", "state.js",
     "kAz+AncRtKuIknedxT1bq4XwXv4UowhbkHU1myPrtVb/jZtImWuV5BXzv5vK6i3kYACsdiZiQKFQQ5Mq7elW8w=="),
    ("@codemirror/view", "6.44.2", "dist/index.js", "view.js",
     "7yxTh7+iCbxIV9QCJAVlkYjWV/TCHD0zmLIaIR3NOb47YpCWwVUuFUnHwkRC3z+8cXNgeJzrCy4QtlR3fVt5kg=="),
    ("@codemirror/commands", "6.11.2", "dist/index.js", "commands.js",
     "NbH6Q9lmcXvf9s5/mMJIwL2Hjl2NEdsN/dDlezGnaFOQgNZ59dT7ndKUf21/PIjJacD/Ti2Ifi4TsBkO6WHvsg=="),
    ("@codemirror/language", "6.13.1", "dist/index.js", "language.js",
     "zfvU2r3TyylQLMj/te+5CnQ0rSqZi8B1oTCBbQkagcLW4Xc6imab6qN+pEJhsuNOLaJqiRyBXp9UhWA1DhVvDw=="),
    ("@codemirror/lang-python", "6.2.1", "dist/index.js", "lang-python.js",
     "IRjC8RUBhn9mGR9ywecNhB51yePWCGgvHfY1lWN/Mrp3cKuHr0isDKia+9HnvhiWNnMpbGhWrkhuWOc09exRyw=="),
    ("@codemirror/autocomplete", "6.20.4", "dist/index.js", "autocomplete.js",
     "yF8RhOf2SXlg00+qtupzLhrglcas61boqaONiNcbPIebHCpJocpqTBA6dyrtUrQO47hqyTdeob/3XnYilT7TaQ=="),
    ("@codemirror/streamparser", "6.0.0", "dist/index.js", "streamparser.js",
     "JTFPF6xrfjt0mnfGPgzcLiMwYmvIyNaoizp8BYzv8FE8KrT6GBGDZ190rtt+O7Wke3gG/MFHyiY9YGNeimof4w=="),
    ("@lezer/common", "1.5.7", "dist/index.js", "lezer-common.js",
     "3+3PN+M/3xSjrlQz8/wBPOl+JYGJ+G37ZszHfnhphFwj41qPUPxsz4WEic3ZyVpL23rX1qefaGqz0lA7jGUqwg=="),
    ("@lezer/highlight", "1.2.5", "dist/index.js", "lezer-highlight.js",
     "O1GMVKgtf5YspFaRzpmqkVgMtIk2HG9uMAbH6wdAIdNh3TVzCsch/+cRi+6l2//UGDKe6NB9BW3cvuR5ezMQ0w=="),
    ("@lezer/lr", "1.4.13", "dist/index.js", "lezer-lr.js",
     "Ez6qF9rXdnR/7hTcA6kHq1uTcPV+17hyUFjiHBVYNi0a81TgbkC0SwiNvxcuUMkvX7phuhTHo+QAXh9L2kjGdg=="),
    ("@lezer/python", "1.1.20", "dist/index.js", "lezer-python.js",
     "pHg8ViehmXZJZnqztg/Qo/4NaSF5/a9IW2tWJctbZYD/CPGK06TNP3iRyyxDGA+qpAeIS9Mc1Zqk4PIBjWrSug=="),
    ("@marijn/find-cluster-break", "1.0.4", "src/index.js", "find-cluster-break.js",
     "Wy0V7+SGUjnF9/TkiM1hKVDPj7jKXduPNboMVtHTA8dySMURWqfg/JZ9E2Sq8JgSJmkl7k7Qe9FLeMSrSraWmQ=="),
    ("style-mod", "4.1.5", "src/style-mod.js", "style-mod.js",
     "WQ2llCZa9sZSkJA+aOwpg5DkfbAXFKGh//t3MRTBeruFiSBC+GXUmbBzrw3bXyboCWAbtCW9InDfBsXrRD/rAg=="),
    ("w3c-keyname", "2.2.8", "index.js", "keyname.js",
     "dpojBhNsCNN7T82Tm7k26A6G9ML3NkhDsnw9n/eoxSRlVBB4CEtIQ/KTCLI2Fwf3ataSXRhYFkQi3SlnFwPvPQ=="),
    ("crelt", "1.0.7", "index.js", "crelt.js",
     "aK6BbWfhf4U/wCcLHKPJl/xa6VkVstRaPywWtMKGwuOLc/wZTyQYuoxgvZnNsBvv7Kg3YTBQYYBCggcviQczuA=="),
]

TARGET = pathlib.Path(__file__).resolve().parent.parent / "web" / "vendor" / "codemirror"

# `import ... from "x"`, `export ... from "x"` and `import "x"` at the start of a line.
IMPORT = re.compile(
    r"""^((?:import|export)\s*(?:\{[^}]*\}|\*(?:\s*as\s+[\w$]+)?|[\w$]+(?:\s*,\s*\{[^}]*\})?)\s*from\s*|import\s*)"""
    r"""(['"])([^'"\n]+)\2""",
    re.MULTILINE,
)


def download(name: str, version: str, checksum: str) -> bytes:
    url = f"https://registry.npmjs.org/{name}/-/{name.rpartition('/')[2]}-{version}.tgz"
    print(f"Downloading {url}")
    with urllib.request.urlopen(url, timeout=120) as response:
        archive = response.read()
    if base64.b64encode(hashlib.sha512(archive).digest()).decode("ascii") != checksum:
        raise ValueError(f"{name} {version} does not match the pinned checksum")
    return archive


def member(tar: tarfile.TarFile, path: str) -> str:
    found = tar.getmember(f"package/{path}")
    if not found.isfile():
        raise ValueError(f"{path} is not a plain file")
    return tar.extractfile(found).read().decode("utf-8")


def relink(code: str, files: dict[str, str]) -> str:
    def local(match: re.Match) -> str:
        name = match.group(3)
        if name not in files:
            raise ValueError(f"imports {name!r}, which is not among the pinned packages")
        return f"{match.group(1)}{match.group(2)}./{files[name]}{match.group(2)}"

    return IMPORT.sub(local, code)


def main() -> int:
    files = {name: file for name, _, _, file, _ in PACKAGES}
    written: dict[str, str] = {}
    try:
        # Everything is fetched and checked before anything is written.
        for name, version, module, file, checksum in PACKAGES:
            with tarfile.open(fileobj=io.BytesIO(download(name, version, checksum)), mode="r:gz") as tar:
                written[file] = relink(member(tar, module), files)
                written[f"LICENSE-{file.removesuffix('.js')}.txt"] = f"{name} {version}\n\n{member(tar, 'LICENSE')}"
    except (OSError, KeyError, ValueError, tarfile.TarError) as error:
        print(f"{error}; nothing was written.", file=sys.stderr)
        return 1

    TARGET.mkdir(parents=True, exist_ok=True)
    for file, content in written.items():
        (TARGET / file).write_text(content, encoding="utf-8", newline="\n")
    print(f"Wrote {len(written)} files to {TARGET}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
