//! Output for XFCE's Generic Monitor (genmon) panel plugin.
//!
//! XFCE's status tray draws icons only, so the countdown text has to come from
//! genmon instead: the plugin runs `lanebellrs --genmon` every second and shows
//! what it prints. See <https://docs.xfce.org/panel-plugins/xfce4-genmon-plugin/start>.

use crate::app::Snapshot;
use crate::icons;

/// Renders one genmon frame. `click` is the command run when the panel item is
/// clicked; genmon splits it like a shell would, so it must already be quoted.
pub fn render(snapshot: &Snapshot, click: &str) -> String {
    let click = escape(click);
    let mut out = String::new();

    // The icon is always present so there is something to click after school.
    out.push_str(&format!(
        "<icon>{}</icon><iconclick>{click}</iconclick>",
        icons::panel_for(snapshot)
    ));

    let label = &snapshot.panel.label;
    if !label.is_empty() {
        // Tabular digits stop the panel from shifting as the seconds tick.
        let weight = if snapshot.warn { "bold" } else { "normal" };
        out.push_str(&format!(
            "<txt><span font_features='tnum' weight='{weight}'>{}</span></txt>\
             <txtclick>{click}</txtclick>",
            escape(label)
        ));
    }

    let mut tooltip = vec![snapshot.summary()];
    tooltip.extend(snapshot.details());
    out.push_str(&format!("<tool>{}</tool>", escape(&tooltip.join("\n"))));

    out
}

/// The command genmon should run to open the schedule window: the `lanebellrs`
/// installed beside this helper, or whichever one is on `PATH`.
pub fn click_command() -> String {
    let beside = std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name("lanebellrs"))
        .filter(|gui| gui.is_file())
        .and_then(|gui| gui.to_str().map(str::to_owned));
    let gui = beside.unwrap_or_else(|| "lanebellrs".to_string());
    format!("{} --window", shell_quote(&gui))
}

/// Escapes text for genmon, whose tags are parsed as XML and whose `<txt>` and
/// `<tool>` bodies are Pango markup.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\'' => out.push_str("&apos;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

fn shell_quote(word: &str) -> String {
    let plain = word
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+=:,@".contains(c));
    if plain && !word.is_empty() {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppState, PanelText};
    use crate::config::Config;

    fn snapshot(label: &str, warn: bool) -> Snapshot {
        let mut snapshot = AppState::new(Config::default()).snapshot();
        snapshot.panel = PanelText { label: label.into(), guide: String::new() };
        snapshot.warn = warn;
        snapshot
    }

    #[test]
    fn shows_the_countdown_and_opens_the_window_on_click() {
        let out = render(&snapshot("P7 17:52", false), "lanebellrs --window");
        assert!(out.contains("<txt><span font_features='tnum' weight='normal'>P7 17:52</span></txt>"));
        assert!(out.contains("<txtclick>lanebellrs --window</txtclick>"));
        assert!(out.contains("<iconclick>lanebellrs --window</iconclick>"));
        assert!(out.contains(&format!("<icon>{}</icon>", icons::PANEL)));
    }

    #[test]
    fn rings_and_bolds_near_the_bell() {
        let out = render(&snapshot("P7 02:00", true), "x");
        assert!(out.contains(&format!("<icon>{}</icon>", icons::PANEL_RINGING)));
        assert!(out.contains("weight='bold'"));
    }

    #[test]
    fn keeps_a_clickable_icon_when_there_is_no_countdown() {
        let out = render(&snapshot("", false), "x");
        assert!(!out.contains("<txt>"));
        assert!(out.contains("<iconclick>x</iconclick>"));
    }

    #[test]
    fn escapes_markup() {
        let out = render(&snapshot("a<b & 'c'", false), "x");
        assert!(out.contains("a&lt;b &amp; &apos;c&apos;"));
    }

    #[test]
    fn quotes_paths_with_spaces() {
        assert_eq!(shell_quote("/usr/bin/lanebellrs"), "/usr/bin/lanebellrs");
        assert_eq!(shell_quote("/home/me/my apps/lanebellrs"), "'/home/me/my apps/lanebellrs'");
        assert_eq!(shell_quote("/it's/here"), r"'/it'\''s/here'");
    }
}
