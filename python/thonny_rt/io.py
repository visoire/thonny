# SPDX-License-Identifier: MIT OR Apache-2.0
"""``sys.stdout``, ``sys.stderr`` and ``sys.stdin`` over a channel."""

import io

_FLUSH_AT = 4096


class ChannelOutput(io.TextIOBase):
    """Sends text as ``stdout`` or ``stderr`` messages, a line or a large block at a time."""

    def __init__(self, send, stream):
        super().__init__()
        self._send = send
        self._stream = stream
        self._pending = []
        self._size = 0

    encoding = "utf-8"

    def writable(self):
        return True

    def write(self, text):
        if not isinstance(text, str):
            raise TypeError(f"write() argument must be str, not {type(text).__name__}")
        if not text:
            return 0
        self._pending.append(text)
        self._size += len(text)
        if "\n" in text or self._size >= _FLUSH_AT:
            self.flush()
        return len(text)

    def flush(self):
        if not self._pending:
            return
        text = "".join(self._pending).encode("utf-8", "backslashreplace").decode("utf-8")
        self._pending = []
        self._size = 0
        self._send(self._stream, text=text)


class ChannelInput(io.TextIOBase):
    """Asks the IDE for a line. ``input()`` writes its prompt to stdout and then reads here."""

    def __init__(self, channel, send, flush):
        super().__init__()
        self._channel = channel
        self._send = send
        self._flush = flush
        self._buffer = ""

    encoding = "utf-8"

    def readable(self):
        return True

    def readline(self, size=-1):
        if not self._buffer:
            self._buffer = self._request_line()
        if size is None or size < 0:
            size = len(self._buffer)
        line, self._buffer = self._buffer[:size], self._buffer[size:]
        return line

    def read(self, size=-1):
        if size is not None and size >= 0:
            return self.readline(size)
        lines = []
        while line := self.readline():
            lines.append(line)
        return "".join(lines)

    def _request_line(self):
        self._flush()
        # A web page without cross-origin isolation cannot answer while Python is running.
        if not getattr(self._channel, "blocking", True):
            raise RuntimeError("input() needs cross-origin isolation, which this page does not have.")
        self._send("input_request")
        while True:
            message = self._channel.receive()
            kind = message.get("type")
            if kind == "input":
                return message["text"] + "\n"
            if kind == "eof":
                return ""
            if kind == "interrupt":
                raise KeyboardInterrupt
            if kind == "debug_stop":
                from .tracer import StopRequested

                raise StopRequested()
