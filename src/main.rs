//! A GNOME panel applet for the Lane Tech bell schedule.
//!
//! The applet lives in the top bar as a StatusNotifierItem, showing the time with
//! a countdown to the next bell beside it. Clicking it opens a window with the
//! whole day's schedule.

mod app;
mod config;
mod icons;
mod schedule;
mod status;
mod tray;
mod ui;

use std::rc::Rc;
use std::time::Duration;

use gtk::glib;
use ksni::TrayMethods;

use app::{AppState, Shared};
use config::Config;
use tray::{BellTray, UiCommand};

const HELP: &str = "\
lanebellrs — Lane Tech bell schedule in the GNOME panel

USAGE:
    lanebellrs [OPTIONS]

OPTIONS:
    -w, --window     Open the schedule window at startup
    -s, --status     Print the current status and exit
        --schedules  Print every bell schedule and exit
    -h, --help       Show this message
    -V, --version    Show the version

The panel shows a countdown to the next bell, tagged with the period it belongs
to: \"P7 27:56\" is 27 minutes left of 7th, \"→P8 02:30\" is 8th starting in two
and a half minutes. GNOME's top bar already has a clock, so the applet does not
add one; enable it under Panel → Clock if you want it anyway.

Right-click the applet to change the countdown detail, pin a schedule, or add
the clock. Settings are saved to:
    $XDG_CONFIG_HOME/lanebellrs/config.toml

GNOME has no native tray, so the applet is displayed by the \"AppIndicator and
KStatusNotifierItem Support\" extension. Install it if nothing appears.
";

fn main() -> glib::ExitCode {
    let mut open_window = false;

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
            "-w" | "--window" => open_window = true,
            other => {
                eprintln!("lanebellrs: unrecognized argument '{other}'\n");
                print!("{HELP}");
                return glib::ExitCode::FAILURE;
            }
        }
    }

    // Set before GTK starts: Wayland derives the window's app_id from the program
    // name, which is how the window finds its icon and .desktop entry.
    glib::set_prgname(Some(icons::APP_ID));
    glib::set_application_name("Lane Tech Bell Schedule");

    if let Err(err) = adw::init() {
        eprintln!("lanebellrs: could not initialize GTK: {err}");
        return glib::ExitCode::FAILURE;
    }
    icons::register_with_gtk();

    let shared = AppState::shared(Config::load());
    let (tx, rx) = async_channel::unbounded::<UiCommand>();

    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(err) => {
            eprintln!("lanebellrs: could not start async runtime: {err}");
            return glib::ExitCode::FAILURE;
        }
    };

    let tray = spawn_tray(&runtime, shared.clone(), tx.clone());

    let window = Rc::new(ui::ScheduleWindow::new(shared.clone()));
    let main_loop = glib::MainLoop::new(None, false);

    // Closing the window leaves the applet in the panel, which is the point of
    // an applet, so nothing to do here beyond letting GTK hide it.
    window.connect_close(|| {});

    start_clock(window.clone(), tray.clone(), runtime.handle().clone());
    listen_for_commands(rx, window.clone(), main_loop.clone());

    if open_window {
        window.present();
    }

    main_loop.run();

    window.close();
    drop(tray);
    runtime.shutdown_timeout(Duration::from_millis(250));
    glib::ExitCode::SUCCESS
}

type TrayHandle = Rc<Option<ksni::Handle<BellTray>>>;

fn spawn_tray(
    runtime: &tokio::runtime::Runtime,
    shared: Shared,
    tx: async_channel::Sender<UiCommand>,
) -> TrayHandle {
    let result = runtime.block_on(async {
        BellTray::new(shared, tx)
            // Flatpak and other sandboxes cannot own the well-known name.
            .disable_dbus_name(std::path::Path::new("/.flatpak-info").exists())
            .spawn()
            .await
    });

    match result {
        Ok(handle) => Rc::new(Some(handle)),
        Err(err) => {
            eprintln!("lanebellrs: no panel applet ({err}).");
            eprintln!(
                "lanebellrs: GNOME needs the \"AppIndicator and KStatusNotifierItem \
                 Support\" extension to show it. Falling back to the window."
            );
            Rc::new(None)
        }
    }
}

/// Ticks once a second, aligned to the start of each second so the clock and the
/// countdown roll over when they should.
fn start_clock(
    window: Rc<ui::ScheduleWindow>,
    tray: TrayHandle,
    runtime: tokio::runtime::Handle,
) {
    let tick = Rc::new(move || {
        if window.is_visible() {
            window.refresh();
        }
        if let Some(handle) = tray.as_ref() {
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
    main_loop: glib::MainLoop,
) {
    glib::spawn_future_local(async move {
        while let Ok(command) = rx.recv().await {
            match command {
                UiCommand::ShowWindow => window.present(),
                // Settings changed, so the period list may need rebuilding.
                UiCommand::Refresh => window.invalidate(),
                UiCommand::Quit => {
                    main_loop.quit();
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
    for schedule in schedule::ALL {
        println!("{}", schedule.name);
        for period in schedule.periods {
            println!("  {:<10} {}", period.label.to_string(), status::format_range(*period));
        }
        println!();
    }
}
