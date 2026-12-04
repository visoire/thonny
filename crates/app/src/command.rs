//! The one list of things the IDE can do. Menus, toolbars, shortcuts and automation all go
//! through these ids, so a shell never invents an action of its own.

/// What the Python side is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RuntimeStatus {
    #[default]
    Loading,
    /// No Python could be started.
    Unavailable,
    Idle,
    Running,
    Debugging,
}

/// What enablement depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    pub runtime: RuntimeStatus,
    /// The debugger shows a state and is not waiting for the program.
    pub can_step: bool,
    pub can_step_back: bool,
    /// The file on screen is not text: there is nothing to edit or run.
    pub binary_file: bool,
}

macro_rules! commands {
    ($($variant:ident => ($name:literal, $label:literal, $short:literal, $implemented:literal),)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum CommandId {
            $($variant,)*
        }

        impl CommandId {
            pub const ALL: &'static [CommandId] = &[$(CommandId::$variant,)*];

            /// Stable identifier for settings and automation.
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            /// Menu label; the English text is also the translation key.
            pub fn label(self) -> &'static str {
                match self { $(Self::$variant => $label,)* }
            }

            /// Toolbar caption, short enough to sit under an icon.
            pub fn caption(self) -> &'static str {
                match self { $(Self::$variant => $short,)* }
            }

            /// `false` for features that exist in the plan but not in the code. Shells show them
            /// disabled and say so.
            pub fn is_implemented(self) -> bool {
                match self { $(Self::$variant => $implemented,)* }
            }
        }
    };
}

commands! {
    NewFile => ("new", "New", "New", true),
    OpenFile => ("open", "Open…", "Open", true),
    SaveFile => ("save", "Save", "Save", true),
    SaveAs => ("save_as", "Save as…", "Save as", true),
    DownloadAll => ("download_all", "Download all files (ZIP)", "ZIP", true),
    ShareLink => ("share_link", "Share as link…", "Share", true),
    RenameFile => ("rename", "Rename…", "Rename", true),
    CloseFile => ("close", "Close", "Close", true),
    Undo => ("undo", "Undo", "Undo", true),
    Redo => ("redo", "Redo", "Redo", true),
    SelectAll => ("select_all", "Select all", "Select all", true),
    Indent => ("indent", "Indent", "Indent", true),
    Dedent => ("dedent", "Dedent", "Dedent", true),
    ToggleComment => ("toggle_comment", "Toggle comment", "Comment", true),
    Complete => ("complete", "Auto-complete", "Complete", true),
    CallTip => ("call_tip", "Show parameter info", "Info", true),
    Find => ("find", "Find & Replace…", "Find", true),
    GoToLine => ("go_to_line", "Go to line…", "Go to line", true),
    Run => ("run", "Run current script", "Run", true),
    DebugNicer => ("debug_nicer", "Debug current script (nicer)", "Debug", true),
    DebugFaster => ("debug_faster", "Debug current script (faster)", "Fast", true),
    StepOver => ("step_over", "Step over", "Over", true),
    StepInto => ("step_into", "Step into", "Into", true),
    StepOut => ("step_out", "Step out", "Out", true),
    Resume => ("resume", "Resume", "Resume", true),
    RunToCursor => ("run_to_cursor", "Run to cursor", "To cursor", true),
    StepBack => ("step_back", "Step back", "Back", true),
    ToggleBreakpoint => ("toggle_breakpoint", "Toggle breakpoint", "Breakpoint", true),
    StopRestart => ("stop_restart", "Stop/Restart backend", "Stop", true),
    Interrupt => ("interrupt", "Interrupt execution", "Interrupt", true),
    SendEof => ("send_eof", "Send EOF", "EOF", true),
    ClearShell => ("clear_shell", "Clear shell", "Clear", true),
    ToggleVariables => ("view_variables", "Variables", "Variables", true),
    ToggleStack => ("view_stack", "Stack", "Stack", true),
    ToggleOutline => ("view_outline", "Outline", "Outline", true),
    ToggleFiles => ("view_files", "Files", "Files", true),
    ToggleAssistant => ("view_assistant", "Assistant", "Assistant", true),
    ToggleHeap => ("view_heap", "Heap", "Heap", true),
    ToggleInspector => ("view_inspector", "Object inspector", "Inspector", true),
    TogglePlotter => ("view_plotter", "Plotter", "Plotter", true),
    ToggleNameHighlight => ("highlight_names", "Highlight matching names", "Names", true),
    ToggleLocalHighlight => ("highlight_locals", "Highlight local variables", "Locals", true),
    SimpleMode => ("simple_mode", "Switch to simple mode", "Simple", true),
    RegularMode => ("regular_mode", "Switch to regular mode", "Regular", true),
    CycleTheme => ("cycle_theme", "Change theme", "Theme", true),
    IncreaseFont => ("increase_font", "Increase font size", "Larger", true),
    DecreaseFont => ("decrease_font", "Decrease font size", "Smaller", true),
    Options => ("options", "Options…", "Options", true),
    About => ("about", "About Thonny Web", "About", true),
}

