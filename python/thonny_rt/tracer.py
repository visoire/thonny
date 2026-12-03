# SPDX-License-Identifier: MIT
"""Statement and expression stepping.

Derived from ``NiceTracer`` in Thonny 5.0.1 (``thonny/plugins/cpython_backend/cp_tracers.py``)
and ``get_last_child`` in ``thonny/ast_utils.py``.
Copyright (c) 2026 Aivar Annamaa. MIT License, see ``NOTICE`` and ``LICENSE-MIT``.

The program's syntax tree gets calls to empty marker functions around every statement and
expression, and is compiled with its original positions. ``sys.settrace`` sees each marker call
and turns it into a state, which is sent to the IDE; the program then waits for ``debug_next``.

Differences from Thonny:

* Which states to *show* for step over, out, back and so on is decided by the Rust core
  (``thonny-debugger``). This module only reports states, one at a time.
* Positions come from CPython's own ``ast`` (``end_lineno``), so ``asttokens`` is not needed.
* Docstrings are not instrumented, so ``__doc__`` keeps working; annotations are left alone.
* Statements inside ``match`` cases are stepped through; slices are not wrapped.
* The main program and the user's own modules (``.py`` files beside it) are instrumented; the
  standard library and installed packages run without stepping. Packages (folders) are not looked
  into, as the IDE has no folders.
"""

import ast
import builtins
import inspect
import os
import sys
from importlib.machinery import PathFinder, SourceFileLoader
from importlib.util import decode_source

from .values import export_value, export_variables

BEFORE_STATEMENT = "_thonny_hidden_before_stmt"
BEFORE_EXPRESSION = "_thonny_hidden_before_expr"
AFTER_STATEMENT = "_thonny_hidden_after_stmt"
AFTER_EXPRESSION = "_thonny_hidden_after_expr"

_MARKERS = {
    BEFORE_STATEMENT: "before_statement",
    AFTER_STATEMENT: "after_statement",
    BEFORE_EXPRESSION: "before_expression",
    AFTER_EXPRESSION: "after_expression",
}

_COMPREHENSION_FRAMES = ("<listcomp>", "<setcomp>", "<dictcomp>")
_RESUMABLE = inspect.CO_GENERATOR | inspect.CO_COROUTINE | inspect.CO_ASYNC_GENERATOR
_FOR_VARIABLE = "__for_loop_var"


class StopRequested(BaseException):
    """The IDE asked to abandon the program."""


class _Frame:
    """What is known about one active call, beyond the real frame object."""

    def __init__(self, system_frame, serial):
        self.system_frame = system_frame
        self.serial = serial
        self.event = "call"
        self.node = None
        self.focus = None
        self.current_statement = None
        self.current_root_expression = None
        self.current_evaluations = []
        self.exported = None


class _SteppingFinder:
    """Imports modules that lie in ``folder`` instrumented, so they can be stepped through."""

    def __init__(self, tracer, folder):
        self._tracer = tracer
        self._folder = folder

    def find_spec(self, fullname, path=None, target=None):
        if path is not None:  # inside a package, and the IDE has no folders
            return None
        spec = PathFinder.find_spec(fullname)
        origin = spec.origin if spec is not None else None
        if not origin or not origin.endswith(".py") or os.path.dirname(origin) != self._folder:
            return None
        spec.loader = _SteppingLoader(fullname, origin, self._tracer)
        return spec

    def install(self):
        # Just before the finder of files, so that built-in modules still come first.
        at = sys.meta_path.index(PathFinder) if PathFinder in sys.meta_path else len(sys.meta_path)
        sys.meta_path.insert(at, self)

    def remove(self):
        if self in sys.meta_path:
            sys.meta_path.remove(self)


class _SteppingLoader(SourceFileLoader):
    def __init__(self, fullname, path, tracer):
        super().__init__(fullname, path)
        self._tracer = tracer

    def get_code(self, fullname):
        """Compiled from the instrumented tree; never read from or written to a cache."""
        path = self.get_filename(fullname)
        return self._tracer.compile_module(decode_source(self.get_data(path)), path)


