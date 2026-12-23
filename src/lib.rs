//! Alnomac, the anomaly almanac: compare a day's weather with its history.
//!
//! The binary in `main.rs` launches [`Alnomac`]. The `archive` and `catalog` are
//! independent of the UI; `welcome` and `dashboard` render the two pages.

mod app;
mod archive;
mod catalog;
mod dashboard;
mod icons;
mod layout;
mod map;
mod masthead;
mod search;
mod selection;
mod theme;
mod weather_data;
mod welcome;

pub use app::Alnomac;

/// Display name shared by the window title and masthead.
pub const APP_NAME: &str = "Alnomac";
