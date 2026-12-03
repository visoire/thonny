# SPDX-License-Identifier: MIT OR Apache-2.0
"""Agreements between files of the web app that no compiler checks."""

import pathlib
import re
import unittest

APP = pathlib.Path(__file__).resolve().parents[2]


def read(*parts):
    return APP.joinpath(*parts).read_text(encoding="utf-8")


class ServiceWorkerTest(unittest.TestCase):
    def test_the_cache_is_named_after_the_pinned_pyodide(self):
        # Pyodide's files are served from the cache without asking, so a new one needs a new cache.
        version = re.search(r'^VERSION = "([^"]+)"', read("tools", "fetch_pyodide.py"), re.M)[1]
        cache = re.search(r'^const CACHE = "([^"]+)";', read("web", "sw.js"), re.M)[1]
        self.assertTrue(cache.endswith(f"-pyodide-{version}"), f"{cache} does not name Pyodide {version}")

    def test_the_runtime_files_the_worker_loads_are_shipped_and_kept_offline(self):
        # __main__.py is for running thonny_rt under a local Python and stays out of the web app.
        modules = sorted(
            path.stem for path in APP.joinpath("python", "thonny_rt").glob("*.py") if path.stem != "__main__"
        )
        worker = re.search(r"const RUNTIME_FILES = \[([^\]]*)\]", read("web", "worker-bootstrap.js"))[1]
        kept = re.search(r"\.\.\.\[([^\]]*)\]\.map\(\(name\) => `thonny_rt/", read("web", "sw.js"))[1]
        shipped = re.findall(r'href="\.\./python/thonny_rt/(\w+)\.py"', read("web", "index.html"))
        self.assertEqual(sorted(re.findall(r'"(\w+)\.py"', worker)), modules)
        self.assertEqual(sorted(re.findall(r'"(\w+)"', kept)), modules)
        self.assertEqual(sorted(shipped), modules)

    def test_the_editor_modules_fetched_are_the_ones_imported_and_kept_offline(self):
        fetched = sorted(re.findall(r'"dist/index\.js", "([\w-]+)\.js"|"[\w/-]+\.js", "([\w-]+)\.js",\n',
                                    read("tools", "fetch_codemirror.py")))
        fetched = sorted(first or second for first, second in fetched)
        worker = read("web", "sw.js")
        kept = re.search(r"\.\.\.\[([^\]]*)\]\.map\(\(name\) => `vendor/codemirror/", worker)[1]
        self.assertEqual(sorted(re.findall(r'"([\w-]+)"', kept)), fetched)
        imported = re.findall(r'from "\./vendor/codemirror/([\w-]+)\.js"', read("web", "editor-bridge.js"))
        self.assertTrue(imported)
        self.assertEqual(sorted(set(imported) - set(fetched)), [])
        self.assertIn('"editor-bridge.js"', worker)
        self.assertIn('href="editor-bridge.js"', read("web", "index.html"))


if __name__ == "__main__":
    unittest.main()
