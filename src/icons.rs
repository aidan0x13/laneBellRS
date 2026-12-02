//! Icon names, and finding them when the applet runs straight from `target/`.

use std::path::{Path, PathBuf};

pub const APP_ID: &str = "org.lanetech.LaneBellRS";
/// Panel icon. An Ayatana label is only drawn when the item has an icon, so this
/// has to resolve or the countdown will not appear at all.
pub const PANEL: &str = "org.lanetech.LaneBellRS-symbolic";
/// Panel icon for the last few minutes of a period.
pub const PANEL_RINGING: &str = "org.lanetech.LaneBellRS-ringing-symbolic";

pub fn panel_for(snapshot: &crate::app::Snapshot) -> &'static str {
    if snapshot.warn { PANEL_RINGING } else { PANEL }
}

/// An extra icon theme search path containing our `hicolor` tree, or `None` when
/// the icons are already installed somewhere the theme looks by default.
///
/// Installed icons always win: panel hosts handle a custom theme path less
/// reliably than the standard lookup.
pub fn search_path() -> Option<PathBuf> {
    if standard_dirs().iter().any(|dir| has_panel_icon(dir)) {
        return None;
    }
    candidates().into_iter().find(|dir| has_panel_icon(dir))
}

/// `$XDG_DATA_HOME/icons` and `$XDG_DATA_DIRS/*/icons`, per the icon theme spec.
fn standard_dirs() -> Vec<PathBuf> {
    let env_path = |name| std::env::var_os(name).filter(|v| !v.is_empty());

    let data_home = env_path("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| env_path("HOME").map(|home| PathBuf::from(home).join(".local/share")));
    let data_dirs = env_path("XDG_DATA_DIRS")
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());

    data_home
        .into_iter()
        .chain(std::env::split_paths(&data_dirs))
        .map(|dir| dir.join("icons"))
        .collect()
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
