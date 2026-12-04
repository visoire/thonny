# SPDX-License-Identifier: MIT OR Apache-2.0
"""The built app in a real browser. Not part of the unit tests: it needs a release build and
Playwright (see e2e/README.md).

    python -B -m unittest discover -s e2e -v

E2E_BROWSER   chromium (default), firefox or webkit
E2E_CHANNEL   use an installed browser instead, for example msedge
E2E_SITE      the built site, default web/dist
E2E_SHOTS     a folder for screenshots of the sizes tried
"""

import functools
import io
import json
import os
import sys
import threading
import unittest
import zipfile
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parent.parent
SITE = Path(os.environ.get("E2E_SITE") or ROOT / "web" / "dist").resolve()
BROWSER = os.environ.get("E2E_BROWSER") or "chromium"
CHANNEL = os.environ.get("E2E_CHANNEL") or None
SHOTS = os.environ.get("E2E_SHOTS")

# Python in the browser takes a while to load on a slow machine.
LOAD_MS = 90_000
expect.set_options(timeout=20_000)

SETTINGS = {"language": "english", "mode": "regular"}


class Quiet(SimpleHTTPRequestHandler):
    """Serves the site as a plain static host does: no isolation headers of its own."""

    # Windows takes these from the registry, which is often wrong for scripts.
    extensions_map = {
        **SimpleHTTPRequestHandler.extensions_map,
        ".js": "text/javascript",
        ".mjs": "text/javascript",
        ".wasm": "application/wasm",
        ".css": "text/css",
        ".html": "text/html",
        ".svg": "image/svg+xml",
        ".webmanifest": "application/manifest+json",
    }

    def log_message(self, *arguments):
        pass

    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def do_GET(self):
        # Another site's page with the app in a frame, as a learning platform shows it.
        if self.path != "/embed.html":
            return super().do_GET()
        app = f"http://localhost:{self.server.server_address[1]}/"
        page = f'<!doctype html><iframe src="{app}" style="width:1300px;height:720px"></iframe>'
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(page)))
        self.end_headers()
        self.wfile.write(page.encode())


class Hosting(ThreadingHTTPServer):
    daemon_threads = True

    def handle_error(self, request, client_address):
        # A browser that leaves a page drops its downloads; that is not a failure.
        if not isinstance(sys.exc_info()[1], ConnectionError):
            super().handle_error(request, client_address)


class Server:
    def __init__(self):
        handler = functools.partial(Quiet, directory=str(SITE))
        self.httpd = Hosting(("127.0.0.1", 0), handler)
        self.url = f"http://localhost:{self.httpd.server_address[1]}/"
        threading.Thread(target=self.httpd.serve_forever, daemon=True).start()
        self.running = True

    def stop(self):
        if self.running:
            self.running = False
            self.httpd.shutdown()
            self.httpd.server_close()


def setUpModule():
    global playwright, browser
    if not (SITE / "index.html").is_file():
        raise RuntimeError(f"No built site in {SITE}. Run: trunk build --release (in web/)")
    playwright = sync_playwright().start()
    browser = getattr(playwright, BROWSER).launch(channel=CHANNEL)


def tearDownModule():
    browser.close()
    playwright.stop()


class AppTest(unittest.TestCase):
    viewport = {"width": 1366, "height": 768}
    context_options = {}

    def setUp(self):
        self.server = Server()
        self.addCleanup(self.server.stop)
        # A context of its own: no stored files and no service worker from another test.
        self.context = browser.new_context(viewport=self.viewport, **self.context_options)
        self.addCleanup(self.context.close)
        self.context.add_init_script(
            "if (!localStorage.getItem('thonny.settings'))"
            f" localStorage.setItem('thonny.settings', {json.dumps(json.dumps(SETTINGS))});"
        )
        self.page = self.context.new_page()
        self.errors = []
        self.page.on("pageerror", lambda error: self.errors.append(str(error)))
        self.page.on("console", self.heard)
        self.page.goto(self.server.url)
        self.ready()

    def tearDown(self):
        panics = [line for line in self.errors if "panicked" in line or "unreachable" in line]
        self.assertEqual(panics, [], "the app panicked")

    def heard(self, message):
        if message.type == "error":
            self.errors.append(message.text)

    # What a user sees and does.

    def ready(self):
        # The first visit reloads once, for the isolation that input() and debugging need.
        self.page.wait_for_function(
            "() => crossOriginIsolated"
            " && document.querySelector('.statusbar [role=status]')?.textContent === 'Ready'",
            timeout=LOAD_MS,
        )

    @property
    def editor(self):
        return self.page.locator(".editor .cm-content")

    @property
    def shell(self):
        return self.page.locator(".shell-output")

    @property
    def status(self):
        return self.page.locator(".statusbar [role=status]")

    def program(self, code):
        self.editor.click()
        self.page.keyboard.press("ControlOrMeta+a")
        self.page.keyboard.press("Delete")
        self.page.keyboard.insert_text(code)
        expect(self.page.locator(".editor .cm-line")).to_have_count(code.count("\n") + 1)

    def lines(self):
        return self.page.locator(".editor .cm-line").all_text_contents()

    def tool(self, name):
        return self.page.locator(f".toolbar .tool-{name}")

    def menu(self, title, item):
        self.page.locator(".menubar .menu-button", has_text=title).click()
        self.page.locator(".menu-items .menu-item", has_text=item).click()


