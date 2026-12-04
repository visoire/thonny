use serde::{Deserialize, Serialize};

use crate::{CommandId, Language};

pub const FONT_SIZE_RANGE: std::ops::RangeInclusive<u8> = 11..=28;
/// The editor's share of the height it has together with the shell, in percent.
pub const EDITOR_SHARE_RANGE: std::ops::RangeInclusive<u8> = 20..=80;
pub const EDITOR_SHARE: u8 = 60;
/// The width of the panels beside the editor, in pixels.
pub const SIDE_WIDTH_RANGE: std::ops::RangeInclusive<u16> = 200..=800;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    /// Large captioned toolbar and no menu; the default for new users.
    #[default]
    Simple,
    Regular,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: Theme,
    pub mode: UiMode,
    pub language: Language,
    pub font_size: u8,
    pub show_variables: bool,
    pub show_stack: bool,
    pub show_assistant: bool,
    pub show_outline: bool,
    pub show_files: bool,
    /// Heap mode: the variables show ids and the heap view the values behind them.
    pub show_heap: bool,
    pub show_inspector: bool,
    /// The numbers the program prints, drawn beside the shell.
    pub show_plotter: bool,
    /// Marks all places of the name at the caret.
    pub highlight_names: bool,
    /// Marks the variables that are local to a function.
    pub highlight_locals: bool,
    pub editor_share: u8,
    /// 0 leaves the width to the layout.
    pub side_width: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            mode: UiMode::default(),
            language: Language::default(),
            font_size: 15,
            show_variables: true,
            show_stack: true,
            show_assistant: true,
            // As in Thonny, the outline is opened when wanted.
            show_outline: false,
            show_files: false,
            show_heap: false,
            show_inspector: false,
            show_plotter: false,
            // Thonny's defaults for its two highlights.
            highlight_names: true,
            highlight_locals: false,
            editor_share: EDITOR_SHARE,
            side_width: 0,
        }
    }
}

impl Settings {
    /// Reads stored settings. Anything unreadable gives the defaults.
    pub fn from_json(text: &str) -> Self {
        let mut settings: Self = serde_json::from_str(text).unwrap_or_default();
        settings.font_size = settings.font_size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end());
        settings.set_editor_share(settings.editor_share.into());
        if settings.side_width != 0 {
            settings.set_side_width(settings.side_width.into());
        }
        settings
    }

    pub fn set_editor_share(&mut self, share: i32) {
        let (low, high) = (*EDITOR_SHARE_RANGE.start(), *EDITOR_SHARE_RANGE.end());
        self.editor_share = u8::try_from(share.clamp(low.into(), high.into())).unwrap_or(EDITOR_SHARE);
    }

    pub fn set_side_width(&mut self, width: i32) {
        let (low, high) = (*SIDE_WIDTH_RANGE.start(), *SIDE_WIDTH_RANGE.end());
        self.side_width = u16::try_from(width.clamp(low.into(), high.into())).unwrap_or(0);
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// For commands that switch something on and off: whether it is on.
    pub fn is_checked(&self, command: CommandId) -> Option<bool> {
        use CommandId as C;
        match command {
            C::ToggleVariables => Some(self.show_variables),
            C::ToggleStack => Some(self.show_stack),
            C::ToggleAssistant => Some(self.show_assistant),
            C::ToggleOutline => Some(self.show_outline),
            C::ToggleFiles => Some(self.show_files),
            C::ToggleHeap => Some(self.show_heap),
            C::ToggleInspector => Some(self.show_inspector),
            C::TogglePlotter => Some(self.show_plotter),
            C::ToggleNameHighlight => Some(self.highlight_names),
            C::ToggleLocalHighlight => Some(self.highlight_locals),
            _ => None,
        }
    }

    /// Applies a command that only changes settings. `false` when `command` is something else.
    pub fn apply(&mut self, command: CommandId) -> bool {
        use CommandId as C;
        match command {
            C::SimpleMode => self.mode = UiMode::Simple,
            C::RegularMode => self.mode = UiMode::Regular,
            C::ToggleVariables => self.show_variables = !self.show_variables,
            C::ToggleStack => self.show_stack = !self.show_stack,
            C::ToggleAssistant => self.show_assistant = !self.show_assistant,
            C::ToggleOutline => self.show_outline = !self.show_outline,
            C::ToggleFiles => self.show_files = !self.show_files,
            C::ToggleHeap => self.show_heap = !self.show_heap,
            C::ToggleInspector => self.show_inspector = !self.show_inspector,
            C::TogglePlotter => self.show_plotter = !self.show_plotter,
            C::ToggleNameHighlight => self.highlight_names = !self.highlight_names,
            C::ToggleLocalHighlight => self.highlight_locals = !self.highlight_locals,
            C::CycleTheme => {
                self.theme = match self.theme {
                    Theme::System => Theme::Light,
                    Theme::Light => Theme::Dark,
                    Theme::Dark => Theme::System,
                }
            }
            C::IncreaseFont => self.font_size = (self.font_size + 1).min(*FONT_SIZE_RANGE.end()),
            C::DecreaseFont => self.font_size = (self.font_size - 1).max(*FONT_SIZE_RANGE.start()),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_settings_survive_and_bad_ones_fall_back() {
        let mut settings = Settings::default();
        settings.apply(CommandId::RegularMode);
        settings.apply(CommandId::CycleTheme);
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
        assert_eq!(Settings::from_json("{not json"), Settings::default());
        assert!(FONT_SIZE_RANGE.contains(&Settings::from_json(r#"{"font_size":200}"#).font_size));
    }

    #[test]
    fn panel_sizes_stay_usable() {
        let stored = Settings::from_json(r#"{"editor_share":99,"side_width":7}"#);
        assert_eq!((stored.editor_share, stored.side_width), (80, 200));
        let mut settings = Settings::default();
        // Not set, the width stays the layout's.
        assert_eq!((settings.editor_share, settings.side_width), (EDITOR_SHARE, 0));
        settings.set_editor_share(-5);
        settings.set_side_width(100_000);
        assert_eq!((settings.editor_share, settings.side_width), (20, 800));
        assert_eq!(Settings::from_json(&settings.to_json()), settings);
    }
}
