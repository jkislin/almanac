//! What a click can ask the app to do.

use crate::{archive::Units, catalog::Place};
use chrono::NaiveDate;
use eframe::egui::Theme;

/// A change requested by the user. Screens return these instead of changing state themselves, so
/// `Almanac::apply` is the one place where the app's state changes.
pub enum Action {
    /// Back to the start page.
    GoHome,
    /// Open a city, on its current day.
    OpenPlace(&'static Place),
    /// Show another edition of the city's day, or another calendar day altogether.
    OpenDate(NaiveDate),
    SetUnits(Units),
    /// Use light or dark mode from now on, instead of following the system.
    SetTheme(Theme),
    ScrollToTop,
}
