//! The desktop app. Everything but the window works without it, so that it is tested with a real
//! Python: files, the Python process and what the commands do. The window (feature "gui") draws
//! this.

pub mod backend;
pub mod documents;
pub mod ide;
pub mod picker;
pub mod places;
#[cfg(feature = "gui")]
pub mod window;
