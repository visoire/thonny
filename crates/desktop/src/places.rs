//! Where the app keeps its own things on this computer.

use std::path::{Path, PathBuf};

use thonny_app::Settings;

use crate::documents::write_safely;

const NAME: &str = "thonny-rs";

fn variable(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute())
}

/// The user's own folder for the app's data. `None` when the system does not say where.
pub fn data_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        variable("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        variable("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        variable("XDG_DATA_HOME").or_else(|| variable("HOME").map(|home| home.join(".local/share")))
    };
    base.map(|base| base.join(NAME))
}

/// The user's home folder, where the shell starts.
pub fn home_dir() -> Option<PathBuf> {
    variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

pub fn load_settings(data: &Path) -> Settings {
    std::fs::read_to_string(data.join("settings.json")).map(|text| Settings::from_json(&text)).unwrap_or_default()
}

pub fn save_settings(data: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(data)?;
    write_safely(&data.join("settings.json"), settings.to_json().as_bytes())
}
