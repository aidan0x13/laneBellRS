//! Persisted user preferences, stored at `$XDG_CONFIG_HOME/lanebellrs/config.toml`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Which side of the clock the countdown sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CountdownSide {
    Left,
    Right,
}

/// How much detail the countdown shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CountdownStyle {
    /// Always `MM:SS`.
    Full,
    /// Whole minutes until the warning threshold, then `MM:SS`.
    MinutesUntilWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClockFormat {
    /// Follow the desktop's own 12/24 hour setting.
    Auto,
    H12,
    H24,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub countdown_side: CountdownSide,
    pub countdown_style: CountdownStyle,
    pub clock_format: ClockFormat,
    /// Text placed between the clock and the countdown.
    pub separator: String,
    /// Minutes left in a period at which the applet starts asking for attention.
    pub warn_minutes: i64,
    /// Run the normal schedule on Saturday and Sunday too.
    pub weekend_schedule: bool,
    /// Add a clock to the panel. Off by default: GNOME's top bar already has one.
    pub show_clock: bool,
    /// Tag the countdown with the period it belongs to, e.g. `P7 27:56`.
    pub show_period: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            countdown_side: CountdownSide::Right,
            countdown_style: CountdownStyle::Full,
            clock_format: ClockFormat::Auto,
            separator: " · ".to_string(),
            warn_minutes: 5,
            weekend_schedule: false,
            show_clock: false,
            show_period: true,
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        let dir = match std::env::var_os("XDG_CONFIG_HOME") {
            Some(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => PathBuf::from(std::env::var_os("HOME")?).join(".config"),
        };
        Some(dir.join("lanebellrs").join("config.toml"))
    }

    /// Loads the config, falling back to defaults if it is missing or unreadable.
    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        match toml::from_str(&text) {
            Ok(config) => config,
            Err(err) => {
                eprintln!("lanebellrs: ignoring {}: {err}", path.display());
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        let Some(dir) = path.parent() else { return };
        if let Err(err) = std::fs::create_dir_all(dir) {
            eprintln!("lanebellrs: could not create {}: {err}", dir.display());
            return;
        }
        match toml::to_string_pretty(self) {
            Ok(text) => {
                if let Err(err) = std::fs::write(&path, text) {
                    eprintln!("lanebellrs: could not write {}: {err}", path.display());
                }
            }
            Err(err) => eprintln!("lanebellrs: could not serialize config: {err}"),
        }
    }

    /// Resolves [`ClockFormat::Auto`] against the desktop setting, which the GUI
    /// reports through [`set_desktop_prefers_24_hour`]. Without it (the genmon
    /// helper, which must stay free of GIO) `Auto` means 12-hour.
    pub fn uses_24_hour_clock(&self) -> bool {
        match self.clock_format {
            ClockFormat::H12 => false,
            ClockFormat::H24 => true,
            ClockFormat::Auto => DESKTOP_PREFERS_24_HOUR.get().copied().unwrap_or(false),
        }
    }
}

static DESKTOP_PREFERS_24_HOUR: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Records the desktop's 12/24-hour preference. Only the first call counts.
pub fn set_desktop_prefers_24_hour(prefers: bool) {
    let _ = DESKTOP_PREFERS_24_HOUR.set(prefers);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip_through_toml() {
        let config = Config::default();
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), config);
    }

    #[test]
    fn partial_files_fill_in_defaults() {
        let config: Config = toml::from_str("countdown_side = \"left\"").unwrap();
        assert_eq!(config.countdown_side, CountdownSide::Left);
        assert_eq!(config.warn_minutes, Config::default().warn_minutes);
    }
}
