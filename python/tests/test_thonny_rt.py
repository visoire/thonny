# SPDX-License-Identifier: MIT OR Apache-2.0
"""Run from the repository root: ``python -m unittest discover -s python/tests``."""

import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "python"))

from thonny_rt import Session  # noqa: E402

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
    Session(channel).handle({"v": 1, "type": command, "source": source, "filename": "main.py"})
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
        session.handle({"v": 1, "type": "run", "source": "x = 6\n", "filename": "main.py"})
        session.handle({"v": 1, "type": "shell", "source": "x * 7"})
        self.assertEqual(channel.text(), "42\n")
        session.handle({"v": 1, "type": "reset"})
        session.handle({"v": 1, "type": "shell", "source": "x"})
        self.assertEqual(channel.of_type("finished")[-1]["exception"]["type_name"], "NameError")

    def test_input_says_why_when_the_host_cannot_answer(self):
        channel = ScriptedChannel()
        channel.blocking = False
        Session(channel).handle({"v": 1, "type": "run", "source": "input('x? ')", "filename": "main.py"})
        self.assertEqual(channel.of_type("input_request"), [])
        exception = channel.of_type("finished")[-1]["exception"]
        self.assertIn("cross-origin isolation", exception["message"])
        self.assertNotIn("thonny_rt", exception["traceback"])

    def test_another_protocol_version_is_refused(self):
        channel = ScriptedChannel()
        Session(channel).handle({"v": 99, "type": "run", "source": "print(1)", "filename": "main.py"})
        self.assertEqual([message["type"] for message in channel.messages], ["error"])


if __name__ == "__main__":
    unittest.main()
