//! `lanebellrs-genmon`: prints one frame for XFCE's Generic Monitor plugin.
//!
//! Kept separate from `lanebellrs` so it does not link GTK; see `lib.rs`.

use lanebell::app::AppState;
use lanebell::config::Config;
use lanebell::genmon;

fn main() {
    let snapshot = AppState::new(Config::load()).snapshot();
    println!("{}", genmon::render(&snapshot, &genmon::click_command()));
}
