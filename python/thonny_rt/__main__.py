# SPDX-License-Identifier: MIT OR Apache-2.0
"""Native host: ``python -m thonny_rt``. One JSON message per line on stdin and stdout.

With ``--graphics``, ``import turtle`` sends drawing steps instead of opening a window.
"""

import json
import sys

from . import Session


class StdioChannel:
    def __init__(self, source, sink):
        self._source = source
        self._sink = sink

    def send(self, message):
        line = json.dumps(message, ensure_ascii=False) + "\n"
        self._sink.write(line.encode("utf-8"))
        self._sink.flush()

    def receive(self):
        while True:
            line = self._source.readline()
            if not line:
                # The IDE is gone.
                raise SystemExit(0)
            if line.strip():
                return json.loads(line)


def main():
    # The real streams carry the protocol; the user's program gets replacements.
    channel = StdioChannel(sys.__stdin__.buffer, sys.__stdout__.buffer)
    session = Session(channel, graphics="--graphics" in sys.argv[1:])
    session.ready()
    while True:
        session.handle(channel.receive())


if __name__ == "__main__":
    main()
