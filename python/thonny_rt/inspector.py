# SPDX-License-Identifier: MIT OR Apache-2.0
"""What the heap view and the object inspector show.

Follows ``get_heap`` and ``get_object_info`` of Thonny 5.0.1 (MIT, Copyright (c) 2026 Aivar
Annamaa, see NOTICE), with one difference: Thonny keeps every value it has ever shown. Here an
object is found among the program's variables and what they contain, so showing values does not
keep them alive. Only what the user opens in the inspector is kept, so that its links keep working.
"""

import inspect
import io
import types
from decimal import Decimal

from .values import export_value, export_variables

# How much of an object is listed, and how far an id is searched for.
MAX_ITEMS = 200
MAX_TEXT = 5000
MAX_VISIT = 20000
MAX_KEPT = 5000
MAX_HEAP = 500
# Larger numbers would take long to write in other bases.
MAX_INT_BITS = 10000

_FUNCTIONS = (types.FunctionType, types.MethodType, types.BuiltinFunctionType, types.BuiltinMethodType)


class Inspector:
    def __init__(self):
        self._kept = {}

    def forget(self):
        """For a new program: nothing of the old one is held."""
        self._kept.clear()

    def answer(self, message, namespaces):
        """The fields of the reply to an ``inspect`` command.

        ``namespaces`` are the mappings whose variables count: the program's globals, and while it
        is debugged also the locals of every active call.
        """
        reply = {"object_id": message.get("object"), "object": None, "heap": None}
        if reply["object_id"] is not None:
            found, value = self._find(reply["object_id"], namespaces)
            if found:
                reply["object"] = self._describe(value, bool(message.get("attributes")))
        if message.get("heap"):
            reply["heap"] = self._heap(namespaces)
        return reply

    def _heap(self, namespaces):
        """The values of all variables and of what was opened, by id."""
        objects = dict(self._kept)
        for value in _variable_values(namespaces):
            objects[id(value)] = value
        return [export_value(objects[key]) for key in sorted(objects)[:MAX_HEAP]]

    def _find(self, wanted, namespaces):
        if wanted in self._kept:
            return True, self._kept[wanted]
        queue = list(_variable_values(namespaces)) + list(self._kept.values())
        seen = set()
        at = 0
        while at < len(queue) and at < MAX_VISIT:
            value = queue[at]
            at += 1
            if id(value) == wanted:
                return True, value
            if id(value) in seen:
                continue
            seen.add(id(value))
            if len(queue) < MAX_VISIT:
                queue.extend(_parts(value))
        return False, None

    def _keep(self, value):
        if len(self._kept) >= MAX_KEPT:
            self._kept.clear()
        self._kept[id(value)] = value
        return value

    def _exported(self, value):
        return export_value(self._keep(value))

    def _describe(self, value, with_attributes):
        self._keep(value)
        kind = type(value)
        module = getattr(kind, "__module__", None)
        name = getattr(kind, "__qualname__", kind.__name__)
        info = {
            "value": export_value(value, MAX_TEXT),
            "full_type_name": name if module in (None, "builtins") else f"{module}.{name}",
            "count": None,
            "elements": None,
            "indexed": False,
            "entries": None,
            "text": None,
            "read": None,
            "source": None,
            "details": [],
            "attributes": None,
        }
        try:
            self._add_content(value, info)
        except Exception as error:  # a user's own container may fail in any way
            info["details"].append(["error", f"{type(error).__name__}"])
        if with_attributes:
            info["attributes"] = self._attributes(value)
        return info

    def _add_content(self, value, info):
        if isinstance(value, str):
            info["text"] = _clean(str.__getitem__(value, slice(MAX_TEXT)))
            info["count"] = str.__len__(value)
        elif type(value) is int and value.bit_length() <= MAX_INT_BITS:
            info["details"] = [["bin", bin(value)], ["oct", oct(value)], ["hex", hex(value)]]
        elif type(value) is float:
            if value == value and value not in (float("inf"), float("-inf")) and not value.is_integer():
                top, bottom = value.as_integer_ratio()
                info["details"] = [["ratio", f"{top} / {bottom}"], ["exact", str(Decimal(top) / Decimal(bottom))]]
        elif isinstance(value, (list, tuple, set, frozenset)):
            items = []
            for element in value:
                if len(items) == MAX_ITEMS:
                    break
                items.append(self._exported(element))
            info["elements"] = items
            info["indexed"] = isinstance(value, (list, tuple))
            info["count"] = len(value)
        elif isinstance(value, dict):
            entries = []
            for key in value:
                if len(entries) == MAX_ITEMS:
                    break
                entries.append([self._exported(key), self._exported(value[key])])
            info["entries"] = entries
            info["count"] = len(value)
        elif isinstance(value, _FUNCTIONS):
            try:
                info["source"] = inspect.getsource(value)[:MAX_TEXT]
            except (OSError, TypeError):
                pass
        elif isinstance(value, io.TextIOWrapper) and value.mode in ("r", "rt", "tr") and not value.closed:
            self._add_file(value, info)

    def _add_file(self, value, info):
        """What the file holds, and how much of it the program has read."""
        try:
            position = value.tell()
            with open(value.name, encoding=value.encoding) as copy:
                content = copy.read(MAX_TEXT)
            read = content.encode(value.encoding)[:position].decode(value.encoding, "ignore")
        except (OSError, TypeError, ValueError, LookupError):
            return
        info["text"] = _clean(content)
        info["read"] = len(read)

    def _attributes(self, value):
        found = {}
        try:
            names = dir(value)
        except Exception:
            return []
        for name in names:
            if isinstance(name, str) and not name.startswith("__") and len(found) < MAX_ITEMS:
                try:
                    found[name] = self._keep(getattr(value, name))
                except Exception:  # a property may raise anything
                    pass
        return export_variables(found)


def _variable_values(namespaces):
    for namespace in namespaces:
        for name, value in list(namespace.items()):
            if isinstance(name, str) and not name.startswith(("__", ".")) and "__for_loop_var" not in name:
                yield value


def _parts(value):
    """What ``value`` contains, read without running the user's code."""
    try:
        if isinstance(value, dict):
            items = list(dict.items(value))[:MAX_ITEMS]
            return [part for item in items for part in item]
        for kind in (list, tuple, set, frozenset):
            if isinstance(value, kind):
                parts = []
                for part in kind.__iter__(value):
                    if len(parts) == MAX_ITEMS:
                        break
                    parts.append(part)
                return parts
        if isinstance(value, (type, types.ModuleType)):
            return []
        attributes = object.__getattribute__(value, "__dict__")
        return list(attributes.values())[:MAX_ITEMS] if type(attributes) is dict else []
    except Exception:
        return []


def _clean(text):
    return text.encode("utf-8", "backslashreplace").decode("utf-8")
