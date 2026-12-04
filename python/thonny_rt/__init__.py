# SPDX-License-Identifier: MIT OR Apache-2.0
"""The Python half of the IDE: runs programs and steps through them.

The same package runs in CPython (natively, JSON lines over stdio, see ``__main__.py``) and in
Pyodide (in a web worker, see ``web.py``). The message types are defined by the Rust crate
``thonny-protocol``; keep the two in step.

A *channel* connects the runtime to the IDE. It has two methods: ``send(message: dict)`` and
``receive() -> dict``, which blocks until the next command arrives.
"""

import builtins
import linecache
import os
import ast
import platform
import signal
import sys
import traceback
from pathlib import Path

from . import analysis, turtle_graphics
from .files import Workdir, name_in
from .inspector import Inspector
from .io import ChannelOutput, ChannelInput
from .tracer import FastTracer, NiceTracer, StopRequested
from .values import export_variables

__version__ = "0.1.0-alpha.4"
PROTOCOL_VERSION = 5

_RUNTIME_DIR = str(Path(__file__).parent)

__all__ = ["PROTOCOL_VERSION", "Session", "__version__"]


class Session:
    """One backend process: a namespace and the programs run in it.

    ``workdir`` is a folder in which the session keeps the IDE's files; see ``files.py``.
    With ``graphics``, programs that import ``turtle`` draw in the IDE; see ``turtle_graphics.py``.
    Without it the Python in use keeps its own module, which opens a window where there is one.
    ``folder`` is where the program lies when the IDE does not hand over files: the debuggers step
    into the modules there, and error reports name them.
    """

    def __init__(self, channel, workdir=None, graphics=False, folder=None):
        self._channel = channel
        self._workdir = Workdir(workdir) if workdir else None
        self._folder = self._workdir.path if self._workdir else folder
        self._graphics = graphics
        if graphics:
            turtle_graphics.connect(lambda ops: self.send("draw", ops=ops))
            self._turtle = turtle_graphics.public_module()
        self.stdout = ChannelOutput(self.send, "stdout")
        self.stderr = ChannelOutput(self.send, "stderr")
        self.stdin = ChannelInput(channel, self.send, flush=self._flush)
        self._inspector = Inspector()
        self.namespace = self._fresh_namespace("<shell>")

    def send(self, message_type, **fields):
        self._channel.send({"v": PROTOCOL_VERSION, "type": message_type, **fields})

    def ready(self):
        self.send("ready", python_version=platform.python_version(), runtime_version=__version__)

    def handle(self, message):
        """Carries out one command. Never raises for errors in the user's program."""
        if message.get("v") != PROTOCOL_VERSION:
            self.send("error", message=f"unsupported protocol version {message.get('v')!r}")
            return
        kind = message.get("type")
        if kind in ("run", "debug", "shell"):
            if not self._take_files(message.get("files", []), kind):
                return
            if self._graphics:
                if kind != "shell":
                    turtle_graphics.new_screen()
                    self._turtle = turtle_graphics.public_module()
                _offer_turtle(self._turtle, message.get("files", []))
        if kind in ("run", "debug"):
            self._warn(message["source"], message["filename"], message.get("files", []))
        if kind == "run":
            self._run(message["source"], message["filename"])
        elif kind == "debug":
            self._debug(
                message["source"], message["filename"], message.get("mode", "nicer"), message.get("breakpoints", {})
            )
        elif kind == "shell":
            self._shell(message["source"])
        elif kind == "reset":
            # As far as one interpreter allows, as if it were new: the user's imported modules
            # and the drawing go too.
            if self._workdir is not None:
                self._workdir.forget_modules()
            if self._graphics:
                turtle_graphics.new_screen()
                self._turtle = turtle_graphics.public_module()
            self.namespace = self._fresh_namespace("<shell>")
            self._inspector.forget()
            self._finish("ok")
        elif kind == "inspect":
            self._inspect(message, [self.namespace])
        elif kind == "complete":
            self._answer("completions", analysis.complete, message, "at", {"prefix": "", "items": []})
        elif kind == "signature":
            self._answer("signature", analysis.signature, message, "paren", {"label": None, "doc": ""})
        elif kind in ("debug_next", "debug_run", "debug_stop", "input", "eof", "interrupt"):
            # Answers to a program that has already ended.
            pass
        else:
            self.send("error", message=f"unknown command {kind!r}")

    # -- commands ----------------------------------------------------------

    def _take_files(self, files, kind):
        """Puts the IDE's files in place. ``False`` when that failed and nothing may run."""
        if self._workdir is None:
            if files:
                self.send("error", message="this backend does not take files")
                self._finish("stopped")
                return False
            return True
        try:
            if kind != "shell":
                self._workdir.forget_modules()
                self._workdir.report_again()
            self._workdir.replace(files)
            self._workdir.enter()
        except (OSError, ValueError, KeyError) as error:
            self.send("error", message=f"the files could not be prepared: {error}")
            self._finish("stopped")
            return False
        return True

    def _answer(self, event, ask, message, place, nothing):
        """Answers a question of the editor. Nothing that goes wrong there reaches the user."""
        try:
            answer = ask(message["source"], message[place], message.get("files", []), self.namespace)
        except Exception:
            answer = nothing
        self.send(event, id=message.get("id", 0), **answer)
        self._flush()  # importing a module of the library may print

    def _warn(self, source, filename, files):
        """Says what looks wrong before the program runs. It runs either way."""
        try:
            warnings = analysis.check(source, filename, files)
        except Exception:
            return
        if warnings:
            self.send("warnings", filename=filename, items=warnings)

    def _run(self, source, filename):
        sys.argv = [filename]
        self.namespace = self._fresh_namespace(filename)
        self._inspector.forget()
        _remember_source(filename, source)
        self._execute(lambda: exec(compile(source, filename, "exec"), self.namespace), filename)

    def _debug(self, source, filename, mode, breakpoints):
        if mode not in ("nicer", "faster"):
            self.send("error", message=f"unknown debug mode {mode!r}")
            self._finish("stopped")
            return
        sys.argv = [filename]
        self.namespace = self._fresh_namespace(filename)
        self._inspector.forget()
        _remember_source(filename, source)
        if mode == "nicer":
            tracer = NiceTracer(self._channel, self.send, self._flush, filename, self._folder, inspect=self._inspect)
        else:
            tracer = FastTracer(
                self._channel, self.send, self._flush, filename, self._folder, breakpoints, inspect=self._inspect
            )
        self._execute(lambda: tracer.run(source, self.namespace), filename)

    def _inspect(self, message, namespaces):
        self.send("inspected", **self._inspector.answer(message, namespaces))
        self._flush()  # a user's __repr__ may print

    def _shell(self, source):
        def evaluate():
            # "single" makes expression values print, as at the >>> prompt, also for several lines.
            tree = ast.parse(source, "<shell>", "exec")
            exec(compile(ast.Interactive(body=tree.body), "<shell>", "single"), self.namespace)

        _remember_source("<shell>", source)
        self._execute(evaluate)

    # -- helpers -----------------------------------------------------------

    def _fresh_namespace(self, filename):
        namespace = {"__name__": "__main__", "__builtins__": builtins, "__doc__": None}
        if filename != "<shell>":
            # A real file has its full path, as under ``python program.py``.
            on_disk = self._workdir is None and self._folder
            namespace["__file__"] = os.path.join(self._folder, filename) if on_disk else filename
        return namespace

    def _execute(self, action, filename="<shell>"):
        old = sys.stdout, sys.stderr, sys.stdin
        # A compiled copy beside the user's module could outlive an edit.
        sys.dont_write_bytecode = sys.dont_write_bytecode or self._workdir is not None
        sys.stdout, sys.stderr, sys.stdin = self.stdout, self.stderr, self.stdin
        status, exception = "ok", None
        previous = _on_interrupt(signal.default_int_handler)
        try:
            action()
        except StopRequested:
            status = "stopped"
        except SystemExit as error:
            if error.code not in (None, 0):
                self.stderr.write(f"SystemExit: {error.code}\n")
        except KeyboardInterrupt:
            status = "stopped"
            self.stderr.write("KeyboardInterrupt\n")
        except BaseException as error:  # the user's program may raise anything
            status = "error"
            exception = describe_exception(error, filename, self._folder)
            self.stderr.write(exception["traceback"])
        finally:
            # An interrupt that arrives now is too late and must not break the report.
            _on_interrupt(signal.SIG_IGN)
            self._flush()
            sys.stdout, sys.stderr, sys.stdin = old
        self._report_files()
        self._finish(status, exception)
        _on_interrupt(previous)

    def _report_files(self):
        if self._workdir is None:
            return
        try:
            written, skipped = self._workdir.changes()
        except OSError as error:
            self.send("error", message=f"the files could not be read back: {error}")
            return
        if written or skipped:
            self.send("files", written=written, skipped=skipped)

    def _flush(self):
        self.stdout.flush()
        self.stderr.flush()
        if self._graphics:
            turtle_graphics.flush()

    def _finish(self, status, exception=None):
        self.send("finished", status=status, exception=exception, globals=export_variables(self.namespace))


