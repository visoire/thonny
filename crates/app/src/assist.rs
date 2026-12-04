//! Plain-language hints for the errors beginners meet. Written for this project from CPython's
//! messages. A hint is advice about where to look, not a diagnosis.

use thonny_protocol::SourceFile;

use crate::highlight::{TokenKind, tokens};

/// One hint. `{}` in the translated text stands for `subject`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// English text and translation key.
    pub key: &'static str,
    pub subject: Option<String>,
}

pub const COLON: &str = "A colon is missing at the end of the line, after if, else, for, while, def or class.";
pub const NEVER_CLOSED: &str =
    "A bracket was opened and never closed. Python may notice it only later, so look at the lines before too.";
pub const NO_OPENING: &str = "There is a closing bracket without a matching opening one.";
pub const OPEN_TEXT: &str = "A text has an opening quote but no closing one.";
pub const COMPARE: &str = "To compare two values use ==. A single = gives a name its value.";
pub const PRINT: &str = "print needs brackets: print(...).";
pub const SYNTAX: &str =
    "Python could not read this. Look for a missing bracket, quote, comma or colon, also on the line before.";
pub const NEEDS_BLOCK: &str = "The lines that belong to a line ending in a colon must be indented.";
pub const EXTRA_INDENT: &str = "This line is indented more than expected.";
pub const UNEVEN_INDENT: &str = "The indentation matches no earlier line. Use four spaces for each level.";
pub const TABS: &str = "Tabs and spaces are mixed. Use four spaces for each level.";
pub const DID_YOU_MEAN: &str = "Did you mean {}?";
pub const UNKNOWN_NAME: &str =
    "{} is not known here. Check the spelling, and define or import it before this line is reached.";
pub const LOCAL_NAME: &str =
    "{} is used in a function before it has a value there. A name assigned in a function belongs to that function.";
pub const TEXT_AND_NUMBER: &str =
    "Text and numbers cannot be combined directly. Use str() to make text, or int() or float() to make a number.";
pub const OPERANDS: &str = "These two kinds of values cannot be combined with this operator.";
pub const NOT_CALLABLE: &str =
    "Brackets follow something that is not a function. Does a variable have the name of a function?";
pub const IS_NONE: &str = "The value is None. Does the function that made it have a return line?";
pub const NOT_INDEXABLE: &str = "Only lists, texts, dictionaries and the like can be indexed with [ ].";
pub const NOT_ITERABLE: &str = "A loop needs something with several items. To count, use range().";
pub const ARGUMENTS: &str =
    "The function got another number of values than it expects. Compare the call with the def line.";
pub const WHOLE_NUMBER: &str = "A whole number is needed here. int() makes one.";
pub const NOT_A_NUMBER: &str = "The text is not a number, for example because input() got letters or nothing.";
pub const INDEX: &str = "There is no item at this position. The first index is 0, the last one is len() minus 1.";
pub const KEY: &str = "The dictionary has no such key. Test with in first, or use get().";
pub const ZERO: &str = "Something was divided by zero. Check the divisor before dividing.";
pub const SHADOWED: &str = "Your file {} has the same name as a module and hides it. Rename your file.";
pub const ATTRIBUTE: &str = "This value has no such attribute. Check the spelling and what kind of value it is.";
pub const NO_MODULE: &str =
    "There is no module {}. Only Python's standard library and your open files are available here.";
pub const NO_FILE: &str = "Python sees only the files that are open as tabs. Open the file or check its name.";
pub const RECURSION: &str = "A function keeps calling itself. It needs a case in which it stops.";
pub const END_OF_INPUT: &str = "input() asked for a line, but the input had ended.";

// What Python finds in a program before it runs (`python/thonny_rt/analysis.py`, which sends the
// English text); `SHADOWED` is one of these too.
pub const NEVER_DEFINED: &str = "{} is never given a value in this program. Check the spelling.";
pub const ONLY_COMPARES: &str = "This line compares with == and then does nothing. To give a name a value, use =.";
pub const NOT_CALLED: &str = "{} is named here but not called. To call it, add brackets: {}()";
pub const HIDES_BUILTIN: &str = "{} is also the name of a built-in. After this line the built-in is hidden.";

