//! Shortcuts per platform. Desktop follows Thonny 5.0.1.
//!
//! iPad keyboards usually lack function keys, so `⌃` plus the digit of the F key stands in
//! (`⌃5` for `F5`). `Option` plus a digit must never be used on Apple platforms: on the German
//! layout `⌥5` to `⌥9` type `[ ] | { }`.

use crate::CommandId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    /// Windows, Linux, ChromeOS.
    Desktop,
    Mac,
    IPad,
}

impl Platform {
    pub fn is_apple(self) -> bool {
        matches!(self, Self::Mac | Self::IPad)
    }
}

/// A key with modifiers. `key` is `"F5"`, a digit, a lower case letter, `"/"`, `"+"`, `"-"` or
/// `"Space"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// `⌘` on Apple keyboards.
    pub meta: bool,
    pub key: &'static str,
}

const fn plain(key: &'static str) -> Chord {
    Chord { ctrl: false, shift: false, alt: false, meta: false, key }
}

const fn ctrl(key: &'static str) -> Chord {
    Chord { ctrl: true, ..plain(key) }
}

const fn ctrl_shift(key: &'static str) -> Chord {
    Chord { ctrl: true, shift: true, ..plain(key) }
}

const fn shift(key: &'static str) -> Chord {
    Chord { shift: true, ..plain(key) }
}

const fn meta(key: &'static str) -> Chord {
    Chord { meta: true, ..plain(key) }
}

const fn meta_shift(key: &'static str) -> Chord {
    Chord { meta: true, shift: true, ..plain(key) }
}

const fn alt(key: &'static str) -> Chord {
    Chord { alt: true, ..plain(key) }
}

