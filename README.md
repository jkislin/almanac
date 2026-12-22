# Alnomac

**The anomaly almanac.** A Rust desktop app for exploring what the weather on a particular calendar day is usually like, and how far it has strayed from those averages. **All weather readings, averages, and records are simulated**, and the app makes no network requests at runtime.

## How to run it

With Rust and Cargo installed, run:

```sh
cargo run --locked
```

The GUI uses [egui/eframe](https://github.com/emilk/egui) and needs a graphical desktop. For tests, use `cargo test --locked`.

![Alnomac’s full New York location view in dark mode, including the day comparison, map, temperature history, and year table](docs/dashboard.png)

[Temperature history and year comparison preview](docs/temperature-history.png)

## Explore the archive

1. Search for a demo city, choose one of the suggested cities, or select a dot on the map. Use ↑/↓ and Enter in search, or use Ctrl/⌘+K to jump to the search box.
2. The city opens on **today in that city’s time zone**. An **instance** is one year’s entry for the selected city and calendar day.
3. Change the month and day independently of the year. Use the year menu or arrows to switch between available instances without changing the calendar day; the arrows skip non-leap years for February 29. **Last year** and **10 years ago** count back from the city’s current year.
4. The **vs average** card has one row each for the high and low, showing the temperature, its archive range, and how much warmer or cooler it was than average. Both range lines use the same gradient: icy blue and turquoise below the baseline band, green within it, and yellow through dark red above it. Where they fall within the archive range, the dashed notches show the temperatures one standard deviation below (−1 SD) and above (+1 SD) the average. The solid tick is the average, the dot is the selected reading, and the endpoints show the record temperatures and their years.
5. Choose **Temperature history** to see daily highs and lows for that same calendar day across the archive. The comparison table includes precipitation and shows up to seven years, with the selected year centered when possible. It sits to the right of the graph, or below it in a narrow window. Hover over the graph to read both temperatures, or click a year in the graph or table to open its instance. Years without an instance have no plotted point and show dashes in the table.

Use **Home** in the top bar to return to the start page and its world map. To try a new location, simply search for it.

The sun/moon button at the right of the top bar switches between light and dark mode. The app starts in your system’s mode and follows it until you choose one.

The demo data start in 1980. The averages and standard deviations use the available instances for the same calendar day in 1991–2020. A single day’s difference from average doesn’t establish a climate trend or identify its cause.

## Code layout

This is one Cargo package. `src/main.rs` opens the window; `src/lib.rs` exposes `Alnomac` and lists the internal modules. The archive and city catalog don't depend on egui.

| To change… | Start here |
| --- | --- |
| Cities, coordinates, aliases, and demo climate inputs | `src/catalog/places.rs`. Entries have named fields; keep their IDs stable because IDs seed the simulated weather. `src/catalog.rs` ranks search matches. |
| Weather, records, or dates | `src/archive.rs` builds a history of same-calendar-day instances, records, and a baseline average. `src/archive/` contains the calendar, unit conversion, and simulated weather generator. |
| What the app is showing | `src/app.rs` runs each frame and applies page and settings changes. `src/selection.rs` keeps the city, its local date, and its selected instance together. |
| The start page, top bar, or city search | `src/welcome.rs`, `src/masthead.rs`, and `src/search.rs`. |
| The order or content of the city page | `src/dashboard.rs` assembles the panels in `src/dashboard/`. The chart's scales and labels are in `src/dashboard/temperature_chart/axes.rs`. |
| The offline world map | `src/map.rs` builds the map card. `src/map/` handles the basemap, coordinates, and pan, zoom, and pins. |
| Fonts, colors, buttons, and spacing | `src/theme.rs` and `src/theme/palette.rs` handle both modes. `src/layout.rs` holds shared layout helpers; `src/icons.rs` draws icons. |

Screens read the current selection and return an `Action` when the user asks to change pages, dates, or settings. `Alnomac::apply` handles those actions. Search and map widgets keep their own input state, such as the highlighted result or zoom level.

### Working on the code

- Use the default formatter and naming conventions from the [Rust Style Guide](https://doc.rust-lang.org/style-guide/). Run `cargo fmt --all` and `cargo clippy --locked --all-targets -- -D warnings`.
- Keep tests beside the code they cover, such as `src/archive/tests.rs`. `src/app/tests/` drives navigation, weather views, and themes in a virtual window using `harness.rs`. Run them with `cargo test --locked`.

## Assets

- `assets/world.txt` contains public-domain [Natural Earth](https://www.naturalearthdata.com/about/terms-of-use/) 1:110m map geometry; `python3 scripts/make_map.py` regenerates it. Regeneration needs internet, but running the app does not.
- The bundled typefaces are static, subsetted instances of [Fraunces](https://github.com/undercasetype/Fraunces) and [Inter](https://github.com/rsms/inter). Their SIL Open Font License texts are in `assets/`.
