use thonny_protocol::{Evaluation, StepEvent, ValueInfo};

use super::*;

const SOURCE: &str = "\
import math

@staticmethod
# between
def total(values,
          start=0):
    \"\"\"Adds up.
not indented
\"\"\"
    result = start
# at the margin
    for value in values:
        result += value

    return result

def one(): return 1
class Point:
    x = 0
key = sorted([], key=lambda item:
             item.x)
";

fn range(line: u32, col: u32, end_line: u32, end_col: u32) -> TextRange {
    TextRange { line, col, end_line, end_col }
}

fn frame(id: u64, code_name: &str, first_line: u32, local: bool) -> Frame {
    Frame {
        id,
        code_name: code_name.into(),
        filename: "main.py".into(),
        first_line,
        event: StepEvent::BeforeStatement,
        focus: range(first_line, 0, first_line, 0),
        current_statement: None,
        root_expression: None,
        evaluations: Vec::new(),
        locals: local.then(Vec::new),
        globals: Vec::new(),
    }
}

fn text(line: &CallLine) -> String {
    line.parts
        .iter()
        .map(|part| match part {
            Part::Code { text, focused: true, .. } => format!("<{text}>"),
            Part::Code { text, .. } => text.clone(),
            Part::Box(found) => format!("{{{}}}", found.text()),
        })
        .collect()
}

#[test]
fn a_definition_runs_to_the_next_line_that_is_not_indented_further() {
    // Decorator, a header over two lines, a string and a comment at the margin.
    assert_eq!(block(SOURCE, 3), Some((3, 15)));
    assert_eq!(block(SOURCE, 17), Some((17, 17)));
    assert_eq!(block(SOURCE, 18), Some((18, 19)));
    // A lambda: the statement around it.
    assert_eq!(block(SOURCE, 21), Some((20, 21)));
    assert_eq!(block(SOURCE, 99), None);
    assert_eq!(block(SOURCE, 0), None);
}

#[test]
fn the_view_shows_the_function_with_the_marked_statement() {
    let mut call = frame(2, "total", 3, true);
    call.focus = range(10, 4, 10, 18);
    let lines = call_lines(SOURCE, &call);
    assert_eq!((lines.first().map(|line| line.number), lines.last().map(|line| line.number)), (Some(3), Some(15)));
    assert_eq!(lines.len(), 13);
    let marked = lines.iter().find(|line| line.number == 10).map(text);
    assert_eq!(marked.as_deref(), Some("    <result = start>"));
    assert!(lines.iter().any(|line| {
        line.parts.iter().any(|part| matches!(part, Part::Code { kind: TokenKind::Keyword, text, .. } if text == "for"))
    }));
}

#[test]
fn the_expression_box_stands_in_place_of_its_source() {
    let source = "def f(n):\n    return (n +\n            1) * 2\n";
    let mut call = frame(2, "f", 1, true);
    // From the bracket on line 2 to the end of line 3.
    call.root_expression = Some(range(2, 11, 3, 18));
    call.focus = range(2, 12, 2, 13);
    call.event = StepEvent::AfterExpression;
    call.evaluations = vec![Evaluation {
        range: range(2, 12, 2, 13),
        value: ValueInfo { id: 1, type_name: "int".into(), repr: "4".into() },
    }];
    let lines = call_lines(source, &call);
    assert_eq!(lines.iter().map(|line| line.number).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(lines.get(1).map(text).as_deref(), Some("    return {(4 +\n            1) * 2}"));
}

#[test]
fn a_frame_that_does_not_fit_the_source_shows_nothing() {
    assert_eq!(call_lines("x = 1\n", &frame(2, "f", 7, true)), []);
}

#[test]
fn only_calls_get_a_view_of_their_own() {
    let module = frame(1, "<module>", 1, false);
    let outer = frame(2, "total", 3, true);
    let inner = frame(3, "total", 3, true);
    let stack = [module.clone(), outer.clone(), inner.clone()];
    assert!(has_calls(&stack));
    assert!(!has_calls(&stack[..1]));
    assert_eq!(shown_call(&stack, Viewed::Active), Some(&inner));
    assert_eq!(shown_call(&stack, Viewed::Call(2)), Some(&outer));
    assert_eq!(shown_call(&stack, Viewed::Call(1)), None);
    // A call that has returned.
    assert_eq!(shown_call(&stack, Viewed::Call(9)), Some(&inner));
    assert_eq!(shown_call(&stack, Viewed::Program), None);
    assert_eq!(shown_call(&stack[..1], Viewed::Active), None);
    assert_eq!(editor_frame(&stack, "main.py"), Some(&module));
    assert_eq!(editor_frame(&stack[1..], "main.py"), Some(&inner));
    assert_eq!(editor_frame(&stack, "other.py"), None);
}
