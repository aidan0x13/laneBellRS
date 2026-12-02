//! Bell schedule logic shared by the applet and the genmon helper.
//!
//! Nothing here may depend on GTK: `lanebellrs-genmon` is spawned by XFCE's panel
//! every second, and linking GTK alone costs ~50 ms of start-up per run.

pub mod app;
pub mod config;
pub mod genmon;
pub mod icons;
pub mod schedule;
pub mod status;
