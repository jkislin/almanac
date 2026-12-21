use crate::catalog::Place;
use chrono::{Datelike, NaiveDate};
use std::f64::consts::TAU;

pub const FIRST_YEAR: i32 = 1980;
pub const NORMAL_YEARS: std::ops::RangeInclusive<i32> = 1991..=2020;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarDay {
    month: u32,
    day: u32,
}

impl CalendarDay {
    pub fn new(month: u32, day: u32) -> Option<Self> {
        NaiveDate::from_ymd_opt(2000, month, day).map(Self::from)
    }

    pub fn in_year(self, year: i32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(year, self.month, self.day)
    }

    pub fn short_label(self) -> String {
        self.in_year(2000).unwrap().format("%b %-d").to_string()
    }

    // Keep the requested year where possible, otherwise use the nearest older
    // edition. This also handles Feb 29 and a day still ahead in the current year.
    pub fn resolve(self, preferred_year: i32, today: NaiveDate) -> Option<NaiveDate> {
        let mut editions = self.editions(today);
        let latest = editions.next()?;
        if latest.year() <= preferred_year {
            Some(latest)
        } else {
            editions
                .find(|date| date.year() <= preferred_year)
                .or(Some(latest))
        }
    }

    pub fn editions(self, today: NaiveDate) -> impl Iterator<Item = NaiveDate> {
        (FIRST_YEAR..=today.year())
            .rev()
            .filter_map(move |year| self.in_year(year).filter(|&date| date <= today))
    }
}

impl From<NaiveDate> for CalendarDay {
    fn from(date: NaiveDate) -> Self {
        Self {
            month: date.month(),
            day: date.day(),
        }
    }
}

