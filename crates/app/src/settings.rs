use serde::{Deserialize, Serialize};

use crate::{CommandId, Language};

pub const FONT_SIZE_RANGE: std::ops::RangeInclusive<u8> = 11..=28;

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
        }
    }
}

impl Settings {
    /// Reads stored settings. Anything unreadable gives the defaults.
    pub fn from_json(text: &str) -> Self {
        let mut settings: Self = serde_json::from_str(text).unwrap_or_default();
        settings.font_size = settings.font_size.clamp(*FONT_SIZE_RANGE.start(), *FONT_SIZE_RANGE.end());
        settings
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
}
