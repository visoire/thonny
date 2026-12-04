//! Which names in a program mean the same thing, for the two highlights of the editor: all places
//! of the name at the caret, and the names that are local to a function.
//!
//! Thonny does the first with jedi and the second with parso (`plugins/highlight_names.py` and
//! `plugins/locals_marker.py`); this is an own, smaller reading of Python's scoping rules, without
//! types: attributes (the name after a dot) are never marked. It reads half-typed code and never
//! fails; at worst a mark is missing.

use std::collections::HashSet;
use std::ops::Range;

use crate::highlight::string_length;

/// Longer programs get no marks, so that typing in them stays quick.
const UP_TO_BYTES: usize = 100_000;
/// How deeply f-strings may lie in f-strings before their inside is left alone.
const NESTED_STRINGS: usize = 8;

const KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

/// Statements that end their header with a colon.
const HEADERS: &[&str] = &["class", "def", "elif", "else", "except", "finally", "for", "if", "try", "while", "with"];

/// Longest first, so that `**=` is not read as `*`, `*` and `=`.
const OPERATORS: &[&str] = &[
    "**=", "//=", ">>=", "<<=", "!=", "%=", "&=", "**", "*=", "+=", "-=", "->", "//", "/=", ":=", "<<", "<=", "==",
    ">=", ">>", "@=", "^=", "|=",
];
const AUGMENTED: &[&str] = &["**=", "//=", ">>=", "<<=", "%=", "&=", "*=", "+=", "-=", "/=", "@=", "^=", "|="];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Name,
    Keyword,
    Operator,
    Literal,
}

#[derive(Clone, Copy, Debug)]
struct Token<'a> {
    start: usize,
    text: &'a str,
    kind: Kind,
}

impl Token<'_> {
    fn is(&self, text: &str) -> bool {
        matches!(self.kind, Kind::Keyword | Kind::Operator) && self.text == text
    }

    fn opens(&self) -> bool {
        matches!(self.text, "(" | "[" | "{") && self.kind == Kind::Operator
    }

    fn closes(&self) -> bool {
        matches!(self.text, ")" | "]" | "}") && self.kind == Kind::Operator
    }
}

/// One logical line.
#[derive(Debug, Default)]
struct Line<'a> {
    indent: usize,
    tokens: Vec<Token<'a>>,
    /// The names inside f-strings, each with the place of its string among the tokens.
    inside: Vec<(usize, usize, &'a str)>,
}

fn name_length(rest: &str) -> usize {
    rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len())
}

/// Whether a string literal starting with `literal` has expressions in it.
fn is_formatted(literal: &str) -> bool {
    literal.chars().take_while(|c| *c != '"' && *c != '\'').any(|c| matches!(c, 'f' | 'F' | 't' | 'T'))
}

