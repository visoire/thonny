# SPDX-License-Identifier: MIT OR Apache-2.0
"""Native host: ``python -m thonny_rt``. One JSON message per line on stdin and stdout.

With ``--graphics``, ``import turtle`` sends drawing steps instead of opening a window. With
``--user-folder``, the current folder holds the user's program: its modules can be stepped into and
are named as files in error reports.
"""

import json
import os
import queue
import signal
import sys
import threading
import time

from . import Session

# How long a program still computing after the IDE has gone may take to end by itself.
_ORPHAN_SECONDS = 2


class StdioChannel:
    """Messages over two streams that only this channel uses.

    A thread reads all the time, so that "interrupt" reaches a program that is computing.
    """

    def __init__(self, source, sink):
        self._source = source  # a file descriptor
        self._sink = sink  # a binary file
        self._lines = queue.SimpleQueue()
        self._waiting = False
        self._main = threading.get_ident()
        threading.Thread(target=self._read, daemon=True).start()

    def send(self, message):
        line = json.dumps(message, ensure_ascii=False) + "\n"
        self._sink.write(line.encode("utf-8"))
        self._sink.flush()

    def receive(self):
        self._waiting = True
        try:
            line = self._lines.get()
            if line is None:
                # The IDE is gone.
                raise SystemExit(0)
            return json.loads(line)
        finally:
            self._waiting = False

    def _read(self):
        pending = b""
        while True:
            try:
                data = os.read(self._source, 65536)
            except OSError:
                data = b""
            if not data:
                break
            *lines, pending = (pending + data).split(b"\n")
            for line in lines:
                if not line.strip():
                    continue
                # A program waiting for a message gets it; a computing one is interrupted.
                if not self._waiting and _is_interrupt(line):
                    self._interrupt()
                else:
                    self._lines.put(line)
        self._lines.put(None)
        time.sleep(_ORPHAN_SECONDS)
        os._exit(0)

    def _interrupt(self):
        # The signal also wakes a sleeping program.
        if hasattr(signal, "pthread_kill"):
            signal.pthread_kill(self._main, signal.SIGINT)
        else:
            signal.raise_signal(signal.SIGINT)


def _is_interrupt(line):
    if b'"interrupt"' not in line:
        return False
    try:
        return json.loads(line).get("type") == "interrupt"
    except ValueError:
        return False


def _take_streams():
    """Keeps the protocol's streams to itself: what a subprocess or C code writes to the standard
    output goes to the error output, and reading the standard input finds it empty."""
    source, sink = os.dup(0), os.dup(1)
    if sys.platform == "win32":
        import msvcrt

        msvcrt.setmode(source, os.O_BINARY)
        msvcrt.setmode(sink, os.O_BINARY)
    empty = os.open(os.devnull, os.O_RDONLY)
    os.dup2(empty, 0)
    os.close(empty)
    os.dup2(2, 1)
    return source, os.fdopen(sink, "wb")


def main():
    # Ctrl+C means something only while a program runs; see Session.
    signal.signal(signal.SIGINT, signal.SIG_IGN)
    channel = StdioChannel(*_take_streams())
    folder = os.getcwd() if "--user-folder" in sys.argv[1:] else None
    session = Session(channel, graphics="--graphics" in sys.argv[1:], folder=folder)
    session.ready()
    while True:
        session.handle(channel.receive())


if __name__ == "__main__":
    main()
