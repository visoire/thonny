# SPDX-License-Identifier: MIT OR Apache-2.0
"""The folder in which the user's files lie while Python runs.

The IDE owns its files. Before a program or shell entry runs, they are written into the folder, and
the ones it no longer has are removed; afterwards the files that are new or changed go back. A name
may hold folders (``daten/werte.csv``); a file that is not text travels as Base64. What a program
made that the IDE cannot keep (too large or too many files) stays until Python restarts.
Only the browser host uses this: files in the folder are overwritten and removed, so it must never be
a folder holding anything else.
"""

import base64
import importlib
import os
import shutil
import sys

# The same limits as the editor's (``crates/app/src/workspace.rs``).
MAX_TEXT_BYTES = 1_000_000
MAX_BINARY_BYTES = 5_000_000
MAX_FILES = 100
MAX_NAME_BYTES = 200
MAX_PARTS = 8


def name_in(path, folder):
    """The IDE's name for the file at ``path`` inside ``folder``, or ``None`` if it is not one of
    the user's: outside the folder, or a library that happens to lie in it."""
    if not folder or not isinstance(path, str):
        return None
    inside = folder.rstrip(os.sep) + os.sep
    if not path.startswith(inside):
        return None
    for root in (sys.prefix, sys.base_prefix):
        if root.startswith(inside) and path.startswith(root.rstrip(os.sep) + os.sep):
            return None
    name = path[len(inside) :].replace(os.sep, "/")
    if "site-packages" in name.split("/"):
        return None
    return name


def _parts(name):
    """The folders and file name of ``name``; raises ``ValueError`` for anything else."""
    parts = name.split("/")
    if len(parts) > MAX_PARTS or any(part in ("", ".", "..") or "\\" in part or "\0" in part for part in parts):
        raise ValueError(f"not a file name: {name!r}")
    return parts


def _entry(name, data):
    """``data`` as the IDE takes it: text if it reads as the editor's text, else Base64."""
    if len(data) <= MAX_TEXT_BYTES and b"\0" not in data:
        try:
            text = data.decode("utf-8")
        except UnicodeDecodeError:
            pass
        else:
            # The editor knows one line break; text mode on Windows writes another.
            return {"name": name, "text": text.replace("\r\n", "\n").replace("\r", "\n")}
    return {"name": name, "text": "", "base64": base64.b64encode(data).decode("ascii")}


class Workdir:
    def __init__(self, path):
        self.path = os.path.abspath(path)
        os.makedirs(self.path, exist_ok=True)
        # The files the IDE knows, as they were last handed over in either direction.
        self._sent = {}
        # The names already reported as not kept.
        self._told = set()

    def enter(self):
        """Makes the folder the current one and the first place imports look."""
        os.chdir(self.path)
        if self.path not in sys.path:
            sys.path.insert(0, self.path)

    def replace(self, files):
        """Puts ``files``, a list of ``{"name", "text"}`` or ``{"name", "base64"}``, in place of
        the IDE's files from before.

        A file whose content the IDE did not change is left as it is: a program may have turned it
        into something the IDE cannot keep.
        """
        wanted = {}
        for file in files:
            name = file["name"]
            _parts(name)
            encoded = file.get("base64")
            if encoded is None:
                wanted[name] = file["text"].encode("utf-8", "replace")
            else:
                wanted[name] = base64.b64decode(encoded, validate=True)
        for name in self._sent.keys() - wanted.keys():
            self._remove(name)
        for name, data in wanted.items():
            path = self._make_way(name)
            if os.path.islink(path):
                os.remove(path)
            elif os.path.isdir(path):
                shutil.rmtree(path)
            elif self._sent.get(name) == data and os.path.exists(path):
                continue
            with open(path, "wb") as handle:
                handle.write(data)
        self._sent = wanted
        importlib.invalidate_caches()

    def _make_way(self, name):
        """The path for ``name``, with its folders there. Nothing is written through a link."""
        *folders, last = _parts(name)
        path = self.path
        for folder in folders:
            path = os.path.join(path, folder)
            if os.path.islink(path) or os.path.isfile(path):
                os.remove(path)
            if not os.path.isdir(path):
                os.mkdir(path)
        return os.path.join(path, last)

    def _remove(self, name):
        """Removes a file the IDE no longer has, and the folders that leaves empty."""
        *folders, last = _parts(name)
        places = [self.path]
        for folder in folders:
            places.append(os.path.join(places[-1], folder))
        if any(os.path.islink(place) for place in places[1:]):
            return
        path = os.path.join(places[-1], last)
        if os.path.isfile(path) or os.path.islink(path):
            os.remove(path)
        for place in reversed(places[1:]):
            try:
                os.rmdir(place)
            except OSError:
                break

    def report_again(self):
        """The next ``changes`` names everything that is not kept, also what it named before."""
        self._told = set()

    def forget_modules(self):
        """Drops modules imported from the folder, so the next import reads the edited file."""
        inside = self.path + os.sep
        for name, module in list(sys.modules.items()):
            file = getattr(module, "__file__", None)
            # A package without ``__init__.py`` has only a path.
            places = [file] if isinstance(file, str) else list(getattr(module, "__path__", []))
            if any(isinstance(place, str) and os.path.abspath(place).startswith(inside) for place in places):
                del sys.modules[name]

    def _walk(self, skipped):
        """``(name, path)`` of every file in the folder, in order; adds links and names the IDE
        cannot hold to ``skipped``."""
        for place, folders, files in os.walk(self.path):
            relative = os.path.relpath(place, self.path)
            before = "" if relative == "." else relative.replace(os.sep, "/") + "/"
            links = [folder for folder in folders if os.path.islink(os.path.join(place, folder))]
            skipped.extend(before + folder + "/" for folder in links)
            folders[:] = sorted(folder for folder in folders if folder != "__pycache__" and folder not in links)
            for file in sorted(files):
                name, path = before + file, os.path.join(place, file)
                try:
                    _parts(name)
                    usable = len(name.encode("utf-8")) <= MAX_NAME_BYTES and name.strip() == name
                except (ValueError, UnicodeEncodeError):
                    usable = False
                if usable and not os.path.islink(path):
                    yield name, path
                else:
                    skipped.append(name)

    def changes(self):
        """``(written, skipped)``: new or changed files, and names that cannot be kept.

        A name that cannot be kept is given once, until ``report_again``.
        """
        written, skipped = [], []
        count = len(self._sent)
        for name, path in self._walk(skipped):
            before = self._sent.get(name)
            try:
                if os.path.getsize(path) > MAX_BINARY_BYTES:
                    skipped.append(name)
                    continue
                with open(path, "rb") as handle:
                    data = handle.read()
            except OSError:
                skipped.append(name)
                continue
            if data == before:
                continue
            if before is None and count >= MAX_FILES:
                skipped.append(name)
                continue
            count += before is None
            written.append(_entry(name, data))
            self._sent[name] = data
        untold = [name for name in skipped if name not in self._told]
        self._told = set(skipped)
        return written, untold
