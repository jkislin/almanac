#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Desktop entry point and native window settings.

use alnomac::{Alnomac, APP_NAME};
use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1280.0, 810.0])
            .with_min_inner_size([440.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(Alnomac::new(cc)))),
    )
}