class Running(AppTest):
    def test_a_program_runs_and_prints(self):
        self.program("for number in range(3):\n    print('line', number)")
        self.tool("run").click()
        expect(self.shell).to_contain_text("line 2")
        expect(self.status).to_have_text("Ready")

    def test_input_is_asked_in_the_shell(self):
        self.program("name = input('Name? ')\nprint('Hello', name)")
        self.tool("run").click()
        field = self.page.locator(".shell-line.waiting textarea")
        expect(field).to_be_focused()
        field.fill("Ada")
        field.press("Enter")
        expect(self.shell).to_contain_text("Hello Ada")
        expect(self.status).to_have_text("Ready")

    def test_an_error_is_marked_and_explained(self):
        self.program("total = 1\nprint(totl)")
        self.tool("run").click()
        expect(self.shell).to_contain_text("NameError")
        expect(self.page.locator(".panel-assistant")).to_contain_text("totl")

    def test_the_shell_keeps_what_the_program_defined(self):
        self.program("answer = 40")
        self.tool("run").click()
        expect(self.status).to_have_text("Ready")
        field = self.page.locator(".shell-line textarea")
        field.fill("answer + 2")
        field.press("Enter")
        expect(self.shell).to_contain_text("42")

    def test_the_shell_still_has_a_binary_file_the_program_wrote(self):
        self.program("with open('picture.bin', 'wb') as file:\n    file.write(bytes([255, 0]))")
        self.tool("run").click()
        expect(self.shell).to_contain_text("The program wrote: picture.bin")
        expect(self.status).to_have_text("Ready")
        field = self.page.locator(".shell-line textarea")
        for _ in range(2):
            field.fill("list(open('picture.bin', 'rb').read())")
            field.press("Enter")
        expect(self.shell.get_by_text("[255, 0]")).to_have_count(2)
        # Said after the run, not again after each entry.
        expect(self.shell.get_by_text("The program wrote")).to_have_count(1)

    def test_a_file_that_is_too_large_to_keep_is_named(self):
        self.program("with open('gross.bin', 'wb') as file:\n    file.write(bytes(6_000_000))")
        self.tool("run").click()
        expect(self.shell).to_contain_text("Not kept")
        expect(self.shell).to_contain_text("gross.bin")


class Shell(AppTest):
    def test_a_place_in_a_traceback_leads_to_the_line(self):
        self.program("a = 1\nprint(b)\nc = 3")
        self.tool("run").click()
        expect(self.status).to_have_text("Ready")
        self.shell.get_by_role("button", name='File "main.py", line 2').click()
        expect(self.editor).to_be_focused()
        self.page.keyboard.insert_text("X")
        self.assertEqual(self.lines(), ["a = 1", "Xprint(b)", "c = 3"])

    def test_a_very_long_line_is_folded(self):
        self.program("print('x' * 3000)\nprint('after')")
        self.tool("run").click()
        expect(self.shell).to_contain_text("after")
        folded = self.shell.locator("button.folded")
        expect(folded).to_contain_text("3000 characters")
        expect(self.shell).not_to_contain_text("x" * 100)
        folded.click()
        expect(folded).to_have_attribute("aria-expanded", "true")
        expect(self.shell).to_contain_text("x" * 3000)
        folded.click()
        expect(self.shell).not_to_contain_text("x" * 100)


class Splitters(AppTest):
    def box(self, selector):
        return self.page.locator(selector).bounding_box()

    def test_the_panels_can_be_resized_with_keys_and_mouse(self):
        rows = self.page.get_by_role("separator", name="Height of editor and shell")
        side = self.page.get_by_role("separator", name="Width of the side panels")
        editor = self.box(".panel-editor")["height"]
        column = self.box(".right-column")["width"]
        rows.focus()
        self.page.keyboard.press("ArrowDown")
        self.assertGreater(self.box(".panel-editor")["height"], editor + 10)
        side.focus()
        self.page.keyboard.press("ArrowLeft")
        self.assertGreater(self.box(".right-column")["width"], column + 10)
        # The choice is kept.
        self.page.reload()
        self.ready()
        self.assertGreater(self.box(".panel-editor")["height"], editor + 10)
        self.assertGreater(self.box(".right-column")["width"], column + 10)
        # Dragging upwards makes the editor smaller; a double click restores.
        handle = rows.bounding_box()
        x, y = handle["x"] + handle["width"] / 2, handle["y"] + handle["height"] / 2
        self.page.mouse.move(x, y)
        self.page.mouse.down()
        self.page.mouse.move(x, y - 150, steps=5)
        self.page.mouse.up()
        self.assertLess(self.box(".panel-editor")["height"], editor - 80)
        rows.dblclick()
        self.assertAlmostEqual(self.box(".panel-editor")["height"], editor, delta=3)