/// Collects the names used by the expressions in `source[from..to]`, the inside of an f-string.
fn names_in_string<'a>(source: &'a str, from: usize, to: usize, depth: usize, found: &mut Vec<(usize, &'a str)>) {
    let mut at = from;
    while at < to {
        let Some(rest) = source.get(at..to) else { return };
        if rest.starts_with("{{") || rest.starts_with("}}") {
            at += 2;
        } else if rest.starts_with('{') {
            at = names_in_field(source, at + 1, to, depth, found);
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
}

/// One `{...}` of an f-string, from after its brace. Returns where it ends.
fn names_in_field<'a>(
    source: &'a str,
    from: usize,
    to: usize,
    depth: usize,
    found: &mut Vec<(usize, &'a str)>,
) -> usize {
    let (mut at, mut open, mut after_dot) = (from, 0_usize, false);
    while at < to {
        let Some(rest) = source.get(at..to) else { return to };
        let Some(c) = rest.chars().next() else { return to };
        if let Some(length) = string_length(rest) {
            if is_formatted(rest) && depth < NESTED_STRINGS {
                names_in_string(source, at, at + length, depth + 1, found);
            }
            (at, after_dot) = (at + length.max(1), false);
        } else if c.is_alphabetic() || c == '_' {
            let length = name_length(rest);
            let word = &rest[..length];
            if !after_dot && !KEYWORDS.contains(&word) {
                found.push((at, word));
            }
            (at, after_dot) = (at + length, false);
        } else if c.is_ascii_digit() {
            at += name_length(rest);
        } else if open == 0 && c == '}' {
            return at + 1;
        } else if open == 0 && (c == ':' || (c == '!' && !rest.starts_with("!="))) {
            // The format, which may have fields of its own.
            let mut spec = at + 1;
            while spec < to {
                match source.get(spec..to).and_then(|rest| rest.chars().next()) {
                    Some('{') => spec = names_in_field(source, spec + 1, to, depth, found),
                    Some('}') => return spec + 1,
                    Some(c) => spec += c.len_utf8(),
                    None => break,
                }
            }
            return to;
        } else {
            match c {
                '(' | '[' | '{' => open += 1,
                ')' | ']' | '}' => open = open.saturating_sub(1),
                _ => {}
            }
            if !c.is_whitespace() {
                after_dot = c == '.';
            }
            at += c.len_utf8();
        }
    }
    to
}

fn logical_lines(source: &str) -> Vec<Line<'_>> {
    let mut lines = Vec::new();
    let mut line = Line::default();
    let (mut at, mut open, mut line_start) = (0, 0_usize, 0);
    while let Some(c) = source.get(at..).and_then(|rest| rest.chars().next()) {
        let rest = &source[at..];
        if c == '\n' {
            at += 1;
            line_start = at;
            // A bracket left open must not swallow the rest of a half-typed program.
            let next = &source[at..];
            let starts_anew = ["def ", "class ", "import "].iter().any(|word| next.starts_with(word));
            if (open == 0 || starts_anew) && !line.tokens.is_empty() {
                lines.push(std::mem::take(&mut line));
                open = 0;
            }
            continue;
        }
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        if c == '#' {
            at += rest.find('\n').unwrap_or(rest.len());
            continue;
        }
        if let Some(after) = rest.strip_prefix('\\') {
            let skipped = after.find('\n').filter(|end| after[..*end].trim().is_empty());
            at += skipped.map_or(1, |end| end + 2);
            continue;
        }
        if line.tokens.is_empty() {
            line.indent = source.get(line_start..at).map_or(0, |before| before.chars().count());
        }
        let (length, kind) = if let Some(length) = string_length(rest) {
            if is_formatted(rest) {
                let mut found = Vec::new();
                names_in_string(source, at, at + length, 0, &mut found);
                let place = line.tokens.len();
                line.inside.extend(found.into_iter().map(|(start, name)| (place, start, name)));
            }
            (length.max(1), Kind::Literal)
        } else if c.is_alphabetic() || c == '_' {
            let length = name_length(rest);
            let kind = if KEYWORDS.contains(&&rest[..length]) { Kind::Keyword } else { Kind::Name };
            (length, kind)
        } else if c.is_ascii_digit() {
            let length =
                rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '.')).unwrap_or(rest.len());
            (length, Kind::Literal)
        } else {
            let length = OPERATORS.iter().find(|operator| rest.starts_with(**operator)).map(|operator| operator.len());
            match c {
                '(' | '[' | '{' => open += 1,
                ')' | ']' | '}' => open = open.saturating_sub(1),
                _ => {}
            }
            (length.unwrap_or(c.len_utf8()), Kind::Operator)
        };
        line.tokens.push(Token { start: at, text: &source[at..at + length], kind });
        at += length;
    }
    if !line.tokens.is_empty() {
        lines.push(line);
    }
    lines
}

/// How many brackets are open around each token; a bracket counts as outside itself.
fn depths(tokens: &[Token]) -> Vec<usize> {
    let mut open = 0_usize;
    tokens
        .iter()
        .map(|token| {
            if token.closes() {
                open = open.saturating_sub(1);
            }
            let depth = open;
            if token.opens() {
                open += 1;
            }
            depth
        })
        .collect()
}

/// Where the statements of a line end: at `;`, and after the colon of a header.
fn statements(tokens: &[Token]) -> Vec<Range<usize>> {
    let depths = depths(tokens);
    let mut found = Vec::new();
    let mut from = 0;
    for (at, token) in tokens.iter().enumerate() {
        let header = tokens.get(from).is_some_and(|first| {
            HEADERS.iter().any(|word| first.is(word))
                || first.is("async")
                || (matches!(first.text, "match" | "case")
                    && tokens.get(from + 1).is_some_and(|next| !is_binding(next)))
        });
        if depths.get(at) == Some(&0) && (token.is(";") || (header && token.is(":"))) {
            found.push(from..at);
            from = at + 1;
        }
    }
    found.push(from..tokens.len());
    found.retain(|statement| !statement.is_empty());
    found
}

