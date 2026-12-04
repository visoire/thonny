# SPDX-License-Identifier: MIT OR Apache-2.0
"""Packs the release build into a ZIP for a school server: one folder, `thonny/`, to copy there.

    cd web && trunk build --release && cd ..
    py -3 tools/package_school.py

The ZIP holds the built app, an `.htaccess` for Apache, HOSTING.md and the licences of everything
in it. Nothing is downloaded; cargo is asked for the licence texts of the crates it already has.
"""

import argparse
import re
import zipfile
from pathlib import Path

from third_party_notices import HEADER, ROOT, crates, table, texts

FOLDER = "thonny"
# Without these the folder on the server would not be a working app.
NEEDED = ["index.html", "sw.js", "vendor/pyodide/pyodide.asm.wasm", "vendor/pyodide/python_stdlib.zip",
          "vendor/codemirror/view.js"]
# Path in the ZIP's folder -> file in the repository.
EXTRA = {
    ".htaccess": "packaging/htaccess",
    "HOSTING.md": "packaging/HOSTING.md",
    "LICENSE-MIT": "LICENSE-MIT",
    "LICENSE-APACHE": "LICENSE-APACHE",
    "NOTICE.txt": "NOTICE",
    "LICENSE-pyodide.txt": "licenses/pyodide-LICENSE.txt",
    "LICENSE-cpython.txt": "licenses/cpython-LICENSE.txt",
}


def version():
    found = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.MULTILINE)
    if not found:
        raise SystemExit("No version in Cargo.toml.")
    return found.group(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--dist", type=Path, default=ROOT / "web" / "dist", help="the release build")
    parser.add_argument("--out", type=Path, help="the ZIP to write (default: in target/)")
    args = parser.parse_args()
    missing = [name for name in NEEDED if not (args.dist / name).is_file()]
    if missing:
        raise SystemExit(f"{args.dist} is not a complete release build, missing: {', '.join(missing)}")
    # Checked before writing, so that a failure does not leave half a ZIP behind.
    absent = [source for source in EXTRA.values() if not (ROOT / source).is_file()]
    if absent:
        raise SystemExit(f"Missing in the repository: {', '.join(absent)}")
    out = args.out or ROOT / "target" / f"thonny-web-{version()}-school.zip"
    out.parent.mkdir(parents=True, exist_ok=True)
    found = crates()
    written = {
        "THIRD-PARTY-NOTICES.txt": HEADER + table(found),
        "LICENSES-crates.txt": texts(found),
    }
    # Hidden files in the build folder belong to the build tool, not to the app.
    built = {
        path.relative_to(args.dist).as_posix(): path
        for path in args.dist.rglob("*")
        if path.is_file() and not any(part.startswith(".") for part in path.relative_to(args.dist).parts)
    }
    files = {**built, **{name: ROOT / source for name, source in EXTRA.items()}}
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for name in sorted({*files, *written}):
            if name in written:
                archive.writestr(f"{FOLDER}/{name}", written[name])
            else:
                archive.write(files[name], f"{FOLDER}/{name}")
    print(f"{out}  ({len({*files, *written})} files, {out.stat().st_size / 1_000_000:.1f} MB)")


if __name__ == "__main__":
    main()