class Debugging(AppTest):
    def variable(self, name):
        return self.page.locator(".variables").get_by_role("rowheader", name=name, exact=True)

    def test_stepping_back_shows_an_earlier_state(self):
        self.program("first = 1\nsecond = 2\nthird = 3\nprint(first + second + third)")
        self.tool("debug_nicer").click()
        expect(self.status).to_contain_text("Debugging")
        for _ in range(2):
            expect(self.tool("step_over")).to_be_enabled()
            self.tool("step_over").click()
        expect(self.variable("second")).to_have_count(1)
        expect(self.tool("step_back")).to_be_enabled()
        self.tool("step_back").click()
        expect(self.status).to_contain_text("earlier step")
        expect(self.variable("second")).to_have_count(0)
        expect(self.tool("resume")).to_be_enabled()
        self.tool("resume").click()
        expect(self.status).to_have_text("Ready")
        expect(self.shell).to_contain_text("6")

    def test_a_breakpoint_stops_the_program(self):
        self.program("a = 40\nb = 2\nprint(a + b)")
        self.page.locator(".editor .cm-lineNumbers .cm-gutterElement").get_by_text("3", exact=True).click()
        expect(self.page.locator(".editor .cm-breakpoint")).to_have_count(1)
        # As in Thonny, debugging with breakpoints runs to the first of them.
        self.tool("debug_nicer").click()
        expect(self.page.locator(".editor mark.focus")).to_contain_text(["print"])
        expect(self.variable("b")).to_have_count(1)
        expect(self.status).to_contain_text("Debugging")
        expect(self.shell).not_to_contain_text("42")
        self.tool("resume").click()
        expect(self.shell).to_contain_text("42")
        expect(self.status).to_have_text("Ready")

    def test_stop_while_debugging_keeps_python(self):
        self.program("a = 1\nb = 2")
        self.tool("debug_nicer").click()
        expect(self.tool("step_over")).to_be_enabled()
        self.tool("stop_restart").click()
        expect(self.shell).to_contain_text("The program was stopped.")
        expect(self.status).to_have_text("Ready")
        expect(self.shell).not_to_contain_text("Python was restarted.")

    def step_into_until(self, done):
        for _ in range(80):
            if done():
                return
            expect(self.tool("step_into")).to_be_enabled()
            self.tool("step_into").click()
        self.fail("the debugger did not get there")

    def test_each_call_of_a_recursion_has_its_own_view(self):
        self.program(
            "def factorial(n):\n    if n <= 1:\n        return 1\n"
            "    return n * factorial(n - 1)\n\nprint(factorial(3))"
        )
        bar = self.page.locator(".call-bar")
        view = self.page.locator(".call-view")
        calls = bar.get_by_role("button", name="factorial")
        value = view.locator(".call-locals td")
        self.tool("debug_nicer").click()
        expect(self.status).to_contain_text("Debugging")
        expect(view).to_have_count(0)
        self.step_into_until(lambda: calls.count() == 3)
        expect(view.locator(".call-source")).to_contain_text("return n * factorial(n - 1)")
        expect(view.locator(".call-source")).not_to_contain_text("print")
        expect(value).to_have_text("1")
        # The editor under the view cannot be reached.
        expect(self.editor).to_be_hidden()
        if SHOTS:
            self.page.screenshot(path=Path(SHOTS) / f"{BROWSER}-recursion.png")
        # An outer call keeps its own n, and marks where it waits.
        calls.first.click()
        expect(calls.first).to_have_attribute("aria-current", "true")
        expect(value).to_have_text("3")
        expect(view.locator("mark, .expression-box").first).to_be_visible()
        # The module level is the editor.
        bar.get_by_role("button", name="main.py").click()
        expect(view).to_have_count(0)
        expect(self.editor).to_be_visible()
        # The next step goes back to the running call.
        self.tool("step_into").click()
        expect(view).to_have_count(1)
        self.tool("resume").click()
        expect(self.shell).to_contain_text("6")
        expect(bar).to_have_count(0)
        expect(view).to_have_count(0)

    def test_the_faster_mode_runs_to_breakpoints_and_steps_by_lines(self):
        self.program(
            "def double(x):\n    return x * 2\n\ntotal = 0\nfor i in range(2000):\n    total += i\n"
            "print(double(total))\nprint('end')"
        )
        self.page.locator(".editor .cm-lineNumbers .cm-gutterElement").get_by_text("7", exact=True).click()
        self.menu("Run", "Debug current script (faster)")
        focus = self.page.locator(".editor mark.focus")
        # Two thousand rounds of the loop pass without a stop.
        expect(focus).to_contain_text(["print(double(total))"])
        expect(self.variable("total")).to_have_count(1)
        expect(self.tool("step_back")).to_be_disabled()
        self.tool("step_into").click()
        # The function has its own view, as in the nicer mode.
        expect(self.page.locator(".call-view mark")).to_contain_text("return x * 2")
        expect(self.page.locator(".call-view .call-locals td")).to_have_text("1999000")
        # Out of the function, the next stop is the next line, as in Thonny.
        self.tool("step_out").click()
        expect(focus).to_contain_text(["print", "(", "'end'", ")"])
        expect(self.shell).to_contain_text("3998000")
        self.tool("resume").click()
        expect(self.status).to_have_text("Ready")

    def test_breakpoint_in_the_program_and_slices_work_while_debugging(self):
        self.program("xs = [1, 2, 3]\nprint(xs[1:], xs[:2], xs[::-1])\nbreakpoint()\nprint('after')")
        self.tool("debug_nicer").click()
        expect(self.tool("resume")).to_be_enabled()
        self.tool("resume").click()
        expect(self.status).to_contain_text("Debugging")
        expect(self.shell).to_contain_text("[2, 3] [1, 2] [3, 2, 1]")
        expect(self.page.locator(".editor mark.focus, .editor .expression-box").first).to_be_visible()
        expect(self.shell).not_to_contain_text("after\n")
        expect(self.tool("resume")).to_be_enabled()
        self.tool("resume").click()
        expect(self.status).to_have_text("Ready")
        expect(self.shell).to_contain_text("after")

    def test_stop_ends_an_endless_loop(self):
        self.program("while True:\n    pass")
        # The editor indents after the colon; what matters is that it is one loop.
        self.tool("run").click()
        expect(self.status).to_have_text("Running")
        self.tool("stop_restart").click()
        expect(self.shell).to_contain_text("Python was restarted.")
        self.ready()


