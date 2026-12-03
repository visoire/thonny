//! The expression box: the expression being evaluated, with every finished part replaced by its
//! value, as in Thonny.

use thonny_protocol::{Frame, TextRange};

use crate::position::byte_offset;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentKind {
    /// Source text not yet evaluated.
    Code,
    /// The value that replaced a part of the source.
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub kind: SegmentKind,
    /// Part of what the current step is about.
    pub focused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpressionBox {
    /// Where the box sits in the source.
    pub range: TextRange,
    pub segments: Vec<Segment>,
}

impl ExpressionBox {
    pub fn text(&self) -> String {
        self.segments.iter().map(|segment| segment.text.as_str()).collect()
    }
}

/// A byte range of the source.
type Span = (usize, usize);

/// The box for `frame`, or `None` when no expression is being evaluated or the ranges do not fit
/// `source` (the editor changed since the program started).
pub fn expression_box(source: &str, frame: &Frame) -> Option<ExpressionBox> {
    let root = frame.root_expression?;
    let span = |range: &TextRange| -> Option<Span> {
        let start = byte_offset(source, range.line, range.col)?;
        let end = byte_offset(source, range.end_line, range.end_col)?;
        (start <= end).then_some((start, end))
    };
    let (start, end) = span(&root)?;

    // A later evaluation replaces everything it contains, and anything stale that contains it.
    let mut parts: Vec<(TextRange, &str)> = Vec::new();
    for evaluation in frame.evaluations.iter().filter(|evaluation| root.contains(&evaluation.range)) {
        parts.retain(|(range, _)| !evaluation.range.contains(range) && !range.contains(&evaluation.range));
        parts.push((evaluation.range, &evaluation.value.repr));
    }
    parts.sort_by_key(|(range, _)| (range.line, range.col));

    let focus = span(&frame.focus).filter(|(from, to)| *from >= start && *to <= end);
    let mut segments = Vec::new();
    let mut at = start;
    for (range, repr) in parts {
        let (from, to) = span(&range)?;
        push_code(&mut segments, source, (at, from), focus);
        // A value is focused when the focus covers it or lies inside what it replaced.
        let focused = focus.is_some_and(|(a, b)| from < b && to > a);
        segments.push(Segment { text: repr.to_owned(), kind: SegmentKind::Value, focused });
        at = to;
    }
    push_code(&mut segments, source, (at, end), focus);

    Some(ExpressionBox { range: root, segments })
}

/// Adds the source text of `gap`, split at the focus edges so exactly the focused text is marked.
fn push_code(segments: &mut Vec<Segment>, source: &str, gap: Span, focus: Option<Span>) {
    let (from, to) = gap;
    let mut cuts = vec![from, to];
    if let Some((a, b)) = focus {
        cuts.extend([a, b].into_iter().filter(|cut| *cut > from && *cut < to));
    }
    cuts.sort_unstable();
    for pair in cuts.windows(2) {
        if let [a, b] = *pair
            && let Some(text) = source.get(a..b)
            && !text.is_empty()
        {
            let focused = focus.is_some_and(|(x, y)| a < y && b > x);
            segments.push(Segment { text: text.to_owned(), kind: SegmentKind::Code, focused });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thonny_protocol::{Evaluation, StepEvent, ValueInfo};

    const SOURCE: &str = "grüße = 'Hallo ' + name.upper()\n";

    fn range_of(text: &str) -> TextRange {
        let start = SOURCE.find(text).unwrap();
        TextRange { line: 1, col: start as u32, end_line: 1, end_col: (start + text.len()) as u32 }
    }

    fn frame(focus: &str, evaluated: &[(&str, &str)]) -> Frame {
        Frame {
            id: 1,
            code_name: "<module>".into(),
            filename: "main.py".into(),
            first_line: 1,
            event: StepEvent::AfterExpression,
            focus: range_of(focus),
            current_statement: None,
            root_expression: Some(range_of("'Hallo ' + name.upper()")),
            evaluations: evaluated
                .iter()
                .map(|(text, repr)| Evaluation {
                    range: range_of(text),
                    value: ValueInfo { id: 1, type_name: "str".into(), repr: (*repr).into() },
                })
                .collect(),
            locals: None,
            globals: Vec::new(),
        }
    }

    #[test]
    fn values_replace_their_source_and_outer_values_swallow_inner_ones() {
        let inner = expression_box(SOURCE, &frame("name", &[("name", "'Ada'")])).unwrap();
        assert_eq!(inner.text(), "'Hallo ' + 'Ada'.upper()");

        let outer =
            expression_box(SOURCE, &frame("name.upper()", &[("name", "'Ada'"), ("name.upper()", "'ADA'")])).unwrap();
        assert_eq!(outer.text(), "'Hallo ' + 'ADA'");
    }

    #[test]
    fn exactly_the_focus_is_marked() {
        let shown = expression_box(SOURCE, &frame("name.upper()", &[])).unwrap();
        let focused: String =
            shown.segments.iter().filter(|segment| segment.focused).map(|segment| segment.text.as_str()).collect();
        assert_eq!(focused, "name.upper()");
        assert_eq!(shown.text(), "'Hallo ' + name.upper()");
    }

    #[test]
    fn ranges_that_no_longer_fit_the_source_give_no_box() {
        assert_eq!(expression_box("x\n", &frame("name", &[])), None);
    }
}
