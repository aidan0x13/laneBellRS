//! The detail window: a big clock, the live countdown, and the full day's bells.
//! Opened from the panel applet; closing it only hides it, the applet keeps running.

use std::cell::RefCell;

use adw::prelude::*;

use crate::app::{self, Shared, Snapshot};
use crate::schedule::{Period, Schedule, ScheduleId};
use crate::status::{self, Phase};

const CSS: &str = "
.bell-clock {
    font-size: 44pt;
    font-weight: 300;
    font-feature-settings: 'tnum';
}
.bell-countdown {
    font-size: 64pt;
    font-weight: 700;
    font-feature-settings: 'tnum';
}
.bell-countdown.warn { color: @warning_color; }
.bell-countdown.idle { opacity: 0.35; }
.bell-phase {
    font-size: 19pt;
    font-weight: 600;
}
.bell-row-now {
    background-color: alpha(@accent_bg_color, 0.18);
    font-weight: 700;
}
.bell-row-done { opacity: 0.45; }
.bell-time {
    font-feature-settings: 'tnum';
}
";

pub struct ScheduleWindow {
    window: adw::ApplicationWindow,
    title: adw::WindowTitle,
    clock: gtk::Label,
    phase: gtk::Label,
    countdown: gtk::Label,
    caption: gtk::Label,
    next_up: gtk::Label,
    periods: gtk::ListBox,
    rendered: RefCell<Option<ScheduleId>>,
    rows: RefCell<Vec<gtk::Widget>>,
    shared: Shared,
}

impl ScheduleWindow {
    /// `keep_alive` hides the window on close instead of destroying it, for when
    /// the panel applet owns the process and will want the window back later.
    pub fn new(app: &adw::Application, shared: Shared, keep_alive: bool) -> Self {
        install_css();

        let title = adw::WindowTitle::new("Bell Schedule", "");
        let header = adw::HeaderBar::builder().title_widget(&title).build();

        let clock = gtk::Label::builder().css_classes(["bell-clock"]).build();
        let phase = gtk::Label::builder().css_classes(["bell-phase", "dim-label"]).build();
        let countdown = gtk::Label::builder().css_classes(["bell-countdown"]).build();
        let caption = gtk::Label::builder()
            .css_classes(["dim-label"])
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        let next_up = gtk::Label::builder().css_classes(["dim-label"]).build();

        let hero = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(6)
            .margin_top(18)
            .margin_bottom(12)
            .build();
        hero.append(&clock);
        hero.append(&phase);
        hero.append(&countdown);
        hero.append(&caption);

        let periods = gtk::ListBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .css_classes(["boxed-list"])
            .build();

        let list_area = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(8)
            .margin_start(18)
            .margin_end(18)
            .margin_bottom(18)
            .build();
        list_area.append(&next_up);
        list_area.append(&periods);

        let scroller = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list_area)
            .build();

        let body = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
        body.append(&hero);
        body.append(&scroller);

        let toolbar = adw::ToolbarView::builder().content(&body).build();
        toolbar.add_top_bar(&header);

        let window = adw::ApplicationWindow::builder()
            .application(app)
            .title("Bell Schedule")
            .icon_name(crate::icons::APP_ID)
            .default_width(420)
            .default_height(640)
            .content(&toolbar)
            .hide_on_close(keep_alive)
            .build();

