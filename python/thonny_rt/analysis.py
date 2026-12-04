# SPDX-License-Identifier: MIT OR Apache-2.0
"""What the editor asks about a program that is not running: completions, the parameters of a call
and warnings before a run.

None of it runs the user's code. Their modules are only parsed, attributes are looked up without
calling properties, and only modules of the standard library are imported.
"""

import ast
import builtins
import importlib
import inspect
import keyword
import re
import sys
import types

# Longer programs are left alone, so that neither typing nor Run has to wait.
MAX_SOURCE = 200_000
MAX_ITEMS = 100
MAX_WARNINGS = 20

# The same texts as in ``crates/app/src/assist.rs``, which translates them.
NEVER_DEFINED = "{} is never given a value in this program. Check the spelling."
ONLY_COMPARES = "This line compares with == and then does nothing. To give a name a value, use =."
NOT_CALLED = "{} is named here but not called. To call it, add brackets: {}()"
HIDES_BUILTIN = "{} is also the name of a built-in. After this line the built-in is hidden."
SHADOWED = "Your file {} has the same name as a module and hides it. Rename your file."

# Importing these does something.
_NOT_IMPORTED = {"antigravity", "this", "__hello__", "__phello__", "idlelib"}
# The built-ins beginners use and are likely to take as a name of their own.
_OFTEN_HIDDEN = frozenset(
    "abs all any bool chr dict filter float format id input int len list map max min next object "
    "open ord print range round set sorted str sum tuple type zip".split()
)
_LITERALS = {ast.List: list, ast.ListComp: list, ast.Dict: dict, ast.DictComp: dict, ast.Set: set,
             ast.SetComp: set, ast.Tuple: tuple, ast.JoinedStr: str}
# What a call of these gives.
_MADE_BY = {"str": str, "int": int, "float": float, "list": list, "dict": dict, "set": set,
            "tuple": tuple, "input": str, "sorted": list, "bytes": bytes}

# The expression before the cursor: what stands before the last dot, and the word being typed.
_BEFORE = re.compile(
    r"""(?:((?:[^\W\d]\w*|"[^"\\]*"|'[^'\\]*'|\[[^][]*\]|\{[^{}]*\})(?:\s*\.\s*[^\W\d]\w*)*)\s*\.\s*)?"""
    r"""([^\W\d]\w*)?$"""
)
_CALLEE = re.compile(r"""((?:[^\W\d]\w*|"[^"\\]*"|'[^'\\]*')(?:\s*\.\s*[^\W\d]\w*)*)\s*$""")


def _parse(source, line):
    """The tree of a program that is being typed: without the line at ``line`` if it does not
    parse, and without what follows an earlier error."""
    lines = source.split("\n")
    for _ in range(4):
        try:
            return ast.parse("\n".join(lines))
        except SyntaxError as error:
            at = line if 0 <= line < len(lines) and lines[line].strip() != "pass" else (error.lineno or 1) - 1
            if not 0 <= at < len(lines):
                break
            text = lines[at]
            indent = text[: len(text) - len(text.lstrip())]
            if text.strip() == "pass":
                del lines[at:]
            else:
                lines[at] = indent + "pass"
        except (ValueError, RecursionError, MemoryError):
            break
    return ast.Module(body=[], type_ignores=[])


