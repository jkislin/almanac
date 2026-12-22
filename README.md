# Weather Almanac

A Rust desktop GUI for exploring what the weather on a particular calendar day is usually like, and how far it has strayed from those averages. This is a GUI prototype: **all weather readings, averages, and records are simulated**, and the app makes no network requests at runtime.

## Run it

With Rust and Cargo installed, run:

```sh
cargo run --locked
```

The GUI uses [egui/eframe](https://github.com/emilk/egui) and needs a graphical desktop. For tests, use `cargo test --locked`.

![Weather Almanac dashboard for Saranac Lake, showing the selected day versus average, previous years, and a location map](docs/dashboard.png)

[Record book and temperature history preview](docs/temperature-history.png)

## Explore the archive

1. Search for a demo city, choose one of the suggested cities, or select a dot on the map. Use ↑/↓ and Enter in search, or use Ctrl/⌘+K to jump to the search box.
2. The city opens on **today in that city’s time zone**.
3. Change the month and day independently of the year. Use the year menu or arrows to switch between available editions without changing the calendar day; the arrows skip non-leap years for February 29. **Last year** and **10 years ago** count back from the city’s current year. The comparison table instead shows one and ten years **before the selected edition**.
4. The record book sits directly above **Temperature history**. It pairs the highest daily high with the lowest daily low. The lowest daily high and highest daily low are the same size, in muted colors. The wettest day stays in its own group. Click a record’s year to open its edition.
5. Choose **Temperature history** to see daily highs and lows for that same calendar day across the archive. Hover to read both temperatures or click a year to open it. Only years with an edition have plotted points.

The day comparison shows how far the daily high and daily low each differ from their own averages.

Use **Home** in the top bar to return to the start page and its world map. To try the new location, search for **Saranac Lake, NY**.

The sun/moon button at the right of the top bar switches between light and dark mode. The app starts in your system’s mode and follows it until you choose one.

The demo starts in 1980. The baseline is the average of available editions for the same calendar day in 1991–2020. A single day’s difference from average doesn’t establish a climate trend or identify its cause.

## Code layout

The weather is simulated for now, and the code is arranged so a real data source can replace it later.

- **Data.** `src/archive/` holds one calendar day's history (editions, records, averages), calendar rules and display units. `archive/demo_weather.rs` is the simulated generator to swap out. `src/catalog.rs` is the offline city list and search; it isn’t a geocoding service.
- **Screens.** `src/welcome.rs` is the start page. `src/dashboard.rs` builds the city page from the panels in `src/dashboard/`. `src/masthead.rs` is the top bar, `src/search.rs` the city search box, and `src/map.rs` (with `src/map/`) the offline atlas.
- **App.** `src/app.rs` owns the state and runs each frame. Screens return an `Action` (`src/action.rs`) when something is clicked, and `Almanac::apply` is the one place state changes. `src/selection.rs` is the city, day and edition being viewed.
- **Look and feel.** `src/theme.rs` (fonts, spacing and styled pieces) with the light and dark colors side by side in `src/theme/palette.rs`, plus `src/layout.rs` and `src/icons.rs`. Screens get the colors in use with `theme::colors(ui)`. The deep-green feature panels look the same in both modes.
- **Tests** sit in a `tests.rs` beside the module they test (for example `src/archive/tests.rs`), so source files stay free of test code. `src/app/tests.rs` drives the whole app in a virtual window; its driver is `src/app/tests/harness.rs`.

## Assets

- `assets/world.txt` contains public-domain [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) 1:110m map geometry; `python3 scripts/make_map.py` regenerates it. Regeneration needs internet, but running the app does not.
- The bundled typefaces are static, subsetted instances of [Fraunces](https://github.com/undercasetype/Fraunces) and [Inter](https://github.com/rsms/inter). Their SIL Open Font License texts are in `assets/`.
