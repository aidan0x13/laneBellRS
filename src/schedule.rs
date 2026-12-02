//! Bell schedule data for Lane Tech College Prep.
//!
//! Transcribed from <https://lanetech.org/bell-schedule-beta.html>. The source page
//! stores times as bare 12-hour strings ("1:25") and recovers the meridiem with a
//! heuristic; here they are resolved once into minutes past midnight so nothing has
//! to guess at runtime.

use chrono::{Datelike, NaiveDate, Weekday};

/// Minutes past local midnight.
pub type Minutes = u16;

const fn at(hour24: u16, minute: u16) -> Minutes {
    hour24 * 60 + minute
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodLabel {
    Numbered(u8),
    Named(&'static str),
}

impl std::fmt::Display for PeriodLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeriodLabel::Numbered(n) => write!(f, "Period {n}"),
            PeriodLabel::Named(name) => write!(f, "{name}"),
        }
    }
}

impl PeriodLabel {
    /// The compact form used in the panel, e.g. `P3` instead of `Period 3`.
    pub fn short(&self) -> String {
        match self {
            PeriodLabel::Numbered(n) => format!("P{n}"),
            PeriodLabel::Named(name) => (*name).to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Period {
    pub label: PeriodLabel,
    pub start: Minutes,
    pub end: Minutes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScheduleId {
    Normal,
    Advisory,
    WinterAssembly,
    FinalMonday,
    FinalTuesday,
    FinalWednesday,
    FirstDay,
    Week1Advisory,
    Homecoming,
    FallPsat,
    FallPreAct,
}

#[derive(Debug, Clone, Copy)]
pub struct Schedule {
    pub id: ScheduleId,
    pub name: &'static str,
    pub periods: &'static [Period],
}

impl Schedule {
    pub fn first_bell(&self) -> Minutes {
        self.periods.first().map(|p| p.start).unwrap_or(0)
    }

    pub fn last_bell(&self) -> Minutes {
        self.periods.last().map(|p| p.end).unwrap_or(0)
    }

    /// The span of the whole school day, e.g. `8:00 – 2:56`.
    pub fn day_span(&self) -> String {
        format!("{} – {}", format_bell(self.first_bell()), format_bell(self.last_bell()))
    }
}

use PeriodLabel::{Named, Numbered};

macro_rules! periods {
    ($($label:expr, $sh:expr, $sm:expr, $eh:expr, $em:expr;)*) => {
        &[$(Period { label: $label, start: at($sh, $sm), end: at($eh, $em) }),*]
    };
}

const NORMAL: &[Period] = periods! {
    Numbered(1),  8, 0,  8, 50;
    Numbered(2),  8, 55, 9, 45;
    Numbered(3),  9, 50, 10, 40;
    Numbered(4), 10, 45, 11, 35;
    Numbered(5), 11, 40, 12, 30;
    Numbered(6), 12, 35, 13, 25;
    Numbered(7), 13, 30, 14, 20;
    Numbered(8), 14, 25, 15, 15;
};

const ADVISORY: &[Period] = periods! {
    Numbered(1),       8, 0,  8, 42;
    Named("Advisory"), 8, 47, 9, 27;
    Numbered(2),       9, 32, 10, 14;
    Numbered(3),      10, 19, 11, 1;
    Numbered(4),      11, 6,  11, 48;
    Numbered(5),      11, 53, 12, 35;
    Numbered(6),      12, 40, 13, 22;
    Numbered(7),      13, 27, 14, 9;
    Numbered(8),      14, 14, 14, 56;
};

const WINTER_ASSEMBLY: &[Period] = periods! {
    Numbered(1),      8, 0,  8, 50;
    Named("2 (A)"),   8, 55, 10, 15;
    Named("2 (B)"),  10, 20, 11, 40;
    Numbered(7),     11, 45, 12, 35;
    Numbered(8),     12, 40, 13, 30;
};

const FINAL_MONDAY: &[Period] = periods! {
    Named("Advisory"), 8, 0,  9, 40;
    Numbered(1),       9, 50, 11, 30;
    Numbered(2),      11, 40, 13, 20;
    Named("Lunch"),   13, 20, 14, 11;
};

const FINAL_TUESDAY: &[Period] = periods! {
    Numbered(7),       8, 0,  9, 40;
    Named("Advisory"), 9, 50, 11, 30;
    Numbered(8),      11, 40, 13, 20;
    Named("Lunch"),   13, 20, 14, 11;
};

const FINAL_WEDNESDAY: &[Period] = periods! {
    Numbered(3),  8, 0,  9, 40;
    Numbered(4),  9, 50, 11, 30;
    Numbered(5), 11, 40, 13, 20;
    Numbered(6), 13, 30, 15, 10;
};

const FIRST_DAY: &[Period] = periods! {
    Numbered(1),  8, 0,  9, 0;
    Numbered(2),  9, 5,  9, 45;
    Numbered(3),  9, 50, 10, 40;
    Numbered(4), 10, 45, 11, 35;
    Numbered(5), 11, 40, 12, 30;
    Numbered(6), 12, 35, 13, 25;
    Numbered(7), 13, 30, 14, 10;
    Numbered(8), 14, 15, 14, 55;
};

const WEEK1_ADVISORY: &[Period] = periods! {
    Numbered(1),       8, 0,  8, 40;
    Named("Advisory"), 8, 45, 9, 35;
    Numbered(2),       9, 40, 10, 20;
    Numbered(3),      10, 25, 11, 10;
    Numbered(4),      11, 15, 12, 0;
    Numbered(5),      12, 5,  12, 50;
    Numbered(6),      12, 55, 13, 40;
    Numbered(7),      13, 45, 14, 25;
    Numbered(8),      14, 30, 15, 10;
};

const HOMECOMING: &[Period] = periods! {
    Numbered(1),       8, 0,  8, 30;
    Named("Advisory"), 8, 35, 10, 15;
    Numbered(2),      10, 20, 10, 50;
    Numbered(3),      10, 55, 11, 25;
    Numbered(4),      11, 30, 12, 0;
    Numbered(5),      12, 5,  12, 35;
    Numbered(6),      12, 40, 13, 10;
    Numbered(7),      13, 15, 13, 45;
    Numbered(8),      13, 50, 14, 20;
};

const FALL_PSAT: &[Period] = periods! {
    Named("Testing"),  8, 0,  12, 30;
    Named("Lunch"),   12, 35, 13, 30;
    Numbered(7),      13, 30, 14, 20;
    Numbered(8),      14, 25, 15, 15;
};

const FALL_PRE_ACT: &[Period] = periods! {
    Named("Testing"),  8, 0,  12, 30;
    Named("Lunch"),   12, 35, 13, 30;
    Numbered(1),      13, 30, 14, 20;
    Numbered(2),      14, 25, 15, 15;
};

/// Every schedule, in the order shown in the schedule picker.
pub const ALL: &[Schedule] = &[
    Schedule { id: ScheduleId::Normal, name: "Normal", periods: NORMAL },
    Schedule { id: ScheduleId::Advisory, name: "Advisory", periods: ADVISORY },
    Schedule { id: ScheduleId::FirstDay, name: "First Day", periods: FIRST_DAY },
    Schedule { id: ScheduleId::Week1Advisory, name: "Week 1 Advisory", periods: WEEK1_ADVISORY },
    Schedule { id: ScheduleId::Homecoming, name: "Homecoming", periods: HOMECOMING },
    Schedule { id: ScheduleId::FallPsat, name: "PSAT", periods: FALL_PSAT },
    Schedule { id: ScheduleId::FallPreAct, name: "PreACT", periods: FALL_PRE_ACT },
    Schedule { id: ScheduleId::WinterAssembly, name: "Winter Assembly", periods: WINTER_ASSEMBLY },
    Schedule { id: ScheduleId::FinalMonday, name: "Finals (Monday)", periods: FINAL_MONDAY },
    Schedule { id: ScheduleId::FinalTuesday, name: "Finals (Tuesday)", periods: FINAL_TUESDAY },
    Schedule { id: ScheduleId::FinalWednesday, name: "Finals (Wednesday)", periods: FINAL_WEDNESDAY },
];

pub fn by_id(id: ScheduleId) -> &'static Schedule {
    ALL.iter().find(|s| s.id == id).expect("every ScheduleId is listed in ALL")
}

/// The schedule the school runs on a given date, mirroring the source page's
/// auto-switch rules. Weekends return `None` so the applet can fall back to a
/// plain clock instead of counting down to a bell that will not ring.
pub fn auto_for(date: NaiveDate) -> Option<&'static Schedule> {
    let (y, m, d) = (date.year(), date.month(), date.day());

    let special = match (y, m, d) {
        (2026, 8, 24) => Some(ScheduleId::FirstDay),
        (2026, 8, 25 | 26 | 27) => Some(ScheduleId::Week1Advisory),
        (2026, 10, 2) => Some(ScheduleId::Homecoming),
        (2026, 10, 8) => Some(ScheduleId::FallPsat),
        (2026, 10, 15) => Some(ScheduleId::FallPreAct),
        _ => None,
    };
    if let Some(id) = special {
        return Some(by_id(id));
    }

    match date.weekday() {
        Weekday::Sat | Weekday::Sun => None,
        Weekday::Wed => Some(by_id(ScheduleId::Advisory)),
        _ => Some(by_id(ScheduleId::Normal)),
    }
}

/// Formats minutes past midnight the way the bell schedule is written, e.g. `1:25`.
pub fn format_bell(minutes: Minutes) -> String {
    let hour24 = minutes / 60;
    let minute = minutes % 60;
    let hour12 = match hour24 % 12 {
        0 => 12,
        h => h,
    };
    format!("{hour12}:{minute:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods_are_ordered_and_non_overlapping() {
        for schedule in ALL {
            for pair in schedule.periods.windows(2) {
                let (a, b) = (&pair[0], &pair[1]);
                assert!(a.start < a.end, "{} {} is inverted", schedule.name, a.label);
                assert!(
                    a.end <= b.start,
                    "{}: {} overlaps {}",
                    schedule.name,
                    a.label,
                    b.label
                );
            }
        }
    }

    #[test]
    fn school_day_starts_at_eight() {
        for schedule in ALL {
            assert_eq!(schedule.first_bell(), at(8, 0), "{}", schedule.name);
        }
    }

    #[test]
    fn wednesday_is_an_advisory_day() {
        let wednesday = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        assert_eq!(auto_for(wednesday).unwrap().id, ScheduleId::Advisory);
    }

    #[test]
    fn weekends_have_no_schedule() {
        let saturday = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
        assert!(auto_for(saturday).is_none());
    }

    #[test]
    fn special_dates_win_over_the_weekday_rule() {
        let psat = NaiveDate::from_ymd_opt(2026, 10, 8).unwrap();
        assert_eq!(auto_for(psat).unwrap().id, ScheduleId::FallPsat);
    }

    #[test]
    fn bells_format_as_twelve_hour() {
        assert_eq!(format_bell(at(8, 0)), "8:00");
        assert_eq!(format_bell(at(13, 25)), "1:25");
        assert_eq!(format_bell(at(12, 30)), "12:30");
    }
}
