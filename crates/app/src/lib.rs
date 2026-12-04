//! Everything about the IDE that is not drawing: the command registry, menus and toolbars,
//! shortcuts per platform, simple and regular mode, panel layout, settings, translations and the
//! editing rules. The web and desktop shells render this and nothing else decides it.

pub mod assist;
pub mod call_view;
pub mod command;
pub mod complete;
pub mod drawing;
pub mod editing;
pub mod highlight;
pub mod i18n;
pub mod inspector;
pub mod keymap;
pub mod layout;
pub mod menu;
pub mod names;
pub mod outline;
pub mod plot;
pub mod search;
pub mod settings;
pub mod share;
pub mod shell_log;
pub mod workspace;
pub mod zip;

pub use command::{CommandId, RuntimeStatus, Status};
pub use i18n::{Language, tr};
pub use keymap::{Chord, Platform, command_for, shortcuts};
pub use layout::{Layout, LayoutClass, PanelId, Region};
pub use settings::{Settings, Theme, UiMode};
pub use shell_log::{ShellChunk, ShellLog, ShellStream};
pub use workspace::{Content, FileError, OpenFile, Taken, Workspace};
