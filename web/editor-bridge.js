// SPDX-License-Identifier: MIT OR Apache-2.0
// The JavaScript between the app and CodeMirror. It only passes things on: what the editor shows
// and what a key means is decided in Rust (crates/web/src/codemirror.rs and thonny-app).
// Positions are offsets in UTF-16 units, as CodeMirror counts them.
// CodeMirror comes from tools/fetch_codemirror.py; web/sw.js lists the same files.

import {
    acceptCompletion,
    autocompletion,
    closeBrackets,
    closeBracketsKeymap,
    startCompletion,
} from "./vendor/codemirror/autocomplete.js";
import { defaultKeymap, history, historyKeymap, redo, selectAll, undo } from "./vendor/codemirror/commands.js";
import { python } from "./vendor/codemirror/lang-python.js";
import { bracketMatching, indentUnit } from "./vendor/codemirror/language.js";
import { Annotation, Compartment, EditorState, RangeSet, StateEffect, StateField } from "./vendor/codemirror/state.js";
import {
    Decoration,
    EditorView,
    GutterMarker,
    keymap,
    lineNumberMarkers,
    lineNumbers,
    showTooltip,
} from "./vendor/codemirror/view.js";

/**
 * One editor for the whole app. `classes` are the CSS classes of the colour kinds. The callbacks:
 * `changed(text)` after the user changed the text, `pressed(key)` for every key, `typed(name)` for
 * Enter, Tab and Shift-Tab (true when handled), `gutter(line)`, `focused()`, `moved(pos)` when
 * the caret or the text changed, and `completions(pos)`, which gives `null` or a promise of
 * `null` or `[from, name, ...]`.
 */
