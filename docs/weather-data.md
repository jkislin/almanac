# Where Alnomac gets real weather

The desktop app makes HTTPS requests directly to public NOAA/NWS, RCC ACIS, and Iowa State IEM endpoints. There is no app server, API key, database, or bulk download. **Demo data** makes no weather requests.

## Trace a request

1. [`src/catalog/stations.rs`](../src/catalog/stations.rs) maps each pilot city's ID to a named station. We use the same physical station for daily history and current observations; its location may be outside the city center.
2. [`src/app.rs`](../src/app.rs) asks [`src/weather_data.rs`](../src/weather_data.rs) for only the open city's data in Real mode. The blocking [`ureq`](https://docs.rs/ureq/3.2.1/ureq/) calls run on background threads, identify the app with a `User-Agent`, and time out after 20 seconds. There is at most one outstanding request per station and feed. Returning to a station reuses the data already in memory.
3. Each feed has its own request and parser in [`src/weather_data/`](../src/weather_data/). [`readings.rs`](../src/weather_data/readings.rs) defines the source order. The [history view](../src/dashboard/temperature_chart/entries.rs) picks one reading per year for the chart and table and passes only observations to [`src/archive.rs`](../src/archive.rs) for statistics.

| City | Station | NCEI GHCN-Daily ID | NWS ID |
| --- | --- | --- | --- |
| New York | Central Park | `USW00094728` | `KNYC` |
| Seattle | Seattle–Tacoma International Airport | `USW00024233` | `KSEA` |
| San Diego | San Diego International Airport | `USW00023188` | `KSAN` |
| Chicago | Chicago O’Hare International Airport | `USW00094846` | `KORD` |
| Miami | Miami International Airport | `USW00012839` | `KMIA` |

## NOAA/NCEI: daily history