class Files(AppTest):
    @property
    def question(self):
        return self.page.locator("dialog.ask")

    def new_module(self, name, code):
        self.tool("new").click()
        self.menu("File", "Rename")
        field = self.question.locator("input")
        expect(field).to_be_focused()
        field.fill(name)
        field.press("Enter")
        expect(self.page.locator(".panel-editor")).to_contain_text(name)
        self.program(code)

    def test_a_program_imports_another_file_and_writes_one(self):
        self.new_module("helper.py", "def double(number):\n    return number * 2")
        self.page.get_by_role("button", name="main.py", exact=True).click()
        self.program("import helper\nprint(helper.double(21))\nopen('out.txt', 'w').write('kept')")
        self.tool("run").click()
        expect(self.shell).to_contain_text("42")
        expect(self.page.get_by_role("button", name="out.txt", exact=True)).to_be_visible()

    def test_files_are_there_after_a_reload(self):
        self.program("print('first file')")
        self.new_module("second.py", "print('second file')")
        self.page.reload()
        self.ready()
        expect(self.editor).to_contain_text("second file")
        self.page.get_by_role("button", name="main.py", exact=True).click()
        expect(self.editor).to_contain_text("first file")

    def test_what_was_typed_last_survives_leaving_at_once(self):
        self.program("print('first')")
        self.page.wait_for_timeout(1000)
        self.editor.click()
        self.page.keyboard.press("ControlOrMeta+a")
        self.page.keyboard.insert_text("print('just typed')")
        self.page.reload()
        self.ready()
        expect(self.editor).to_contain_text("just typed")

    def test_a_second_tab_does_not_silently_overwrite(self):
        other = self.context.new_page()
        other.goto(self.server.url)
        expect(other.locator(".statusbar [role=status]")).to_have_text("Ready", timeout=LOAD_MS)
        other.locator(".editor .cm-content").click()
        other.keyboard.insert_text("print('from the other tab')")
        notice = self.page.locator(".notice.choice")
        expect(notice).to_be_visible()
        # What is typed here meanwhile must not reach the storage.
        self.editor.click()
        self.page.keyboard.insert_text("print('from this tab')")
        self.page.wait_for_timeout(1000)
        stored = "() => localStorage.getItem('thonny.files')"
        self.assertIn("from the other tab", self.page.evaluate(stored))
        self.assertNotIn("from this tab", self.page.evaluate(stored))
        notice.get_by_role("button", name="Keep this version").click()
        self.page.wait_for_function("() => localStorage.getItem('thonny.files').includes('from this tab')")

    def test_closing_unsaved_work_asks_first(self):
        self.program("precious = 1")
        close = self.page.get_by_role("button", name="Close: main.py")
        close.click()
        expect(self.question).to_contain_text("main.py")
        # Enter must not be a yes.
        self.page.keyboard.press("Enter")
        expect(self.question).to_be_hidden()
        expect(self.editor).to_contain_text("precious")
        close.click()
        self.page.keyboard.press("Escape")
        expect(self.editor).to_contain_text("precious")
        close.click()
        self.question.get_by_role("button", name="Close", exact=True).click()
        expect(self.editor).not_to_contain_text("precious")

    def test_go_to_line(self):
        self.program("a = 1\nb = 2\nc = 3")
        # The app goes by what the browser says it runs on: Playwright's WebKit says Mac also on Windows.
        mac = self.page.evaluate("navigator.userAgent.includes('Macintosh')")
        self.page.keyboard.press("Meta+g" if mac else "Control+g")
        field = self.question.locator("input")
        field.fill("2")
        field.press("Enter")
        expect(self.editor).to_be_focused()
        # The browser gives the editor the focus as the dialog closes, a moment before the app
        # places the caret. A test types faster than that; a person does not.
        self.page.wait_for_function(
            """() => {
                const at = getSelection().anchorNode;
                const line = (at?.nodeType === 3 ? at.parentElement : at)?.closest(".cm-line");
                return line?.textContent === "b = 2";
            }"""
        )
        self.page.keyboard.insert_text("X")
        self.assertEqual(self.lines(), ["a = 1", "Xb = 2", "c = 3"])

    def test_each_file_has_its_own_undo(self):
        self.program("one = 1")
        self.new_module("other.py", "two = 2")
        self.page.get_by_role("button", name="main.py", exact=True).click()
        self.editor.click()
        self.page.keyboard.press("ControlOrMeta+z")
        expect(self.editor).not_to_contain_text("one = 1")
        self.page.get_by_role("button", name="other.py", exact=True).click()
        expect(self.editor).to_contain_text("two = 2")

    def test_brackets_and_indentation(self):
        self.editor.click()
        self.page.keyboard.type("def f(a")
        self.assertEqual(self.lines(), ["def f(a)"])
        self.page.keyboard.type("):")
        self.page.keyboard.press("Enter")
        self.page.keyboard.type("pass")
        self.assertEqual(self.lines(), ["def f(a):", "    pass"])


