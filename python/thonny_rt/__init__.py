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
import platform
import sys
import traceback
from pathlib import Path

from .io import ChannelOutput, ChannelInput
from .tracer import NiceTracer, StopRequested
from .values import export_variables

__version__ = "0.1.0-alpha.2"
PROTOCOL_VERSION = 1

_RUNTIME_DIR = str(Path(__file__).parent)

__all__ = ["PROTOCOL_VERSION", "Session", "__version__"]


class Session:
    """One backend process: a namespace and the programs run in it."""

    def __init__(self, channel):
        self._channel = channel
        self.stdout = ChannelOutput(channel, "stdout")
        self.stderr = ChannelOutput(channel, "stderr")
        self.stdin = ChannelInput(channel, flush=self._flush)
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
        if kind == "run":
            self._run(message["source"], message["filename"])
        elif kind == "debug":
            self._debug(message["source"], message["filename"], message.get("mode", "nicer"))
        elif kind == "shell":
            self._shell(message["source"])
        elif kind == "reset":
            self.namespace = self._fresh_namespace("<shell>")
            self._finish("ok")
        elif kind in ("debug_next", "debug_stop", "input", "eof"):
            # Answers to a program that has already ended.
            pass
        else:
            self.send("error", message=f"unknown command {kind!r}")

    # -- commands ----------------------------------------------------------

    def _run(self, source, filename):
        self.namespace = self._fresh_namespace(filename)
        _remember_source(filename, source)
        self._execute(lambda: exec(compile(source, filename, "exec"), self.namespace))

    def _debug(self, source, filename, mode):
        if mode != "nicer":
            self.send("error", message=f"debug mode {mode!r} is not implemented yet")
            return
        self.namespace = self._fresh_namespace(filename)
        _remember_source(filename, source)
        tracer = NiceTracer(self._channel, self.send, self._flush, filename)
        self._execute(lambda: tracer.run(source, self.namespace))

    def _shell(self, source):
        def evaluate():
            # "single" makes expression values print, as at the >>> prompt.
            try:
                code = compile(source, "<shell>", "single")
            except SyntaxError:
                code = compile(source, "<shell>", "exec")
            exec(code, self.namespace)

        _remember_source("<shell>", source)
        self._execute(evaluate)

    # -- helpers -----------------------------------------------------------

    def _fresh_namespace(self, filename):
        namespace = {"__name__": "__main__", "__builtins__": builtins, "__doc__": None}
        if filename != "<shell>":
            namespace["__file__"] = filename
        return namespace

    def _execute(self, action):
        old = sys.stdout, sys.stderr, sys.stdin
        sys.stdout, sys.stderr, sys.stdin = self.stdout, self.stderr, self.stdin
        status, exception = "ok", None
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
            exception = describe_exception(error)
            self.stderr.write(exception["traceback"])
        finally:
            self._flush()
            sys.stdout, sys.stderr, sys.stdin = old
        self._finish(status, exception)

    def _flush(self):
        self.stdout.flush()
        self.stderr.flush()

    def _finish(self, status, exception=None):
        self.send("finished", status=status, exception=exception, globals=export_variables(self.namespace))


def describe_exception(error):
    """The exception as the IDE shows it, without frames of this package."""
    report = traceback.TracebackException.from_exception(error)
    link, seen = report, set()
    while link is not None and id(link) not in seen:
        seen.add(id(link))
        link.stack = traceback.StackSummary.from_list(
            [frame for frame in link.stack if not frame.filename.startswith(_RUNTIME_DIR)]
        )
        link = link.__cause__ or link.__context__

    if isinstance(error, SyntaxError):
        line = error.lineno
    else:
        line = report.stack[-1].lineno if report.stack else None
    return {
        "type_name": type(error).__name__,
        "message": _safe_str(error),
        "line": line,
        "traceback": "".join(report.format()),
    }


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
