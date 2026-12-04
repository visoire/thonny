//! Where the panels sit. Positions follow Thonny: editor top left, shell below it, variables top
//! right, stack and assistant bottom right.

use crate::{Settings, UiMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    Editor,
    Shell,
    /// Turtle graphics; there only while a program has drawn something.
    Turtle,
    Files,
    Variables,
    Outline,
    Stack,
    Assistant,
    Heap,
    Inspector,
}

impl PanelId {
    /// English text and translation key.
    pub fn title(self) -> &'static str {
        match self {
            Self::Editor => "Editor",
            Self::Shell => "Shell",
            Self::Turtle => "Turtle graphics",
            Self::Files => "Files",
            Self::Variables => "Variables",
            Self::Stack => "Stack",
            Self::Assistant => "Assistant",
            Self::Outline => "Outline",
            Self::Heap => "Heap",
            Self::Inspector => "Object inspector",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Center,
    Bottom,
    RightTop,
    RightBottom,
}

/// Chosen from the width available, not the device, so split view works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutClass {
    /// Editor and shell beside a right column.
    Wide,
    /// One column: editor, then one of the other panels chosen by a segment switcher.
    Narrow,
}

impl LayoutClass {
    /// Below this many CSS pixels there is no room for a right column.
    pub const NARROW_BELOW: f64 = 900.0;

    pub fn for_width(width: f64) -> Self {
        if width < Self::NARROW_BELOW { Self::Narrow } else { Self::Wide }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    panels: Vec<(PanelId, Region)>,
}

impl Layout {
    /// The visible panels. As in Thonny's simple mode, the stack only appears there while
    /// debugging and the assistant only after an error or a warning, which `has_error` stands for.
    pub fn new(settings: &Settings, debugging: bool, has_error: bool, has_drawing: bool) -> Self {
        let simple = settings.mode == UiMode::Simple;
        let mut panels = vec![(PanelId::Editor, Region::Center), (PanelId::Shell, Region::Bottom)];
        if has_drawing {
            panels.push((PanelId::Turtle, Region::RightTop));
        }
        if settings.show_files {
            panels.push((PanelId::Files, Region::RightTop));
        }
        if settings.show_variables {
            panels.push((PanelId::Variables, Region::RightTop));
        }
        if settings.show_outline {
            panels.push((PanelId::Outline, Region::RightTop));
        }
        if settings.show_heap {
            panels.push((PanelId::Heap, Region::RightTop));
        }
        if settings.show_stack && (!simple || debugging) {
            panels.push((PanelId::Stack, Region::RightBottom));
        }
        if settings.show_assistant && (!simple || has_error) {
            panels.push((PanelId::Assistant, Region::RightBottom));
        }
        if settings.show_inspector {
            panels.push((PanelId::Inspector, Region::RightBottom));
        }
        Self { panels }
    }

    pub fn contains(&self, panel: PanelId) -> bool {
        self.panels.iter().any(|(id, _)| *id == panel)
    }

    pub fn in_region(&self, region: Region) -> impl Iterator<Item = PanelId> + '_ {
        self.panels.iter().filter(move |(_, at)| *at == region).map(|(id, _)| *id)
    }

    /// The panels behind the segment switcher of the narrow layout.
    pub fn switchable(&self) -> impl Iterator<Item = PanelId> + '_ {
        self.panels.iter().map(|(id, _)| *id).filter(|id| *id != PanelId::Editor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_mode_adds_stack_and_assistant_only_when_needed() {
        let settings = Settings::default();
        let calm = Layout::new(&settings, false, false, false);
        assert!(calm.contains(PanelId::Variables) && !calm.contains(PanelId::Stack));
        assert!(!calm.contains(PanelId::Turtle));
        assert!(Layout::new(&settings, true, false, false).contains(PanelId::Stack));
        assert!(Layout::new(&settings, false, true, false).contains(PanelId::Assistant));
        assert!(Layout::new(&settings, false, false, true).contains(PanelId::Turtle));
    }

    #[test]
    fn heap_and_inspector_are_there_only_when_asked_for() {
        let plain = Layout::new(&Settings::default(), true, true, true);
        assert!(!plain.contains(PanelId::Heap) && !plain.contains(PanelId::Inspector));
        let asked = Settings { show_heap: true, show_inspector: true, show_files: true, ..Settings::default() };
        assert!(!plain.contains(PanelId::Files));
        assert!(Layout::new(&asked, false, false, false).contains(PanelId::Files));
        let layout = Layout::new(&asked, false, false, false);
        assert!(layout.contains(PanelId::Heap) && layout.contains(PanelId::Inspector));
    }

    #[test]
    fn editor_and_shell_are_always_there() {
        let hidden =
            Settings { show_variables: false, show_stack: false, show_assistant: false, ..Settings::default() };
        let layout = Layout::new(&hidden, true, true, false);
        assert!(layout.contains(PanelId::Editor) && layout.contains(PanelId::Shell));
        assert_eq!(layout.switchable().count(), 1);
        assert_eq!(layout.in_region(Region::RightTop).count(), 0);
    }
}
