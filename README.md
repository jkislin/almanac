# Weather Almanac

A Rust desktop GUI for exploring what the weather on a particular calendar day is usually like, and how far it has strayed from those averages. This is a GUI prototype: **all weather readings, averages, and records are simulated**, and the app makes no network requests at runtime.

## Run it

With Rust and Cargo installed, run:

```sh
cargo run --locked
```

The GUI uses [egui/eframe](https://github.com/emilk/egui) and needs a graphical desktop. For tests, use `cargo test --locked`.

![Weather Almanac dashboard for Saranac Lake, showing grouped temperature records, the selected day versus average, previous years, and a location map](docs/dashboard.png)

[Temperature history preview](docs/temperature-history.png)

## Explore the archive

1. Search for a demo city, choose one of the suggested cities, or select a dot on the map. Use ↑/↓ and Enter in search, or use Ctrl/⌘+K to jump to the search box.
2. The city opens on **today in that city’s time zone**. The record book stacks the highest and lowest records within separate **Daily highs** and **Daily lows** groups, with the wettest day in its own group. Click a record’s year to open its edition.
3. Change the month and day independently of the year. Use the year menu or arrows to switch between available editions without changing the calendar day; the arrows skip non-leap years for February 29. **Last year** and **10 years ago** count back from the city’s current year. The comparison table instead shows one and ten years **before the selected edition**.
4. Choose **Temperature history** to see daily highs and lows for that same calendar day across the archive. Hover to read both temperatures or click a year to open it. Only years with an edition have plotted points.

The day comparison shows how far the daily high and daily low each differ from their own averages.

Use **Home** in the top bar to return to the start page and its world map. To try the new location, search for **Saranac Lake, NY**.

The demo starts in 1980. The baseline is the average of available editions for the same calendar day in 1991–2020. A single day’s difference from average doesn’t establish a climate trend or identify its cause.

## Code and assets

- `src/archive.rs` owns the deterministic demo history, calendar rules, and statistics. It’s separate from the widget code so a real data source can replace the generator later.
- `src/catalog.rs` is the offline searchable city catalog; it isn’t a worldwide geocoding service.
- `assets/world.txt` contains public-domain [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) 1:110m map geometry; `python3 scripts/make_map.py` regenerates it. Regeneration needs internet, but running the app does not.
- The bundled typefaces are static, subsetted instances of [Fraunces](https://github.com/undercasetype/Fraunces) and [Inter](https://github.com/rsms/inter). Their SIL Open Font License texts are in `assets/`.