fn is_binding(token: &Token) -> bool {
    token.is("=") || token.is(".") || token.is(":=") || AUGMENTED.iter().any(|operator| token.is(operator))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeKind {
    Module,
    Function,
    Class,
    /// A comprehension or a lambda: only its own variables live in it.
    Inline,
}

#[derive(Debug)]
struct Scope<'a> {
    kind: ScopeKind,
    parent: usize,
    bound: HashSet<&'a str>,
    global: HashSet<&'a str>,
    nonlocal: HashSet<&'a str>,
}

#[derive(Clone, Copy, Debug)]
struct Occurrence<'a> {
    start: usize,
    name: &'a str,
    scope: usize,
}

struct Names<'a> {
    scopes: Vec<Scope<'a>>,
    found: Vec<Occurrence<'a>>,
}

impl<'a> Names<'a> {
    fn new_scope(&mut self, kind: ScopeKind, parent: usize) -> usize {
        self.scopes.push(Scope {
            kind,
            parent,
            bound: HashSet::new(),
            global: HashSet::new(),
            nonlocal: HashSet::new(),
        });
        self.scopes.len() - 1
    }

    fn add(&mut self, token: &Token<'a>, scope: usize, binds: bool) {
        if binds && let Some(own) = self.scopes.get_mut(scope) {
            own.bound.insert(token.text);
        }
        self.found.push(Occurrence { start: token.start, name: token.text, scope });
    }

    fn kind(&self, scope: usize) -> ScopeKind {
        self.scopes.get(scope).map_or(ScopeKind::Module, |scope| scope.kind)
    }

    fn parent(&self, scope: usize) -> usize {
        self.scopes.get(scope).map_or(0, |scope| scope.parent)
    }

    /// The scope a name used in `scope` is found in.
    fn resolve(&self, mut scope: usize, name: &str) -> usize {
        while let Some(own) = self.scopes.get(scope) {
            if scope == 0 || own.global.contains(name) {
                break;
            }
            if own.bound.contains(name) && !own.nonlocal.contains(name) {
                return scope;
            }
            scope = own.parent;
            // A function does not see the names of a class around it.
            while self.kind(scope) == ScopeKind::Class {
                scope = self.parent(scope);
            }
        }
        0
    }

    /// Whether a variable of `scope` belongs to a function.
    fn is_local(&self, mut scope: usize) -> bool {
        while self.kind(scope) == ScopeKind::Inline {
            scope = self.parent(scope);
        }
        self.kind(scope) == ScopeKind::Function
    }
}

/// One statement, with what is needed to look around in it.
struct Statement<'t, 'a> {
    tokens: &'t [Token<'a>],
    depth: Vec<usize>,
}

