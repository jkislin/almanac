# Where Alnomac gets real weather

The desktop app makes HTTPS requests directly to public NOAA/NWS, RCC ACIS, and Iowa State IEM endpoints. There is no app server, API key, database, or bulk download. Home and the bundled map work offline.

## Trace a request

1. [`src/catalog/places.rs`](../src/catalog/places.rs) pairs each supported city with its station. We use the same physical station for daily history and current observations except for the explicitly labeled older Saranac Lake Area record.
2. [`src/app.rs`](../src/app.rs) asks [`src/weather_data.rs`](../src/weather_data.rs) for only the open city's data. The blocking [`ureq`](https://docs.rs/ureq/3.5.2/ureq/) calls run on background threads, identify the app with a `User-Agent`, and time out after 20 seconds. There is at most one outstanding request per station and feed. Returning to a station reuses the data already in memory.
3. Each feed has its own request and parser in [`src/weather_data/`](../src/weather_data/). [`readings.rs`](../src/weather_data/readings.rs) defines the source order. The [history view](../src/dashboard/temperature_chart/entries.rs) picks one reading per year for the chart and passes only observations to [`src/archive.rs`](../src/archive.rs) for statistics.

| City | Station | NCEI GHCN-Daily ID | NWS ID |
| --- | --- | --- | --- |
| New York | Central Park | `USW00094728` | `KNYC` |
| Seattle | Seattle–Tacoma International Airport | `USW00024233` | `KSEA` |
| San Diego | San Diego International Airport | `USW00023188` | `KSAN` |
| Chicago | Chicago O’Hare International Airport | `USW00094846` | `KORD` |
| Miami | Miami International Airport | `USW00012839` | `KMIA` |
| Saranac Lake | Adirondack Regional Airport | `USW00094740` | `KSLK` |

## NOAA/NCEI: daily history