class Inspecting(AppTest):
    """The object inspector and the heap view."""

    @property
    def inspector(self):
        return self.page.locator(".panel-object")

    def value_of(self, name):
        row = self.page.locator(".panel-variables tr").filter(
            has=self.page.get_by_role("rowheader", name=name, exact=True)
        )
        return row.locator("td button")

    def test_a_list_leads_to_its_items_and_back(self):
        self.menu("View", "Object inspector")
        self.program("zahlen = [10, 2.5]\nandere = zahlen")
        self.tool("run").click()
        self.value_of("zahlen").click()
        expect(self.inspector.locator(".inspector-title")).to_contain_text("list @ 0x")
        expect(self.inspector).to_contain_text("Items: 2")
        self.inspector.get_by_role("button", name="2.5", exact=True).click()
        expect(self.inspector.locator(".inspector-title")).to_contain_text("float @ 0x")
        expect(self.inspector).to_contain_text("5 / 2")
        self.inspector.get_by_role("button", name="Previous object").click()
        expect(self.inspector.locator(".inspector-title")).to_contain_text("list @ 0x")
        self.inspector.get_by_role("tab", name="Attributes").click()
        expect(self.inspector.get_by_role("rowheader", name="append", exact=True)).to_be_visible()

    def test_heap_mode_shows_that_two_names_are_one_object(self):
        self.menu("View", "Heap")
        self.program("zahlen = [10]\nandere = zahlen")
        self.tool("run").click()
        first = self.value_of("zahlen")
        expect(first).to_contain_text("0x")
        address = first.text_content()
        expect(self.value_of("andere")).to_have_text(address)
        heap = self.page.locator(".panel-heap tr").filter(has_text=address)
        expect(heap).to_have_count(1)
        expect(heap.locator("td")).to_have_text("[10]")

    def test_stepping_goes_on_after_looking_at_an_object(self):
        self.menu("View", "Object inspector")
        self.program("zahlen = [1]\nzahlen.append(2)\nzahlen.append(3)\nprint(zahlen)")
        self.tool("debug_nicer").click()
        self.tool("step_over").click()
        self.value_of("zahlen").click()
        expect(self.inspector).to_contain_text("Items: 1")
        self.tool("step_over").click()
        expect(self.inspector).to_contain_text("Items: 2")
        self.tool("step_over").click()
        self.tool("resume").click()
        expect(self.shell).to_contain_text("[1, 2, 3]")
        expect(self.status).to_have_text("Ready")
        expect(self.inspector).to_contain_text("Items: 3")


class Plotting(AppTest):
    def test_numbers_printed_to_the_shell_are_drawn(self):
        self.menu("View", "Plotter")
        plotter = self.page.locator(".plotter")
        expect(plotter.locator(".plot-info")).to_contain_text("series of numbers")
        self.program("for i in range(5):\n    print('t=', i, 'h=', 2 * i)")
        self.tool("run").click()
        expect(plotter.locator("polyline")).to_have_count(2)
        expect(plotter.locator(".plot-ticks span")).to_have_text(["0", "5", "10"])
        expect(plotter.locator(".plot-legend")).to_contain_text("h=")
        expect(plotter.locator(".plot-info")).to_have_count(0)
        # A click fits the range anew; the lines stay.
        plotter.locator(".plot-area").click()
        expect(plotter.locator("polyline")).to_have_count(2)
        plotter.get_by_role("button", name="Close: Plotter").click()
        expect(plotter).to_have_count(0)


class Names(AppTest):
    def test_the_places_of_the_name_at_the_caret_are_marked(self):
        marks = self.page.locator(".editor .cm-name-match")
        self.program("total = 0\nfor n in range(3):\n    total += n\nprint(total)")
        expect(marks).to_have_count(0)
        self.page.keyboard.press("ArrowLeft")
        expect(marks).to_have_text(["total", "total", "total"])
        self.page.keyboard.press("ArrowRight")
        expect(marks).to_have_count(0)

    def test_local_variables_are_marked_when_asked_for(self):
        marks = self.page.locator(".editor .cm-name-local")
        self.program("def f(a):\n    b = a\n    return b\nc = f(1)")
        expect(marks).to_have_count(0)
        self.menu("View", "Highlight local variables")
        expect(marks).to_have_text(["a", "b", "a", "b"])
        self.menu("View", "Highlight local variables")
        expect(marks).to_have_count(0)


class Inside:
    """What the tests use of a page, looking into its frame."""

    def __init__(self, page):
        frame = page.frame_locator("iframe")
        self.keyboard = page.keyboard
        self.locator = frame.locator
        self.get_by_role = frame.get_by_role