class NiceTracer:
    def __init__(self, channel, send, flush, filename, folder=None):
        self._channel = channel
        self._send = send
        self._flush = flush
        self._filename = filename
        # How compiled code names the files stepped through, and how the IDE names them.
        self._names = {filename: filename}
        self._folder = folder
        self._nodes = {}
        self._stack = []
        self._calls = 0
        # Suspended generators and coroutines, so a resumed one keeps its serial and expression.
        self._suspended = {}
        self._fresh_exception = None
        self._last_state_key = None

    def run(self, source, namespace):
        """Runs ``source`` in ``namespace``. Errors of the program propagate to the caller."""
        root = self.prepare(source, self._filename)
        code = compile(root, self._filename, "exec")
        for name in _MARKERS:
            setattr(builtins, name, getattr(self, name))
        finder = _SteppingFinder(self, self._folder) if self._folder else None
        previous = sys.gettrace()
        try:
            if finder:
                finder.install()
            sys.settrace(self._trace)
            exec(code, namespace)
        finally:
            sys.settrace(previous)
            if finder:
                finder.remove()

    def compile_module(self, source, path):
        """The code of one of the user's modules, ready to be stepped through."""
        code = compile(self.prepare(source, path), path, "exec", dont_inherit=True)
        self._names[path] = os.path.basename(path)
        return code

    def prepare(self, source, filename):
        """The instrumented syntax tree."""
        root = ast.parse(source, filename, "exec")
        _tag_nodes(root)
        self._insert_expression_markers(root)
        self._insert_statement_markers(root)
        self._insert_for_target_markers(root)
        return root

    # -- the markers. Only their being called matters. ---------------------

    def _thonny_hidden_before_stmt(self, node_id):
        return None

    def _thonny_hidden_after_stmt(self, node_id):
        return None

    def _thonny_hidden_before_expr(self, node_id):
        return node_id

    def _thonny_hidden_after_expr(self, node_id, value):
        return value

    # -- tracing -----------------------------------------------------------

    def _trace(self, frame, event, arg):
        try:
            return self._handle_trace(frame, event, arg)
        except StopRequested:
            # Raising from a trace function switches tracing off and unwinds the program.
            raise
        except BaseException as error:  # a bug here must not look like one in the program
            sys.settrace(None)
            self._send("error", message=f"the debugger failed and was switched off: {error!r}")
            return None

    def _is_interesting(self, frame):
        code = frame.f_code
        return code.co_filename in self._names and code.co_name not in _COMPREHENSION_FRAMES

    def _handle_trace(self, frame, event, arg):
        name = frame.f_code.co_name
        if event == "call" and name in _MARKERS:
            self._fresh_exception = None
            args = frame.f_locals
            node = self._nodes.get(args.get("node_id"))
            if node is None or frame.f_back is None:
                return None
            values = {"value": args["value"]} if "value" in args else {}
            step_event = _MARKERS[name]
            if "call_function" not in node.tags:
                self._report(frame.f_back, step_event, values, node)
            self._report_again(frame.f_back, step_event, values, node)
            return None

        if event == "call":
            if not self._is_interesting(frame):
                return None
            self._fresh_exception = None
            known = self._suspended.get(frame)
            if known is None:
                self._calls += 1
                known = _Frame(frame, self._calls)
                if frame.f_code.co_flags & _RESUMABLE:
                    self._suspended[frame] = known
            self._stack.append(known)
        elif event == "exception":
            self._on_exception(frame, arg)
        elif event == "return":
            self._fresh_exception = None
            if self._stack and self._stack[-1].system_frame is frame:
                self._stack.pop()
                if not self._stack:
                    sys.settrace(None)
        else:
            self._fresh_exception = None
        return self._trace

    def _on_exception(self, frame, arg):
        """Shows the state that never got its "after" event."""
        if issubclass(arg[0], (StopIteration, StopAsyncIteration, StopRequested)):
            return
        self._fresh_exception = arg
        if not self._stack:
            return
        top = self._stack[-1]
        if top.system_frame is not frame or top.node is None or not top.event.startswith("before_"):
            return
        after = top.event.replace("before_", "after_").replace("_again", "")
        self._report(frame, after, {}, top.node)

    def _report_again(self, frame, event, values, node):
        """After the last part of something, report being just about to apply the whole."""
        if event != "after_expression":
            return
        value = values.get("value")
        last = (
            "last_child" in node.tags
            or ("or_arg" in node.tags and _is_true(value))
            or ("and_arg" in node.tags and not _is_true(value))
        )
        if not last:
            return
        parent = node.parent_node
        if "skip_after_statement_again" in parent.tags or "skip_after_expression_again" in parent.tags:
            return
        again = "before_expression_again" if "child_of_expression" in node.tags else "before_statement_again"
        self._report(frame, again, {}, parent)

    def _report(self, frame, event, values, node):
        if not self._stack:
            return
        current = self._stack[-1]
        if current.system_frame is not frame:
            return
        previous_key = self._last_state_key
        previous_event = current.event
        previous_root = current.current_root_expression

        focus = _range_of(node)
        current.event = event
        current.node = node
        current.focus = focus

        if "statement" in event:
            current.current_statement = focus
            if event != "before_statement_again":
                current.current_root_expression = None
                current.current_evaluations = []
        else:
            # The statement may be a loop test being evaluated again.
            if hasattr(node, "parent_statement_focus"):
                current.current_statement = node.parent_statement_focus
            if event == "before_expression" and (
                previous_key is None
                or previous_key[0] != current.serial
                or "statement" in previous_event
                or (previous_root is not None and not _contains(previous_root, focus))
            ):
                current.current_root_expression = focus
                current.current_evaluations = []
            if event == "after_expression" and "value" in values:
                current.current_evaluations = current.current_evaluations + [
                    {"range": focus, "value": export_value(values["value"])}
                ]

        exception = self._fresh_exception
        # Variables cannot have changed before something happens, or after a node that only reads.
        share = (
            previous_key == (current.serial, id(exception))
            and ("before" in event or "skipexport" in node.tags)
            and all(item.exported is not None for item in self._stack)
        )
        if not share:
            for item in self._stack:
                item.exported = _export_scope(item.system_frame)
        self._last_state_key = (current.serial, id(exception))

        state = {
            "stack": [self._export_frame(item) for item in self._stack],
            "visible": f"skip_{event}" not in node.tags,
            "exception": self._export_exception(exception),
        }
        self._flush()
        self._send("debug", **state)
        self._wait()

    def _wait(self):
        while True:
            kind = self._channel.receive().get("type")
            if kind == "debug_next":
                return
            if kind == "debug_stop":
                raise StopRequested()

    def _export_frame(self, item):
        code = item.system_frame.f_code
        local_variables, global_variables = item.exported
        return {
            "id": item.serial,
            "code_name": code.co_name,
            "filename": self._names.get(code.co_filename, code.co_filename),
            "first_line": max(code.co_firstlineno, 1),
            # A caller that has not reported anything yet cannot happen, but must not crash.
            "event": item.event if item.event != "call" else "before_statement",
            "focus": item.focus or _whole_line(code),
            "current_statement": item.current_statement,
            "root_expression": item.current_root_expression,
            "evaluations": item.current_evaluations,
            "locals": local_variables,
            "globals": global_variables,
        }

    def _export_exception(self, exception):
        if exception is None:
            return None
        kind, value, trace = exception
        line, filename = None, None
        while trace is not None:
            name = self._names.get(trace.tb_frame.f_code.co_filename)
            if name is not None:
                line, filename = trace.tb_lineno, name
            trace = trace.tb_next
        try:
            message = str(value)
        except BaseException:
            message = "<str() failed>"
        return {
            "type_name": kind.__name__,
            "message": message,
            "line": line,
            "filename": filename,
            "traceback": f"{kind.__name__}: {message}\n",
        }

    # -- instrumentation ---------------------------------------------------

    def _marker_call(self, node, name):
        self._nodes[id(node)] = node
        call = ast.Call(func=ast.Name(id=name, ctx=ast.Load()), args=[ast.Constant(id(node))], keywords=[])
        ast.copy_location(call, node)
        return call

    def _statement_marker(self, node, name):
        statement = ast.Expr(value=self._marker_call(node, name))
        ast.copy_location(statement, node)
        ast.fix_missing_locations(statement)
        return statement

    def _insert_statement_markers(self, root):
        for _, value in ast.iter_fields(root):
            if isinstance(value, ast.AST):
                self._insert_statement_markers(value)
            elif isinstance(value, list):
                new_list = []
                for node in value:
                    instrument = _is_instrumented_statement(node)
                    if instrument:
                        new_list.append(self._statement_marker(node, BEFORE_STATEMENT))
                    if isinstance(node, ast.AST) and (instrument or not isinstance(node, ast.stmt)):
                        # Handlers and match cases hold statements without being one.
                        if not isinstance(node, ast.expr):
                            self._insert_statement_markers(node)
                    new_list.append(node)
                    if instrument and "skipexport" not in node.tags:
                        new_list.append(self._statement_marker(node, AFTER_STATEMENT))
                value[:] = new_list

    def _insert_expression_markers(self, root):
        tracer = self

        class Visitor(ast.NodeTransformer):
            def generic_visit(self, node):
                if isinstance(node, ast.pattern):
                    return node
                if isinstance(node, ast.arg):
                    return node
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                    returns, node.returns = node.returns, None
                    super().generic_visit(node)
                    node.returns = returns
                    return node
                if isinstance(node, ast.AnnAssign):
                    node.target = self.visit(node.target)
                    if node.value is not None:
                        node.value = self.visit(node.value)
                    return node
                if not isinstance(node, ast.expr):
                    return super().generic_visit(node)
                if isinstance(node, (ast.Starred, ast.Slice)) or _is_slice_tuple(node):
                    # These are not allowed as call arguments; instrument what is inside.
                    return super().generic_visit(node)
                if not _is_instrumented_expression(node):
                    return node

                before = tracer._marker_call(node, BEFORE_EXPRESSION)
                inner = node if "ignore_children" in node.tags else super().generic_visit(node)
                after = ast.Call(func=ast.Name(id=AFTER_EXPRESSION, ctx=ast.Load()), args=[before, inner], keywords=[])
                ast.copy_location(after, node)
                ast.fix_missing_locations(after)
                return after

        Visitor().visit(root)

    def _insert_for_target_markers(self, root):
        """Makes the assignment to a ``for`` variable visible."""
        for node in ast.walk(root):
            if not isinstance(node, ast.For):
                continue
            target = node.target
            node.target = ast.Name(_FOR_VARIABLE, ast.Store())
            ast.copy_location(node.target, target)

            load = ast.Name(_FOR_VARIABLE, ast.Load())
            load.tags = {"skip_before_expression", "skip_after_expression", "last_child"}
            ast.copy_location(load, node.iter)
            after = ast.Call(
                func=ast.Name(id=AFTER_EXPRESSION, ctx=ast.Load()),
                args=[self._marker_call(load, BEFORE_EXPRESSION), load],
                keywords=[],
            )
            ast.copy_location(after, node.iter)

            assign = ast.Assign(targets=[target], value=after)
            assign.lineno, assign.col_offset = target.lineno, target.col_offset
            assign.end_lineno, assign.end_col_offset = node.iter.end_lineno, node.iter.end_col_offset
            assign.tags = {"skip_before_statement"}  # "before_statement_again" shows it
            assign.parent_node = node
            load.parent_node = assign

            node.body[0:0] = [
                self._statement_marker(assign, BEFORE_STATEMENT),
                assign,
                self._statement_marker(assign, AFTER_STATEMENT),
            ]
            ast.fix_missing_locations(node)