class _Program:
    """What the source says about its names, without running it."""

    def __init__(self, tree, files, namespace):
        self.files = {}
        for file in files:
            name = file.get("name", "")
            if name.endswith(".py"):
                self.files[name[:-3].replace("/", ".")] = file.get("text", "")
        self.namespace = namespace
        # name -> ("module", dotted) | ("from", module, name) | ("def", node) | ("class", node)
        #         | ("type", type) | ("value",)
        self.names = {}
        for node in ast.walk(tree):
            self._take(node)

    def _take(self, node):
        if isinstance(node, ast.Import):
            for alias in node.names:
                if alias.asname:
                    self.names[alias.asname] = ("module", alias.name)
                else:
                    first = alias.name.split(".")[0]
                    self.names[first] = ("module", first)
        elif isinstance(node, ast.ImportFrom):
            for alias in node.names:
                if alias.name != "*":
                    self.names[alias.asname or alias.name] = ("from", node.module or "", alias.name)
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            self.names[node.name] = ("def", node)
        elif isinstance(node, ast.ClassDef):
            self.names[node.name] = ("class", node)
        elif isinstance(node, (ast.Assign, ast.AnnAssign)):
            targets = node.targets if isinstance(node, ast.Assign) else [node.target]
            made = _type_of(node.value)
            for target in targets:
                if isinstance(target, ast.Name) and made is not None:
                    self.names[target.id] = ("type", made)
        elif isinstance(node, ast.Name) and not isinstance(node.ctx, ast.Load):
            self.names.setdefault(node.id, ("value",))
        elif isinstance(node, ast.arg):
            self.names.setdefault(node.arg, ("value",))
        elif isinstance(node, ast.ExceptHandler) and node.name:
            self.names.setdefault(node.name, ("value",))

    def module(self, dotted):
        """A module as ``(object, tree)``: the user's own parsed, the standard library's imported."""
        if dotted in self.files:
            return None, _parse(self.files[dotted], -1)
        if dotted == "turtle" and "turtle" in sys.modules:
            return sys.modules["turtle"], None
        first = dotted.split(".")[0]
        if first in self.files or first in _NOT_IMPORTED or first not in sys.stdlib_module_names:
            return None, None
        try:
            return importlib.import_module(dotted), None
        except Exception:  # a module of the library that this platform lacks
            return None, None

    def lookup(self, name):
        """What ``name`` stands for: ``("object", value)``, ``("instance", type)``,
        ``("def", node)``, ``("class", node)``, ``("tree", module_tree)`` or ``None``."""
        found = self.names.get(name)
        if found is not None:
            kind = found[0]
            if kind in ("def", "class"):
                return found
            if kind == "type":
                return ("instance", found[1])
            if kind == "module":
                return self._as_module(found[1])
            if kind == "from":
                module = self._as_module(found[1])
                inside = self.attribute(module, found[2]) if module else None
                return inside or self._as_module(f"{found[1]}.{found[2]}")
        if name in self.namespace:
            return ("object", self.namespace[name])
        if found is None and hasattr(builtins, name):
            return ("object", getattr(builtins, name))
        return None

    def _as_module(self, dotted):
        value, tree = self.module(dotted)
        if value is not None:
            return ("object", value)
        return ("tree", tree) if tree is not None else None

    def attribute(self, found, name):
        kind, thing = found
        if kind == "tree":
            return _top_level(thing).names_in_module(name)
        if kind == "object":
            try:
                value = inspect.getattr_static(thing, name)
            except AttributeError:
                return None
            if isinstance(value, (staticmethod, classmethod)):
                value = value.__func__
            # What a property gives is only known by running it.
            if isinstance(value, property) or inspect.isdatadescriptor(value):
                return None
            return ("object", value)
        if kind == "instance":
            value = getattr(thing, name, None)
            return None if value is None else ("object", value)
        if kind == "class":
            for node in thing.body:
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name == name:
                    return ("def", node)
        return None

    def names_in_module(self, name):
        found = self.names.get(name)
        if found is None:
            return None
        if found[0] in ("def", "class"):
            return found
        return ("instance", found[1]) if found[0] == "type" else None

    def resolve(self, chain):
        """What a dotted expression stands for."""
        first, *rest = [part.strip() for part in chain.split(".")]
        if first[:1] in "\"'":
            found = ("instance", str)
        elif first[:1] == "[":
            found = ("instance", list)
        elif first[:1] == "{":
            found = ("instance", dict if ":" in first or first == "{}" else set)
        else:
            found = self.lookup(first)
        for part in rest:
            if found is None:
                return None
            found = self.attribute(found, part)
        return found


def _top_level(tree):
    """What a module's own statements give names to, not what its functions use inside."""
    program = _Program(ast.Module(body=[], type_ignores=[]), [], {})
    for node in tree.body:
        if isinstance(node, (ast.Assign, ast.AnnAssign)):
            for inner in ast.walk(node):
                program._take(inner)
        else:
            program._take(node)
    return program


def _type_of(value):
    if isinstance(value, ast.Constant):
        return None if value.value is None else type(value.value)
    made = _LITERALS.get(type(value))
    if made is not None:
        return made
    if isinstance(value, ast.Call) and isinstance(value.func, ast.Name):
        return _MADE_BY.get(value.func.id)
    return None


def _kind_of(value):
    if isinstance(value, type):
        return "class"
    if isinstance(value, types.ModuleType):
        return "namespace"
    if callable(value) or isinstance(value, (classmethod, staticmethod)):
        return "function"
    return "variable"


def _kind_of_found(found):
    if found is None:
        return "variable"
    kind, thing = found
    if kind == "def":
        return "function"
    if kind == "class":
        return "class"
    if kind == "tree":
        return "namespace"
    return _kind_of(thing) if kind == "object" else "variable"