/// Every key, so that a test can check the translations.
pub const KEYS: &[&str] = &[
    COLON,
    NEVER_CLOSED,
    NO_OPENING,
    OPEN_TEXT,
    COMPARE,
    PRINT,
    SYNTAX,
    NEEDS_BLOCK,
    EXTRA_INDENT,
    UNEVEN_INDENT,
    TABS,
    DID_YOU_MEAN,
    UNKNOWN_NAME,
    LOCAL_NAME,
    TEXT_AND_NUMBER,
    OPERANDS,
    NOT_CALLABLE,
    IS_NONE,
    NOT_INDEXABLE,
    NOT_ITERABLE,
    ARGUMENTS,
    WHOLE_NUMBER,
    NOT_A_NUMBER,
    INDEX,
    KEY,
    ZERO,
    SHADOWED,
    ATTRIBUTE,
    NO_MODULE,
    NO_FILE,
    RECURSION,
    END_OF_INPUT,
    NEVER_DEFINED,
    ONLY_COMPARES,
    NOT_CALLED,
    HIDES_BUILTIN,
];

/// The first text between single quotes after `prefix`.
fn quoted<'a>(message: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = &message[message.find(prefix)? + prefix.len()..];
    let rest = &rest[rest.find('\'')? + 1..];
    rest.find('\'').map(|end| &rest[..end])
}

/// Hints for an exception, the most specific first. Empty when there is none.
pub fn explain(type_name: &str, message: &str, files: &[SourceFile]) -> Vec<Hint> {
    let has = |part: &str| message.contains(part);
    let hint = |key| vec![Hint { key, subject: None }];
    let about = |key, subject: &str| vec![Hint { key, subject: Some(subject.to_owned()) }];
    // The user's file that takes the place of module `name`.
    let shadow = |name: Option<&str>| {
        let wanted = format!("{}.py", name?);
        files.iter().any(|file| file.name == wanted).then(|| about(SHADOWED, &wanted))
    };

    match type_name {
        "SyntaxError" => hint(if has("expected ':'") {
            COLON
        } else if has("was never closed") {
            NEVER_CLOSED
        } else if has("unterminated") {
            OPEN_TEXT
        } else if has("unmatched") || has("does not match opening") {
            NO_OPENING
        } else if has("'=='") || has("cannot assign to") {
            COMPARE
        } else if has("Missing parentheses in call to 'print'") {
            PRINT
        } else {
            SYNTAX
        }),
        "IndentationError" => hint(if has("expected an indented block") {
            NEEDS_BLOCK
        } else if has("unexpected indent") {
            EXTRA_INDENT
        } else {
            UNEVEN_INDENT
        }),
        "TabError" => hint(TABS),
        "UnboundLocalError" => quoted(message, "variable").map_or_else(Vec::new, |name| about(LOCAL_NAME, name)),
        "NameError" => {
            let Some(name) = quoted(message, "name") else { return Vec::new() };
            let mut hints = similar(name, files).map_or_else(Vec::new, |found| about(DID_YOU_MEAN, &found));
            hints.extend(about(UNKNOWN_NAME, name));
            hints
        }
        "TypeError" => {
            let key = if has("can only concatenate str") || (has("unsupported operand") && has("'str'")) {
                TEXT_AND_NUMBER
            } else if has("unsupported operand") || has("not supported between") {
                OPERANDS
            } else if has("is not callable") {
                NOT_CALLABLE
            } else if has("'NoneType'") {
                IS_NONE
            } else if has("is not subscriptable") {
                NOT_INDEXABLE
            } else if has("is not iterable") {
                NOT_ITERABLE
            } else if has("positional argument") || has("keyword argument") {
                ARGUMENTS
            } else if has("cannot be interpreted as an integer") || has("indices must be integers") {
                WHOLE_NUMBER
            } else {
                return Vec::new();
            };
            hint(key)
        }
        "ValueError" if has("invalid literal for int()") || has("could not convert string to float") => {
            hint(NOT_A_NUMBER)
        }
        "IndexError" => hint(INDEX),
        "KeyError" => hint(KEY),
        "ZeroDivisionError" => hint(ZERO),
        "AttributeError" => shadow(quoted(message, "module"))
            .unwrap_or_else(|| hint(if has("'NoneType' object") { IS_NONE } else { ATTRIBUTE })),
        "ImportError" => shadow(quoted(message, "from")).unwrap_or_default(),
        "ModuleNotFoundError" => {
            quoted(message, "No module named").map_or_else(Vec::new, |name| about(NO_MODULE, name))
        }
        "FileNotFoundError" => hint(NO_FILE),
        "RecursionError" => hint(RECURSION),
        "EOFError" => hint(END_OF_INPUT),
        _ => Vec::new(),
    }
}