def _export_scope(frame):
    module_globals = export_variables(frame.f_globals)
    local_variables = None if frame.f_locals is frame.f_globals else export_variables(frame.f_locals)
    return local_variables, module_globals


def _range_of(node):
    return {"line": node.lineno, "col": node.col_offset, "end_line": node.end_lineno, "end_col": node.end_col_offset}


def _whole_line(code):
    line = max(code.co_firstlineno, 1)
    return {"line": line, "col": 0, "end_line": line, "end_col": 0}


def _contains(outer, inner):
    return (outer["line"], outer["col"]) <= (inner["line"], inner["col"]) and (
        outer["end_line"],
        outer["end_col"],
    ) >= (inner["end_line"], inner["end_col"])


def _is_true(value):
    """The truth of an operand, without running a user's ``__bool__`` a second time."""
    if value is None or type(value) in (bool, int, float, complex, str, bytes, list, tuple, dict, set, frozenset):
        return bool(value)
    return True


def _is_slice_tuple(node):
    return isinstance(node, ast.Tuple) and any(isinstance(element, ast.Slice) for element in node.elts)


def _is_instrumented_expression(node):
    return (
        getattr(node, "end_lineno", None) is not None
        and "ignore" not in node.tags
        and isinstance(getattr(node, "ctx", ast.Load()), ast.Load)
        # Parts of comprehensions that run once per element are not stepped through (as Thonny).
        and not node.tags & {"ListComp.elt", "SetComp.elt", "DictComp.key", "DictComp.value", "comprehension.if"}
    )