One [Access Data Service](https://www.ncei.noaa.gov/support/access-data-service-api-user-documentation) GET downloads the open station's `daily-summaries` CSV from January 1, 1980 through yesterday in the city's time zone. We request only `TMAX`, `TMIN`, and `PRCP`, with `units=metric` and `includeAttributes=true`. The CSV contains Celsius and millimeters; the app converts them only for display. Try a short [Seattle example](https://www.ncei.noaa.gov/access/services/data/v1?dataset=daily-summaries&stations=USW00024233&startDate=2025-08-15&endDate=2025-08-17&dataTypes=TMAX%2CTMIN%2CPRCP&units=metric&includeAttributes=true&format=csv).

The app uses the date assigned by NOAA, not the timestamp of a live report. It skips days missing either temperature or with a failing [GHCN-Daily quality flag](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt) on either temperature. Missing or unusable precipitation stays blank. NOAA's trace amounts are shown as reported (usually zero at display precision). The source is **NOAA/NCEI GHCN-Daily**, [DOI `10.7289/V5D21VHZ`](https://doi.org/10.7289/V5D21VHZ); the 1991–2020 same-date averages and population standard deviations are calculated by Alnomac from the available pairs.

## NWS: latest observation

Only while viewing **Today**, Alnomac calls the [NWS API](https://www.weather.gov/documentation/services-web-api) at `GET /stations/{id}/observations/latest?require_qc=true` with `Accept: application/geo+json`. Try [Seattle's latest report](https://api.weather.gov/stations/KSEA/observations/latest?require_qc=true). The app shows the reading and local observation time beneath the two temperature ranges in the same card and marks reports older than two hours. This is neither a daily high/low nor a forecast and never enters the history.

## RCC ACIS: recent daily observations

The [Applied Climate Information System](https://docs.rcc-acis.org/acisws), used by [NOAA NOWData](https://www.weather.gov/climateservices/nowdatafaq), can publish observed daily highs and lows before they appear in GHCN-Daily. [`src/weather_data/acis.rs`](../src/weather_data/acis.rs) makes one `GET https://data.rcc-acis.org/StnData?params=…` for the last 60 days. It selects the exact GHCN station (`sid: "USW00024233 6"`, for example), checks the returned station ID, and requests `maxt`, `mint`, and `pcpn` with data flags. It uses only completed days; flagged or missing values aren't replaced with zero. A trace of precipitation is displayed as zero at the app's display precision.

This is preferable to deriving a high and low from intermittent station readings: [NWS explains](https://www.weather.gov/lot/weather_observations_faq) that those samples can miss the actual extremes. We label ACIS observations **preliminary** because they can differ from the archive and can be revised. When both supply a daily pair, NOAA wins in **Automatic** mode. The **Daily temperatures source** menu lets you compare the available alternatives without changing the archive used by the chart. The history table marks ACIS backfills with `*` and the chart credits the sources used.

## NWS: current forecasts

[`src/weather_data/forecast.rs`](../src/weather_data/forecast.rs) reads the [NWS grid forecast](https://weather-gov.github.io/api/gridpoints) at `GET /gridpoints/{office}/{x},{y}`. The shorter `/forecast` response can drop the daytime high once the evening starts, while the grid's `maxTemperature` and `minTemperature` layers can still contain it. The fixed grid keys in `stations.rs` were checked against `/points` at each station. Daytime highs are paired with the following overnight low in the city's time zone; that low is not necessarily the minimum between midnight and midnight on the same calendar date. If an update drops one temperature, the app keeps its previous value for that date when available and notes the earlier issue time on hover. It does not substitute a temperature from another date. The **vs average** card marks forecast values with `*` and uses only observed history for the reference ranges.

## Iowa State IEM: forecasts for past gaps

If neither observed feed has a usable daily pair for a past date, [`src/weather_data/archived_forecast.rs`](../src/weather_data/archived_forecast.rs) can check Iowa State's [IEM MOS archive](https://mesonet.agron.iastate.edu/mos/). It requests the station's `GFS` model run initialized at 12 UTC the day before, using `GET /api/1/mos.json?station=…&model=GFS&runtime=…`. It verifies the station and run and only uses the matching day's [MAV high and overnight minimum guidance](https://vlab.noaa.gov/web/mdl/mav-card). This is an actual archived forecast, not reconstructed weather. IEM's GFS archive starts in December 2003.

History uses one preferred reading per date: **NOAA/NCEI → preliminary RCC ACIS → forecast**. The year table labels preliminary and forecast rows; the chart uses hollow diamonds and a labeled hover readout for forecasts, without joining them to the observed line. Latest values don't replace forecast highs or lows. A date with no usable reading stays blank, and forecasts never feed the records or averages.

A value beyond the observed range has a hollow marker at the nearer endpoint. Hover over the marker to see **Above archived range** or **Below archived range**. It does not move the range endpoints.

## Optional history overlays

The baseline lines show the mean high and low for the same calendar day in 1991–2020. The rolling lines use the observed years within two calendar years on either side of each plotted year, with at least three readings per point. Records, reference ranges, and both overlays exclude forecasts.

## Refresh and verification

- Successful NOAA daily downloads are reused for a day; ACIS is checked hourly, the current observation about every 15 minutes while viewing Today, and point forecasts about every 30 minutes while relevant to the selected calendar day. A failed refresh retains any previously received values and waits at least a minute before retrying. Archived forecast lookups are limited to the open past date and a recent current-year counterpart with a gap. Browsing older gaps requests those dates on demand, not every missing year at once.
- The cache is **in memory for the session**. It keeps recent NWS forecasts that roll off the live feed with their original issue times, and up to 45 previously checked archived forecast dates per station. The app writes no weather data to disk.
- `cargo test --locked` uses offline fixtures. To verify the desktop client's HTTPS requests for all five pilot stations against the public services, run:

  ```sh
  cargo test --locked live_endpoints -- --ignored
  cargo test --locked live_fallback_feeds -- --ignored
  ```
