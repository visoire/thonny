//! The native shell. With the feature "gui" it opens the window; without, it says how to build it.

// No console window beside the app in a release build on Windows.
#![cfg_attr(all(feature = "gui", not(debug_assertions)), windows_subsystem = "windows")]

/// The first argument, if any, is a file to open.
#[cfg(feature = "gui")]
fn main() -> std::process::ExitCode {
    thonny_desktop::window::run(std::env::args_os().nth(1).map(std::path::PathBuf::from))
}

/// Without a window: lists what the app offers, and fails, because nothing was started.
#[cfg(not(feature = "gui"))]
fn main() -> std::process::ExitCode {
    println!("This build has no window. Build with `--features gui` for the desktop app.\n");
    println!("{}", command_overview());
    std::process::ExitCode::FAILURE
}

/// The menus with their shortcuts, as text.
#[cfg(not(feature = "gui"))]
fn command_overview() -> String {
    use std::fmt::Write;
    use thonny_app::menu::{MENUS, MenuItem};
    use thonny_app::{Platform, shortcuts};

    let platform = if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Desktop };
    let mut text = String::new();
    for menu in MENUS {
        text.push_str(menu.title);
        text.push('\n');
        for item in menu.items {
            if let MenuItem::Command(command) = item {
                let chord = shortcuts(*command, platform).first().map(|chord| chord.label(platform));
                // Writing into a String cannot fail.
                let _ = writeln!(text, "  {:<32} {}", command.label(), chord.unwrap_or_default());
            }
        }
    }
    text
}