class Embedded(AppTest):
    """In a frame of a page that is not cross-origin isolated: no shared memory."""

    host = "localhost"

    def setUp(self):
        self.server = Server()
        self.addCleanup(self.server.stop)
        self.context = browser.new_context(viewport=self.viewport)
        self.addCleanup(self.context.close)
        self.context.add_init_script(
            "if (!localStorage.getItem('thonny.settings'))"
            f" localStorage.setItem('thonny.settings', {json.dumps(json.dumps(SETTINGS))});"
        )
        outer = self.context.new_page()
        self.errors = []
        outer.on("pageerror", lambda error: self.errors.append(str(error)))
        outer.on("console", self.heard)
        outer.goto(self.server.url.replace("localhost", self.host) + "embed.html")
        frame = outer.wait_for_selector("iframe").content_frame()
        # The frame reloads once, to come under the service worker.
        frame.wait_for_function(
            "() => sessionStorage.getItem('thonny.isolation-reload') && navigator.serviceWorker.controller"
            " && document.querySelector('.statusbar [role=status]')?.textContent === 'Ready'",
            timeout=LOAD_MS,
        )
        self.assertFalse(frame.evaluate("crossOriginIsolated"))
        self.page = Inside(outer)

    def test_input_and_the_debugger_work_without_shared_memory(self):
        expect(self.page.locator(".notice")).to_have_count(0)
        self.program("name = input('Name? ')\nprint('Hello', name)")
        self.tool("run").click()
        field = self.page.locator(".shell-line.waiting textarea")
        field.fill("Ada")
        field.press("Enter")
        expect(self.shell).to_contain_text("Hello Ada")
        expect(self.status).to_have_text("Ready")
        self.program("total = 1\ntotal = total + 41\nprint('sum', total)")
        self.tool("debug_nicer").click()
        # Each step waits for the page to answer.
        for _ in range(2):
            self.tool("step_over").click()
            expect(self.tool("step_over")).to_be_enabled()
        expect(self.page.locator(".panel-variables")).to_contain_text("total")
        self.tool("resume").click()
        expect(self.shell).to_contain_text("sum 42")
        expect(self.status).to_have_text("Ready")

    def test_a_computing_program_is_ended_by_stop(self):
        self.program("while True:\n    pass")
        self.tool("run").click()
        self.menu("Run", "Interrupt execution")
        expect(self.shell).to_contain_text("cannot be interrupted")
        self.tool("stop_restart").click()
        expect(self.shell).to_contain_text("Python was restarted")
        expect(self.status).to_have_text("Ready", timeout=LOAD_MS)


class EmbeddedByAnotherOrigin(Embedded):
    host = "127.0.0.1"


class Sharing(AppTest):
    def test_a_program_travels_in_a_link_and_is_not_run(self):
        self.program("print('ge' + 'teilt')")
        self.menu("File", "Share as link")
        field = self.page.locator("dialog.ask input")
        expect(field).to_be_visible()
        link = field.input_value()
        self.assertIn("/#share=", link)
        self.page.keyboard.press("Escape")
        # In another browser the link opens the program, and takes itself out of the address.
        context = browser.new_context(viewport=self.viewport)
        self.addCleanup(context.close)
        context.add_init_script(f"localStorage.setItem('thonny.settings', {json.dumps(json.dumps(SETTINGS))});")
        other = context.new_page()
        other.on("console", self.heard)
        other.goto(link)
        expect(other.locator(".editor .cm-content")).to_have_text("print('ge' + 'teilt')")
        expect(other.locator(".shell-output")).to_contain_text("main.py: This program came with a link")
        expect(other.locator(".statusbar [role=status]")).to_have_text("Ready", timeout=LOAD_MS)
        other.wait_for_function("() => location.hash === ''")
        expect(other.locator(".shell-output")).not_to_contain_text("geteilt")
        # Pasted over a changed program, it gets a tab of its own.
        self.program("mine = 1")
        self.page.goto(link)
        expect(self.page.locator(".file-name")).to_have_text(["main.py", "main-2.py"])
        expect(self.editor).to_have_text("print('ge' + 'teilt')")
        self.page.locator(".file-name", has_text="main.py").first.click()
        expect(self.editor).to_have_text("mine = 1")


def zipped(files):
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, data in files.items():
            archive.writestr(name, data)
    return buffer.getvalue()


