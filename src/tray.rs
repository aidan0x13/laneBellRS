//! The panel applet itself: a StatusNotifierItem whose Ayatana label carries the
//! clock and countdown. GNOME shows this in the top bar through the
//! "AppIndicator and KStatusNotifierItem Support" extension.

use ksni::menu::{CheckmarkItem, MenuItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Category, Status as TrayStatus, ToolTip, Tray};

use crate::app::{self, AppState, Shared, Snapshot};
use crate::config::{ClockFormat, CountdownSide, CountdownStyle};
use crate::schedule::{self, ALL};
use crate::status::{self, Phase};

/// Icon shown in the panel next to the label. The Ayatana label is only
/// rendered when an icon is present, so this is not optional.
const ICON: &str = "appointment-soon-symbolic";
const ICON_WARN: &str = "alarm-symbolic";

/// Messages the tray sends to the GTK main loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiCommand {
    ShowWindow,
    /// Settings changed; redraw the window if it is open.
    Refresh,
    Quit,
}

pub struct BellTray {
    shared: Shared,
    snapshot: Snapshot,
    ui: async_channel::Sender<UiCommand>,
}

impl BellTray {
    pub fn new(shared: Shared, ui: async_channel::Sender<UiCommand>) -> Self {
        let snapshot = app::lock(&shared).snapshot();
        Self { shared, snapshot, ui }
    }

    /// Re-reads the clock. Returns true if the panel label actually changed, so
    /// the caller can skip pointless D-Bus traffic.
    pub fn tick(&mut self) -> bool {
        let next = app::lock(&self.shared).snapshot();
        let changed = next.panel != self.snapshot.panel || next.warn != self.snapshot.warn;
        self.snapshot = next;
        changed
    }

    fn edit(&mut self, edit: impl FnOnce(&mut AppState)) {
        {
            let mut state = app::lock(&self.shared);
            edit(&mut state);
            state.config.save();
        }
        self.snapshot = app::lock(&self.shared).snapshot();
        self.notify(UiCommand::Refresh);
    }

    fn notify(&self, command: UiCommand) {
        // Unbounded channel, so this only fails once the main loop is gone.
        let _ = self.ui.try_send(command);
    }

    fn schedule_menu(&self) -> MenuItem<Self> {
        let state = app::lock(&self.shared);
        let auto_name = schedule::auto_for(app::now().date_naive())
            .map(|s| s.name)
            .unwrap_or("no school");

        let mut options = vec![RadioItem {
            label: format!("Automatic ({auto_name})"),
            ..Default::default()
        }];
        options.extend(ALL.iter().map(|s| RadioItem {
            label: s.name.to_string(),
            ..Default::default()
        }));

        let selected = match state.override_schedule {
            None => 0,
            Some(id) => ALL.iter().position(|s| s.id == id).map_or(0, |i| i + 1),
        };

        SubMenu {
            label: "Schedule".into(),
            submenu: vec![
                RadioGroup {
                    selected,
                    select: Box::new(|tray: &mut Self, index| {
                        tray.edit(|state| {
                            state.override_schedule =
                                index.checked_sub(1).and_then(|i| ALL.get(i)).map(|s| s.id);
                        });
                    }),
                    options,
                }
                .into(),
            ],
            ..Default::default()
        }
        .into()
    }

