//! Shared state and the panel text both the tray and the window render from.

use std::sync::{Arc, Mutex};

use chrono::{DateTime, Timelike};
use chrono_tz::America::Chicago;
use chrono_tz::Tz;

use crate::config::{Config, CountdownSide, CountdownStyle};
use crate::schedule::{self, Schedule, ScheduleId};
use crate::status::{self, Phase, Status};

/// Lane Tech runs on Chicago time regardless of where this is running.
pub const SCHOOL_TZ: Tz = Chicago;

pub fn now() -> DateTime<Tz> {
    chrono::Utc::now().with_timezone(&SCHOOL_TZ)
}

#[derive(Debug)]
pub struct AppState {
    pub config: Config,
    /// `None` picks the schedule from the calendar; `Some` pins it.
    pub override_schedule: Option<ScheduleId>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self { config, override_schedule: None }
    }

    pub fn shared(config: Config) -> Shared {
        Arc::new(Mutex::new(Self::new(config)))
    }

    /// The schedule in effect right now.
    pub fn active_schedule(&self, at: &DateTime<Tz>) -> Option<&'static Schedule> {
        if let Some(id) = self.override_schedule {
            return Some(schedule::by_id(id));
        }
        match schedule::auto_for(at.date_naive()) {
            Some(schedule) => Some(schedule),
            // Weekends have no bells, unless the user asked for them anyway.
            None if self.config.weekend_schedule => Some(schedule::by_id(ScheduleId::Normal)),
            None => None,
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let at = now();
        let schedule = self.active_schedule(&at);
        let status = status::evaluate(&at, schedule);
        Snapshot {
            panel: panel_text(&self.config, &at, &status),
            clock: format_clock(&self.config, &at, true),
            status,
            is_override: self.override_schedule.is_some(),
            warn: false,
        }
        .with_warning(self.config.warn_minutes)
    }
}

pub type Shared = Arc<Mutex<AppState>>;

/// Locks the shared state, recovering rather than cascading if a holder panicked.
pub fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, AppState> {
    shared.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Everything the UI needs for one frame.
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub panel: PanelText,
    /// The clock on its own, for the big display in the window.
    pub clock: String,
    pub status: Status,
    pub is_override: bool,
    /// The current period is inside the warning threshold.
    pub warn: bool,
}

impl Snapshot {
    fn with_warning(mut self, warn_minutes: i64) -> Self {
        self.warn = matches!(self.status.phase, Phase::InPeriod)
            && self.status.remaining.is_some_and(|s| s <= warn_minutes * 60);
        self
    }

    /// One-line summary used for the tray tooltip and the menu header.
    pub fn summary(&self) -> String {
        let phase = self.status.phase_text();
        match (self.status.remaining, self.status.countdown_caption()) {
            (Some(secs), Some(caption)) => {
                format!("{} {}", status::format_countdown(secs), caption)
            }
            _ => phase,
        }
    }