def _members(program, found):
    """``name -> kind`` of what stands after a dot. Reads dictionaries only: no code of the user's
    runs."""
    kind, thing = found
    members = {}
    if kind == "tree":
        inside = _top_level(thing)
        return {name: _kind_of_found(inside.names_in_module(name)) for name in inside.names}
    if kind == "class":
        for node in ast.walk(thing):
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                members[node.name] = "method"
            elif isinstance(node, ast.Attribute) and isinstance(node.ctx, ast.Store):
                members.setdefault(node.attr, "property")
        return members
    if kind == "def":
        return {}
    if kind == "instance":
        spaces = [vars(base) for base in thing.__mro__]
    elif isinstance(thing, types.ModuleType):
        spaces = [vars(thing)]
    else:
        own = getattr(type(thing), "__dict__", {}).get("__dict__")
        spaces = [vars(thing)] if own is not None or isinstance(thing, type) else []
        bases = thing.__mro__ if isinstance(thing, type) else type(thing).__mro__
        spaces += [vars(base) for base in bases]
    for space in spaces:
        for name, value in list(space.items()):
            if isinstance(name, str):
                members.setdefault(name, _kind_of(value))
    return members


def complete(source, at, files, namespace):
    """``{"prefix", "items": [{"name", "kind"}]}`` for the cursor at character ``at``."""
    nothing = {"prefix": "", "items": []}
    if len(source) > MAX_SOURCE or not 0 <= at <= len(source):
        return nothing
    before = source[:at]
    line = before.count("\n")
    typed = _BEFORE.search(before[before.rfind("\n") + 1 :])
    if typed is None:
        return nothing
    chain, prefix = typed.group(1), typed.group(2) or ""
    program = _Program(_parse(source, line), files, namespace)
    if chain is None:
        if not prefix:
            return nothing
        groups = [
            {name: _kind_of_found(program.lookup(name)) for name in program.names},
            {name: _kind_of(value) for name, value in namespace.items()},
            {name: _kind_of(value) for name, value in vars(builtins).items()},
            {name: "keyword" for name in keyword.kwlist},
        ]
    else:
        found = program.resolve(chain)
        groups = [_members(program, found)] if found else []
    items, seen = [], set()
    wanted = prefix.casefold()
    for group in groups:
        for name in sorted(group, key=str.casefold):
            private = name.startswith("_") and not prefix.startswith("_")
            if name not in seen and not private and name.casefold().startswith(wanted):
                seen.add(name)
                items.append({"name": name, "kind": group[name]})
    # The word as typed, alone, is nothing to offer.
    if [item["name"] for item in items] == [prefix]:
        items = []
    return {"prefix": prefix, "items": items[:MAX_ITEMS]}


def _first_line(text):
    return text.strip().split("\n")[0].strip()[:200] if isinstance(text, str) else ""


def _of_def(name, node, skip_first):
    arguments = ast.unparse(node.args)
    if skip_first:
        arguments = ", ".join(part for number, part in enumerate(arguments.split(", ")) if number)
    return {"label": f"{name}({arguments})", "doc": _first_line(ast.get_docstring(node))}


def signature(source, paren, files, namespace):
    """``{"label", "doc"}`` of what is called by the ``(`` at character ``paren``; the label is
    ``None`` when that is not known."""
    nothing = {"label": None, "doc": ""}
    if len(source) > MAX_SOURCE or not 0 <= paren < len(source) or source[paren] != "(":
        return nothing
    before = source[:paren]
    line = before.count("\n")
    callee = _CALLEE.search(before[before.rfind("\n") + 1 :])
    if callee is None:
        return nothing
    chain = "".join(callee.group(1).split())
    # "def name(" declares, it does not call.
    if re.search(r"\b(def|class)\s+$", before[: before.rfind(callee.group(1))]):
        return nothing
    program = _Program(_parse(source, line), files, namespace)
    found = program.resolve(chain)
    if found is None:
        return nothing
    name = chain.split(".")[-1]
    kind, thing = found
    if kind == "def":
        method = "." in chain and bool(thing.args.args) and thing.args.args[0].arg in ("self", "cls")
        return _of_def(name, thing, method)
    if kind == "class":
        for node in thing.body:
            if isinstance(node, ast.FunctionDef) and node.name == "__init__":
                result = _of_def(name, node, True)
                return {"label": result["label"], "doc": _first_line(ast.get_docstring(thing))}
        return {"label": f"{name}()", "doc": _first_line(ast.get_docstring(thing))}
    if kind != "object" or not (inspect.isroutine(thing) or isinstance(thing, type)):
        return nothing
    doc = _first_line(getattr(thing, "__doc__", None))
    try:
        text = str(inspect.signature(thing))
    except (TypeError, ValueError):
        # Some built-ins have no signature, but their documentation starts with one.
        return {"label": doc if doc.startswith(f"{name}(") else f"{name}(…)", "doc": "" if doc.startswith(name) else doc}
    except Exception:  # a signature of the user's own making
        return nothing
    # A method taken from its class still asks for the object before the dot.
    if "." in chain and inspect.isroutine(thing):
        text = re.sub(r"^\((self|cls)(, (/, )?|(?=\)))", "(", text)
        text = text.replace("(/)", "()").replace("(/, ", "(")
    return {"label": f"{name}{text}", "doc": doc}


