# SPDX-License-Identifier: MIT OR Apache-2.0
"""Turning Python values into what the IDE shows."""

MAX_REPR = 1000

_HIDDEN_NAMES = ("__for_loop_var",)


def export_value(value, limit=MAX_REPR):
    """``{id, type_name, repr}``. Never raises, whatever the value's ``__repr__`` does."""
    try:
        text = repr(value)
        if not isinstance(text, str):
            text = "<repr() returned no string>"
    except BaseException as error:  # a user's __repr__ may raise anything
        text = f"<repr() raised {type(error).__name__}>"
    if len(text) > limit:
        text = text[: limit - 1] + "…"
    # Lone surrogates cannot be written as JSON for a strict reader.
    text = text.encode("utf-8", "backslashreplace").decode("utf-8")
    return {"id": id(value), "type_name": type(value).__name__, "repr": text}


def export_variables(mapping):
    """The variables of a namespace in definition order, without Python's and our own names."""
    result = []
    for name, value in list(mapping.items()):
        if not isinstance(name, str) or (name.startswith("__") and name.endswith("__")):
            continue
        # Inside a class body the loop helper is name mangled, hence "in".
        if any(hidden in name for hidden in _HIDDEN_NAMES) or name.startswith("."):
            continue
        result.append({"name": name, "value": export_value(value)})
    return result
