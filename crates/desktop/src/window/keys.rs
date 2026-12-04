//! Key presses to commands, by the shared keymap, which names keys as a browser does.

use egui::{Context, Event, Key, Modifiers};
use thonny_app::keymap::Pressed;
use thonny_app::{CommandId, Platform, RuntimeStatus, command_for};

use super::App;

pub(super) fn platform() -> Platform {
    if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Desktop }
}

/// The command bound to `key` with `modifiers`.
fn command(key: Key, modifiers: Modifiers) -> Option<CommandId> {
    // `key` and `code` as `KeyboardEvent` has them.
    let (key, code) = match key {
        // On many layouts "+" and "=" share a key.
        Key::Plus | Key::Equals => ("+".to_owned(), String::new()),
        Key::Minus => ("-".to_owned(), String::new()),
        Key::Slash => ("/".to_owned(), String::new()),
        Key::Space => (" ".to_owned(), "Space".to_owned()),
        other => {
            let name = other.name();
            let digit = name.len() == 1 && name.bytes().all(|byte| byte.is_ascii_digit());
            (name.to_owned(), if digit { format!("Digit{name}") } else { String::new() })
        }
    };
    let pressed = Pressed {
        key: &key,
        code: &code,
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        alt: modifiers.alt,
        meta: modifiers.mac_cmd,
    };
    command_for(&pressed, platform())
}

impl App {
    /// Runs the commands of this frame's key presses and takes those out, so that no field acts on
    /// them too. A command that is not possible now leaves its key to whoever has the keyboard.
    pub(super) fn shortcuts(&mut self, ctx: &Context) {
        let mut found = Vec::new();
        let mut copy = false;
        ctx.input_mut(|input| {
            input.events.retain(|event| match event {
                Event::Key { key, pressed: true, modifiers, .. } => match command(*key, *modifiers) {
                    Some(command) if self.enabled(command) => {
                        found.push(command);
                        false
                    }
                    _ => true,
                },
                // The system's copy key, which is also Interrupt.
                Event::Copy => {
                    copy = true;
                    true
                }
                _ => true,
            });
        });
        // With text selected, Ctrl+C copies it; without, it interrupts, as in Thonny.
        if copy
            && platform() == Platform::Desktop
            && self.ide.status == RuntimeStatus::Running
            && !self.has_selection(ctx)
        {
            found.push(CommandId::Interrupt);
        }
        for command in found {
            self.execute(command);
        }
    }

    fn has_selection(&self, ctx: &Context) -> bool {
        let labels = ctx.with_plugin(|labels: &mut egui::text_selection::LabelSelectionState| labels.has_selection());
        if labels.unwrap_or(false) {
            return true;
        }
        let Some(focused) = ctx.memory(egui::Memory::focused) else { return false };
        let range = egui::text_edit::TextEditState::load(ctx, focused).and_then(|state| state.cursor.char_range());
        range.is_some_and(|range| range.primary.index != range.secondary.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egui_keys_reach_the_commands_of_the_shared_keymap() {
        let ctrl = Modifiers::CTRL;
        assert_eq!(command(Key::F5, Modifiers::NONE), Some(CommandId::Run));
        assert_eq!(command(Key::F5, ctrl), Some(CommandId::DebugNicer));
        assert_eq!(command(Key::F6, Modifiers::NONE), Some(CommandId::StepOver));
        assert_eq!(command(Key::F2, ctrl), Some(CommandId::StopRestart));
        assert_eq!(command(Key::A, Modifiers::NONE), None);
        if platform() == Platform::Desktop {
            assert_eq!(command(Key::S, ctrl), Some(CommandId::SaveFile));
            assert_eq!(command(Key::S, ctrl | Modifiers::SHIFT), Some(CommandId::SaveAs));
            assert_eq!(command(Key::Plus, ctrl), Some(CommandId::IncreaseFont));
            assert_eq!(command(Key::Equals, ctrl), Some(CommandId::IncreaseFont));
            assert_eq!(command(Key::Num3, Modifiers::ALT), Some(CommandId::ToggleComment));
            assert_eq!(command(Key::Slash, ctrl), Some(CommandId::ToggleComment));
        }
    }
}
