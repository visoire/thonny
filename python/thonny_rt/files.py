# SPDX-License-Identifier: MIT OR Apache-2.0
"""The folder in which the user's files lie while Python runs.

The IDE owns its files. Before a program or shell entry runs, they are written into the folder, and
the ones it no longer has are removed; afterwards the files that are new or changed go back. What a
program made that the IDE cannot keep (binary or large files, folders) stays until Python restarts.
Only the browser host uses this: files in the folder are overwritten and removed, so it must never be
a folder holding anything else.
"""

import importlib
import os
import shutil
import sys

# The same limit as the editor's: larger texts would freeze it.
MAX_BYTES = 1_000_000
MAX_FILES = 50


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
        """Puts ``files``, a list of ``{"name", "text"}``, in place of the IDE's files from before.

        A file whose text the IDE did not change is left as it is: a program may have turned it into
        something the IDE cannot show.
        """
        wanted = {}
        for file in files:
            name, data = file["name"], file["text"].encode("utf-8", "replace")
            if name in ("", ".", "..") or "/" in name or "\\" in name or "\0" in name:
                raise ValueError(f"not a file name: {name!r}")
            wanted[name] = data
        for name in self._sent.keys() - wanted.keys():
            path = os.path.join(self.path, name)
            if os.path.isfile(path) or os.path.islink(path):
                os.remove(path)
        for name, data in wanted.items():
            path = os.path.join(self.path, name)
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

    def report_again(self):
        """The next ``changes`` names everything that is not kept, also what it named before."""
        self._told = set()

    def forget_modules(self):
        """Drops modules imported from the folder, so the next import reads the edited file."""
        inside = self.path + os.sep
        for name, module in list(sys.modules.items()):
            file = getattr(module, "__file__", None)
            if isinstance(file, str) and os.path.abspath(file).startswith(inside):
                del sys.modules[name]

    def changes(self):
        """``(written, skipped)``: new or changed text files, and names that cannot be kept.

        A name that cannot be kept is given once, until ``report_again``.
        """
        written, skipped = [], []
        count = len(self._sent)
        for entry in sorted(os.scandir(self.path), key=lambda item: item.name):
            if entry.is_dir(follow_symlinks=False):
                if entry.name != "__pycache__" and any(files for _, _, files in os.walk(entry.path)):
                    skipped.append(entry.name + "/")
                continue
            before = self._sent.get(entry.name)
            try:
                if entry.stat().st_size > MAX_BYTES:
                    skipped.append(entry.name)
                    continue
                with open(entry.path, "rb") as handle:
                    data = handle.read()
                if data == before:
                    continue
                text = data.decode("utf-8")
            except (OSError, UnicodeDecodeError):
                skipped.append(entry.name)
                continue
            if "\0" in text or (before is None and count >= MAX_FILES):
                skipped.append(entry.name)
                continue
            count += before is None
            # The editor knows one line break; text mode on Windows writes another.
            written.append({"name": entry.name, "text": text.replace("\r\n", "\n").replace("\r", "\n")})
            self._sent[entry.name] = data
        untold = [name for name in skipped if name not in self._told]
        self._told = set(skipped)
        return written, untold
