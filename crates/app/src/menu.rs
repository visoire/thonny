//! Menus and toolbars as data.

use crate::{CommandId, UiMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Command(CommandId),
    Separator,
}

#[derive(Clone, Copy, Debug)]
pub struct Menu {
    /// English text and translation key.
    pub title: &'static str,
    pub items: &'static [MenuItem],
}

macro_rules! item {
    (-) => {
        MenuItem::Separator
    };
    ($command:ident) => {
        MenuItem::Command(CommandId::$command)
    };
}

macro_rules! menu {
    ($title:literal: $($item:tt),*) => {
        Menu { title: $title, items: &[$(item!($item)),*] }
    };
}

/// The menu bar of regular mode, in Thonny's order. Simple mode has none.
pub const MENUS: &[Menu] = &[
    menu!("File": NewFile, OpenFile, SaveFile),
    menu!("Edit": ToggleComment),
    menu!("View": ToggleVariables, ToggleStack, ToggleAssistant, -, IncreaseFont, DecreaseFont, -, CycleTheme,
        CycleLanguage, -, SimpleMode),
    menu!("Run": Run, DebugNicer, DebugFaster, -, StepOver, StepInto, StepOut, Resume, RunToCursor, StepBack, -,
        StopRestart, SendEof, ClearShell),
];

pub fn toolbar(mode: UiMode) -> &'static [CommandId] {
    use CommandId as C;
    match mode {
        UiMode::Simple => &[
            C::NewFile,
            C::OpenFile,
            C::SaveFile,
            C::Run,
            C::DebugNicer,
            C::StepOver,
            C::StepInto,
            C::StepOut,
            C::Resume,
            C::StopRestart,
        ],
        UiMode::Regular => &[
            C::NewFile,
            C::OpenFile,
            C::SaveFile,
            C::Run,
            C::DebugNicer,
            C::StepOver,
            C::StepInto,
            C::StepOut,
            C::Resume,
            C::StepBack,
            C::StopRestart,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_implemented_command_is_reachable_from_regular_mode() {
        let in_menus: Vec<_> = MENUS.iter().flat_map(|menu| menu.items).collect();
        for command in CommandId::ALL.iter().filter(|command| **command != CommandId::RegularMode) {
            assert!(in_menus.contains(&&MenuItem::Command(*command)), "{command:?}");
        }
    }

    #[test]
    fn simple_mode_can_run_debug_and_stop() {
        for command in [CommandId::Run, CommandId::DebugNicer, CommandId::StopRestart] {
            assert!(toolbar(UiMode::Simple).contains(&command));
        }
    }
}