impl<'a> Statement<'_, 'a> {
    fn at(&self, at: usize) -> Option<&Token<'a>> {
        self.tokens.get(at)
    }

    fn is(&self, at: usize, text: &str) -> bool {
        self.at(at).is_some_and(|token| token.is(text))
    }

    fn before(&self, at: usize, text: &str) -> bool {
        at.checked_sub(1).is_some_and(|before| self.is(before, text))
    }

    /// The first token from `from` at bracket depth `depth` that `wanted` accepts. Stops where
    /// the brackets around `from` close.
    fn find(&self, from: usize, depth: usize, wanted: impl Fn(&Token) -> bool) -> Option<usize> {
        (from..self.tokens.len())
            .take_while(|at| self.depth.get(*at).is_some_and(|own| *own >= depth))
            .find(|at| self.depth.get(*at) == Some(&depth) && self.at(*at).is_some_and(&wanted))
    }

    /// The bracket that holds `at`.
    fn opener(&self, at: usize) -> Option<usize> {
        let depth = *self.depth.get(at)?;
        (0..at).rev().find(|before| self.depth.get(*before).is_some_and(|own| *own < depth))
    }

    /// Whether the bracket at `open` calls or subscripts what is before it.
    fn is_postfix(&self, open: usize) -> bool {
        open.checked_sub(1)
            .and_then(|before| self.at(before))
            .is_some_and(|before| matches!(before.kind, Kind::Name | Kind::Literal) || before.closes())
    }

    /// `name=value` in a call is not a variable of this program's scope.
    fn is_keyword_argument(&self, at: usize) -> bool {
        self.is(at + 1, "=")
            && self.opener(at).is_some_and(|open| self.is(open, "(") && self.is_postfix(open))
            && (self.before(at, "(") || self.before(at, ","))
    }

    /// Marks the names that an assignment to `range` would bind: not what is subscripted, called or
    /// has an attribute assigned.
    fn targets(&self, range: Range<usize>, bound: &mut HashSet<usize>) {
        'tokens: for at in range {
            if self.at(at).is_none_or(|token| token.kind != Kind::Name)
                || self.before(at, ".")
                || self.is(at + 1, ".")
                || self.is(at + 1, "(")
                || self.is(at + 1, "[")
            {
                continue;
            }
            let mut inner = at;
            while let Some(open) = self.opener(inner) {
                if self.is_postfix(open) || self.is(open, "{") {
                    continue 'tokens;
                }
                inner = open;
            }
            bound.insert(at);
        }
    }

    /// The tokens this statement assigns to.
    fn bound(&self) -> HashSet<usize> {
        let mut bound = HashSet::new();
        let first = usize::from(self.is(0, "async"));
        let end = self.tokens.len();
        if self.is(first, "for") {
            let to = self.find(first + 1, 0, |token| token.is("in")).unwrap_or(end);
            self.targets(first + 1..to, &mut bound);
        } else if self.is(first, "with") || self.is(first, "except") {
            for at in (first..end).filter(|at| self.is(*at, "as")) {
                let depth = self.depth.get(at).copied().unwrap_or_default();
                let to = self.find(at + 1, depth, |token| token.is(",")).unwrap_or(end);
                self.targets(at + 1..to, &mut bound);
            }
        } else if self.is(first, "del") {
            self.targets(first + 1..end, &mut bound);
        } else if self.at(first).is_some_and(|token| token.text == "case")
            && self.at(first + 1).is_some_and(|next| !is_binding(next))
        {
            // A bare name in a pattern captures.
            let guard = self.find(first + 1, 0, |token| token.is("if")).unwrap_or(end);
            for at in first + 1..guard {
                let captures = self.at(at).is_some_and(|token| token.kind == Kind::Name && token.text != "_");
                if captures && !self.before(at, ".") && ![".", "(", "="].iter().any(|next| self.is(at + 1, next)) {
                    bound.insert(at);
                }
            }
        } else if !HEADERS.iter().any(|word| self.is(first, word)) {
            let mut from = 0;
            let assign = self.find(0, 0, |token| token.is("="));
            let colon = self.find(0, 0, |token| token.is(":"));
            if let Some(colon) = colon.filter(|colon| assign.is_none_or(|assign| *colon < assign)) {
                self.targets(0..colon, &mut bound);
            } else if let Some(augmented) = self.find(0, 0, |token| AUGMENTED.iter().any(|operator| token.is(operator)))
            {
                self.targets(0..augmented, &mut bound);
            } else {
                while let Some(assign) = self.find(from, 0, |token| token.is("=")) {
                    self.targets(from..assign, &mut bound);
                    from = assign + 1;
                }
            }
        }
        bound
    }

    /// The comprehensions and lambdas: where each starts and ends, and the names of its own.
    fn inline(&self) -> Vec<(Range<usize>, HashSet<usize>)> {
        let end = self.tokens.len();
        let mut found: Vec<(Range<usize>, HashSet<usize>)> = Vec::new();
        for at in 0..end {
            let depth = self.depth.get(at).copied().unwrap_or_default();
            if self.is(at, "for") && depth > 0 {
                let Some(open) = self.opener(at) else { continue };
                let close = self.find(at, depth - 1, |token| token.closes()).unwrap_or(end);
                let to = self.find(at + 1, depth, |token| token.is("in")).unwrap_or(close);
                let mut own = HashSet::new();
                // The brackets around a target do not count against it.
                for target in at + 1..to {
                    let name = self.at(target).is_some_and(|token| token.kind == Kind::Name);
                    if name && !self.before(target, ".") && !self.is(target + 1, ".") && !self.is(target + 1, "[") {
                        own.insert(target);
                    }
                }
                match found.iter_mut().find(|(range, _)| range.start == open) {
                    Some((_, names)) => names.extend(own),
                    None => found.push((open..close, own)),
                }
            } else if self.is(at, "lambda") {
                let colon = self.find(at + 1, depth, |token| token.is(":")).unwrap_or(end);
                let body_end = self.find(colon, depth, |token| token.is(",")).unwrap_or_else(|| {
                    (colon..end).find(|later| self.depth.get(*later).is_some_and(|own| *own < depth)).unwrap_or(end)
                });
                let own = (at + 1..colon)
                    .filter(|param| {
                        self.at(*param).is_some_and(|token| token.kind == Kind::Name)
                            && ["lambda", ",", "*", "**"].iter().any(|text| self.before(*param, text))
                    })
                    .collect();
                found.push((at..body_end, own));
            }
        }
        // Outer before inner, so that each finds its parent made.
        found.sort_by_key(|(range, _)| (range.start, std::cmp::Reverse(range.end)));
        found
    }
}