        Self {
            window,
            title,
            clock,
            phase,
            countdown,
            caption,
            next_up,
            periods,
            rendered: RefCell::new(None),
            rows: RefCell::new(Vec::new()),
            shared,
        }
    }

    pub fn present(&self) {
        self.refresh();
        self.window.present();
    }

    pub fn is_visible(&self) -> bool {
        self.window.is_visible()
    }

    /// Forces the period list to be rebuilt on the next refresh.
    pub fn invalidate(&self) {
        *self.rendered.borrow_mut() = None;
        self.refresh();
    }

    pub fn refresh(&self) {
        let (snapshot, clock) = {
            let state = app::lock(&self.shared);
            let snapshot = state.snapshot();
            let clock = app::format_clock(&state.config, &snapshot.at, true);
            (snapshot, clock)
        };

        self.clock.set_label(&clock);
        self.phase.set_label(&snapshot.status.phase_text());

        match snapshot.status.remaining {
            Some(secs) => {
                self.countdown.set_label(&status::format_countdown(secs));
                self.countdown.remove_css_class("idle");
            }
            None => {
                self.countdown.set_label("—:—");
                self.countdown.add_css_class("idle");
            }
        }
        if snapshot.warn {
            self.countdown.add_css_class("warn");
        } else {
            self.countdown.remove_css_class("warn");
        }

        self.caption.set_label(&snapshot.status.countdown_caption().unwrap_or_default());
        self.caption.set_visible(snapshot.status.countdown_caption().is_some());

        let subtitle = match snapshot.status.schedule {
            Some(schedule) if snapshot.is_override => {
                format!("{} · {} · pinned", schedule.name, schedule.day_span())
            }
            Some(schedule) => format!("{} · {}", schedule.name, schedule.day_span()),
            None => "No school today".to_string(),
        };
        self.title.set_subtitle(&subtitle);

        self.next_up.set_label(&match snapshot.status.next {
            Some(next) => format!("Up next: {} at {}", next.label, crate::schedule::format_bell(next.start)),
            None if snapshot.status.phase == Phase::AfterSchool => "That's the last bell.".into(),
            None => String::new(),
        });

        self.sync_periods(&snapshot);
    }

    fn sync_periods(&self, snapshot: &Snapshot) {
        let schedule = snapshot.status.schedule;
        let wanted = schedule.map(|s| s.id);

        if *self.rendered.borrow() != wanted {
            self.rebuild_periods(schedule);
            *self.rendered.borrow_mut() = wanted;
        }

        let Some(schedule) = schedule else { return };
        let current = snapshot.status.current.map(|p| p.start);

        for (row, period) in self.rows.borrow().iter().zip(schedule.periods) {
            let is_now = current == Some(period.start);
            let is_done = !is_now && snapshot.status.phase != Phase::BeforeSchool && {
                let next_start = snapshot.status.next.map(|n| n.start);
                match (current, next_start) {
                    (Some(start), _) => period.end <= start,
                    (None, Some(next)) => period.end <= next,
                    (None, None) => true,
                }
            };

            set_class(row, "bell-row-now", is_now);
            set_class(row, "bell-row-done", is_done);
        }
    }

    fn rebuild_periods(&self, schedule: Option<&'static Schedule>) {
        self.periods.remove_all();
        let mut rows = Vec::new();

        match schedule {
            Some(schedule) => {
                for period in schedule.periods {
                    let row = period_row(period);
                    self.periods.append(&row);
                    rows.push(row.upcast::<gtk::Widget>());
                }
            }
            None => {
                let placeholder = adw::ActionRow::builder()
                    .title("No bells today")
                    .subtitle("Pin a schedule from the panel menu to preview one.")
                    .build();
                self.periods.append(&placeholder);
            }
        }

        *self.rows.borrow_mut() = rows;
    }
}

fn period_row(period: &Period) -> adw::ActionRow {
    let times = gtk::Label::builder()
        .label(status::format_range(*period))
        .css_classes(["bell-time", "dim-label"])
        .build();

    let row = adw::ActionRow::builder()
        .title(period.label.to_string())
        .title_lines(1)
        .activatable(false)
        .build();
    row.add_suffix(&times);
    row
}

fn set_class(widget: &gtk::Widget, class: &str, on: bool) {
    if on {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// Points GTK at our icons when running uninstalled, so the window and the
/// panel agree.
pub fn register_icons() {
    let Some(path) = crate::icons::search_path() else { return };
    let Some(display) = gtk::gdk::Display::default() else { return };
    gtk::IconTheme::for_display(&display).add_search_path(path);
}

/// Reads GNOME's 12/24-hour clock setting, if this desktop has one.
pub fn desktop_prefers_24_hour() -> Option<bool> {
    use gtk::gio;

    const SCHEMA: &str = "org.gnome.desktop.interface";
    let source = gio::SettingsSchemaSource::default()?;
    source.lookup(SCHEMA, true)?;
    let settings = gio::Settings::new(SCHEMA);
    Some(settings.string("clock-format") == "24h")
}

fn install_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(CSS);

    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}