export function createEditor(classes, changed, pressed, typed, gutter, focused, moved, completions) {
    // The states of the files not on screen, so that each keeps its own undo history.
    const kept = new Map();
    let view = null;
    let file = null;

    // Marks a change the app made, which must not come back to it as the user's.
    const fromApp = Annotation.define();
    const settings = new Compartment();
    const language = python();

    const newBreakpoints = StateEffect.define();
    const breakpoint = new (class extends GutterMarker {
        elementClass = "cm-breakpoint";
    })();
    const breakpoints = StateField.define({
        create: () => RangeSet.empty,
        update(set, transaction) {
            set = set.map(transaction.changes);
            const doc = transaction.state.doc;
            for (const effect of transaction.effects) {
                if (effect.is(newBreakpoints)) {
                    const lines = Array.from(effect.value).filter((line) => line >= 1 && line <= doc.lines);
                    set = RangeSet.of(lines.map((line) => breakpoint.range(doc.line(line).from)), true);
                }
            }
            return set;
        },
        provide: (field) => lineNumberMarkers.from(field),
    });

    // A set of decorations that the app replaces as a whole.
    const layer = () => {
        const replace = StateEffect.define();
        const field = StateField.define({
            create: () => Decoration.none,
            update(set, transaction) {
                set = set.map(transaction.changes);
                for (const effect of transaction.effects) if (effect.is(replace)) set = effect.value;
                return set;
            },
            provide: (own) => EditorView.decorations.from(own),
        });
        return { replace, field };
    };
    const marked = layer();
    const coloured = layer();
    const named = layer();
    // In the order the app numbers them: a name like the one at the caret, a local variable.
    const nameMarks = ["cm-name-match", "cm-name-local"].map((name) => Decoration.mark({ class: name }));
    const colour = classes.map((name) => (name ? Decoration.mark({ class: name }) : null));

    // An element the app places at a position of the text.
    const floating = (above, placing) => {
        const replace = StateEffect.define();
        const field = StateField.define({
            create: () => null,
            update(shown, transaction) {
                if (shown && transaction.docChanged) shown = { ...shown, pos: transaction.changes.mapPos(shown.pos) };
                for (const effect of transaction.effects) {
                    if (!effect.is(replace)) continue;
                    const given = effect.value;
                    // CodeMirror keeps a tooltip while its `create` is the same, as when only its
                    // place moves; a new one would take away the element it shares with the old.
                    shown = given && { ...given, create: (view) => ({ dom: given.dom, ...placing(view) }) };
                }
                return shown;
            },
            provide: (own) =>
                showTooltip.from(own, (shown) => shown && { pos: shown.pos, above, create: shown.create }),
        });
        return { replace, field };
    };
    // The expression box lies over its line, starting where the expression does.
    const boxed = floating(false, (own) => ({ overlap: true, offset: { x: -3, y: -own.defaultLineHeight } }));
    const tipped = floating(true, () => ({}));

    // The names to offer come from the app; the list narrows as more of a name is typed.
    const offer = (context) =>
        completions(context.pos)?.then(
            (found) =>
                found && { from: found[0], options: found.slice(1).map((label) => ({ label })), validFor: /^\w*$/ },
        ) ?? null;

    const extensions = [
        EditorView.domEventHandlers({
            keydown: (event) => {
                pressed(event.key);
            },
            focus: () => {
                focused();
            },
        }),
        lineNumbers({
            domEventHandlers: {
                mousedown(own, block, event) {
                    // Not focusing the text: a tablet would open its keyboard.
                    event.preventDefault();
                    if (event.button === 0) gutter(own.state.doc.lineAt(block.from).number);
                    return true;
                },
            },
        }),
        breakpoints,
        // The later one wraps the earlier: the marked place goes around the colours, in one piece.
        coloured.field,
        named.field,
        marked.field,
        boxed.field,
        tipped.field,
        autocompletion({ override: [offer], activateOnTyping: false, icons: false }),
        history(),
        bracketMatching(),
        closeBrackets(),
        EditorState.tabSize.of(4),
        indentUnit.of("    "),
        keymap.of([
            // Only while the list of completions is open; Enter takes one too.
            { key: "Tab", run: acceptCompletion },
            { key: "Enter", run: () => typed("Enter"), shift: () => typed("Enter") },
            { key: "Tab", run: () => typed("Tab"), shift: () => typed("Shift-Tab") },
            ...closeBracketsKeymap,
            ...historyKeymap,
            ...defaultKeymap,
        ]),
        EditorView.updateListener.of((update) => {
            if (update.docChanged && !update.transactions.some((transaction) => transaction.annotation(fromApp))) {
                changed(update.state.doc.toString());
            }
            if (update.docChanged || update.selectionSet) moved(update.state.selection.main.head);
        }),
    ];

    const configured = (isPython, label, readOnly) => [
        isPython ? language : [],
        EditorState.readOnly.of(readOnly),
        // While read only a tap places the caret without opening the on-screen keyboard.
        EditorView.contentAttributes.of(
            readOnly ? { "aria-label": label, "aria-readonly": "true", inputmode: "none" } : { "aria-label": label },
        ),
    ];

    const send = (spec) => view?.dispatch(spec);

    return {
        mount(parent, key, text, isPython, label, readOnly) {
            const saved = kept.get(key);
            const same = saved?.state.doc.toString() === text;
            const state = same
                ? saved.state
                : EditorState.create({ doc: text, extensions: [extensions, settings.of([])] });
            view = new EditorView({ state, parent, scrollTo: same ? saved.scroll : undefined });
            file = key;
            this.configure(isPython, label, readOnly);
        },
        unmount(keep) {
            if (!view) return;
            if (keep) kept.set(file, { state: view.state, scroll: view.scrollSnapshot() });
            else kept.delete(file);
            view.destroy();
            view = null;
        },
        configure(isPython, label, readOnly) {
            send({ effects: settings.reconfigure(configured(isPython, label, readOnly)) });
        },
        text: () => view?.state.doc.toString(),
        selection: () => {
            const main = view?.state.selection.main;
            return main ? [main.from, main.to] : [0, 0];
        },
        // Replaces a range. With `from_app` the change is not reported back, and the caret stays.
        change(from, to, insert, selectFrom, selectTo, app) {
            send({
                changes: { from, to, insert },
                selection: app ? undefined : { anchor: selectFrom, head: selectTo },
                annotations: app ? fromApp.of(true) : [],
                scrollIntoView: !app,
                userEvent: "input",
            });
        },
        select(from, to) {
            send({
                selection: { anchor: from, head: to },
                effects: EditorView.scrollIntoView(from, { y: "center" }),
            });
            view?.focus();
        },
        reveal(pos) {
            send({ effects: EditorView.scrollIntoView(pos, { y: "nearest", yMargin: 40 }) });
        },
        focus: () => view?.focus(),
        undo: () => {
            if (view) undo(view);
        },
        redo: () => {
            if (view) redo(view);
        },
        selectAll: () => {
            if (!view) return;
            view.focus();
            selectAll(view);
        },
        breakpoints(lines) {
            send({ effects: newBreakpoints.of(lines) });
        },
        // `spans` holds from, to and colour kind, three numbers for each piece.
        colours(spans) {
            const ranges = [];
            for (let at = 0; at < spans.length; at += 3) {
                ranges.push(colour[spans[at + 2]].range(spans[at], spans[at + 1]));
            }
            send({ effects: coloured.replace.of(Decoration.set(ranges)) });
        },
        // As `colours`, with the kind of each mark.
        names(spans) {
            const ranges = [];
            for (let at = 0; at < spans.length; at += 3) {
                ranges.push(nameMarks[spans[at + 2]].range(spans[at], spans[at + 1]));
            }
            send({ effects: named.replace.of(Decoration.set(ranges, true)) });
        },
        mark(from, to, name) {
            const set =
                from < to
                    ? Decoration.set(Decoration.mark({ tagName: "mark", class: name }).range(from, to))
                    : Decoration.none;
            send({ effects: marked.replace.of(set) });
        },
        box(pos, dom) {
            send({ effects: boxed.replace.of(dom ? { pos, dom } : null) });
        },
        tip(pos, dom) {
            send({ effects: tipped.replace.of(dom ? { pos, dom } : null) });
        },
        suggest() {
            if (view) startCompletion(view);
        },
    };
}