    pub fn schedule_name(&self) -> &'static str {
        self.status.schedule.map(|s| s.name).unwrap_or("No school today")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PanelText {
    /// What goes in the panel.
    pub label: String,
    /// The widest string the label can become, so the panel stops twitching.
    pub guide: String,
}

/// Builds the panel label: the clock with the countdown beside it.
pub fn panel_text(config: &Config, at: &DateTime<Tz>, status: &Status) -> PanelText {
    let clock = config.show_clock.then(|| format_clock(config, at, false));
    let countdown = status.remaining.map(|secs| format_countdown(config, secs));

    let label = match (clock, countdown) {
        (Some(clock), Some(countdown)) => match config.countdown_side {
            CountdownSide::Right => format!("{clock}{}{countdown}", config.separator),
            CountdownSide::Left => format!("{countdown}{}{clock}", config.separator),
        },
        (Some(clock), None) => clock,
        (None, Some(countdown)) => countdown,
        (None, None) => String::new(),
    };

    PanelText { label, guide: guide_for(config) }
}

/// The widest label the current settings can produce. `0` is not the widest digit
/// in most panel fonts, so the guide uses `8`s and the long meridiem.
fn guide_for(config: &Config) -> String {
    let clock = config.show_clock.then(|| {
        if config.uses_24_hour_clock() { "88:88".to_string() } else { "88:88 AM".to_string() }
    });
    let countdown = Some("88:88".to_string());

    match (clock, countdown) {
        (Some(clock), Some(countdown)) => format!("{clock}{}{countdown}", config.separator),
        (Some(clock), None) => clock,
        (None, Some(countdown)) => countdown,
        (None, None) => String::new(),
    }
}

fn format_countdown(config: &Config, seconds: i64) -> String {
    match config.countdown_style {
        CountdownStyle::Full => status::format_countdown(seconds),
        CountdownStyle::MinutesUntilWarning => {
            if seconds <= config.warn_minutes * 60 {
                status::format_countdown(seconds)
            } else {
                status::format_countdown_coarse(seconds)
            }
        }
    }
}

/// `with_seconds` is for the big clock in the window, which ticks visibly.
pub fn format_clock(config: &Config, at: &DateTime<Tz>, with_seconds: bool) -> String {
    let (h, m, s) = (at.hour(), at.minute(), at.second());
    if config.uses_24_hour_clock() {
        if with_seconds { format!("{h:02}:{m:02}:{s:02}") } else { format!("{h:02}:{m:02}") }
    } else {
        let meridiem = if h < 12 { "AM" } else { "PM" };
        let hour12 = match h % 12 {
            0 => 12,
            h => h,
        };
        if with_seconds {
            format!("{hour12}:{m:02}:{s:02} {meridiem}")
        } else {
            format!("{hour12}:{m:02} {meridiem}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ClockFormat;
    use chrono::NaiveDate;

    fn at(h: u32, m: u32, s: u32) -> DateTime<Tz> {
        NaiveDate::from_ymd_opt(2026, 12, 2)
            .unwrap()
            .and_hms_opt(h, m, s)
            .unwrap()
            .and_local_timezone(SCHOOL_TZ)
            .unwrap()
    }

    fn config() -> Config {
        Config { clock_format: ClockFormat::H12, ..Config::default() }
    }

    #[test]
    fn countdown_sits_right_of_the_clock_by_default() {
        let state = AppState::new(config());
        let moment = at(10, 0, 0);
        let schedule = state.active_schedule(&moment);
        let status = status::evaluate(&moment, schedule);
        // Wednesday is an advisory day: period 2 runs 9:32 - 10:14.
        assert_eq!(panel_text(&state.config, &moment, &status).label, "10:00 AM · 14:00");
    }

    #[test]
    fn countdown_can_move_to_the_left() {
        let cfg = Config { countdown_side: CountdownSide::Left, ..config() };
        let moment = at(10, 0, 0);
        let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
        assert_eq!(panel_text(&cfg, &moment, &status).label, "14:00 · 10:00 AM");
    }

    #[test]
    fn after_school_leaves_just_the_clock() {
        let moment = at(16, 30, 0);
        let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
        assert_eq!(panel_text(&config(), &moment, &status).label, "4:30 PM");
    }

    #[test]
    fn hiding_the_clock_leaves_just_the_countdown() {
        let cfg = Config { show_clock: false, ..config() };
        let moment = at(10, 0, 0);
        let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
        assert_eq!(panel_text(&cfg, &moment, &status).label, "14:00");
    }

    #[test]
    fn coarse_style_switches_to_seconds_near_the_bell() {
        let cfg = Config { countdown_style: CountdownStyle::MinutesUntilWarning, ..config() };
        let early = at(10, 0, 0);
        let late = at(10, 58, 0);
        let schedule = schedule::auto_for(early.date_naive());
        assert_eq!(panel_text(&cfg, &early, &status::evaluate(&early, schedule)).label, "10:00 AM · 14 min");
        assert_eq!(panel_text(&cfg, &late, &status::evaluate(&late, schedule)).label, "10:58 AM · 03:00");
    }

    #[test]
    fn weekends_show_only_the_clock_unless_asked() {
        let saturday = NaiveDate::from_ymd_opt(2026, 12, 5)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap()
            .and_local_timezone(SCHOOL_TZ)
            .unwrap();

        let off = AppState::new(config());
        assert!(off.active_schedule(&saturday).is_none());

        let on = AppState::new(Config { weekend_schedule: true, ..config() });
        assert_eq!(on.active_schedule(&saturday).unwrap().id, ScheduleId::Normal);
    }

    #[test]
    fn an_override_pins_the_schedule() {
        let mut state = AppState::new(config());
        state.override_schedule = Some(ScheduleId::FallPsat);
        assert_eq!(state.active_schedule(&at(10, 0, 0)).unwrap().id, ScheduleId::FallPsat);
    }

    #[test]
    fn the_guide_is_never_narrower_than_the_label() {
        let cfg = config();
        let moment = at(10, 0, 0);
        let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
        let panel = panel_text(&cfg, &moment, &status);
        assert!(panel.guide.len() >= panel.label.len());
    }

    #[test]
    fn twentyfour_hour_clock_drops_the_meridiem() {
        let cfg = Config { clock_format: ClockFormat::H24, ..config() };
        assert_eq!(format_clock(&cfg, &at(16, 5, 9), false), "16:05");
        assert_eq!(format_clock(&cfg, &at(16, 5, 9), true), "16:05:09");
    }
}
