//! Works out where in the bell schedule "now" falls, and how long until the next bell.

use chrono::{DateTime, TimeZone, Timelike};

use crate::schedule::{Minutes, Period, Schedule, format_bell};

/// What the countdown is counting down to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No schedule for today at all (weekend, or overridden off).
    NoSchool,
    /// Before the first bell.
    BeforeSchool,
    /// Inside a period; counting down to its end bell.
    InPeriod,
    /// Between two periods; counting down to the next start bell.
    Passing,
    /// The last bell has rung.
    AfterSchool,
}

#[derive(Debug, Clone)]
pub struct Status {
    pub phase: Phase,
    pub schedule: Option<&'static Schedule>,
    pub current: Option<Period>,
    pub next: Option<Period>,
    /// Seconds until the next bell, or `None` when nothing is coming.
    pub remaining: Option<i64>,
}

impl Status {
    /// Short name for the current phase, e.g. `Period 3` or `Passing`.
    pub fn phase_text(&self) -> String {
        match self.phase {
            Phase::InPeriod => self
                .current
                .map(|p| p.label.to_string())
                .unwrap_or_else(|| "In class".into()),
            Phase::Passing => "Passing period".into(),
            Phase::BeforeSchool => "Before school".into(),
            Phase::AfterSchool => "After school".into(),
            Phase::NoSchool => "No school".into(),
        }
    }

    /// What the countdown means, e.g. `until Period 4`.
    pub fn countdown_caption(&self) -> Option<String> {
        match self.phase {
            Phase::InPeriod => Some(match self.next {
                Some(next) => format!("left in {} · next {}", self.phase_text(), next.label),
                None => format!("left in {}", self.phase_text()),
            }),
            Phase::Passing => self.next.map(|next| format!("until {}", next.label)),
            Phase::BeforeSchool => self.next.map(|next| format!("until {}", next.label)),
            Phase::AfterSchool | Phase::NoSchool => None,
        }
    }

    /// The range of the current period, e.g. `9:50 – 10:40`.
    pub fn current_range(&self) -> Option<String> {
        self.current.map(format_range)
    }

    pub fn next_range(&self) -> Option<String> {
        self.next.map(format_range)
    }

    pub fn is_live(&self) -> bool {
        matches!(self.phase, Phase::InPeriod | Phase::Passing | Phase::BeforeSchool)
    }
}

pub fn format_range(period: Period) -> String {
    format!("{} – {}", format_bell(period.start), format_bell(period.end))
}