const COMMON_NAMES: &[&str] = &[
    "False",
    "None",
    "True",
    "abs",
    "bool",
    "dict",
    "enumerate",
    "float",
    "input",
    "int",
    "len",
    "list",
    "max",
    "min",
    "open",
    "print",
    "range",
    "round",
    "set",
    "sorted",
    "str",
    "sum",
    "tuple",
    "type",
    "zip",
];

/// A name from the program or the common built-ins that differs from `name` only a little.
fn similar(name: &str, files: &[SourceFile]) -> Option<String> {
    let allowed = if name.chars().count() <= 4 { 1 } else { 2 };
    let words = files.iter().filter(|file| file.name.ends_with(".py")).flat_map(|file| {
        tokens(&file.text)
            .into_iter()
            // Words in strings and comments are not names.
            .filter(|token| !matches!(token.kind, TokenKind::Text | TokenKind::Comment))
            .flat_map(|token| file.text[token.start..token.end].split(|c: char| !(c.is_alphanumeric() || c == '_')))
    });
    words
        .chain(COMMON_NAMES.iter().copied())
        .filter(|word| *word != name && word.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_'))
        .map(|word| (distance(&word.to_lowercase(), &name.to_lowercase()), word))
        // One-letter names are all "close" to each other.
        .filter(|(distance, word)| *distance <= allowed && *distance < word.chars().count().min(name.chars().count()))
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, word)| word.to_owned())
}

/// Edits between two words, counting two swapped neighbours as one.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 2 {
        return usize::MAX;
    }
    let mut table = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in table.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in table[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let change = table[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            let mut best = change.min(table[i - 1][j] + 1).min(table[i][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(table[i - 2][j - 2] + 1);
            }
            table[i][j] = best;
        }
    }
    table[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(type_name: &str, message: &str, files: &[(&str, &str)]) -> Vec<(&'static str, Option<String>)> {
        let files: Vec<_> = files.iter().map(|(name, text)| SourceFile::text(*name, *text)).collect();
        explain(type_name, message, &files).into_iter().map(|hint| (hint.key, hint.subject)).collect()
    }

    #[test]
    fn a_mistyped_name_is_suggested_but_not_from_text_or_comments() {
        let program = [("main.py", "anzahl = 3\n# anzal\nprint('anzah', anzhal)\n")];
        assert_eq!(
            keys("NameError", "name 'anzhal' is not defined", &program)[0],
            (DID_YOU_MEAN, Some("anzahl".into()))
        );
        assert_eq!(keys("NameError", "name 'pritn' is not defined", &[])[0], (DID_YOU_MEAN, Some("print".into())));
        assert_eq!(keys("NameError", "name 'q' is not defined", &program), [(UNKNOWN_NAME, Some("q".into()))]);
    }

    #[test]
    fn a_file_hiding_a_module_is_named() {
        let message = "partially initialized module 'random' has no attribute 'randint'";
        assert_eq!(keys("AttributeError", message, &[("random.py", "")]), [(SHADOWED, Some("random.py".into()))]);
        assert_eq!(keys("AttributeError", message, &[]), [(ATTRIBUTE, None)]);
    }

    #[test]
    fn python_sends_the_warnings_that_are_translated_here() {
        let python = include_str!("../../../python/thonny_rt/analysis.py");
        for key in [NEVER_DEFINED, ONLY_COMPARES, NOT_CALLED, HIDES_BUILTIN, SHADOWED] {
            assert!(python.contains(&format!("\"{key}\"")), "{key}");
        }
    }

    #[test]
    fn cpython_messages_get_their_hint() {
        for (type_name, message, key) in [
            ("SyntaxError", "expected ':'", COLON),
            ("SyntaxError", "'(' was never closed", NEVER_CLOSED),
            ("SyntaxError", "unterminated string literal (detected at line 1)", OPEN_TEXT),
            ("IndentationError", "expected an indented block after 'if' statement on line 1", NEEDS_BLOCK),
            ("TypeError", "can only concatenate str (not \"int\") to str", TEXT_AND_NUMBER),
            ("TypeError", "'NoneType' object is not subscriptable", IS_NONE),
            ("TypeError", "f() missing 1 required positional argument: 'x'", ARGUMENTS),
            ("ValueError", "invalid literal for int() with base 10: ''", NOT_A_NUMBER),
        ] {
            assert_eq!(keys(type_name, message, &[]), [(key, None)], "{message}");
        }
        assert_eq!(keys("ModuleNotFoundError", "No module named 'numpy'", &[]), [(NO_MODULE, Some("numpy".into()))]);
        assert!(keys("RuntimeError", "anything", &[]).is_empty());
        assert!(KEYS.iter().filter(|key| key.contains("{}")).count() >= 4);
    }
}