One [Access Data Service](https://www.ncei.noaa.gov/support/access-data-service-api-user-documentation) GET downloads the open station's `daily-summaries` CSV from January 1, 1961 (June 6, 1998 for Saranac Lake's airport) through yesterday in the city's time zone. We request only `TMAX` and `TMIN`, with `units=metric` and `includeAttributes=true`. The CSV temperatures are already in degrees Celsius, unlike the integers in NOAA's raw `.dly` files, which are in tenths of a degree. Try a short [Seattle example](https://www.ncei.noaa.gov/access/services/data/v1?dataset=daily-summaries&stations=USW00024233&startDate=2025-08-15&endDate=2025-08-17&dataTypes=TMAX%2CTMIN&units=metric&includeAttributes=true&format=csv).

The app uses the date assigned by NOAA, not the timestamp of a live report. It skips days missing either temperature or with a failing [GHCN-Daily quality flag](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt) on either temperature. Observation times and station practices can vary across the archive; these are daily values as reported, not extremes reconstructed from midnight-to-midnight samples. The source is **NOAA/NCEI GHCN-Daily**, [DOI `10.7289/V5D21VHZ`](https://doi.org/10.7289/V5D21VHZ).

## Saranac Lake: area observations before the airport

The regular Saranac Lake archive uses the [RCC ACIS ThreadEx](https://threadex.rcc-acis.org/) Saranac Lake Area series (`SLKthr 9`) from 1961 through June 5, 1998. The source combines daily observations from several nearby stations, including Paul Smiths, Gabriels, and Ray Brook. The day card identifies the contributing temperature stations when supplied. The chart distinguishes **Area** from **Airport** in its readout and breaks the observed lines at the changeover. Missing reports stay blank. From June 6, 1998, the app uses the airport's own records and station-matched fallbacks, not the area series. The Saranac Lake baselines use available observations from both eras where their years overlap.

## NWS: latest observation

Only while viewing **Today**, Alnomac calls the [NWS API](https://www.weather.gov/documentation/services-web-api) at `GET /stations/{id}/observations/latest?require_qc=true` with `Accept: application/geo+json`. Try [Seattle's latest report](https://api.weather.gov/stations/KSEA/observations/latest?require_qc=true). Alnomac checks the station ID, time, and temperature unit before showing the reading and marks reports older than two hours. Latest readings never enter the daily history.

## RCC ACIS: recent daily observations

The [Applied Climate Information System](https://docs.rcc-acis.org/acisws), used by [NOAA NOWData](https://www.weather.gov/climateservices/nowdatafaq), can publish observed daily highs and lows before they appear in GHCN-Daily. [`src/weather_data/acis.rs`](../src/weather_data/acis.rs) makes one `GET https://data.rcc-acis.org/StnData?params=…` for the last 60 days. It selects the exact GHCN station (`sid: "USW00024233 6"`, for example), checks the returned station ID, and requests `maxt` and `mint` with data flags. It converts Fahrenheit to Celsius and uses only completed days with an unflagged high/low pair.

This is preferable to deriving a high and low from intermittent station readings: [NWS explains](https://www.weather.gov/lot/weather_observations_faq) that those samples can miss the actual extremes. We label ACIS observations **preliminary** because they can differ from the archive and can be revised. When both supply a daily pair, NOAA wins in **Automatic** mode. The **Daily temperatures source** menu lets you compare the available alternatives without changing the archive used by the chart. The chart readout marks ACIS backfills with `*` and credits the sources used.

## NWS: current forecasts

[`src/weather_data/forecast.rs`](../src/weather_data/forecast.rs) reads the [NWS grid forecast](https://weather-gov.github.io/api/gridpoints) at `GET /gridpoints/{office}/{x},{y}`. The shorter `/forecast` response can drop the daytime high once the evening starts, while the grid's `maxTemperature` and `minTemperature` layers can still contain it. The fixed grid keys in [`src/catalog/places.rs`](../src/catalog/places.rs) were checked against `/points` at each station. Daytime highs are paired with the following overnight low in the city's time zone; that low is not necessarily the minimum between midnight and midnight on the same calendar date. If an update drops one temperature, the app keeps its previous value for that date when available. Hover over the source to see each issue time when they differ. It does not substitute a temperature from another date. The **vs average** card marks forecast values with `*` and uses only observed history for the reference ranges.

## Iowa State IEM: forecasts for past gaps

If neither observed feed has a usable daily pair for a past date, [`src/weather_data/archived_forecast.rs`](../src/weather_data/archived_forecast.rs) can check Iowa State's [IEM MOS archive](https://mesonet.agron.iastate.edu/mos/). It requests the station's `GFS` model run initialized at 12 UTC the day before, using `GET /api/1/mos.json?station=…&model=GFS&runtime=…`. It verifies the station and run and only uses the matching day's [MAV high and overnight minimum guidance](https://vlab.noaa.gov/web/mdl/mav-card). This is an actual archived forecast, not reconstructed weather. IEM's GFS archive starts in December 2003.

History uses one preferred reading per date: **NOAA/NCEI → preliminary RCC ACIS → forecast**. The chart uses hollow diamonds and a labeled hover readout for forecasts, without joining them to the observed line. Latest values don't replace forecast highs or lows. A date with no usable reading stays blank, and forecasts never feed the records or averages.

A value beyond the observed range has a hollow marker at the nearer endpoint. Hover over the marker to see **Above archived range** or **Below archived range**. It does not move the range endpoints.

## Historical baselines

**Compare to** switches the comparison card's departures, means, and standard-deviation markers. The windows are **1991–2020** (the default NOAA/WMO window), **1961–1990** (the [WMO long-term reference](https://community.wmo.int/site/knowledge-hub/programmes-and-initiatives/climate-services/wmo-climatological-normals)), **1931–1960** (a [former WMO standard window](https://www.ncei.noaa.gov/products/wmo-climate-normals)), and **1931–2020** (Alnomac's custom 90-year window, pooling available observations through 2020). Alnomac computes these averages rather than importing published normals. Record endpoints change only when the observed data changes, such as when older records arrive. Missing baselines are left blank.

**Midpoint** is `(high + low) / 2` for the displayed pair. It is not a measured daily mean or a median of hourly readings. For a forecast it uses the displayed daytime high and forecast low; if either value is missing, there is no midpoint. The midpoint range and baseline use individual observed daily midpoints, not a combination of the separate high and low records.

Each chart overlay shows the means for its period and only for the temperature series you’ve enabled. The chart starts with midpoint readings and their **1991–2020 average**. Turn off the readings toggle to show only the enabled baseline lines. Chart options are independent of **Compare to**. Hover over the legend for the number of contributing observations. Forecasts do not enter records or baselines.

## Weekly, monthly, and seasonal comparisons

- **Week** uses numbered, city-local periods beginning on January 1: Week 1 is Jan 1–7, Week 2 is Jan 8–14, and so on. These are not ISO weeks. Week 52 takes the year-end remainder, so it has eight days in a regular year and nine in a leap year. The dates shown for a week can shift after February 29.
- **Month** uses calendar months, including February 29 in leap years.
- **Season** uses Northern Hemisphere meteorological seasons: Winter (Dec–Feb), Spring (Mar–May), Summer (Jun–Aug), and Fall (Sep–Nov). Winter is labeled by the year containing January and February. That year is also used for its chart point, records, and baselines.

Each period averages its observed daily highs, midpoints, and lows. A date contributes at most once: NOAA/NCEI takes priority, and preliminary RCC ACIS can fill a gap. The labeled Saranac Lake Area record still supplies dates before the airport handoff. No forecasts or latest station snapshots are used. Months and seasons need observations for at least 70% of the full period, even if it is still in progress. For a 31-day December that means 22 completed days with observations. The current week can still be shown with fewer observations. Historical chart points, records, and baselines use finished periods that meet the 70% rule. Baselines give each qualifying year's period average equal weight.

## On-demand older records

Selecting **1931–1960** or **1931–2020** under **Compare to**, or enabling either chart overlay, fetches the open city's available 1931–1960 observations from NOAA/NCEI or, for Saranac Lake, ThreadEx. Simply opening another city doesn't start the download. Each job makes up to three consecutive ten-year requests; another explicitly selected city queues behind it. Both baselines share the per-station session cache, including successful results with no records. Select the baseline again (or turn its overlay off and on) to retry a failed download. The custom baseline waits for a successful older-archive check and the regular archive; if the older archive returns no records, it uses the available years and notes the gap.

## Refresh and verification

- Successful NOAA daily downloads and Saranac Lake Area downloads are reused for a day; recent ACIS reports are checked hourly, the current observation about every 15 minutes while viewing Today, and point forecasts about every 30 minutes while relevant to the selected calendar day. A failed refresh retains any previously received values and waits at least a minute before retrying. Archived forecast lookups are limited to the open past date and a recent current-year counterpart with a gap. Browsing older gaps requests those dates on demand, not every missing year at once.
- The cache is **in memory for the session**. It keeps recent NWS forecasts that roll off the live feed with their original issue times, and up to 45 previously checked archived forecast dates per station. The app writes no weather data to disk.
- `cargo test --locked` uses offline fixtures. To verify the desktop client's HTTPS requests against the public services, run:

  ```sh
  cargo test --locked live_endpoints -- --ignored
  cargo test --locked live_fallback_feeds -- --ignored
  cargo test --locked live_saranac_lake_area -- --ignored
  cargo test --locked live_older_archives -- --ignored
  ```
