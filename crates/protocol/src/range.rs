//! Source ranges as CPython's `ast` reports them.
//!
//! The containment rules follow `range_contains_smaller` in Thonny 5.0.1 (`thonny/common.py`),
//! MIT, Copyright (c) 2026 Aivar Annamaa. See `NOTICE`.

use serde::{Deserialize, Serialize};

/// A half open range of source text. Lines count from 1. Columns count from 0 in **UTF-8 bytes**,
/// not characters: `thonny_debugger::position` converts them for display.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TextRange {
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

impl TextRange {
    fn start(&self) -> (u32, u32) {
        (self.line, self.col)
    }

    fn end(&self) -> (u32, u32) {
        (self.end_line, self.end_col)
    }

    /// `other` lies inside `self` and is not the same range.
    pub fn contains_smaller(&self, other: &TextRange) -> bool {
        self.start() <= other.start() && self.end() >= other.end() && self != other
    }

    /// `other` lies inside `self` or is the same range.
    pub fn contains(&self, other: &TextRange) -> bool {
        self == other || self.contains_smaller(other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(col: u32, end_col: u32) -> TextRange {
        TextRange { line: 1, col, end_line: 1, end_col }
    }

    #[test]
    fn containment_covers_shared_edges_but_not_overlaps() {
        let outer = range(0, 10);
        assert!(outer.contains_smaller(&range(0, 4)));
        assert!(outer.contains_smaller(&range(4, 10)));
        assert!(!outer.contains_smaller(&outer));
        assert!(outer.contains(&outer));
        assert!(!outer.contains(&range(5, 11)));
        assert!(!range(0, 4).contains(&outer));
    }
}
