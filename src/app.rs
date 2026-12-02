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
            at,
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
    /// The moment this snapshot describes.
    pub at: DateTime<Tz>,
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

    /// Tooltip body: the schedule, the current period, and what comes next.
    pub fn details(&self) -> Vec<String> {
        let status = &self.status;
        let mut lines = vec![match status.schedule {
            Some(schedule) => format!("{} schedule", schedule.name),
            None => "No school today".to_string(),
        }];

        if let (Some(current), Some(range)) = (status.current, status.current_range()) {
            lines.push(format!("{}: {range}", current.label));
        }
        if let Some(next) = status.next {
            lines.push(format!("Next: {} at {}", next.label, schedule::format_bell(next.start)));
        }
        lines
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PanelText {
    /// What goes in the panel.
    pub label: String,
    /// The widest string the label can become, so the panel stops twitching.
    pub guide: String,
}

/// Builds the panel label. The countdown is the point of the applet, so it leads;
/// the clock is opt-in because GNOME's top bar already shows one.
pub fn panel_text(config: &Config, at: &DateTime<Tz>, status: &Status) -> PanelText {
    let clock = config.show_clock.then(|| format_clock(config, at, false));
    let countdown = status.remaining.map(|secs| {
        let time = format_countdown(config, secs);
        match config.show_period.then(|| period_tag(status)).flatten() {
            Some(tag) => format!("{tag} {time}"),
            None => time,
        }
    });

    let label = match (clock, countdown) {
        (Some(clock), Some(countdown)) => match config.countdown_side {
            CountdownSide::Right => format!("{clock}{}{countdown}", config.separator),
            CountdownSide::Left => format!("{countdown}{}{clock}", config.separator),
        },
        (Some(clock), None) => clock,
        (None, Some(countdown)) => countdown,
        (None, None) => String::new(),
    };

    PanelText { label, guide: guide_for(config, status) }
}

/// Which period the countdown belongs to. An arrow means the period has not
/// started yet, so `P7 05:00` is "5 minutes left of 7th" and `→P8 05:00` is
/// "8th starts in 5 minutes".
fn period_tag(status: &Status) -> Option<String> {
    match status.phase {
        Phase::InPeriod => status.current.map(|p| p.label.short()),
        Phase::Passing | Phase::BeforeSchool => {
            status.next.map(|p| format!("→{}", p.label.short()))
        }
        Phase::AfterSchool | Phase::NoSchool => None,
    }
}

/// The widest label the current settings can produce, so the panel stops
/// resizing as the countdown ticks. `0` is not the widest digit in most panel
/// fonts, hence the `8`s.
fn guide_for(config: &Config, status: &Status) -> String {
    let clock = config.show_clock.then(|| {
        if config.uses_24_hour_clock() { "88:88".to_string() } else { "88:88 AM".to_string() }
    });

    let tag = config
        .show_period
        .then(|| status.schedule)
        .flatten()
        .and_then(|schedule| {
            schedule
                .periods
                .iter()
                .map(|p| p.label.short())
                .max_by_key(|label| label.chars().count())
        })
        .map(|widest| format!("→{widest} "))
        .unwrap_or_default();
    let countdown = format!("{tag}88:88");

    match clock {
        Some(clock) => match config.countdown_side {
            CountdownSide::Right => format!("{clock}{}{countdown}", config.separator),
            CountdownSide::Left => format!("{countdown}{}{clock}", config.separator),
        },
        None => countdown,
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

    fn label_at(cfg: &Config, h: u32, m: u32) -> String {
        let moment = at(h, m, 0);
        let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
        panel_text(cfg, &moment, &status).label
    }

    #[test]
    fn the_panel_shows_only_the_countdown_by_default() {
        // GNOME's top bar already has a clock, so the applet does not add another.
        // Wednesday is an advisory day: period 2 runs 9:32 - 10:14.
        assert_eq!(label_at(&config(), 10, 0), "P2 14:00");
    }

    #[test]
    fn an_arrow_marks_a_period_that_has_not_started() {
        // Advisory passing period between 2nd and 3rd.
        assert_eq!(label_at(&config(), 10, 16), "→P3 03:00");
        // Before the first bell.
        assert_eq!(label_at(&config(), 7, 30), "→P1 30:00");
    }

    #[test]
    fn the_period_tag_can_be_turned_off() {
        let cfg = Config { show_period: false, ..config() };
        assert_eq!(label_at(&cfg, 10, 0), "14:00");
    }

    #[test]
    fn the_clock_can_be_added_back_on_either_side() {
        let right = Config { show_clock: true, ..config() };
        assert_eq!(label_at(&right, 10, 0), "10:00 AM · P2 14:00");

        let left = Config { countdown_side: CountdownSide::Left, ..right };
        assert_eq!(label_at(&left, 10, 0), "P2 14:00 · 10:00 AM");
    }

    #[test]
    fn after_school_empties_the_panel() {
        assert_eq!(label_at(&config(), 16, 30), "");
    }

    #[test]
    fn after_school_still_shows_an_enabled_clock() {
        let cfg = Config { show_clock: true, ..config() };
        assert_eq!(label_at(&cfg, 16, 30), "4:30 PM");
    }

    #[test]
    fn coarse_style_switches_to_seconds_near_the_bell() {
        let cfg = Config { countdown_style: CountdownStyle::MinutesUntilWarning, ..config() };
        assert_eq!(label_at(&cfg, 10, 0), "P2 14 min");
        assert_eq!(label_at(&cfg, 10, 58), "P3 03:00");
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
        for cfg in [config(), Config { show_clock: true, ..config() }] {
            for (h, m) in [(7, 30), (10, 0), (10, 16), (14, 30)] {
                let moment = at(h, m, 0);
                let status = status::evaluate(&moment, schedule::auto_for(moment.date_naive()));
                let panel = panel_text(&cfg, &moment, &status);
                assert!(
                    panel.guide.chars().count() >= panel.label.chars().count(),
                    "guide {:?} is narrower than label {:?}",
                    panel.guide,
                    panel.label
                );
            }
        }
    }

    #[test]
    fn twentyfour_hour_clock_drops_the_meridiem() {
        let cfg = Config { clock_format: ClockFormat::H24, ..config() };
        assert_eq!(format_clock(&cfg, &at(16, 5, 9), false), "16:05");
        assert_eq!(format_clock(&cfg, &at(16, 5, 9), true), "16:05:09");
    }
}