pub fn days_in_month(month: u32) -> u32 {
    match month {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Weather {
    pub high_c: f64,
    pub low_c: f64,
    pub precip_mm: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Edition {
    pub date: NaiveDate,
    pub weather: Weather,
}

#[derive(Clone, Copy)]
pub struct Records {
    pub highest_high: Edition,
    pub lowest_high: Edition,
    pub highest_low: Edition,
    pub lowest_low: Edition,
    pub wettest: Edition,
}

pub struct DayHistory {
    pub editions: Vec<Edition>,
    pub normal: Weather,
    pub normal_samples: usize,
    pub records: Records,
}

impl DayHistory {
    pub fn new(place: &Place, day: CalendarDay, today: NaiveDate) -> Option<Self> {
        let editions: Vec<_> = day
            .editions(today)
            .map(|date| Edition {
                date,
                weather: demo_weather(place, date),
            })
            .collect();
        let first = *editions.first()?;
        let mut records = Records {
            highest_high: first,
            lowest_high: first,
            highest_low: first,
            lowest_low: first,
            wettest: first,
        };
        let mut normal = Weather::default();
        let mut normal_samples = 0;
        for &entry in &editions {
            let w = entry.weather;
            // With descending years and strict comparisons, ties keep the latest year.
            if w.high_c > records.highest_high.weather.high_c {
                records.highest_high = entry;
            }
            if w.high_c < records.lowest_high.weather.high_c {
                records.lowest_high = entry;
            }
            if w.low_c > records.highest_low.weather.low_c {
                records.highest_low = entry;
            }
            if w.low_c < records.lowest_low.weather.low_c {
                records.lowest_low = entry;
            }
            if w.precip_mm > records.wettest.weather.precip_mm {
                records.wettest = entry;
            }
            if NORMAL_YEARS.contains(&entry.date.year()) {
                normal.high_c += w.high_c;
                normal.low_c += w.low_c;
                normal.precip_mm += w.precip_mm;
                normal_samples += 1;
            }
        }
        if normal_samples > 0 {
            let count = normal_samples as f64;
            normal.high_c /= count;
            normal.low_c /= count;
            normal.precip_mm /= count;
        }
        Some(Self {
            editions,
            normal,
            normal_samples,
            records,
        })
    }

    pub fn in_year(&self, year: i32) -> Option<Edition> {
        self.editions
            .iter()
            .find(|entry| entry.date.year() == year)
            .copied()
    }

    pub fn adjacent(&self, year: i32, toward_past: bool) -> Option<NaiveDate> {
        if toward_past {
            self.editions.iter().find(|entry| entry.date.year() < year)
        } else {
            self.editions
                .iter()
                .rev()
                .find(|entry| entry.date.year() > year)
        }
        .map(|entry| entry.date)
    }
}

// Small deterministic generator for the GUI prototype. The series does not
// model a climate trend and is not meant to predict or reproduce real weather.
fn demo_weather(place: &Place, date: NaiveDate) -> Weather {
    let seed = place.id.bytes().fold(2_166_136_261_u64, |seed, byte| {
        (seed ^ u64::from(byte)).wrapping_mul(16_777_619)
    });
    let mut seed = seed ^ (date.num_days_from_ce() as u64).wrapping_mul(0x9e3779b97f4a7c15);
    let mut sample = || {
        seed = seed.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    };
    let ordinal = CalendarDay::from(date).in_year(2000).unwrap().ordinal() as f64;
    let peak = if place.lat < 0.0 { 22.0 } else { 203.0 };
    let season = (TAU * (ordinal - peak) / 366.0).cos();
    let profile = place.climate;
    let noise = sample() + sample() - 1.0;
    let high_c = profile.mean_high_c
        + season * profile.seasonal_swing_c
        + noise * (4.0 + profile.seasonal_swing_c * 0.53);
    let low_c = high_c - profile.daily_range_c * (0.65 + 0.7 * sample());
    let wet_chance = (profile.wet_day_chance - season * 0.08).clamp(0.03, 0.85);
    let precip_mm = if sample() < wet_chance {
        0.4 + sample().powi(3) * (28.0 + 36.0 * profile.wet_day_chance)
    } else {
        0.0
    };
    Weather {
        high_c,
        low_c,
        precip_mm,
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Imperial,
    Metric,
}

impl Units {
    pub fn temperature(self, celsius: f64) -> f64 {
        match self {
            Self::Imperial => celsius.mul_add(1.8, 32.0),
            Self::Metric => celsius,
        }
    }

    pub fn degrees(self, celsius: f64) -> i32 {
        self.temperature(celsius).round() as i32
    }

    pub fn degree_unit(self) -> &'static str {
        match self {
            Self::Imperial => "°F",
            Self::Metric => "°C",
        }
    }

    pub fn temp(self, celsius: f64) -> String {
        format!("{}{}", self.degrees(celsius), self.degree_unit())
    }

    pub fn delta(self, celsius: f64) -> i32 {
        match self {
            Self::Imperial => (celsius * 1.8).round() as i32,
            Self::Metric => celsius.round() as i32,
        }
    }

    pub fn precip(self, mm: f64) -> String {
        match self {
            Self::Imperial => format!("{:.2} in", mm / 25.4),
            Self::Metric => format!("{mm:.1} mm"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::PLACES;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn leap_day_uses_only_leap_years() {
        let day = CalendarDay::new(2, 29).unwrap();
        let today = date(2024, 2, 28);
        assert_eq!(day.resolve(2024, today), Some(date(2020, 2, 29)));
        assert_eq!(day.in_year(2023), None);
        let history = DayHistory::new(&PLACES[0], day, today).unwrap();
        assert_eq!(history.adjacent(2020, true), Some(date(2016, 2, 29)));
        assert_eq!(history.adjacent(2016, false), Some(date(2020, 2, 29)));
        assert!(history.adjacent(1980, true).is_none());
        assert_eq!(history.normal_samples, 8);
    }

    #[test]
    fn editions_keep_the_month_and_day_and_skip_future_dates() {
        let today = date(2026, 5, 11);
        let day = CalendarDay::from(today);
        assert_eq!(day.editions(today).next(), Some(today));
        assert_eq!(day.editions(today).last(), Some(date(1980, 5, 11)));
        assert_eq!(day.resolve(2016, today), Some(date(2016, 5, 11)));
        let tomorrow = CalendarDay::new(5, 12).unwrap();
        assert_eq!(tomorrow.resolve(2026, today), Some(date(2025, 5, 12)));
        assert!(CalendarDay::new(4, 31).is_none());
    }

    #[test]
    fn records_and_normals_match_the_displayed_series() {
        let today = date(2026, 12, 20);
        let place = &PLACES[0];
        let history = DayHistory::new(place, today.into(), today).unwrap();
        let baseline: Vec<_> = history
            .editions
            .iter()
            .filter(|edition| NORMAL_YEARS.contains(&edition.date.year()))
            .collect();
        let average_high = baseline.iter().map(|e| e.weather.high_c).sum::<f64>() / 30.0;
        assert_eq!(history.normal_samples, 30);
        assert_eq!(history.normal.high_c, average_high);
        assert_eq!(
            history.in_year(2026).unwrap().weather,
            demo_weather(place, today)
        );
        for edition in &history.editions {
            let w = edition.weather;
            assert!(w.high_c >= w.low_c);
            assert!((history.records.lowest_high.weather.high_c
                ..=history.records.highest_high.weather.high_c)
                .contains(&w.high_c));
            assert!((history.records.lowest_low.weather.low_c
                ..=history.records.highest_low.weather.low_c)
                .contains(&w.low_c));
            assert!((0.0..=history.records.wettest.weather.precip_mm).contains(&w.precip_mm));
        }
    }

    #[test]
    fn each_temperature_record_points_to_the_correct_extreme_and_year() {
        let today = date(2026, 8, 17);
        let place = crate::catalog::search("Saranac Lake, NY")[0];
        let history = DayHistory::new(place, today.into(), today).unwrap();
        let mut by_high = history.editions.clone();
        let mut by_low = history.editions.clone();
        by_high.sort_by(|left, right| left.weather.high_c.total_cmp(&right.weather.high_c));
        by_low.sort_by(|left, right| left.weather.low_c.total_cmp(&right.weather.low_c));
        let records = history.records;
        assert_eq!(records.highest_high.date, by_high.last().unwrap().date);
        assert_eq!(records.lowest_high.date, by_high[0].date);
        assert_eq!(records.highest_low.date, by_low.last().unwrap().date);
        assert_eq!(records.lowest_low.date, by_low[0].date);
    }

    #[test]
    fn temperature_deltas_do_not_add_the_fahrenheit_offset() {
        assert_eq!(Units::Imperial.temp(0.0), "32°F");
        assert_eq!(Units::Imperial.delta(5.0), 9);
        assert_eq!(Units::Metric.delta(-3.0), -3);
        assert_eq!(Units::Imperial.precip(25.4), "1.00 in");
    }
}