/// Formats a countdown as `MM:SS`, rolling over to `H:MM:SS` past an hour.
pub fn format_countdown(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (h, m, s) = (seconds / 3600, (seconds / 60) % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Formats a countdown as whole minutes, rounded up, e.g. `13 min`.
pub fn format_countdown_coarse(seconds: i64) -> String {
    let minutes = (seconds.max(0) + 59) / 60;
    if minutes == 1 { "1 min".to_string() } else { format!("{minutes} min") }
}

pub fn evaluate<Tz: TimeZone>(now: &DateTime<Tz>, schedule: Option<&'static Schedule>) -> Status {
    let Some(schedule) = schedule else {
        return Status {
            phase: Phase::NoSchool,
            schedule: None,
            current: None,
            next: None,
            remaining: None,
        };
    };

    let seconds_into_day = now.hour() as i64 * 3600 + now.minute() as i64 * 60 + now.second() as i64;
    let secs_until = |bell: Minutes| bell as i64 * 60 - seconds_into_day;

    for (i, period) in schedule.periods.iter().enumerate() {
        let next = schedule.periods.get(i + 1).copied();

        if secs_until(period.start) > 0 {
            // We have not reached this period yet, so the gap before it is where we are.
            let phase = if i == 0 { Phase::BeforeSchool } else { Phase::Passing };
            return Status {
                phase,
                schedule: Some(schedule),
                current: None,
                next: Some(*period),
                remaining: Some(secs_until(period.start)),
            };
        }

        if secs_until(period.end) > 0 {
            return Status {
                phase: Phase::InPeriod,
                schedule: Some(schedule),
                current: Some(*period),
                next,
                remaining: Some(secs_until(period.end)),
            };
        }
    }

    Status {
        phase: Phase::AfterSchool,
        schedule: Some(schedule),
        current: schedule.periods.last().copied(),
        next: None,
        remaining: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schedule::{self, PeriodLabel, ScheduleId};
    use chrono::NaiveDate;
    use chrono_tz::America::Chicago;

    fn chicago(h: u32, m: u32, s: u32) -> DateTime<chrono_tz::Tz> {
        NaiveDate::from_ymd_opt(2026, 12, 2)
            .unwrap()
            .and_hms_opt(h, m, s)
            .unwrap()
            .and_local_timezone(Chicago)
            .unwrap()
    }

    fn normal() -> Option<&'static Schedule> {
        Some(schedule::by_id(ScheduleId::Normal))
    }

    #[test]
    fn counts_down_to_the_end_of_the_current_period() {
        let status = evaluate(&chicago(10, 0, 0), normal());
        assert_eq!(status.phase, Phase::InPeriod);
        assert_eq!(status.current.unwrap().label, PeriodLabel::Numbered(3));
        assert_eq!(status.next.unwrap().label, PeriodLabel::Numbered(4));
        assert_eq!(status.remaining, Some(40 * 60));
    }

    #[test]
    fn counts_down_to_the_next_start_during_passing() {
        let status = evaluate(&chicago(8, 52, 30), normal());
        assert_eq!(status.phase, Phase::Passing);
        assert!(status.current.is_none());
        assert_eq!(status.next.unwrap().label, PeriodLabel::Numbered(2));
        assert_eq!(status.remaining, Some(150));
    }

    #[test]
    fn counts_down_to_the_first_bell() {
        let status = evaluate(&chicago(7, 30, 0), normal());
        assert_eq!(status.phase, Phase::BeforeSchool);
        assert_eq!(status.remaining, Some(30 * 60));
    }

    #[test]
    fn stops_after_the_last_bell() {
        let status = evaluate(&chicago(16, 0, 0), normal());
        assert_eq!(status.phase, Phase::AfterSchool);
        assert_eq!(status.remaining, None);
        assert!(!status.is_live());
    }

    #[test]
    fn the_end_bell_starts_the_next_passing_period() {
        let status = evaluate(&chicago(8, 50, 0), normal());
        assert_eq!(status.phase, Phase::Passing);
    }

    #[test]
    fn the_start_bell_puts_us_in_the_period() {
        let status = evaluate(&chicago(8, 0, 0), normal());
        assert_eq!(status.phase, Phase::InPeriod);
        assert_eq!(status.remaining, Some(50 * 60));
    }

    #[test]
    fn no_schedule_means_no_countdown() {
        let status = evaluate(&chicago(10, 0, 0), None);
        assert_eq!(status.phase, Phase::NoSchool);
        assert!(status.remaining.is_none());
    }

    #[test]
    fn back_to_back_periods_have_no_passing_gap() {
        // PSAT lunch ends at 1:30 and period 7 starts at 1:30.
        let psat = Some(schedule::by_id(ScheduleId::FallPsat));
        let status = evaluate(&chicago(13, 30, 0), psat);
        assert_eq!(status.phase, Phase::InPeriod);
        assert_eq!(status.current.unwrap().label, PeriodLabel::Numbered(7));
    }

    #[test]
    fn countdowns_format_as_expected() {
        assert_eq!(format_countdown(90), "01:30");
        assert_eq!(format_countdown(0), "00:00");
        assert_eq!(format_countdown(3671), "1:01:11");
        assert_eq!(format_countdown_coarse(90), "2 min");
        assert_eq!(format_countdown_coarse(60), "1 min");
    }
}