class Folders(AppTest):
    def pick(self, name, data):
        self.page.locator("input[type=file]").set_input_files(
            {"name": name, "mimeType": "application/octet-stream", "buffer": data}
        )

    def tab(self, name):
        return self.page.locator(".file-tabs").get_by_role("button", name=name, exact=True)

    def test_a_file_that_is_not_text_is_kept_over_a_reload_and_read_by_python(self):
        self.pick("werte.bin", bytes([1, 0, 255]))
        binary = self.page.locator(".binary-file")
        expect(binary).to_contain_text("3 bytes")
        expect(self.tool("run")).to_be_disabled()
        self.page.wait_for_timeout(1000)
        if BROWSER == "chromium":
            # In the origin private file system, not as text in localStorage.
            kept = self.page.evaluate(
                "async () => { const root = await navigator.storage.getDirectory();"
                " const folder = await root.getDirectoryHandle('thonny-blobs'); let count = 0;"
                " for await (const name of folder.keys()) count++; return count; }"
            )
            self.assertEqual(kept, 1)
        self.page.reload()
        self.ready()
        expect(binary).to_contain_text("This file is not text")
        with self.page.expect_download() as download:
            binary.get_by_role("button", name="Download").click()
        self.assertEqual(Path(download.value.path()).read_bytes(), bytes([1, 0, 255]))
        self.tool("new").click()
        self.program("print(list(open('werte.bin', 'rb').read()))")
        self.tool("run").click()
        expect(self.shell).to_contain_text("[1, 0, 255]")

    def test_a_large_file_that_is_not_text_is_still_there_after_a_reload(self):
        # Larger than localStorage takes: it needs the file system or the database of the browser.
        self.pick("big.bin", bytes([0, 7]) * 2_000_000)
        binary = self.page.locator(".binary-file")
        expect(binary).to_contain_text("4000000 bytes")
        self.page.wait_for_timeout(2000)
        self.page.reload()
        self.ready()
        expect(binary).to_contain_text("This file is not text")

    def test_a_zip_brings_folders_which_python_imports_from_and_download_keeps(self):
        files = {
            "paket/modul.py": "def gruss():\n    return 'aus dem Paket'\n",
            "daten/werte.csv": "7;8;9\n",
            "start.py": "from paket import modul\nprint(modul.gruss())\nprint(open('daten/werte.csv').read())\n"
            "import os\nos.makedirs('aus', exist_ok=True)\nopen('aus/roh.dat', 'wb').write(bytes([0, 1]))\n",
        }
        self.pick("projekt.zip", zipped(files))
        # The first program of the archive is shown.
        expect(self.editor).to_contain_text("from paket import modul")
        self.menu("View", "Files")
        panel = self.page.locator(".panel-files")
        expect(panel.locator(".folder-name")).to_have_text(["daten/", "paket/"])
        self.tool("run").click()
        expect(self.shell).to_contain_text("aus dem Paket")
        expect(self.shell).to_contain_text("7;8;9")
        expect(self.tab("aus/roh.dat")).to_be_visible()
        expect(panel.locator(".folder-name")).to_have_text(["aus/", "daten/", "paket/"])
        expect(self.status).to_have_text("Ready")
        panel.locator(".tree-file", has_text="modul.py").click()
        expect(self.editor).to_contain_text("def gruss")
        with self.page.expect_download() as download:
            panel.get_by_role("button", name="Download all files (ZIP)").click()
        with zipfile.ZipFile(download.value.path()) as archive:
            self.assertEqual(archive.read("daten/werte.csv"), b"7;8;9\n")
            self.assertEqual(archive.read("aus/roh.dat"), bytes([0, 1]))
            self.assertIn("paket/modul.py", archive.namelist())

    def test_a_broken_zip_is_refused_with_words(self):
        self.pick("kaputt.zip", b"not a zip at all, only some text")
        expect(self.shell).to_contain_text("kaputt.zip: This ZIP file is damaged")


class Options(AppTest):
    def test_the_dialog_changes_settings_which_stay(self):
        self.page.get_by_role("button", name="Options…").click()
        dialog = self.page.locator("dialog.options")
        expect(dialog).to_be_visible()
        dialog.get_by_label("Files").check()
        expect(self.page.locator(".panel-files")).to_be_visible()
        dialog.locator("select").select_option("de")
        expect(dialog.locator("h2")).to_have_text("Einstellungen")
        # No program runs behind the dialog.
        self.page.keyboard.press("F5")
        self.page.keyboard.press("Escape")
        expect(dialog).to_be_hidden()
        expect(self.shell).not_to_contain_text("%Run")
        self.page.reload()
        self.page.wait_for_function(
            "() => document.querySelector('.statusbar [role=status]')?.textContent === 'Bereit'", timeout=LOAD_MS
        )
        expect(self.page.locator(".panel-files")).to_be_visible()

    def test_it_fits_a_phone_and_the_page_does_not_scroll_sideways(self):
        self.page.set_viewport_size({"width": 375, "height": 667})
        self.page.get_by_role("button", name="Options…").click()
        dialog = self.page.locator("dialog.options")
        expect(dialog.get_by_role("button", name="Close")).to_be_in_viewport()
        box = dialog.bounding_box()
        self.assertLessEqual(box["x"] + box["width"], 375)
        if SHOTS:
            Path(SHOTS).mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=str(Path(SHOTS) / f"{BROWSER}-options-phone.png"))
        dialog.get_by_role("button", name="Close").click()
        overflow = self.page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
        self.assertLessEqual(overflow, 0, "the page scrolls sideways")


