# SPDX-License-Identifier: MIT OR Apache-2.0
"""Pyodide host, used by ``web/worker-bootstrap.js``.

Messages cross the JavaScript border as JSON strings. ``post`` hands one to the page; ``wait``
blocks the worker until the page has written the next one into the shared buffer.
"""

import json

from . import Session

# In Pyodide's in-memory file system, which lives as long as the worker.
WORKDIR = "/home/thonny"


class JsChannel:
    def __init__(self, post, wait):
        self._post = post
        self._wait = wait
        self.blocking = wait is not None

    def send(self, message):
        self._post(json.dumps(message, ensure_ascii=False))

    def receive(self):
        return json.loads(str(self._wait()))


def start(post, wait):
    """Announces readiness and returns the function that takes commands while idle."""
    session = Session(JsChannel(post, wait), workdir=WORKDIR, graphics=True)
    session.ready()

    def handle(text):
        session.handle(json.loads(str(text)))

    return handle
