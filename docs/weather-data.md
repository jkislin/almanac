# Where Alnomac gets real weather

The desktop app makes HTTPS requests directly to NOAA and NWS. There is no app server, API key, database, or download of the entire NOAA dataset. **Demo data** makes no weather requests.

## Trace a request

1. [`src/catalog/stations.rs`](../src/catalog/stations.rs) maps each pilot city's ID to a named station. We use the same physical station for daily history and current observations; its location may be outside the city center.
2. [`src/app.rs`](../src/app.rs) asks [`src/weather_data.rs`](../src/weather_data.rs) for only the open city's data in Real mode. The blocking [`ureq`](https://docs.rs/ureq/3.2.1/ureq/) calls run on background threads, identify the app with a `User-Agent`, and time out after 20 seconds. There is at most one outstanding request per station and feed. Returning to a station reuses the data already in memory.
3. [`src/weather_data/noaa.rs`](../src/weather_data/noaa.rs) and [`src/weather_data/nws.rs`](../src/weather_data/nws.rs) contain the URLs, request parameters, and parsers. [`src/archive.rs`](../src/archive.rs) calculates same-calendar-day statistics from the daily reports. [`src/dashboard/observed.rs`](../src/dashboard/observed.rs) renders the current observation and station credits.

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

Only while viewing **Today**, Alnomac calls the [NWS API](https://www.weather.gov/documentation/services-web-api) at `GET /stations/{id}/observations/latest?require_qc=true` with `Accept: application/geo+json`. Try [Seattle's latest report](https://api.weather.gov/stations/KSEA/observations/latest?require_qc=true). The app reads the reported temperature and timestamp, converts the timestamp to the city's time zone, and marks reports older than two hours. It never treats a current temperature as a daily high or low, or writes it into the archive. The pilot doesn't request forecasts.

## Refresh and verification

- Successful daily downloads are reused for a day; the current observation is checked about once every 15 minutes while viewing Today. After a failed request, the open feed waits at least a minute before trying again. A failed refresh keeps any previously downloaded data and labels it. Without a usable response, the app shows that the feed is unavailable, rather than substituting demo readings.
- The cache is **in memory for the session**, limited to the five stations and one response per feed per station. The app writes no weather data to disk. The 4 MiB limit on each daily CSV is above the roughly 1.2 MB per station seen in pilot checks.
- `cargo test --locked` uses offline fixtures. To verify the desktop client's HTTPS requests for all five pilot stations against both real services, run:

  ```sh
  cargo test --locked live_endpoints -- --ignored
  ```
