//! Weather Almanac: a desktop GUI for seeing how a day's weather compares with its history.
//!
//! The weather is simulated for now (see `archive`); the screens are `welcome` and `dashboard`.

mod action;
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
