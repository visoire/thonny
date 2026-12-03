#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Fetches the pinned Pyodide into web/vendor/pyodide/, so the app serves it itself.

Downloads one archive from the npm registry (about 12.6 MB unpacked, MPL-2.0), checks it against
the checksum below, and unpacks its top-level files. Nothing is executed.
"""

import base64
import hashlib
import io
import pathlib
import sys
import tarfile
import urllib.request

VERSION = "0.29.5"
URL = f"https://registry.npmjs.org/pyodide/-/pyodide-{VERSION}.tgz"
# `npm view pyodide@0.29.5 dist.integrity`
SHA512 = "TkYrUv9m8QmfImADKRmpwZulL48E0uUaBSO+dvRQKyAJc0qh9gu7jn8btyHPh3NZm1r2IH2YrJhIr7Q2B9urAw=="
REQUIRED = {"pyodide.mjs", "pyodide.asm.wasm", "python_stdlib.zip", "pyodide-lock.json"}

TARGET = pathlib.Path(__file__).resolve().parent.parent / "web" / "vendor" / "pyodide"


def main() -> int:
    print(f"Downloading {URL}")
    with urllib.request.urlopen(URL, timeout=120) as response:
        archive = response.read()

    digest = base64.b64encode(hashlib.sha512(archive).digest()).decode("ascii")
    if digest != SHA512:
        print("The download does not match the pinned checksum; nothing was written.", file=sys.stderr)
        return 1

    files = {}
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
        for member in tar:
            folder, _, name = member.name.partition("/")
            # Only plain files directly inside "package/", so no member can name another place.
            if folder != "package" or not member.isfile() or "/" in name or "\\" in name:
                continue
            # Not the demo pages, type declarations and source maps, nor over our README.
            if name in ("", ".", "..", "README.md") or name.endswith((".html", ".ts", ".map")):
                continue
            files[name] = tar.extractfile(member).read()

    missing = REQUIRED - files.keys()
    if missing:
        print(f"The archive lacks {', '.join(sorted(missing))}; nothing was written.", file=sys.stderr)
        return 1

    TARGET.mkdir(parents=True, exist_ok=True)
    for name, content in files.items():
        (TARGET / name).write_bytes(content)
    print(f"Wrote {len(files)} files to {TARGET}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