def check(source, filename, files):
    """Warnings about a program before it runs: ``[{"line", "key", "subject"}]``, by line.

    Only what is very likely a mistake. A program that does not compile gives none: running it
    reports the error.
    """
    if len(source) > MAX_SOURCE:
        return []
    try:
        tree = ast.parse(source)
        warnings = _check(tree, filename, files)
    except (SyntaxError, ValueError, RecursionError, MemoryError):
        return []
    return sorted(warnings, key=lambda warning: warning["line"])[:MAX_WARNINGS]


def _bound(tree):
    """Every name the program gives a value anywhere."""
    names = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Name) and not isinstance(node.ctx, ast.Load):
            names.add(node.id)
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            names.add(node.name)
        elif isinstance(node, ast.arg):
            names.add(node.arg)
        elif isinstance(node, (ast.Import, ast.ImportFrom)):
            names.update(alias.asname or alias.name.split(".")[0] for alias in node.names)
        elif isinstance(node, (ast.Global, ast.Nonlocal)):
            names.update(node.names)
        elif isinstance(node, (ast.ExceptHandler, ast.MatchAs, ast.MatchStar)) and node.name:
            names.add(node.name)
        elif isinstance(node, ast.MatchMapping) and node.rest:
            names.add(node.rest)
        elif type(node).__name__ in ("TypeVar", "ParamSpec", "TypeVarTuple"):
            names.add(node.name)
    return names


def _check(tree, filename, files):
    warnings, told = [], set()

    def warn(node, key, subject=None):
        if (key, subject) not in told:
            told.add((key, subject))
            warnings.append({"line": node.lineno, "key": key, "subject": subject})

    bound = _bound(tree)
    nodes = list(ast.walk(tree))
    # With these a name can appear that the source does not show.
    unseen = any(
        isinstance(node, ast.ImportFrom) and any(alias.name == "*" for alias in node.names)
        or isinstance(node, ast.Name) and node.id in ("exec", "eval", "globals", "locals", "vars", "__builtins__")
        for node in nodes
    )
    modules = {
        alias.asname or alias.name: alias.name
        for node in nodes if isinstance(node, ast.Import) for alias in node.names
    }
    functions = {node.name for node in nodes if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))}
    own = _Program(ast.Module(body=[], type_ignores=[]), files, {})
    stem = filename.rsplit("/", 1)[-1].removesuffix(".py")

    for node in sorted(nodes, key=lambda node: (getattr(node, "lineno", 0), getattr(node, "col_offset", 0))):
        if isinstance(node, ast.Name):
            if isinstance(node.ctx, ast.Load):
                known = node.id in bound or hasattr(builtins, node.id) or node.id.startswith("__")
                if not known and not unseen:
                    warn(node, NEVER_DEFINED, node.id)
            elif node.id in _OFTEN_HIDDEN and isinstance(node.ctx, ast.Store):
                warn(node, HIDES_BUILTIN, node.id)
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            # A method of that name hides nothing.
            if node.name in _OFTEN_HIDDEN and node in tree.body:
                warn(node, HIDES_BUILTIN, node.name)
        elif isinstance(node, ast.arg) and node.arg in _OFTEN_HIDDEN:
            warn(node, HIDES_BUILTIN, node.arg)
        elif isinstance(node, ast.Expr):
            value = node.value
            if isinstance(value, ast.Compare) and len(value.ops) == 1 and isinstance(value.ops[0], ast.Eq):
                warn(node, ONLY_COMPARES)
            elif isinstance(value, ast.Name):
                if value.id in functions or value.id not in bound and callable(getattr(builtins, value.id, None)):
                    warn(node, NOT_CALLED, value.id)
            elif isinstance(value, ast.Attribute) and isinstance(value.value, ast.Name):
                module = modules.get(value.value.id)
                found = own.module(module)[0] if module else None
                if found is not None and inspect.isroutine(inspect.getattr_static(found, value.attr, None)):
                    warn(node, NOT_CALLED, f"{value.value.id}.{value.attr}")
        elif isinstance(node, (ast.Import, ast.ImportFrom)):
            imported = [alias.name for alias in node.names] if isinstance(node, ast.Import) else [node.module or ""]
            if stem in sys.stdlib_module_names and stem in (name.split(".")[0] for name in imported):
                warn(node, SHADOWED, filename)
    return warnings
