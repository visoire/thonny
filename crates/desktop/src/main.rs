//! The native shell. Phase 0 is a skeleton: it takes the standard layout, menus and commands from
//! `thonny-app`, and says plainly what is missing.

#[cfg(feature = "gui")]
mod window;

#[cfg(feature = "gui")]
fn main() -> std::process::ExitCode {
    window::run()
}

/// Without a window: lists what the shell will offer, and fails, because nothing was started.
#[cfg(not(feature = "gui"))]
fn main() -> std::process::ExitCode {
    println!("Thonny desktop is not built yet. Build with `--features gui` for the window skeleton.\n");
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