def _is_instrumented_statement(node):
    return (
        isinstance(node, ast.stmt)
        and "ignore" not in node.tags
        # Nothing may come before "from __future__".
        and not (isinstance(node, ast.ImportFrom) and node.module == "__future__")
    )


def _last_child(node):
    """The part of ``node`` evaluated last, ``True`` if that varies, ``None`` if there is none."""

    def last(nodes):
        for item in reversed(nodes):
            if item is not None:
                return item.value if isinstance(item, ast.Starred) else item
        return None

    if isinstance(node, ast.Call):
        return last([keyword.value for keyword in node.keywords]) or last(node.args) or node.func
    if isinstance(node, ast.BoolOp):
        return last(node.values)
    if isinstance(node, ast.BinOp):
        return node.right
    if isinstance(node, ast.Compare):
        return last(node.comparators)
    if isinstance(node, ast.UnaryOp):
        return node.operand
    if isinstance(node, (ast.Tuple, ast.List, ast.Set)):
        return last(node.elts)
    if isinstance(node, ast.Dict):
        return last(node.values)
    if isinstance(node, (ast.Return, ast.Assign, ast.AugAssign, ast.Yield, ast.YieldFrom, ast.Expr)):
        return node.value
    if isinstance(node, ast.Delete):
        return last(node.targets)
    if isinstance(node, ast.Assert):
        return node.msg or node.test
    if isinstance(node, ast.Slice):
        return node.step or node.upper or node.lower
    if isinstance(node, ast.Subscript):
        # Exactly as Thonny 5.0.1, also on Python 3.9+: for a bare index such as xs[0] the
        # container counts as the last part, because the index has no parts of its own.
        return _last_child(node.slice) or node.value
    if isinstance(node, ast.Raise):
        return node.cause or node.exc
    if isinstance(node, (ast.For, ast.While, ast.If, ast.With)):
        return True
    return None


