//! Opens and saves projects.

use rocket_timeline::{Timeline, project};
use std::path::{Path, PathBuf};

const EXTENSION: &str = "rocket";

fn dialog(title: &str) -> rfd::FileDialog {
    rfd::FileDialog::new().set_title(title).add_filter("Rocket project", &[EXTENSION])
}

pub fn ask_open() -> Option<PathBuf> {
    dialog("Open project").pick_file()
}

pub fn ask_save() -> Option<PathBuf> {
    dialog("Save project").set_file_name(format!("rocket.{EXTENSION}")).save_file()
}

pub fn read(path: &Path) -> Result<Timeline, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Could not open: {e}"))?;
    project::from_text(&text)
}

/// Writes a new file first and then swaps it in, so a crash or a full disk
/// can't destroy the version you already had.
pub fn write(path: &Path, timeline: &Timeline) -> Result<(), String> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    std::fs::write(&partial, project::to_text(timeline))
        .and_then(|()| std::fs::rename(&partial, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&partial);
            format!("Could not save: {e}")
        })
}
