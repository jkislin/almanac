#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;
use weather_almanac::Almanac;

fn main() -> eframe::Result<()> {
    let size = std::env::var("ALMANAC_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        })
        .unwrap_or([1280.0, 810.0]);
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([440.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Weather Almanac",
        options,
        Box::new(|cc| Ok(Box::new(Almanac::new(cc)))),
    )
}
