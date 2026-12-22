//! Weather Almanac: a desktop GUI for seeing how a day's weather compares with its history.
//!
//! The binary in `main.rs` launches [`Almanac`]. The `archive` and `catalog` are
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
mod welcome;

pub use app::Almanac;
