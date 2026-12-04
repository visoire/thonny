# SPDX-License-Identifier: MIT OR Apache-2.0
"""Run from the repository root: ``python -m unittest discover -s python/tests``."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "python"))

from thonny_rt import PROTOCOL_VERSION, Session, analysis, turtle_graphics  # noqa: E402

CORPUS = sorted((ROOT / "tests" / "corpus").glob("*.py"))


class ScriptedChannel:
    """Answers debug states with ``debug_next`` and input requests from a list."""

    def __init__(self, inputs=()):
        self.inputs = list(inputs)
        self.messages = []
        self.after_state = None

    def send(self, message):
        self.messages.append(message)

    def receive(self):
        if self.messages[-1]["type"] == "input_request":
            if not self.inputs:
                return {"type": "eof"}
            return {"type": "input", "text": self.inputs.pop(0)}
        if self.after_state:
            return {"type": self.after_state}
        return {"type": "debug_next"}

    def of_type(self, message_type):
        return [message for message in self.messages if message["type"] == message_type]

    def text(self, stream="stdout"):
        return "".join(message["text"] for message in self.of_type(stream))


def execute(command, source, inputs=(), after_state=None):
    channel = ScriptedChannel(inputs)
    channel.after_state = after_state
    Session(channel).handle({"v": PROTOCOL_VERSION, "type": command, "source": source, "filename": "main.py"})
    return channel


def stdin_of(program):
    path = program.with_suffix(".stdin")
    return path.read_text(encoding="utf-8") if path.exists() else ""


class CorpusTest(unittest.TestCase):
    """Stepping through a program must not change what it does."""

    def test_there_are_ten_programs(self):
        self.assertGreaterEqual(len(CORPUS), 10)

    def test_debugged_output_equals_plain_python(self):
        for program in CORPUS:
            with self.subTest(program=program.name):
                source = program.read_text(encoding="utf-8")
                stdin = stdin_of(program)
                plain = subprocess.run(
                    [sys.executable, "-I", "-X", "utf8", str(program)],
                    input=stdin,
                    capture_output=True,
                    encoding="utf-8",
                    timeout=60,
                    check=True,
                )
                for command in ("run", "debug"):
                    channel = execute(command, source, stdin.splitlines())
                    self.assertEqual(channel.of_type("error"), [], command)
                    finished = channel.of_type("finished")[-1]
                    self.assertEqual(finished["status"], "ok", channel.text("stderr"))
                    self.assertEqual(channel.text(), plain.stdout, command)
                self.assertTrue(channel.of_type("debug"), "debugging produced no states")

    def test_every_range_lies_in_the_source_and_inside_its_root(self):
        for program in CORPUS:
            with self.subTest(program=program.name):
                source = program.read_text(encoding="utf-8")
                lines = [line.encode("utf-8") for line in source.split("\n")]
                channel = execute("debug", source, stdin_of(program).splitlines())
                for state in channel.of_type("debug"):
                    for frame in state["stack"]:
                        focus = frame["focus"]
                        self.assertLessEqual(focus["end_line"], len(lines), focus)
                        self.assertLessEqual(focus["end_col"], len(lines[focus["end_line"] - 1]), focus)
                        root = frame["root_expression"]
                        for evaluation in frame["evaluations"]:
                            inner = evaluation["range"]
                            self.assertIsNotNone(root)
                            self.assertLessEqual((root["line"], root["col"]), (inner["line"], inner["col"]))


class ExpressionTest(unittest.TestCase):
    def test_sub_expressions_are_evaluated_inside_out(self):
        channel = execute("debug", "a = 2\nb = (a + 3) * a\n")
        states = channel.of_type("debug")
        evaluated = [
            state
            for state in states
            if state["stack"][-1]["event"] == "after_expression" and state["stack"][-1]["focus"]["line"] == 2
        ]
        values = [state["stack"][-1]["evaluations"][-1]["value"]["repr"] for state in evaluated]
        # a, 3, a + 3, a, the product
        self.assertEqual(values, ["2", "3", "5", "2", "10"])
        # The assigned value is shown by the statement's "again" state, not by a step of its own.
        self.assertEqual([state["visible"] for state in evaluated], [True, True, True, True, False])

    def test_variables_appear_after_their_assignment(self):
        channel = execute("debug", "x = 1\ny = x + 1\n")
        seen = [
            tuple(variable["name"] for variable in state["stack"][-1]["globals"]) for state in channel.of_type("debug")
        ]
        self.assertEqual(seen[0], ())
        self.assertIn(("x",), seen)
        self.assertEqual(seen[-1], ("x", "y"))

    def test_a_call_adds_a_frame_with_its_locals(self):
        channel = execute("debug", "def doppelt(n):\n    return n * 2\n\ndoppelt(21)\n")
        inside = [state["stack"][-1] for state in channel.of_type("debug") if len(state["stack"]) == 2]
        self.assertTrue(inside)
        self.assertEqual(inside[0]["code_name"], "doppelt")
        self.assertEqual([(v["name"], v["value"]["repr"]) for v in inside[0]["locals"]], [("n", "21")])


class ErrorTest(unittest.TestCase):
    def test_an_unhandled_exception_is_reported_with_the_users_line_only(self):
        for command in ("run", "debug"):
            with self.subTest(command=command):
                channel = execute(command, "zahlen = [1]\nprint(zahlen[3])\n")
                finished = channel.of_type("finished")[-1]
                self.assertEqual(finished["status"], "error")
                self.assertEqual(finished["exception"]["type_name"], "IndexError")
                self.assertEqual(finished["exception"]["line"], 2)
                traceback = finished["exception"]["traceback"]
                self.assertIn("print(zahlen[3])", traceback)
                self.assertNotIn("thonny_rt", traceback)

    def test_a_syntax_error_names_its_line(self):
        for command in ("run", "debug"):
            with self.subTest(command=command):
                finished = execute(command, "x = 1\nif x\n    pass\n").of_type("finished")[-1]
                self.assertEqual((finished["exception"]["type_name"], finished["exception"]["line"]), ("SyntaxError", 2))

    def test_an_exception_deep_in_calls_keeps_the_debugger_alive(self):
        source = "def a():\n    return 1 / 0\n\ndef b():\n    return a()\n\ntry:\n    b()\nexcept ZeroDivisionError:\n    pass\nprint('weiter')\n"
        channel = execute("debug", source)
        self.assertEqual(channel.of_type("error"), [])
        self.assertEqual(channel.text(), "weiter\n")
        self.assertTrue(any(state["exception"] for state in channel.of_type("debug")))

    def test_a_failing_repr_does_not_stop_the_session(self):
        source = "class K:\n    def __repr__(self):\n        raise RuntimeError\nk = K()\nprint('da')\n"
        channel = execute("debug", source)
        self.assertEqual(channel.of_type("finished")[-1]["status"], "ok")
        self.assertEqual(channel.text(), "da\n")


class SessionTest(unittest.TestCase):
    def test_stop_ends_a_debug_session(self):
        channel = execute("debug", "while True:\n    pass\n", after_state="debug_stop")
        self.assertEqual(channel.of_type("finished")[-1]["status"], "stopped")
        self.assertEqual(len(channel.of_type("debug")), 1)

    def test_the_shell_sees_the_programs_variables_and_prints_values(self):
        channel = ScriptedChannel()
        session = Session(channel)
        session.handle({"v": PROTOCOL_VERSION, "type": "run", "source": "x = 6\n", "filename": "main.py"})
        session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "x * 7"})
        self.assertEqual(channel.text(), "42\n")
        session.handle({"v": PROTOCOL_VERSION, "type": "reset"})
        session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "x"})
        self.assertEqual(channel.of_type("finished")[-1]["exception"]["type_name"], "NameError")

    def test_input_says_why_when_the_host_cannot_answer(self):
        channel = ScriptedChannel()
        channel.blocking = False
        Session(channel).handle({"v": PROTOCOL_VERSION, "type": "run", "source": "input('x? ')", "filename": "main.py"})
        self.assertEqual(channel.of_type("input_request"), [])
        exception = channel.of_type("finished")[-1]["exception"]
        self.assertIn("cross-origin isolation", exception["message"])
        self.assertNotIn("thonny_rt", exception["traceback"])

    def test_an_interrupt_while_waiting_for_input_keeps_the_variables(self):
        channel = ScriptedChannel()
        channel.receive = lambda: {"type": "interrupt"}
        session = Session(channel)
        session.handle({"v": PROTOCOL_VERSION, "type": "run", "source": "x = 1\ninput()\nx = 2\n", "filename": "main.py"})
        finished = channel.of_type("finished")[-1]
        self.assertEqual(finished["status"], "stopped")
        self.assertEqual(channel.text("stderr"), "KeyboardInterrupt\n")
        self.assertEqual([(v["name"], v["value"]["repr"]) for v in finished["globals"]], [("x", "1")])

    def test_the_shell_takes_blocks_and_several_lines(self):
        channel = ScriptedChannel()
        session = Session(channel)
        session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "for i in range(2):\n    i\n"})
        session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "a = 5\na\n"})
        self.assertEqual(channel.text(), "0\n1\n5\n")

    def test_another_protocol_version_is_refused(self):
        channel = ScriptedChannel()
        Session(channel).handle({"v": 99, "type": "run", "source": "print(1)", "filename": "main.py"})
        self.assertEqual([message["type"] for message in channel.messages], ["error"])


class FasterTest(unittest.TestCase):
    """Line stepping: the runtime itself decides where a step ends."""

    PROGRAM = (
        "def double(x):\n"  # 1
        "    y = x * 2\n"  # 2
        "    return y\n"  # 3
        "total = 0\n"  # 4
        "for i in range(3):\n"  # 5
        "    total += double(i)\n"  # 6
        "print(total)\n"  # 7
    )

    def stops(self, steps, breakpoints=None, source=None):
        """Where the program stopped when told to go on with ``steps``, then to resume."""
        steps = list(steps)

        class Scripted(ScriptedChannel):
            def receive(channel):
                step, lines = steps.pop(0) if steps else ("resume", breakpoints)
                return {"type": "debug_run", "step": step, "breakpoints": {"main.py": lines or []}}

        channel = Scripted()
        Session(channel).handle(
            {
                "v": PROTOCOL_VERSION,
                "type": "debug",
                "mode": "faster",
                "source": source or self.PROGRAM,
                "filename": "main.py",
                "breakpoints": {"main.py": breakpoints or []},
            }
        )
        self.assertEqual(channel.of_type("error"), [])
        self.assertEqual(channel.of_type("finished")[-1]["status"], "ok", channel.text("stderr"))
        self.channel = channel
        return [(len(state["stack"]), state["stack"][-1]["focus"]["line"]) for state in channel.of_type("debug")]

    def test_step_into_visits_every_line_and_the_output_is_the_programs(self):
        stops = self.stops([("step_into", None)] * 6)
        self.assertEqual(stops, [(1, 1), (1, 4), (1, 5), (1, 6), (2, 2), (2, 3), (1, 5)])
        self.assertEqual(self.channel.text(), "6\n")

    def test_step_over_does_not_enter_the_function(self):
        stops = self.stops([("step_over", None)] * 6)
        self.assertEqual(stops, [(1, 1), (1, 4), (1, 5), (1, 6), (1, 5), (1, 6), (1, 5)])

    def test_resume_stops_only_at_breakpoints_and_step_out_returns_to_the_caller(self):
        stops = self.stops([("step_out", [3])], breakpoints=[3])
        # In the first call, out of it into the loop, then in the second and third call.
        self.assertEqual([depth for depth, _ in stops], [2, 1, 2, 2])
        self.assertEqual([line for depth, line in stops if depth == 2], [3, 3, 3])

    def test_without_breakpoints_resume_runs_to_the_end(self):
        self.assertEqual(self.stops([]), [(1, 1)])
        self.assertEqual(self.channel.text(), "6\n")

    def test_values_are_shown_and_calls_keep_their_number(self):
        self.stops([("step_into", [3]), ("resume", [3])], breakpoints=[3])
        states = self.channel.of_type("debug")
        locals_ = {v["name"]: v["value"]["repr"] for v in states[0]["stack"][-1]["locals"]}
        self.assertEqual(locals_, {"x": "0", "y": "0"})
        self.assertIsNone(states[0]["stack"][-1]["root_expression"])
        self.assertNotEqual(states[-1]["stack"][-1]["id"], states[0]["stack"][-1]["id"])

    def test_breakpoint_function_stops_without_a_breakpoint_in_the_editor(self):
        source = "x = 1\nbreakpoint()\nx = 2\nprint(x)\n"
        stops = self.stops([("resume", None)], source=source)
        self.assertEqual(stops, [(1, 1), (1, 2)])
        self.assertTrue(self.channel.of_type("debug")[1]["breakpoint"])

    def test_breakpoint_function_stops_the_nicer_debugger_too(self):
        channel = execute("debug", "x = 1\nbreakpoint()\nprint(x)\n")
        marked = [state for state in channel.of_type("debug") if state.get("breakpoint")]
        self.assertEqual([state["stack"][-1]["focus"]["line"] for state in marked], [2])
        self.assertEqual(channel.of_type("error"), [])
        self.assertEqual(channel.text(), "1\n")
        self.assertEqual(channel.of_type("finished")[-1]["status"], "ok")


class InspectorTest(unittest.TestCase):
    """What the heap view and the object inspector are told."""

    PROGRAM = (
        "class Konto:\n"
        "    def __init__(self):\n"
        "        self.stand = 5\n"
        "    @property\n"
        "    def kaputt(self):\n"
        "        raise ValueError\n"
        "zahlen = [1000, 2.5]\n"
        "dasselbe = zahlen\n"
        "preise = {'Brot': zahlen}\n"
        "konto = Konto()\n"
        "def quadrat(x):\n"
        "    return x * x\n"
        "wort = 'ä\\n' * 3000\n"
    )

    def setUp(self):
        self.channel = ScriptedChannel()
        self.session = Session(self.channel)
        self.session.handle({"v": PROTOCOL_VERSION, "type": "run", "source": self.PROGRAM, "filename": "main.py"})
        self.globals = {v["name"]: v["value"] for v in self.channel.of_type("finished")[-1]["globals"]}

    def ask(self, object_id=None, attributes=False, heap=False):
        self.session.handle(
            {"v": PROTOCOL_VERSION, "type": "inspect", "object": object_id, "attributes": attributes, "heap": heap}
        )
        reply = self.channel.of_type("inspected")[-1]
        self.assertEqual(reply["object_id"], object_id)
        return reply

    def test_the_heap_has_each_object_once(self):
        heap = self.ask(heap=True)["heap"]
        ids = [value["id"] for value in heap]
        self.assertEqual(ids, sorted(set(ids)))
        self.assertEqual(self.globals["zahlen"]["id"], self.globals["dasselbe"]["id"])
        self.assertEqual(ids.count(self.globals["zahlen"]["id"]), 1)
        self.assertEqual(self.channel.of_type("error"), [])

    def test_a_list_leads_to_its_items_and_a_dictionary_to_its_values(self):
        listed = self.ask(self.globals["zahlen"]["id"])["object"]
        self.assertEqual((listed["full_type_name"], listed["count"], listed["indexed"]), ("list", 2, True))
        self.assertEqual([element["repr"] for element in listed["elements"]], ["1000", "2.5"])
        half = self.ask(listed["elements"][1]["id"])["object"]
        self.assertEqual(half["details"][0], ["ratio", "5 / 2"])
        number = self.ask(listed["elements"][0]["id"])["object"]
        self.assertEqual(number["details"][2], ["hex", "0x3e8"])
        entries = self.ask(self.globals["preise"]["id"])["object"]["entries"]
        self.assertEqual([(key["repr"], value["id"]) for key, value in entries],
                         [("'Brot'", self.globals["zahlen"]["id"])])

    def test_attributes_only_when_asked_and_a_failing_property_is_left_out(self):
        wanted = self.globals["konto"]["id"]
        self.assertIsNone(self.ask(wanted)["object"]["attributes"])
        found = self.ask(wanted, attributes=True)["object"]
        self.assertEqual(found["full_type_name"], "__main__.Konto")
        self.assertEqual({v["name"]: v["value"]["repr"] for v in found["attributes"]}, {"stand": "5"})

    def test_functions_show_their_source_and_long_texts_are_cut(self):
        function = self.ask(self.globals["quadrat"]["id"])["object"]
        self.assertEqual(function["source"], "def quadrat(x):\n    return x * x\n")
        text = self.ask(self.globals["wort"]["id"])["object"]
        self.assertEqual((text["count"], len(text["text"])), (6000, 5000))

    def test_an_object_no_variable_leads_to_is_not_found_and_a_new_program_forgets(self):
        self.assertIsNone(self.ask(12345)["object"])
        listed = self.globals["zahlen"]["id"]
        self.ask(listed)
        self.session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "del zahlen, dasselbe, preise"})
        self.assertIsNotNone(self.ask(listed)["object"], "opened before, so it is still there")
        self.session.handle({"v": PROTOCOL_VERSION, "type": "run", "source": "x = 1\n", "filename": "main.py"})
        self.assertIsNone(self.ask(listed)["object"])

    def test_it_answers_while_either_debugger_waits_and_sees_the_locals(self):
        source = "def f():\n    werte = [41]\n    breakpoint()\n    return werte\nf()\n"
        for mode in ("nicer", "faster"):
            with self.subTest(mode):
                replies = []

                class Asking(ScriptedChannel):
                    def receive(channel):
                        last = channel.messages[-1]
                        if last["type"] == "debug" and last.get("breakpoint"):
                            local = next(v for v in last["stack"][-1]["locals"] if v["name"] == "werte")
                            return {"v": PROTOCOL_VERSION, "type": "inspect", "object": local["value"]["id"],
                                    "attributes": False, "heap": True}
                        if last["type"] == "inspected":
                            replies.append(last)
                            channel.messages.append({"type": "asked"})
                        if mode == "nicer":
                            return {"type": "debug_next"}
                        return {"type": "debug_run", "step": "resume", "breakpoints": {}}

                channel = Asking()
                Session(channel).handle(
                    {"v": PROTOCOL_VERSION, "type": "debug", "mode": mode, "source": source, "filename": "main.py"}
                )
                self.assertEqual(channel.of_type("error"), [])
                self.assertEqual(channel.of_type("finished")[-1]["status"], "ok")
                self.assertEqual(replies[0]["object"]["elements"][0]["repr"], "41")
                self.assertIn("[41]", [value["repr"] for value in replies[0]["heap"]])


class FilesTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = os.path.realpath(folder.name)
        old = os.getcwd(), list(sys.path), sys.dont_write_bytecode, list(sys.argv)

        def restore():
            os.chdir(old[0])
            sys.path[:], sys.dont_write_bytecode, sys.argv[:] = old[1], old[2], old[3]
            for name in ("helfer", "paket", "paket.modul"):
                sys.modules.pop(name, None)

        # Before the folder is removed: nothing may still be inside it.
        self.addCleanup(restore)
        self.channel = ScriptedChannel()
        self.session = Session(self.channel, workdir=self.folder)

    def run_program(self, source, files=(), command="run"):
        del self.channel.messages[:]
        everything = [{"name": "main.py", "text": source}]
        everything += [{"name": name, "text": text} for name, text in files]
        self.session.handle(
            {"v": PROTOCOL_VERSION, "type": command, "source": source, "filename": "main.py", "files": everything}
        )
        self.assertEqual(self.channel.of_type("error"), [])
        return self.channel.of_type("finished")[-1]

    def test_a_program_imports_and_reads_the_other_files(self):
        source = "import helfer\nprint(helfer.gruss(), open('namen.txt', encoding='utf-8').read())\n"
        helper = "def gruss():\n    return 'Hallo'\n"
        self.run_program(source, [("helfer.py", helper), ("namen.txt", "Jörg")])
        self.assertEqual(self.channel.text(), "Hallo Jörg\n")
        # Nothing was written, so nothing comes back.
        self.assertEqual(self.channel.of_type("files"), [])

    def test_an_edited_module_is_imported_anew(self):
        source = "import helfer\nprint(helfer.ZAHL)\n"
        self.run_program(source, [("helfer.py", "ZAHL = 1\n")])
        self.run_program(source, [("helfer.py", "ZAHL = 2\n")])
        self.assertEqual(self.channel.text(), "2\n")

    def test_a_program_stopped_while_waiting_for_input_hands_back_its_files(self):
        self.channel.inputs = []
        self.channel.receive = lambda: {"type": "debug_stop"}
        finished = self.run_program("open('halb.txt', 'w').write('x')\ninput('? ')\nprint('nie')\n")
        self.assertEqual(finished["status"], "stopped")
        self.assertEqual(self.channel.text(), "? ")
        (report,) = self.channel.of_type("files")
        self.assertEqual(report["written"], [{"name": "halb.txt", "text": "x"}])

    def test_reset_forgets_the_users_modules(self):
        # The IDE sends this after Stop; the loaded Python stays, so it has to forget.
        self.run_program("import helfer\n", [("helfer.py", "ZAHL = 1\n")])
        self.assertIn("helfer", sys.modules)
        self.session.handle({"v": PROTOCOL_VERSION, "type": "reset"})
        self.assertNotIn("helfer", sys.modules)

    def test_written_files_come_back_text_as_text_and_the_rest_as_base64(self):
        source = (
            "open('neu.txt', 'w', encoding='utf-8').write('ü\\n')\n"
            "open('alt.txt', 'a', encoding='utf-8').write('2')\n"
            "open('bild.bin', 'wb').write(b'\\xff\\x00')\n"
        )
        for command in ("run", "debug"):
            with self.subTest(command=command):
                self.run_program(source, [("alt.txt", "1")], command)
                (report,) = self.channel.of_type("files")
                self.assertEqual(
                    {file["name"]: (file["text"], file.get("base64")) for file in report["written"]},
                    {"neu.txt": ("ü\n", None), "alt.txt": ("12", None), "bild.bin": ("", "/wA=")},
                )
                self.assertEqual(report["skipped"], [])

    def test_files_in_folders_and_files_that_are_not_text_reach_the_program(self):
        source = (
            "from paket import modul\n"
            "print(modul.gruss(), open('daten/bild.bin', 'rb').read())\n"
            "open('daten/neu/summe.txt', 'w').write('3')\n"
        )
        self.channel.messages.clear()
        files = [
            {"name": "paket/modul.py", "text": "def gruss():\n    return 'Hallo'\n"},
            {"name": "daten/bild.bin", "text": "", "base64": "/wA="},
        ]
        os.mkdir(os.path.join(self.folder, "daten"))
        os.mkdir(os.path.join(self.folder, "daten", "neu"))
        self.session.handle(
            {"v": PROTOCOL_VERSION, "type": "run", "source": source, "filename": "main.py", "files": files}
        )
        self.assertEqual(self.channel.of_type("error"), [])
        self.assertEqual(self.channel.text(), "Hallo b'\\xff\\x00'\n")
        (report,) = self.channel.of_type("files")
        self.assertEqual(report["written"], [{"name": "daten/neu/summe.txt", "text": "3"}])
        # Files the IDE no longer has take their emptied folders along.
        self.run_program("import os\nprint(os.path.exists('paket/modul.py'), os.path.exists('daten'))\n")
        self.assertEqual(self.channel.text(), "False False\n")

    def test_the_debuggers_step_into_modules_in_folders_and_name_them(self):
        helper = "def doppelt(zahl):\n    return zahl * 2\n"
        steps = {"nicer": {"type": "debug_next"}, "faster": {"type": "debug_run", "step": "step_into"}}
        for mode, step in steps.items():
            with self.subTest(mode=mode):
                del self.channel.messages[:]
                self.channel.receive = lambda: step
                self.session.handle(
                    {
                        "v": PROTOCOL_VERSION,
                        "type": "debug",
                        "mode": mode,
                        "source": "from paket import modul\nprint(modul.doppelt(4))\n",
                        "filename": "main.py",
                        "files": [{"name": "paket/modul.py", "text": helper}],
                    }
                )
                self.assertEqual(self.channel.text(), "8\n")
                names = {state["stack"][-1]["filename"] for state in self.channel.of_type("debug")}
                self.assertIn("paket/modul.py", names)
                self.session.handle({"v": PROTOCOL_VERSION, "type": "reset"})
        finished = self.run_program("from paket import modul\n", [("paket/modul.py", "x = 1 / 0\n")])
        self.assertEqual(finished["exception"]["filename"], "paket/modul.py")

    def test_a_file_the_ide_no_longer_has_is_gone(self):
        self.run_program("pass\n", [("weg.txt", "x")])
        finished = self.run_program("open('weg.txt')\n")
        self.assertEqual(finished["exception"]["type_name"], "FileNotFoundError")
        # Also one that a program wrote and the user then closed.
        self.run_program("open('neu.txt', 'w').write('x')\n")
        self.run_program("pass\n", [("neu.txt", "x")])
        finished = self.run_program("open('neu.txt')\n")
        self.assertEqual(finished["exception"]["type_name"], "FileNotFoundError")

    def test_what_the_ide_cannot_keep_stays_for_the_next_commands(self):
        self.run_program(
            "import os\nos.mkdir('ordner')\nopen('ordner/gross', 'wb').write(b'A' * 5_000_001)\n"
        )
        (report,) = self.channel.of_type("files")
        self.assertEqual((report["written"], report["skipped"]), ([], ["ordner/gross"]))
        read = "print(len(open('ordner/gross', 'rb').read()))"
        self.run_program(read, command="shell")
        self.assertEqual(self.channel.text(), "5000001\n")
        # Said once, not after every entry at the prompt.
        self.assertEqual(self.channel.of_type("files"), [])
        self.run_program(read + "\n")
        self.assertEqual(self.channel.text(), "5000001\n")
        (report,) = self.channel.of_type("files")
        self.assertEqual(report["skipped"], ["ordner/gross"])

    def test_a_file_made_binary_comes_back_as_such(self):
        self.run_program("open('daten.txt', 'wb').write(b'\\xff')\n", [("daten.txt", "alt")])
        (report,) = self.channel.of_type("files")
        self.assertEqual(report["written"], [{"name": "daten.txt", "text": "", "base64": "/w=="}])
        del self.channel.messages[:]
        again = {"v": PROTOCOL_VERSION, "type": "shell", "files": report["written"]}
        self.session.handle({**again, "source": "print(open('daten.txt', 'rb').read())"})
        self.assertEqual(self.channel.text(), "b'\\xff'\n")
        self.assertEqual(self.channel.of_type("files"), [])
        self.run_program("print(open('daten.txt').read())", [("daten.txt", "neu")], "shell")
        self.assertEqual(self.channel.text(), "neu\n")

    def test_a_file_made_too_large_stays_until_the_ide_changes_it(self):
        self.run_program("open('daten.txt', 'wb').write(b'A' * 5_000_001)\n", [("daten.txt", "alt")])
        self.run_program("print(len(open('daten.txt').read()))", [("daten.txt", "alt")], "shell")
        self.assertEqual(self.channel.text(), "5000001\n")
        self.run_program("print(open('daten.txt').read())", [("daten.txt", "neu")], "shell")
        self.assertEqual(self.channel.text(), "neu\n")

    def test_an_error_in_another_file_names_that_file(self):
        finished = self.run_program("import helfer\n", [("helfer.py", "x = 1\ny = x / 0\n")])
        exception = finished["exception"]
        self.assertEqual((exception["filename"], exception["line"]), ("helfer.py", 2))

    def test_the_debugger_steps_into_the_users_modules(self):
        source = "import json\nimport helfer\nprint(json.dumps(helfer.doppelt(4)))\n"
        helper = '"""Hilfe."""\n\ndef doppelt(zahl):\n    return zahl * 2\n'
        finders = list(sys.meta_path)
        finished = self.run_program(source, [("helfer.py", helper)], "debug")
        self.assertEqual((finished["status"], self.channel.text()), ("ok", "8\n"))
        frames = [state["stack"][-1] for state in self.channel.of_type("debug")]
        inside = {(frame["code_name"], frame["focus"]["line"]) for frame in frames if frame["filename"] == "helfer.py"}
        self.assertIn(("<module>", 3), inside)
        self.assertIn(("doppelt", 4), inside)
        # The standard library is not stepped through, and nothing stays installed.
        self.assertEqual({frame["filename"] for frame in frames}, {"main.py", "helfer.py"})
        self.assertEqual(sys.meta_path, finders)

    def test_errors_in_a_module_being_stepped_name_it(self):
        for helper, line in (("x = 1\ny = x / 0\n", 2), ("x = (\n", 1)):
            with self.subTest(helper=helper):
                finished = self.run_program("import helfer\n", [("helfer.py", helper)], "debug")
                exception = finished["exception"]
                self.assertEqual((exception["filename"], exception["line"]), ("helfer.py", line))
                self.assertNotIn("importlib", exception["traceback"])

    def test_an_error_inside_a_library_marks_the_users_line(self):
        finished =self.run_program("import json\n\njson.loads('{')\n")
        exception = finished["exception"]
        self.assertEqual((exception["filename"], exception["line"]), ("main.py", 3))

    def test_a_name_leading_out_of_the_folder_is_refused(self):
        for name in ("../x", "/x", "a//b", "a/../../x", "a\\b"):
            with self.subTest(name=name):
                del self.channel.messages[:]
                files = [{"name": name, "text": ""}]
                self.session.handle({"v": PROTOCOL_VERSION, "type": "shell", "source": "1", "files": files})
                self.assertEqual([message["type"] for message in self.channel.messages], ["error", "finished"])


class TurtleTest(unittest.TestCase):
    def setUp(self):
        self.channel = ScriptedChannel()
        self.session = Session(self.channel, graphics=True)
        self.waits = []
        turtle_graphics.connect(lambda ops: self.session.send("draw", ops=ops), sleep=self.waits.append)
        self.addCleanup(sys.modules.pop, "turtle", None)

    def draw(self, source, command="run"):
        del self.channel.messages[:]
        self.session.handle({"v": PROTOCOL_VERSION, "type": command, "source": source, "filename": "main.py"})
        self.assertEqual(self.channel.of_type("error"), [])
        ops = [op for message in self.channel.of_type("draw") for op in message["ops"]]
        return ops, self.channel.of_type("finished")[-1]

    def of(self, ops, kind):
        return [op for op in ops if op["op"] == kind]

    def test_a_square_has_four_lines_and_ends_where_it_began(self):
        source = "from turtle import *\nfor _ in range(4):\n    forward(100)\n    left(90)\nprint(position(), heading())\n"
        for command in ("run", "debug"):
            with self.subTest(command=command):
                ops, finished = self.draw(source, command)
                self.assertEqual(finished["status"], "ok", finished["exception"])
                lines = self.of(ops, "line")
                self.assertEqual(len(lines), 4)
                self.assertAlmostEqual(lines[1]["to"][0], 100)
                self.assertAlmostEqual(lines[1]["to"][1], 100)
                # As with the standard module, tiny rounding errors can show as -0.00.
                self.assertRegex(self.channel.text(), r"^\(-?0\.00,-?0\.00\) 0\.0\n$")

    def test_the_pen_circle_fill_and_logo_mode(self):
        source = (
            "import turtle\n"
            "t = turtle.Turtle()\n"
            "t.speed(0)\n"
            "t.penup(); t.goto(10, 0); t.pendown()\n"
            "t.begin_fill(); t.circle(50); t.end_fill()\n"
            "print(round(t.distance(10, 0), 6), round(t.heading(), 6))\n"
            "turtle.mode('logo')\n"
            "t.speed(0)\n"
            "t.forward(10)\n"
            "print(t.position(), t.heading(), t.towards(10, 20))\n"
        )
        ops, finished = self.draw(source)
        self.assertEqual(finished["status"], "ok", finished["exception"])
        (fill,) = self.of(ops, "fill")
        # Every corner of the circle lies 50 from its centre, left of the start.
        for x, y in fill["points"]:
            self.assertAlmostEqual((x - 10) ** 2 + (y - 50) ** 2, 2500, places=6)
        self.assertEqual(self.channel.text(), "0.0 0.0\n(0.00,10.00) 0.0 45.0\n")
        self.assertEqual(self.waits, [])

    def test_speed_makes_it_wait_and_tracer_off_collects(self):
        ops, _ = self.draw("import turtle\nturtle.speed(10)\nturtle.forward(1)\n")
        self.assertEqual(len(self.waits), 1)
        del self.waits[:]
        ops, _ = self.draw("import turtle\nturtle.tracer(0)\nfor i in range(20):\n    turtle.forward(1)\n")
        self.assertEqual(self.waits, [])
        self.assertEqual(len(self.of(ops, "line")), 20)
        self.assertEqual(len(self.channel.of_type("draw")), 1)

    def test_colors_are_checked_and_events_say_they_are_missing(self):
        for source, expected in (
            ("import turtle\nturtle.color('rot')\n", "bad color string: rot"),
            ("import turtle\nturtle.color(300, 0, 0)\n", "bad color sequence"),
            ("import turtle\nturtle.onkey(print, 'a')\n", "onkey() is not supported here yet"),
            ("import turtle\nturtle.Screen().listen()\n", "listen() is not supported here yet"),
        ):
            with self.subTest(source=source):
                _, finished = self.draw(source)
                self.assertIn(expected, finished["exception"]["message"])
                self.assertEqual(finished["exception"]["line"], 2)
                self.assertNotIn("thonny_rt", finished["exception"]["traceback"])
        ops, _ = self.draw("import turtle\nturtle.colormode(255)\nturtle.color(255, 128, 0)\nturtle.forward(1)\n")
        self.assertEqual(self.of(ops, "line")[0]["color"], "#ff8000")

    def test_a_new_run_starts_with_a_fresh_turtle_but_the_shell_goes_on(self):
        self.draw("import turtle\nturtle.forward(5)\n")
        ops, _ = self.draw("turtle.forward(5)\n", "shell")
        # The shell has the namespace of the run, so the drawing continues from x = 5.
        self.assertEqual(self.of(ops, "line")[0]["to"], [10.0, 0.0])
        ops, _ = self.draw("import turtle\nturtle.forward(1)\n")
        self.assertEqual(self.of(ops, "line")[0]["from"], [0.0, 0.0])

    def test_an_endless_drawing_stops_growing(self):
        ops, finished = self.draw(
            "import turtle\nturtle.tracer(0)\nfor i in range(20100):\n    turtle.forward(1)\n"
        )
        self.assertEqual(finished["status"], "ok")
        self.assertEqual(len(self.of(ops, "line")), turtle_graphics.MAX_SHAPES)
        self.assertEqual(self.channel.text("stderr").count("the drawing is full"), 1)

def completed(source, files=(), namespace=None):
    """The names offered where ``|`` stands."""
    at = source.index("|")
    answer = analysis.complete(source[:at] + source[at + 1 :], at, list(files), namespace or {})
    return [item["name"] for item in answer["items"]]


def called(source, files=(), namespace=None):
    """The signature at the last ``(`` before ``|``."""
    at = source.index("|")
    source = source[:at] + source[at + 1 :]
    return analysis.signature(source, source.rfind("(", 0, at), list(files), namespace or {})


def warned(source, filename="main.py"):
    return [(warning["line"], warning["key"], warning["subject"]) for warning in analysis.check(source, filename, [])]


class AnalysisTest(unittest.TestCase):
    def test_names_of_the_program_builtins_and_keywords_are_offered(self):
        source = "zahl = 1\ndef zeige(zwei):\n    return zwei\nz|"
        self.assertEqual(completed(source), ["zahl", "zeige", "zwei", "ZeroDivisionError", "zip"])
        self.assertIn("print", completed("pri|"))
        self.assertIn("while", completed("whi|"))
        self.assertIn("aus_der_shell", completed("aus_|", namespace={"aus_der_shell": 1}))
        # Nothing to offer: the word is complete and there is no other.
        self.assertEqual(completed("zahl = 1\nzahl|"), [])

    def test_after_a_dot_come_the_members_even_while_the_line_does_not_parse(self):
        self.assertIn("sqrt", completed("import math\nmath.|"))
        self.assertIn("pi", completed("import math as m\nm.p|"))
        self.assertIn("upper", completed("name = input()\nname.u|"))
        self.assertIn("append", completed("liste = []\nliste.|"))
        self.assertIn("join", completed("print(', '.j|"))
        self.assertIn("randint", completed("import random\nif True:\n    x = random.rand|\nprint(x)"))

    def test_a_file_of_the_user_is_read_but_never_run(self):
        module = {"name": "werkzeug.py", "text": "raise SystemExit\ndef hammer(kraft):\n    pass\nGROESSE = 3\n"}
        self.assertEqual(completed("import werkzeug\nwerkzeug.|", [module]), ["GROESSE", "hammer"])
        self.assertEqual(called("from werkzeug import hammer\nhammer(|", [module])["label"], "hammer(kraft)")
        self.assertNotIn("werkzeug", sys.modules)

    def test_looking_up_members_runs_no_property_of_an_object(self):
        class Falle:
            @property
            def boom(self):
                raise AssertionError("a property ran")

            def __getattr__(self, name):
                raise AssertionError("__getattr__ ran")

        self.assertIn("boom", completed("falle.|", namespace={"falle": Falle()}))
        self.assertEqual(completed("falle.boom.|", namespace={"falle": Falle()}), [])

    def test_modules_that_do_something_when_imported_are_left_alone(self):
        self.assertEqual(completed("import this\nthis.|"), [])
        self.assertNotIn("this", sys.modules)

    def test_signatures_of_functions_classes_and_methods(self):
        self.assertEqual(called('def add(a, b=2):\n    "Adds."\nadd(|'), {"label": "add(a, b=2)", "doc": "Adds."})
        source = "class Hund:\n    def __init__(self, name):\n        pass\n    def lauf(self, weit):\n        pass\n"
        self.assertEqual(called(source + "Hund(|")["label"], "Hund(name)")
        self.assertEqual(called(source + "Hund.lauf(|")["label"], "lauf(weit)")
        self.assertTrue(called("print(|")["label"].startswith("print("))
        self.assertTrue(called("range(1, |")["label"].startswith("range("))
        self.assertEqual(called("''.upper(|")["label"], "upper()")
        # Declaring is not calling, and an unknown name has no signature.
        self.assertIsNone(called("def neu(|")["label"])
        self.assertIsNone(called("nirgends(|")["label"])

    def test_likely_mistakes_are_warned_about_before_the_run(self):
        source = "def hallo():\n    pass\nlist = [1]\nhallo\nx = 1\nx == 2\nprint(totl)\n"
        self.assertEqual(
            warned(source),
            [
                (3, analysis.HIDES_BUILTIN, "list"),
                (4, analysis.NOT_CALLED, "hallo"),
                (6, analysis.ONLY_COMPARES, None),
                (7, analysis.NEVER_DEFINED, "totl"),
            ],
        )
        self.assertEqual(warned("import turtle\nturtle.done\n"), [(2, analysis.NOT_CALLED, "turtle.done")])
        self.assertEqual(warned("import random\n", "random.py"), [(1, analysis.SHADOWED, "random.py")])

    def test_ordinary_programs_give_no_warnings(self):
        for program in CORPUS:
            with self.subTest(program=program.name):
                self.assertEqual(warned(program.read_text(encoding="utf-8"), program.name), [])
        fine = (
            "from math import *\nprint(floor(pi))\n",
            "def f():\n    global y\n    y = 1\nf()\nprint(y)\n",
            "try:\n    pass\nexcept ValueError as e:\n    print(e)\n",
            "match 1:\n    case [a, *b]:\n        print(a, b)\n    case {**c}:\n        print(c)\n",
            "class A:\n    def format(self):\n        return __name__\n",
            "print([i for i in range(3) if (n := i)], n)\n",
            "def broken(:\n",
        )
        for source in fine:
            with self.subTest(source=source):
                self.assertEqual(warned(source), [])

    def test_the_session_warns_before_the_output_and_answers_questions(self):
        channel = execute("run", "print = 1\n")
        kinds = [message["type"] for message in channel.messages]
        self.assertLess(kinds.index("warnings"), kinds.index("finished"))
        channel = ScriptedChannel()
        session = Session(channel)
        session.handle({"v": PROTOCOL_VERSION, "type": "complete", "id": 7, "source": "pri", "at": 3, "files": []})
        session.handle({"v": PROTOCOL_VERSION, "type": "signature", "id": 8, "source": "len(", "paren": 3})
        # A question that makes no sense gets an empty answer, not an error.
        session.handle({"v": PROTOCOL_VERSION, "type": "complete", "id": 9, "source": None, "at": 3})
        first, second, third = channel.messages
        self.assertEqual((first["type"], first["id"], first["items"][0]["name"]), ("completions", 7, "print"))
        self.assertEqual((second["type"], second["id"]), ("signature", 8))
        self.assertTrue(second["label"].startswith("len("))
        self.assertEqual((third["id"], third["items"]), (9, []))


if __name__ == "__main__":
    unittest.main()