impl CommandId {
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|command| command.name() == name)
    }

    pub fn is_enabled(self, status: Status) -> bool {
        use RuntimeStatus::{Debugging, Idle, Running};
        if !self.is_implemented() || (status.binary_file && self.needs_text()) {
            return false;
        }
        match self {
            Self::NewFile | Self::OpenFile | Self::SaveAs | Self::RenameFile | Self::CloseFile => {
                !matches!(status.runtime, Running | Debugging)
            }
            Self::Undo | Self::Redo | Self::Indent | Self::Dedent | Self::ToggleComment => status.runtime != Debugging,
            Self::Run | Self::DebugNicer | Self::DebugFaster => status.runtime == Idle,
            // Python answers these, so it must be free.
            Self::Complete | Self::CallTip => status.runtime == Idle,
            Self::StepOver | Self::StepInto | Self::StepOut | Self::Resume | Self::RunToCursor => {
                status.runtime == Debugging && status.can_step
            }
            Self::StepBack => status.runtime == Debugging && status.can_step_back,
            // Always: after Python has crashed, restarting is the way out.
            Self::StopRestart => true,
            Self::SendEof => matches!(status.runtime, Running | Debugging),
            // While debugging, Stop is the way out.
            Self::Interrupt => status.runtime == Running,
            _ => true,
        }
    }

    /// Whether the command works on the program text on screen.
    fn needs_text(self) -> bool {
        matches!(
            self,
            Self::Run
                | Self::DebugNicer
                | Self::DebugFaster
                | Self::RunToCursor
                | Self::ShareLink
                | Self::ToggleBreakpoint
                | Self::ToggleComment
                | Self::Complete
                | Self::CallTip
                | Self::Indent
                | Self::Dedent
                | Self::Undo
                | Self::Redo
                | Self::SelectAll
                | Self::Find
                | Self::GoToLine
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_and_resolve_back() {
        let names: HashSet<_> = CommandId::ALL.iter().map(|command| command.name()).collect();
        assert_eq!(names.len(), CommandId::ALL.len());
        for command in CommandId::ALL {
            assert_eq!(CommandId::from_name(command.name()), Some(*command));
        }
    }

    #[test]
    fn running_a_program_and_stepping_exclude_each_other() {
        let idle = Status { runtime: RuntimeStatus::Idle, ..Status::default() };
        let debugging = Status { runtime: RuntimeStatus::Debugging, can_step: true, ..Status::default() };
        for command in [CommandId::Run, CommandId::DebugNicer, CommandId::DebugFaster] {
            assert!(command.is_enabled(idle) && !command.is_enabled(debugging), "{command:?}");
        }
        for command in [CommandId::StepOver, CommandId::StepInto, CommandId::Resume] {
            assert!(!command.is_enabled(idle) && command.is_enabled(debugging), "{command:?}");
        }
        assert!(!CommandId::StepBack.is_enabled(debugging));
        assert!(!CommandId::Run.is_enabled(Status::default()), "not while Python is loading");
    }

    #[test]
    fn a_file_that_is_not_text_is_not_run_or_edited() {
        let status = Status { runtime: RuntimeStatus::Idle, binary_file: true, ..Status::default() };
        for command in [CommandId::Run, CommandId::DebugNicer, CommandId::ShareLink, CommandId::ToggleComment] {
            assert!(!command.is_enabled(status), "{command:?}");
        }
        for command in [CommandId::SaveFile, CommandId::RenameFile, CommandId::CloseFile, CommandId::OpenFile] {
            assert!(command.is_enabled(status), "{command:?}");
        }
    }

    #[test]
    fn unimplemented_commands_are_never_enabled() {
        let status = Status { runtime: RuntimeStatus::Idle, can_step: true, can_step_back: true, ..Status::default() };
        for command in CommandId::ALL.iter().filter(|command| !command.is_implemented()) {
            assert!(!command.is_enabled(status), "{command:?}");
        }
    }
}