class Completing(AppTest):
    @property
    def offered(self):
        return self.page.locator(".cm-tooltip-autocomplete li")

    @property
    def tip(self):
        return self.page.locator(".editor .call-tip")

    def take_the_chosen(self):
        # The list ignores a key pressed right as it appears, so that none is taken by accident.
        self.page.wait_for_timeout(300)
        self.page.keyboard.press("Enter")

    def test_tab_completes_a_name_from_the_program(self):
        self.program("anzahl_der_tage = 3\n")
        self.page.keyboard.type("anz")
        self.page.keyboard.press("Tab")
        expect(self.offered).to_have_text(["anzahl_der_tage"])
        if SHOTS:
            Path(SHOTS).mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=str(Path(SHOTS) / f"{BROWSER}-completion.png"))
        self.take_the_chosen()
        expect(self.editor.locator(".cm-line").nth(1)).to_have_text("anzahl_der_tage")
        expect(self.offered).to_have_count(0)

    def test_ctrl_space_completes_after_a_dot_and_escape_closes_the_list(self):
        self.program("import math\n")
        self.page.keyboard.type("math.sq")
        self.page.keyboard.press("Control+Space")
        expect(self.offered.filter(has_text="sqrt")).to_have_count(1)
        self.page.keyboard.press("Escape")
        expect(self.offered).to_have_count(0)
        self.assertEqual(self.lines()[1], "math.sq")

    def test_tab_still_indents_where_there_is_no_name(self):
        self.program("x = 1\n")
        self.page.keyboard.press("Tab")
        self.page.keyboard.type("y")
        self.assertEqual(self.lines()[1], "    y")

    def test_the_parameters_of_a_call_are_shown_while_the_caret_is_in_it(self):
        self.program('def gruss(name, gross=False):\n    """Sagt hallo."""\n    return name\n\n')
        self.page.keyboard.press("Home")
        self.page.keyboard.type("gruss(")
        expect(self.tip).to_contain_text("gruss(name, gross=False)")
        expect(self.tip).to_contain_text("Sagt hallo.")
        if SHOTS:
            self.page.screenshot(path=str(Path(SHOTS) / f"{BROWSER}-call-tip.png"))
        self.page.keyboard.type("'Ada'")
        expect(self.tip).to_be_visible()
        # Out of the call, past the bracket the editor added.
        self.page.keyboard.press("End")
        expect(self.tip).to_have_count(0)
        self.page.keyboard.press("ArrowLeft")
        self.page.keyboard.press("Control+Shift+Space")
        expect(self.tip).to_contain_text("gruss(name, gross=False)")
        self.page.keyboard.press("Escape")
        expect(self.tip).to_have_count(0)

    def test_likely_mistakes_are_named_when_the_program_runs(self):
        self.program("x = 1\nx == 2\nprint(x)")
        self.tool("run").click()
        report = self.page.locator(".panel-assistant .warning-report")
        expect(report).to_contain_text("compares with ==")
        # A warning does not stop the program.
        expect(self.shell).to_contain_text("1")
        expect(self.status).to_have_text("Ready")
        report.get_by_role("button", name="main.py:2").click()
        expect(self.editor).to_be_focused()
        self.page.keyboard.type("y")
        self.assertEqual(self.lines()[1], "yx == 2")
        # Its line numbers no longer hold.
        expect(report).to_have_count(0)


class Offline(AppTest):
    def test_the_app_starts_and_runs_without_its_server(self):
        # Kept for later once Python has loaded.
        self.page.wait_for_function(
            """async () => {
                const names = await caches.keys();
                const paths = [];
                for (const name of names) {
                    for (const request of await (await caches.open(name)).keys()) paths.push(request.url);
                }
                const needed = ["editor-bridge.js", "vendor/codemirror/view.js", "pyodide.asm.wasm",
                                "python_stdlib.zip", "thonny_rt/web.py", "_bg.wasm"];
                return needed.every((part) => paths.some((path) => path.includes(part)));
            }""",
            timeout=LOAD_MS,
            polling=500,
        )
        self.server.stop()
        self.page.reload()
        self.ready()
        self.program("print('without a server')")
        self.tool("run").click()
        expect(self.shell).to_contain_text("without a server")


class Sizes(AppTest):
    """Nothing important is pushed off the screen on the devices of a school."""

    def check(self, name, width, height):
        self.page.set_viewport_size({"width": width, "height": height})
        self.program("print('size')")
        self.tool("run").click()
        expect(self.shell).to_contain_text("size")
        overflow = self.page.evaluate("document.documentElement.scrollWidth - window.innerWidth")
        self.assertLessEqual(overflow, 0, "the page scrolls sideways")
        for part in (self.editor, self.tool("run"), self.tool("stop_restart"), self.status):
            expect(part).to_be_in_viewport()
        self.assertGreaterEqual(self.page.locator(".panel-editor .editor").bounding_box()["height"], 150)
        self.assertGreaterEqual(self.page.locator(".shell").bounding_box()["height"], 80)
        if SHOTS:
            Path(SHOTS).mkdir(parents=True, exist_ok=True)
            self.page.screenshot(path=str(Path(SHOTS) / f"{BROWSER}-{name}.png"))

    def test_school_pc(self):
        self.check("pc-1366x768", 1366, 768)

    def test_school_pc_with_browser_bars(self):
        self.check("pc-1366x657", 1366, 657)

    def test_ipad_upright(self):
        self.check("ipad-820x1180", 820, 1180)

    def test_ipad_sideways(self):
        self.check("ipad-1180x820", 1180, 820)

    def test_phone(self):
        self.check("phone-375x667", 375, 667)


class HomeScreen(AppTest):
    def test_the_hint_is_shown_in_a_tab_of_an_ipad_until_read(self):
        hint = self.page.locator(".home-hint")
        expect(hint).to_be_hidden()
        # What Safari on an iPad says when the app is not opened from the Home Screen.
        self.context.add_init_script("Object.defineProperty(navigator, 'standalone', {value: false})")
        self.page.reload()
        self.ready()
        expect(hint).to_contain_text("Home Screen")
        hint.get_by_role("button", name="OK").click()
        self.page.reload()
        self.ready()
        expect(hint).to_be_hidden()


class Touch(AppTest):
    viewport = {"width": 820, "height": 1180}
    context_options = {"has_touch": True}

    def test_the_symbol_bar_types_into_the_editor(self):
        self.editor.tap()
        self.page.keyboard.insert_text("x ")
        for symbol in ("=", "'"):
            self.page.locator(".symbolbar button").get_by_text(symbol, exact=True).tap()
        self.assertEqual(self.lines(), ["x ='"])
        expect(self.editor).to_be_focused()


if __name__ == "__main__":
    unittest.main()