def _tag_nodes(root):
    """Marks what the instrumentation and the tracer need to know about each node."""
    for node in ast.walk(root):
        node.tags = set()

    def tag(node, name):
        node.tags.add(name)

    for node in ast.walk(root):
        if isinstance(node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            first = node.body[0] if node.body else None
            if (
                isinstance(first, ast.Expr)
                and isinstance(first.value, ast.Constant)
                and isinstance(first.value.value, str)
            ):
                tag(first, "ignore")
                tag(first.value, "ignore")

        if isinstance(node, ast.comprehension):
            for condition in node.ifs:
                tag(condition, "comprehension.if")
        if not isinstance(node, (ast.expr, ast.stmt)):
            continue

        child = _last_child(node)
        # A slice is not wrapped itself, so its last part would never report back.
        if isinstance(child, (ast.expr, ast.stmt)) and not isinstance(child, ast.Slice):
            child.parent_node = node
            tag(child, "last_child")
            tag(child, "child_of_expression" if isinstance(node, ast.expr) else "child_of_statement")

        if isinstance(node, ast.Call):
            tag(node.func, "call_function")
            node.func.parent_node = node
        if isinstance(node, ast.BoolOp):
            name = "or_arg" if isinstance(node.op, ast.Or) else "and_arg"
            for value in node.values:
                tag(value, name)
                value.parent_node = node
        if isinstance(node, ast.stmt):
            for child_node in ast.iter_child_nodes(node):
                child_node.parent_node = node
                child_node.parent_statement_focus = _range_of(node)

        # f-strings and t-strings are shown whole.
        if isinstance(node, ast.JoinedStr) or type(node).__name__ == "TemplateStr":
            tag(node, "ignore_children")
        if isinstance(
            node,
            (ast.List, ast.Tuple, ast.Set, ast.Dict, ast.Name, ast.Constant, ast.BinOp, ast.Attribute, ast.Subscript,
             ast.Compare, ast.If, ast.Return, ast.While, ast.Continue, ast.Break, ast.Pass, ast.For, ast.Try),
        ) or (isinstance(node, ast.Expr) and not isinstance(node.value, (ast.Yield, ast.YieldFrom))):
            tag(node, "skipexport")

        if isinstance(node, (ast.ListComp, ast.SetComp)):
            tag(node.elt, "ListComp.elt")
        if isinstance(node, ast.DictComp):
            tag(node.key, "DictComp.key")
            tag(node.value, "DictComp.value")
        if isinstance(node, (ast.ListComp, ast.SetComp, ast.DictComp)) and len(node.generators) > 1:
            tag(node, "ignore_children")

        if isinstance(node, ast.Assign):
            tag(node.value, "skip_after_expression")  # shown by "before_statement_again"
        if isinstance(node, (ast.Expr, ast.While, ast.For, ast.If, ast.Try, ast.With)):
            tag(node, "skip_after_statement_again")
