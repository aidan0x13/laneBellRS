//! A desktop panel applet for the Lane Tech bell schedule.
//!
//! On GNOME it lives in the top bar as a StatusNotifierItem whose label is a
//! countdown to the next bell. On XFCE the Generic Monitor plugin polls
//! `lanebellrs --genmon` for the same text. Either way, clicking it opens a
//! window with the whole day's schedule.

mod tray;
mod ui;

use lanebell::{app, config, icons, schedule, status};

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use adw::prelude::*;
use gtk::glib;
use ksni::TrayMethods;

use app::{AppState, Shared};
use config::Config;
use tray::{BellTray, UiCommand};

const HELP: &str = "\
lanebellrs — Lane Tech bell schedule in your panel

USAGE:
    lanebellrs [OPTIONS]

OPTIONS:
    (none)           Run the panel applet (GNOME, KDE, and other tray hosts)
    -w, --window     Open the schedule window. If the applet is running, it
                     shows the applet's window; otherwise the window runs on
                     its own and exits when closed.
    -s, --status     Print the current status and exit
        --schedules  Print every bell schedule and exit
    -h, --help       Show this message
    -V, --version    Show the version

The panel shows a countdown to the next bell, tagged with the period it belongs
to: \"P7 27:56\" is 27 minutes left of 7th, \"→P8 02:30\" is 8th starting in two
and a half minutes.

GNOME:
    GNOME has no tray of its own; the \"AppIndicator and KStatusNotifierItem
    Support\" extension is needed for the applet to appear.

XFCE:
    XFCE's tray shows icons only, so use the Generic Monitor plugin instead of
    running the applet. Add \"Generic Monitor\" to the panel and set:
        Command:  lanebellrs-genmon
        Label:    (unchecked)
        Period:   1

Settings are saved to $XDG_CONFIG_HOME/lanebellrs/config.toml.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Tray applet that keeps running, with the window on demand.
    Applet,
    /// Just the window; the process ends when it closes.
    Window,
}

fn main() -> glib::ExitCode {
    let mut mode = Mode::Applet;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return glib::ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("lanebellrs {}", env!("CARGO_PKG_VERSION"));
                return glib::ExitCode::SUCCESS;
            }
            "-s" | "--status" => {
                print_status();
                return glib::ExitCode::SUCCESS;
            }
            "--schedules" => {
                print_schedules();
                return glib::ExitCode::SUCCESS;
            }
            "-w" | "--window" => mode = Mode::Window,
            other => {
                eprintln!("lanebellrs: unrecognized argument '{other}'\n");
                print!("{HELP}");
                return glib::ExitCode::FAILURE;
            }
        }
    }

    run_gui(mode)
}

/// What the primary instance keeps alive until it exits.
#[derive(Default)]
struct Running {
    window: Option<Rc<ui::ScheduleWindow>>,
    runtime: Option<tokio::runtime::Runtime>,
    tray: Option<ksni::Handle<BellTray>>,
    hold: Option<gtk::gio::ApplicationHoldGuard>,
}

fn run_gui(mode: Mode) -> glib::ExitCode {
    // Set before GTK starts: Wayland derives the window's app_id from the program
    // name, which is how the window finds its icon and .desktop entry.
    glib::set_prgname(Some(icons::APP_ID));
    glib::set_application_name("Lane Tech Bell Schedule");

    // A unique application id makes a second launch hand off to the first, so
    // clicking the panel repeatedly reuses one window instead of stacking them.
    let app = adw::Application::builder().application_id(icons::APP_ID).build();
    let running: Rc<RefCell<Running>> = Rc::default();
    // The applet starts hidden; every later activation means "show the window".
    let skip_activation = Rc::new(Cell::new(false));

    // `startup` only runs in the first (primary) instance.
    app.connect_startup({
        let running = running.clone();
        let skip_activation = skip_activation.clone();
        move |app| {
            ui::register_icons();
            if let Some(prefers) = ui::desktop_prefers_24_hour() {
                config::set_desktop_prefers_24_hour(prefers);
            }
            let shared = AppState::shared(Config::load());
            let (tx, rx) = async_channel::unbounded::<UiCommand>();

            let mut state = running.borrow_mut();
            if mode == Mode::Applet {
                match start_applet(shared.clone(), tx) {
                    Some((runtime, tray)) => {
                        state.runtime = Some(runtime);
                        state.tray = Some(tray);
                        state.hold = Some(app.hold());
                        skip_activation.set(true);
                    }
                    None => {
                        eprintln!("lanebellrs: showing the window instead.");
                    }
                }
            }

            let keep_alive = state.hold.is_some();
            let window = Rc::new(ui::ScheduleWindow::new(app, shared, keep_alive));
            start_clock(window.clone(), state.tray.clone(), state.runtime.as_ref());
            listen_for_commands(rx, window.clone(), app.clone());
            state.window = Some(window);
        }
    });

    app.connect_activate({
        let running = running.clone();
        move |_| {
            if skip_activation.replace(false) {
                return;
            }
            if let Some(window) = running.borrow().window.as_ref() {
                window.present();
            }
        }
    });

    // Arguments were already handled above; GApplication must not see them.
    let code = app.run_with_args::<&str>(&[]);

    let running = running.take();
    drop(running.hold);
    drop(running.tray);
    drop(running.window);
    if let Some(runtime) = running.runtime {
        runtime.shutdown_timeout(Duration::from_millis(250));
    }
    code
}