    fn panel_menu(&self) -> MenuItem<Self> {
        let config = app::lock(&self.shared).config.clone();

        let side = SubMenu {
            label: "Countdown position".into(),
            submenu: vec![
                RadioGroup {
                    selected: match config.countdown_side {
                        CountdownSide::Left => 0,
                        CountdownSide::Right => 1,
                    },
                    select: Box::new(|tray: &mut Self, index| {
                        let side =
                            if index == 0 { CountdownSide::Left } else { CountdownSide::Right };
                        tray.edit(move |state| state.config.countdown_side = side);
                    }),
                    options: vec![
                        RadioItem { label: "Left of clock".into(), ..Default::default() },
                        RadioItem { label: "Right of clock".into(), ..Default::default() },
                    ],
                }
                .into(),
            ],
            ..Default::default()
        };

        let style = SubMenu {
            label: "Countdown detail".into(),
            submenu: vec![
                RadioGroup {
                    selected: match config.countdown_style {
                        CountdownStyle::Full => 0,
                        CountdownStyle::MinutesUntilWarning => 1,
                    },
                    select: Box::new(|tray: &mut Self, index| {
                        let style = if index == 0 {
                            CountdownStyle::Full
                        } else {
                            CountdownStyle::MinutesUntilWarning
                        };
                        tray.edit(move |state| state.config.countdown_style = style);
                    }),
                    options: vec![
                        RadioItem { label: "Always minutes and seconds".into(), ..Default::default() },
                        RadioItem {
                            label: format!("Seconds in the last {} min", config.warn_minutes),
                            ..Default::default()
                        },
                    ],
                }
                .into(),
            ],
            ..Default::default()
        };

        let clock = SubMenu {
            label: "Clock".into(),
            submenu: vec![
                CheckmarkItem {
                    label: "Show clock".into(),
                    checked: config.show_clock,
                    activate: Box::new(|tray: &mut Self| {
                        tray.edit(|state| state.config.show_clock = !state.config.show_clock);
                    }),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                RadioGroup {
                    selected: match config.clock_format {
                        ClockFormat::Auto => 0,
                        ClockFormat::H12 => 1,
                        ClockFormat::H24 => 2,
                    },
                    select: Box::new(|tray: &mut Self, index| {
                        let format = match index {
                            1 => ClockFormat::H12,
                            2 => ClockFormat::H24,
                            _ => ClockFormat::Auto,
                        };
                        tray.edit(move |state| state.config.clock_format = format);
                    }),
                    options: vec![
                        RadioItem { label: "Match desktop".into(), ..Default::default() },
                        RadioItem { label: "12-hour".into(), ..Default::default() },
                        RadioItem { label: "24-hour".into(), ..Default::default() },
                    ],
                }
                .into(),
            ],
            ..Default::default()
        };

        SubMenu {
            label: "Panel".into(),
            submenu: vec![
                side.into(),
                style.into(),
                clock.into(),
                MenuItem::Separator,
                CheckmarkItem {
                    label: "Tag countdown with period".into(),
                    checked: config.show_period,
                    activate: Box::new(|tray: &mut Self| {
                        tray.edit(|state| state.config.show_period = !state.config.show_period);
                    }),
                    ..Default::default()
                }
                .into(),
                CheckmarkItem {
                    label: "Run on weekends".into(),
                    checked: config.weekend_schedule,
                    activate: Box::new(|tray: &mut Self| {
                        tray.edit(|state| {
                            state.config.weekend_schedule = !state.config.weekend_schedule;
                        });
                    }),
                    ..Default::default()
                }
                .into(),
            ],
            ..Default::default()
        }
        .into()
    }
}

impl Tray for BellTray {
    fn id(&self) -> String {
        "lanebellrs".into()
    }

    fn title(&self) -> String {
        "Lane Tech Bell Schedule".into()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> TrayStatus {
        TrayStatus::Active
    }

    fn icon_name(&self) -> String {
        if self.snapshot.warn { ICON_WARN.into() } else { ICON.into() }
    }

    fn x_ayatana_label(&self) -> String {
        self.snapshot.panel.label.clone()
    }

    fn x_ayatana_label_guide(&self) -> String {
        self.snapshot.panel.guide.clone()
    }

    fn icon_accessible_desc(&self) -> String {
        self.snapshot.summary()
    }

    fn tool_tip(&self) -> ToolTip {
        let status = &self.snapshot.status;
        let mut lines = vec![format!("{} schedule", self.snapshot.schedule_name())];

        if let Some(range) = status.current_range() {
            let label = status.current.map(|p| p.label.to_string()).unwrap_or_default();
            lines.push(format!("{label}: {range}"));
        }
        if let Some(next) = status.next {
            lines.push(format!(
                "Next: {} at {}",
                next.label,
                schedule::format_bell(next.start)
            ));
        }

        ToolTip {
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
            title: self.snapshot.summary(),
            description: lines.join("\n"),
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.notify(UiCommand::ShowWindow);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        self.notify(UiCommand::ShowWindow);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let header = match self.snapshot.status.phase {
            Phase::NoSchool => "No school today".to_string(),
            _ => self.snapshot.summary(),
        };

        let mut items = vec![
            StandardItem {
                label: header,
                enabled: false,
                ..Default::default()
            }
            .into(),
        ];

        if let Some(current) = self.snapshot.status.current {
            items.push(
                StandardItem {
                    label: format!("{}  {}", current.label, status::format_range(current)),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            );
        }

        items.extend([
            MenuItem::Separator,
            StandardItem {
                label: "Show schedule…".into(),
                icon_name: "view-list-symbolic".into(),
                activate: Box::new(|tray: &mut Self| tray.notify(UiCommand::ShowWindow)),
                ..Default::default()
            }
            .into(),
            self.schedule_menu(),
            self.panel_menu(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit-symbolic".into(),
                activate: Box::new(|tray: &mut Self| tray.notify(UiCommand::Quit)),
                ..Default::default()
            }
            .into(),
        ]);

        items
    }
}
