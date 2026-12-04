//! Menus and toolbars as data.

use crate::{CommandId, UiMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Command(CommandId),
    Separator,
    /// The choice of theme: automatic, light, dark.
    Themes,
    /// The choice among all languages.
    Languages,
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
    ([themes]) => {
        MenuItem::Themes
    };
    ([languages]) => {
        MenuItem::Languages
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
    menu!("File": NewFile, OpenFile, CloseFile, -, SaveFile, SaveAs, DownloadAll, RenameFile, -, ShareLink),
    menu!("Edit": Undo, Redo, -, SelectAll, Indent, Dedent, ToggleComment, -, Complete, CallTip, -,
        Find, GoToLine),
    menu!("View": ToggleFiles, ToggleVariables, ToggleOutline, ToggleStack, ToggleAssistant, ToggleHeap, ToggleInspector,
        TogglePlotter, -, ToggleNameHighlight, ToggleLocalHighlight, -, IncreaseFont, DecreaseFont, -, [themes], -, SimpleMode),
    menu!("Run": Run, DebugNicer, DebugFaster, -, StepOver, StepInto, StepOut, Resume, RunToCursor, StepBack,
        ToggleBreakpoint, -, StopRestart, Interrupt, SendEof, ClearShell),
    menu!("Tools": Options),
    menu!("Help": About),
];

/// The language picker, which both modes show at the end of the top bar.
pub const LANGUAGE_MENU: Menu = menu!("Language": [languages]);

/// Buttons that belong together, under one title.
#[derive(Clone, Copy, Debug)]
pub struct ToolGroup {
    /// English text and translation key.
    pub title: &'static str,
    pub commands: &'static [CommandId],
}

macro_rules! group {
    ($title:literal: $($command:ident),*) => {
        ToolGroup { title: $title, commands: &[$(CommandId::$command),*] }
    };
}

pub fn toolbar(mode: UiMode) -> &'static [ToolGroup] {
    match mode {
        UiMode::Simple => &[
            group!("File": NewFile, OpenFile, SaveFile),
            group!("Run": Run, DebugNicer, StopRestart),
            group!("Debug": StepOver, StepInto, StepOut, Resume),
        ],
        UiMode::Regular => &[
            group!("File": NewFile, OpenFile, SaveFile),
            group!("Run": Run, DebugNicer, StopRestart),
            group!("Debug": StepOver, StepInto, StepOut, Resume, RunToCursor, StepBack),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_implemented_command_is_reachable_from_regular_mode() {
        let in_menus: Vec<_> = MENUS.iter().flat_map(|menu| menu.items).collect();
        // Leaving simple mode and cycling the theme have buttons of their own.
        let elsewhere = [CommandId::RegularMode, CommandId::CycleTheme];
        for command in CommandId::ALL.iter().filter(|command| !elsewhere.contains(command)) {
            assert!(in_menus.contains(&&MenuItem::Command(*command)), "{command:?}");
        }
        assert!(in_menus.contains(&&MenuItem::Themes));
        assert!(LANGUAGE_MENU.items.contains(&MenuItem::Languages));
    }

    #[test]
    fn simple_mode_can_run_debug_and_stop() {
        let shown: Vec<_> = toolbar(UiMode::Simple).iter().flat_map(|group| group.commands).collect();
        for command in [CommandId::Run, CommandId::DebugNicer, CommandId::StopRestart] {
            assert!(shown.contains(&&command));
        }
    }
}
