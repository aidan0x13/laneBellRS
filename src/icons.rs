//! Icon names, and finding them when the applet runs straight from `target/`.

use std::path::{Path, PathBuf};

pub const APP_ID: &str = "org.lanetech.LaneBellRS";
/// Panel icon. An Ayatana label is only drawn when the item has an icon, so this
/// has to resolve or the countdown will not appear at all.
pub const PANEL: &str = "org.lanetech.LaneBellRS-symbolic";
/// Panel icon for the last few minutes of a period.
pub const PANEL_RINGING: &str = "org.lanetech.LaneBellRS-ringing-symbolic";

/// An extra icon theme search path containing our `hicolor` tree, or `None` when
/// the icons are already installed somewhere the theme looks by default.
pub fn search_path() -> Option<PathBuf> {
    candidates().into_iter().find(|dir| has_panel_icon(dir))
}

fn candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(dir) = std::env::var_os("LANEBELLRS_ICON_PATH") {
        dirs.push(PathBuf::from(dir));
    }

    if let Ok(exe) = std::env::current_exe() {
        // Installed next to a prefix: <prefix>/bin/lanebellrs -> <prefix>/share/icons
        if let Some(prefix) = exe.parent().and_then(Path::parent) {
            dirs.push(prefix.join("share").join("icons"));
        }
        // Built by cargo: <repo>/target/<profile>/lanebellrs -> <repo>/data/icons
        if let Some(repo) = exe.parent().and_then(Path::parent).and_then(Path::parent) {
            dirs.push(repo.join("data").join("icons"));
        }
    }

    dirs
}

fn has_panel_icon(dir: &Path) -> bool {
    dir.join("hicolor")
        .join("symbolic")
        .join("apps")
        .join(format!("{PANEL}.svg"))
        .is_file()
}

/// Teaches GTK about the same path, so the window and its icon agree.
pub fn register_with_gtk() {
    let Some(path) = search_path() else { return };
    let Some(display) = gtk::gdk::Display::default() else { return };
    gtk::IconTheme::for_display(&display).add_search_path(path);
}