fn start_applet(
    shared: Shared,
    tx: async_channel::Sender<UiCommand>,
) -> Option<(tokio::runtime::Runtime, ksni::Handle<BellTray>)> {
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("lanebellrs: could not start async runtime: {err}");
            return None;
        }
    };

    let result = runtime.block_on(async {
        BellTray::new(shared, tx)
            // Flatpak and other sandboxes cannot own the well-known name.
            .disable_dbus_name(std::path::Path::new("/.flatpak-info").exists())
            .spawn()
            .await
    });

    match result {
        Ok(handle) => Some((runtime, handle)),
        Err(err) => {
            eprintln!("lanebellrs: no tray to show the applet in ({err}).");
            eprintln!(
                "lanebellrs: on GNOME, install the \"AppIndicator and KStatusNotifierItem \
                 Support\" extension. On XFCE, use `lanebellrs-genmon` with the \
                 Generic Monitor plugin."
            );
            None
        }
    }
}

/// Ticks once a second, aligned to the start of each second so the countdown
/// rolls over when it should.
fn start_clock(
    window: Rc<ui::ScheduleWindow>,
    tray: Option<ksni::Handle<BellTray>>,
    runtime: Option<&tokio::runtime::Runtime>,
) {
    let runtime = runtime.map(|rt| rt.handle().clone());
    let tick = Rc::new(move || {
        if window.is_visible() {
            window.refresh();
        }
        if let (Some(handle), Some(runtime)) = (tray.as_ref(), runtime.as_ref()) {
            let handle = handle.clone();
            runtime.spawn(async move {
                handle.update(|tray: &mut BellTray| tray.tick()).await;
            });
        }
    });

    let repeating = {
        let tick = tick.clone();
        move || {
            tick();
            glib::ControlFlow::Continue
        }
    };

    let now = chrono::Local::now();
    let until_next_second = 1_000 - (now.timestamp_subsec_millis() % 1_000);
    glib::timeout_add_local_once(Duration::from_millis(until_next_second as u64), move || {
        tick();
        glib::timeout_add_local(Duration::from_secs(1), repeating);
    });
}

fn listen_for_commands(
    rx: async_channel::Receiver<UiCommand>,
    window: Rc<ui::ScheduleWindow>,
    app: adw::Application,
) {
    glib::spawn_future_local(async move {
        while let Ok(command) = rx.recv().await {
            match command {
                UiCommand::ShowWindow => window.present(),
                // Settings changed, so the period list may need rebuilding.
                UiCommand::Refresh => window.invalidate(),
                UiCommand::Quit => {
                    app.quit();
                    break;
                }
            }
        }
    });
}

fn print_status() {
    let state = AppState::new(Config::load());
    let snapshot = state.snapshot();

    println!("Panel:    {}", snapshot.panel.label);
    println!("Schedule: {}", snapshot.schedule_name());
    println!("Now:      {}", snapshot.status.phase_text());
    if let Some(range) = snapshot.status.current_range() {
        println!("Period:   {range}");
    }
    if let Some(next) = snapshot.status.next {
        println!("Next:     {} at {}", next.label, schedule::format_bell(next.start));
    }
    if let Some(secs) = snapshot.status.remaining {
        println!("Bell in:  {}", status::format_countdown(secs));
    }
}

fn print_schedules() {
    use std::io::Write;

    // Ignore write errors so piping into `head` does not panic.
    let mut out = std::io::stdout().lock();
    for schedule in schedule::ALL {
        let _ = writeln!(out, "{}", schedule.name);
        for period in schedule.periods {
            let _ = writeln!(out, "  {:<10} {}", period.label.to_string(), status::format_range(*period));
        }
        let _ = writeln!(out);
    }
}