fn walk(source: &str) -> Names<'_> {
    let mut names = Names { scopes: Vec::new(), found: Vec::new() };
    names.new_scope(ScopeKind::Module, 0);
    // The indentation of each `def` and `class` we are inside, with its scope.
    let mut around: Vec<(usize, usize)> = Vec::new();
    for line in logical_lines(source) {
        while around.last().is_some_and(|(indent, _)| *indent >= line.indent) {
            around.pop();
        }
        for range in statements(&line.tokens) {
            let current = around.last().map_or(0, |(_, scope)| *scope);
            let Some(tokens) = line.tokens.get(range.clone()) else { continue };
            let statement = Statement { tokens, depth: depths(tokens) };
            let inside = line
                .inside
                .iter()
                .filter(|(place, _, _)| range.contains(place))
                .map(|(place, start, name)| (place - range.start, *start, *name));
            if let Some(scope) = walk_statement(&mut names, &statement, current, inside) {
                around.push((line.indent, scope));
            }
        }
    }
    names
}

/// Records the names of one statement. Returns the scope that a `def` or `class` opens.
fn walk_statement<'a>(
    names: &mut Names<'a>,
    statement: &Statement<'_, 'a>,
    current: usize,
    inside: impl Iterator<Item = (usize, usize, &'a str)>,
) -> Option<usize> {
    let first = usize::from(statement.is(0, "async"));
    let end = statement.tokens.len();
    let name_at = |at: usize| statement.at(at).copied().filter(|token| token.kind == Kind::Name);

    if statement.is(first, "global") || statement.is(first, "nonlocal") {
        for token in (first + 1..end).filter_map(name_at) {
            if let Some(scope) = names.scopes.get_mut(current) {
                let declared = if statement.is(first, "global") { &mut scope.global } else { &mut scope.nonlocal };
                declared.insert(token.text);
            }
            names.add(&token, current, false);
        }
        return None;
    }
    if statement.is(first, "import") || statement.is(first, "from") {
        let import = (first..end).find(|at| statement.is(*at, "import"))?;
        let from = statement.is(first, "from");
        let mut part = Vec::new();
        for at in import + 1..=end {
            if at < end && !statement.is(at, ",") {
                if let Some(token) = name_at(at) {
                    part.push((token, statement.before(at, "as")));
                }
                continue;
            }
            // `a.b` binds `a`, `from m import x` binds `x`; `as` names what is bound instead.
            let bound = part.iter().find(|(_, renamed)| *renamed).or_else(|| part.first());
            if let Some((token, renamed)) = bound
                && (*renamed || !from || part.len() == 1)
            {
                names.add(token, current, true);
            }
            part.clear();
        }
        return None;
    }

    let mut opened = None;
    let mut bound = statement.bound();
    let mut parameters = HashSet::new();
    let mut skipped = HashSet::new();
    if statement.is(first, "def") || statement.is(first, "class") {
        if let Some(token) = name_at(first + 1) {
            names.add(&token, current, true);
            skipped.insert(first + 1);
        }
        if statement.is(first, "def") {
            let scope = names.new_scope(ScopeKind::Function, current);
            for at in first + 2..end {
                let starts = ["(", ",", "*", "**"].iter().any(|text| statement.before(at, text));
                if statement.depth.get(at) == Some(&1) && starts && name_at(at).is_some() {
                    parameters.insert(at);
                }
            }
            opened = Some(scope);
        } else {
            opened = Some(names.new_scope(ScopeKind::Class, current));
        }
    }

    let mut ranges: Vec<(Range<usize>, usize)> = Vec::new();
    for (range, own) in statement.inline() {
        let parent =
            ranges.iter().rev().find(|(outer, _)| outer.contains(&range.start)).map_or(current, |(_, scope)| *scope);
        let scope = names.new_scope(ScopeKind::Inline, parent);
        for at in own {
            if let (Some(token), Some(inline)) = (name_at(at), names.scopes.get_mut(scope)) {
                inline.bound.insert(token.text);
                bound.remove(&at);
            }
        }
        ranges.push((range, scope));
    }
    let scope_at =
        |at: usize| ranges.iter().rev().find(|(range, _)| range.contains(&at)).map_or(current, |(_, scope)| *scope);

    // `match` and `case` are words of the language only where they start such a header.
    let soft = statement.at(first).is_some_and(|token| matches!(token.text, "match" | "case"))
        && name_at(first + 1).map_or_else(|| statement.at(first + 1).is_some_and(|next| !is_binding(next)), |_| true);
    if soft {
        skipped.insert(first);
    }

    for at in 0..end {
        let Some(token) = name_at(at) else { continue };
        let keyword = statement.is_keyword_argument(at) && !parameters.contains(&at);
        if skipped.contains(&at) || statement.before(at, ".") || keyword {
            continue;
        }
        if let Some(function) = opened.filter(|_| parameters.contains(&at)) {
            names.add(&token, function, true);
        } else if statement.is(at + 1, ":=") {
            // The variable of `:=` belongs to the function around a comprehension.
            names.add(&token, current, true);
        } else if soft && token.text == "_" {
            continue;
        } else {
            names.add(&token, scope_at(at), bound.contains(&at));
        }
    }
    for (place, start, name) in inside {
        names.found.push(Occurrence { start, name, scope: scope_at(place) });
    }
    opened
}