def _offer_turtle(module, files):
    """Makes ``import turtle`` find ``module``, unless the user has a file of that name."""
    if any(file.get("name") == "turtle.py" for file in files):
        if sys.modules.get("turtle") is module:
            del sys.modules["turtle"]
    else:
        sys.modules["turtle"] = module


def _on_interrupt(handler):
    """Sets what Ctrl+C does and returns what it did. Only the main thread may."""
    try:
        return signal.signal(signal.SIGINT, handler) if handler is not None else None
    except ValueError:
        return None


def describe_exception(error, main, workdir=None):
    """The exception as the IDE shows it, without frames of this package.

    The line is the deepest one in the user's own files, never one inside a library.
    """
    report = traceback.TracebackException.from_exception(error)
    link, seen = report, set()
    while link is not None and id(link) not in seen:
        seen.add(id(link))
        # The import machinery is no part of the program either.
        link.stack = traceback.StackSummary.from_list(
            [frame for frame in link.stack if not frame.filename.startswith((_RUNTIME_DIR, "<frozen importlib"))]
        )
        link = link.__cause__ or link.__context__

    places = [(frame.filename, frame.lineno) for frame in report.stack]
    if isinstance(error, SyntaxError):
        places.append((error.filename, error.lineno))
    filename, line = None, None
    for place, number in reversed(places):
        name = user_file(place, main, workdir)
        if name is not None:
            filename, line = name, number
            break
    return {
        "type_name": type(error).__name__,
        "message": _safe_str(error),
        "line": line,
        "filename": filename,
        "traceback": "".join(report.format()),
    }


def user_file(path, main, workdir):
    """The IDE's name for ``path``, or ``None`` if it is not one of the user's files."""
    if path == main:
        return main
    return name_in(path, workdir)


def _safe_str(error):
    try:
        return str(error)
    except BaseException:
        return "<str() failed>"


def _remember_source(filename, source):
    """Lets tracebacks quote lines of a program that exists only in the editor."""
    lines = [line + "\n" for line in source.split("\n")]
    # A modification time of None stops linecache from looking for the file on disk.
    linecache.cache[filename] = (len(source), None, lines, filename)