impl Chord {
    /// How menus write the chord.
    pub fn label(&self, platform: Platform) -> String {
        let key = match self.key {
            "Space" => "Space".to_owned(),
            other if other.chars().count() == 1 => other.to_uppercase(),
            other => other.to_owned(),
        };
        if platform.is_apple() {
            let mut text = String::new();
            for (held, symbol) in [(self.ctrl, "⌃"), (self.alt, "⌥"), (self.shift, "⇧"), (self.meta, "⌘")] {
                if held {
                    text.push_str(symbol);
                }
            }
            text + &key
        } else {
            let mut parts = Vec::new();
            for (held, name) in [(self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift"), (self.meta, "Meta")] {
                if held {
                    parts.push(name.to_owned());
                }
            }
            parts.push(key);
            parts.join("+")
        }
    }
}

/// The shortcuts of `command`, the one to show in menus first.
pub fn shortcuts(command: CommandId, platform: Platform) -> &'static [Chord] {
    use CommandId as C;
    use Platform::{Desktop, IPad, Mac};
    match (command, platform) {
        (C::Run, Desktop) => const { &[plain("F5"), ctrl("r")] },
        (C::Run, Mac) => const { &[plain("F5"), meta("r"), ctrl("5")] },
        (C::Run, IPad) => const { &[ctrl("5"), plain("F5"), meta("r")] },
        (C::DebugNicer, Desktop) => const { &[ctrl("F5")] },
        (C::DebugNicer, Mac) => const { &[ctrl("F5"), ctrl_shift("5")] },
        (C::DebugNicer, IPad) => const { &[ctrl_shift("5"), ctrl("F5")] },
        (C::DebugFaster, Desktop | Mac) => const { &[shift("F5")] },
        (C::StepOver, Desktop) => const { &[plain("F6")] },
        (C::StepOver, Mac) => const { &[plain("F6"), ctrl("6")] },
        (C::StepOver, IPad) => const { &[ctrl("6"), plain("F6")] },
        (C::StepInto, Desktop) => const { &[plain("F7")] },
        (C::StepInto, Mac) => const { &[plain("F7"), ctrl("7")] },
        (C::StepInto, IPad) => const { &[ctrl("7"), plain("F7")] },
        (C::Resume, Desktop) => const { &[plain("F8")] },
        (C::Resume, Mac) => const { &[plain("F8"), ctrl("8")] },
        (C::Resume, IPad) => const { &[ctrl("8"), plain("F8")] },
        (C::RunToCursor, Desktop) => const { &[ctrl("F8")] },
        (C::RunToCursor, Mac) => const { &[ctrl("F8"), ctrl_shift("8")] },
        (C::RunToCursor, IPad) => const { &[ctrl_shift("8"), ctrl("F8")] },
        (C::StepBack, Desktop) => const { &[ctrl("b")] },
        (C::StepBack, Mac) => const { &[meta("b")] },
        (C::StepBack, IPad) => const { &[ctrl("b"), meta("b")] },
        (C::StopRestart, Desktop) => const { &[ctrl("F2")] },
        (C::StopRestart, Mac) => const { &[ctrl("F2"), ctrl("2")] },
        (C::StopRestart, IPad) => const { &[ctrl("2"), ctrl("F2")] },
        (C::SendEof, _) => const { &[ctrl("d")] },
        // With text selected the shells leave Ctrl+C to copying.
        (C::Interrupt, _) => const { &[ctrl("c")] },
        (C::ClearShell, Desktop) => const { &[ctrl("l")] },
        (C::ClearShell, Mac | IPad) => const { &[meta("k")] },
        // Desktop browsers keep Ctrl+N for a new window, so no shortcut is offered there.
        (C::NewFile, Desktop) => &[],
        // Safari keeps ⌘N and ⌘O for itself.
        (C::NewFile, Mac | IPad) => const { &[ctrl("n"), meta("n")] },
        (C::OpenFile, Desktop) => const { &[ctrl("o")] },
        (C::OpenFile, Mac | IPad) => const { &[meta("o"), ctrl("o")] },
        (C::SaveFile, Desktop) => const { &[ctrl("s")] },
        (C::SaveFile, Mac | IPad) => const { &[meta("s")] },
        // Undo, redo and select all are the browser's own keys in every text field.
        (C::Find, Desktop) => const { &[ctrl("f")] },
        (C::Find, Mac | IPad) => const { &[meta("f")] },
        (C::GoToLine, Desktop) => const { &[ctrl("g")] },
        (C::GoToLine, Mac | IPad) => const { &[meta("g")] },
        (C::SaveAs, Desktop) => const { &[ctrl_shift("s")] },
        (C::SaveAs, Mac | IPad) => const { &[meta_shift("s")] },
        (C::ToggleComment, Desktop) => const { &[alt("3"), ctrl("/")] },
        (C::ToggleComment, Mac | IPad) => const { &[meta("/")] },
        (C::Complete, _) => const { &[ctrl("Space")] },
        (C::CallTip, _) => const { &[ctrl_shift("Space")] },
        (C::IncreaseFont, Desktop) => const { &[ctrl("+")] },
        (C::IncreaseFont, Mac | IPad) => const { &[meta("+")] },
        (C::DecreaseFont, Desktop) => const { &[ctrl("-")] },
        (C::DecreaseFont, Mac | IPad) => const { &[meta("-")] },
        _ => &[],
    }
}

/// The command bound to a pressed chord.
pub fn command_for(pressed: &Pressed<'_>, platform: Platform) -> Option<CommandId> {
    let key = pressed.normalized_key();
    // `+` needs Shift on many layouts; the shortcut means the character, not the key.
    let ignore_shift = key == "+" || key == "-" || key == "/";
    CommandId::ALL.iter().copied().find(|command| {
        shortcuts(*command, platform).iter().any(|chord| {
            chord.key == key
                && chord.ctrl == pressed.ctrl
                && chord.alt == pressed.alt
                && chord.meta == pressed.meta
                && (ignore_shift || chord.shift == pressed.shift)
        })
    })
}