/// All places of the variable or function at byte `at`, when there are at least two.
pub fn references(source: &str, at: usize) -> Vec<Range<usize>> {
    if source.len() > UP_TO_BYTES {
        return Vec::new();
    }
    let names = walk(source);
    let Some(here) = names.found.iter().find(|found| (found.start..=found.start + found.name.len()).contains(&at))
    else {
        return Vec::new();
    };
    let owner = names.resolve(here.scope, here.name);
    let mut places: Vec<Range<usize>> = names
        .found
        .iter()
        .filter(|found| found.name == here.name && names.resolve(found.scope, found.name) == owner)
        .map(|found| found.start..found.start + found.name.len())
        .collect();
    places.sort_by_key(|place| place.start);
    if places.len() > 1 { places } else { Vec::new() }
}

/// All places of the variables that are local to a function, in order.
pub fn locals(source: &str) -> Vec<Range<usize>> {
    if source.len() > UP_TO_BYTES {
        return Vec::new();
    }
    let names = walk(source);
    let mut places: Vec<Range<usize>> = names
        .found
        .iter()
        .filter(|found| names.is_local(names.resolve(found.scope, found.name)))
        .map(|found| found.start..found.start + found.name.len())
        .collect();
    places.sort_by_key(|place| place.start);
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `source` with the places in brackets: easier to read than numbers.
    fn marked(source: &str, places: &[Range<usize>]) -> String {
        let mut shown = source.to_owned();
        for place in places.iter().rev() {
            shown.insert(place.end, '>');
            shown.insert(place.start, '<');
        }
        shown
    }

    /// Marks the references of the name where `|` stands.
    fn at_caret(source: &str) -> String {
        let at = source.find('|').unwrap_or(0);
        let source = source.replacen('|', "", 1);
        marked(&source, &references(&source, at))
    }

    #[test]
    fn a_local_name_and_a_global_one_of_the_same_spelling_stay_apart() {
        let source = "x = 1\ndef f(x):\n    return x + 1\nprint(x, f(|x))\n";
        assert_eq!(at_caret(source), "<x> = 1\ndef f(x):\n    return x + 1\nprint(<x>, f(<x>))\n");
        let source = "x = 1\ndef f(x):\n    return |x + 1\nprint(x)\n";
        assert_eq!(at_caret(source), "x = 1\ndef f(<x>):\n    return <x> + 1\nprint(x)\n");
        let source = "x = 1\ndef f():\n    global x\n    |x = x + 1\n";
        assert_eq!(at_caret(source), "<x> = 1\ndef f():\n    global <x>\n    <x> = <x> + 1\n");
        let source = "def f():\n    n = 0\n    def g():\n        nonlocal n\n        |n += 1\n";
        assert_eq!(at_caret(source), "def f():\n    <n> = 0\n    def g():\n        nonlocal <n>\n        <n> += 1\n");
    }

    #[test]
    fn attributes_keywords_arguments_strings_and_comments_are_not_the_name() {
        let source = "|end = 1\nprint(end, end='end')  # end\na.end = end\n";
        assert_eq!(at_caret(source), "<end> = 1\nprint(<end>, end='end')  # end\na.end = <end>\n");
        let source = "|a = [0]\na[0] = 1\nb.a = 2\n";
        assert_eq!(at_caret(source), "<a> = [0]\n<a>[0] = 1\nb.a = 2\n");
        // Only once: nothing is marked.
        assert_eq!(at_caret("|lonely = 1\n"), "lonely = 1\n");
        assert_eq!(at_caret("x = '|x x'\n"), "x = 'x x'\n");
    }

    #[test]
    fn f_strings_comprehensions_lambdas_and_methods_follow_python() {
        let source = "w = 2\nprint(f'{|w:>{w}} {{w}} {o.w!r}')\n";
        assert_eq!(at_caret(source), "<w> = 2\nprint(f'{<w>:>{<w>}} {{w}} {o.w!r}')\n");
        let source = "i = 5\nsq = [i * i for |i in range(3)]\nprint(i)\n";
        assert_eq!(at_caret(source), "i = 5\nsq = [<i> * <i> for <i> in range(3)]\nprint(i)\n");
        let source = "v = 1\nsorted(a, key=lambda |v: -v)\nv\n";
        assert_eq!(at_caret(source), "v = 1\nsorted(a, key=lambda <v>: -<v>)\nv\n");
        let source = "name = 1\nclass A:\n    name = 2\n    def f(self):\n        return |name\n";
        assert_eq!(at_caret(source), "<name> = 1\nclass A:\n    name = 2\n    def f(self):\n        return <name>\n");
    }

    #[test]
    fn imports_loops_and_other_bindings_make_names_local() {
        let source = "g = 1\ndef f(a, *rest, b=g):\n    import os.path\n    from m import x as y\n    for i, (j, k) in a:\n        with open(i) as file: data = file\n    if (n := len(a)) > 1: pass\n    del b\n    c: int = j\n    obj.attr[k] += n\n    return os, y, data, c, g, rest\nz = 1\n";
        assert_eq!(
            marked(source, &locals(source)),
            "g = 1\ndef f(<a>, *<rest>, <b>=g):\n    import <os>.path\n    from m import x as <y>\n    for <i>, (<j>, <k>) in <a>:\n        with open(<i>) as <file>: <data> = <file>\n    if (<n> := len(<a>)) > 1: pass\n    del <b>\n    <c>: int = <j>\n    obj.attr[<k>] += <n>\n    return <os>, <y>, <data>, <c>, g, <rest>\nz = 1\n"
        );
    }

    #[test]
    fn match_patterns_capture_and_soft_keywords_stay_usable_as_names() {
        let source = "def f(p):\n    match = 1\n    match p:\n        case (0, y) if y: return y + match\n        case _: pass\n";
        assert_eq!(
            marked(source, &locals(source)),
            "def f(<p>):\n    <match> = 1\n    match <p>:\n        case (0, <y>) if <y>: return <y> + <match>\n        case _: pass\n"
        );
    }

    #[test]
    fn half_typed_code_never_fails() {
        let pieces = [
            "def",
            "def f(",
            "x = (",
            "f'{",
            "f'{x:{",
            "[a for",
            "lambda",
            "class",
            "from x import",
            "import",
            "'",
            "\\",
            "a.",
            "(((",
            ")))",
            "é = é +",
            "global",
            "with a as",
            "x: ",
            "for in",
            "case",
            "match x:",
        ];
        for first in pieces {
            for second in pieces {
                let source = format!("{first}\n{second} {first}");
                for place in locals(&source) {
                    assert!(source.get(place).is_some(), "{source:?}");
                }
                for at in 0..=source.len() {
                    for place in references(&source, at) {
                        assert!(source.get(place).is_some(), "{source:?}");
                    }
                }
            }
        }
    }
}
