#!/usr/bin/env python3
# SPDX-License-Identifier: MIT OR Apache-2.0
"""Records what Thonny's own debugger shows, as expectations for ours.

Runs the unchanged ``NiceTracer`` of a Thonny source tree on the programs in ``tests/corpus``,
presses "step into" or "step over" until each program ends, and writes one line per state shown
to ``tests/golden``. The Rust test ``golden`` (``crates/debugger/tests/it``) compares ours with it.

    python tools/golden_thonny.py PATH/TO/thonny-5.0.1

Needs ``asttokens`` (which Thonny itself uses). Only for maintainers: the recorded files are in
the repository, so tests need neither Thonny nor this script.
"""

import argparse
import builtins
import io
import pathlib
import re
import shutil
import sys
import tempfile
import types

ROOT = pathlib.Path(__file__).resolve().parent.parent
CORPUS = ROOT / "tests" / "corpus"
GOLDEN = ROOT / "tests" / "golden"
LIMIT = 1500  # states per program and command
ADDRESS = re.compile(r"0x[0-9A-Fa-f]+")


class Enough(BaseException):
    """The recording is as long as it needs to be."""


class _Stream(io.StringIO):
    _processed_symbol_count = 0

    def write(self, text):
        self._processed_symbol_count += len(text)
        return super().write(text)

    def readline(self, *args):
        line = super().readline(*args)
        self._processed_symbol_count += len(line)
        return line


class Recorder:
    """Stands in for Thonny's backend and for the user pressing one button."""

    def __init__(self, command, source):
        self.command = command
        self.lines = source.split("\n")
        self.states = []
        self.last = None

    # -- what the tracer asks of the backend -------------------------------

    def export_value(self, value, max_repr_length=5000):
        try:
            text = repr(value)
        except Exception as error:
            text = f"<repr failed: {type(error).__name__}>"
        return types.SimpleNamespace(id=id(value), repr=text)

    def export_variables(self, variables):
        return {}

    def is_doing_io(self):
        return False

    def _install_custom_import(self):
        pass

    def _get_frame_source_info(self, frame):
        return "", max(frame.f_code.co_firstlineno, 1), False

    def _prepare_user_exception(self):
        return {"type_name": sys.exc_info()[0].__name__}

    def send_message(self, message):
        stack = getattr(message, "stack", None) or message.get("stack")
        if not stack:
            return
        self.last = (stack, message)
        self.states.append(self.describe(stack))
        if len(self.states) >= LIMIT:
            raise Enough

    def _fetch_next_incoming_message(self, timeout=None):
        from thonny.common import DebuggerCommand

        stack, _ = self.last
        frame = stack[-1]
        return DebuggerCommand(
            self.command,
            state=frame.event,
            focus=frame.focus,
            frame_id=frame.id,
            exception=None,
            breakpoints={},
        )

    # -- the description shared with the Rust test -------------------------

    def column(self, line, column):
        """Thonny counts characters, we count UTF-8 bytes as CPython's ``ast`` does."""
        text = self.lines[line - 1] if 0 < line <= len(self.lines) else ""
        return len(text[:column].encode("utf-8"))

    def place(self, area):
        if area is None:
            return "-"
        return (
            f"{area.lineno}:{self.column(area.lineno, area.col_offset)}"
            f"-{area.end_lineno}:{self.column(area.end_lineno, area.end_col_offset)}"
        )

    def describe(self, stack):
        frame = stack[-1]
        # Without a root expression there is no box, and Thonny shows no values.
        evaluations = frame.current_evaluations if frame.current_root_expression else []
        values = "; ".join(f"{self.place(area)}={short(value.repr)}" for area, value in evaluations)
        return " | ".join(
            [
                f"{len(stack)} {frame.code_name} {frame.event} {self.place(frame.focus)}",
                self.place(frame.current_root_expression),
                values,
            ]
        )


def short(text):
    text = ADDRESS.sub("0x?", text).replace("\n", "\\n")
    # The order of a set's elements differs from process to process.
    if text.startswith("{") and text.endswith("}") and ":" not in text:
        text = "{" + ", ".join(sorted(text[1:-1].split(", "))) + "}"
    return text if len(text) <= 40 else text[:40] + "…"


def record(program, command):
    from thonny.common import ToplevelCommand
    from thonny.plugins.cpython_backend.cp_tracers import NiceTracer

    source = program.read_text(encoding="utf-8")
    stdin = program.with_suffix(".stdin")
    recorder = Recorder(command, source)
    with tempfile.TemporaryDirectory() as folder:
        target = pathlib.Path(folder) / "main.py"
        shutil.copyfile(program, target)
        original = ToplevelCommand("Debug", breakpoints={}, args=[str(target)])
        saved = sys.stdin, sys.stdout, sys.stderr, sys.argv, builtins.input
        main_module = sys.modules["__main__"]
        stand_in = types.ModuleType("__main__")
        stand_in.__builtins__ = builtins
        typed = _Stream(stdin.read_text(encoding="utf-8") if stdin.exists() else "")
        try:
            import thonny.plugins.cpython_backend.cp_back as cp_back

            cp_back.__main__ = stand_in
            sys.stdin, sys.stdout, sys.stderr = typed, _Stream(), _Stream()
            sys.argv = ["main.py"]
            tracer = NiceTracer(recorder, original)
            try:
                tracer.execute_source(source, str(target), "exec", [])
            except Enough:
                pass
        finally:
            sys.settrace(None)
            sys.stdin, sys.stdout, sys.stderr, sys.argv, builtins.input = saved
            sys.modules["__main__"] = main_module
    return recorder.states


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("thonny", type=pathlib.Path, help="folder that contains the thonny package")
    arguments = parser.parse_args()
    if not (arguments.thonny / "thonny" / "plugins" / "cpython_backend" / "cp_tracers.py").is_file():
        print("That folder holds no Thonny source.", file=sys.stderr)
        return 1
    sys.path.insert(0, str(arguments.thonny.resolve()))
    sys.dont_write_bytecode = True  # leave the reference sources untouched

    GOLDEN.mkdir(exist_ok=True)
    for program in sorted(CORPUS.glob("*.py")):
        for command in ("step_into", "step_over"):
            states = record(program, command)
            if not states:
                print(f"Thonny's tracer reported nothing for {program.name}.", file=sys.stderr)
                return 1
            target = GOLDEN / f"{program.stem}.{command}.txt"
            target.write_text("".join(f"{state}\n" for state in states), encoding="utf-8", newline="\n")
            print(f"{target.name}: {len(states)} states")
    return 0


if __name__ == "__main__":
    sys.exit(main())