/// A key press as a browser reports it (`KeyboardEvent.key` and `.code`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed<'a> {
    pub key: &'a str,
    pub code: &'a str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl Pressed<'_> {
    fn normalized_key(&self) -> String {
        // These shortcuts mean the character: on a German keyboard "/" is Shift on a digit key.
        if matches!(self.key, "/" | "+" | "-") {
            return self.key.to_owned();
        }
        // Digits go by position: with Shift or Option held, `key` is a punctuation mark.
        if let Some(digit) = self.code.strip_prefix("Digit")
            && (self.ctrl || self.alt || self.meta)
        {
            return digit.to_owned();
        }
        if self.code == "Space" {
            return "Space".to_owned();
        }
        // Letters go by what the layout types, so Ctrl+Z is right on QWERTZ.
        if self.key.chars().count() == 1 { self.key.to_lowercase() } else { self.key.to_owned() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const PLATFORMS: [Platform; 3] = [Platform::Desktop, Platform::Mac, Platform::IPad];

    #[test]
    fn no_chord_means_two_commands_on_one_platform() {
        for platform in PLATFORMS {
            let mut seen: HashMap<String, CommandId> = HashMap::new();
            for command in CommandId::ALL {
                for chord in shortcuts(*command, platform) {
                    let label = chord.label(platform);
                    if let Some(other) = seen.insert(label.clone(), *command) {
                        panic!("{platform:?}: {label} is bound to {other:?} and {command:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn apple_platforms_never_use_option_with_a_digit() {
        for platform in [Platform::Mac, Platform::IPad] {
            for command in CommandId::ALL {
                for chord in shortcuts(*command, platform) {
                    assert!(!(chord.alt && chord.key.chars().all(|c| c.is_ascii_digit())), "{command:?}");
                }
            }
        }
    }

    #[test]
    fn every_stepping_command_has_a_key_an_ipad_keyboard_can_type() {
        use CommandId as C;
        for command in
            [C::Run, C::DebugNicer, C::StepOver, C::StepInto, C::Resume, C::RunToCursor, C::StepBack, C::StopRestart]
        {
            assert!(
                shortcuts(command, Platform::IPad).first().is_some_and(|chord| !chord.key.starts_with('F')),
                "{command:?}"
            );
        }
    }

    #[test]
    fn the_space_bar_asks_for_completions() {
        let space = Pressed { key: " ", code: "Space", ctrl: true, ..Pressed::default() };
        for platform in PLATFORMS {
            assert_eq!(command_for(&space, platform), Some(CommandId::Complete));
            let shifted = Pressed { shift: true, ..space };
            assert_eq!(command_for(&shifted, platform), Some(CommandId::CallTip));
            assert_eq!(command_for(&Pressed { ctrl: false, ..space }, platform), None);
        }
    }

    #[test]
    fn german_layout_presses_resolve() {
        // ⌃⇧5 on a German keyboard reports "%" as the key.
        let debug = Pressed { key: "%", code: "Digit5", ctrl: true, shift: true, ..Pressed::default() };
        assert_eq!(command_for(&debug, Platform::IPad), Some(CommandId::DebugNicer));
        // ⌥5 types "[" there and must stay text.
        let bracket = Pressed { key: "[", code: "Digit5", alt: true, ..Pressed::default() };
        assert_eq!(command_for(&bracket, Platform::IPad), None);
        let run = Pressed { key: "5", code: "Digit5", ctrl: true, ..Pressed::default() };
        assert_eq!(command_for(&run, Platform::IPad), Some(CommandId::Run));
        let typed = Pressed { key: "5", code: "Digit5", ..Pressed::default() };
        assert_eq!(command_for(&typed, Platform::IPad), None);
        // ⌘/ is typed as ⌘⇧7 there.
        let comment = Pressed { key: "/", code: "Digit7", meta: true, shift: true, ..Pressed::default() };
        assert_eq!(command_for(&comment, Platform::Mac), Some(CommandId::ToggleComment));
    }
}
