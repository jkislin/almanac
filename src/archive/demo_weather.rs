//! Simulated weather standing in for a real data source (that comes later).
//!
//! The values are deterministic for a place and date: a seasonal cycle plus noise, drawn from
//! each city's climate numbers. They don't model a climate trend and aren't real weather.

use super::{CalendarDay, Weather};
use crate::catalog::Place;
use chrono::{Datelike, NaiveDate};
use std::f64::consts::TAU;

const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

/// The simulated weather for `place` on `date`.
pub(super) fn generate(place: &Place, date: NaiveDate) -> Weather {
    let mut random = Random::seeded(place.id, date);
    let climate = place.climate;

    // The seasonal cycle peaks around day 203 in the north and day 22 in the south.
    let peak_day = if place.latitude < 0.0 { 22.0 } else { 203.0 };
    let day_of_year = f64::from(CalendarDay::from(date).day_of_year());
    let season = (TAU * (day_of_year - peak_day) / 366.0).cos();

    let noise = random.next() + random.next() - 1.0;
    let high_c = climate.mean_high_c
        + season * climate.seasonal_swing_c
        + noise * (4.0 + climate.seasonal_swing_c * 0.53);
    let low_c = high_c - climate.daily_range_c * (0.65 + 0.7 * random.next());

    let wet_chance = (climate.wet_day_chance - season * 0.08).clamp(0.03, 0.85);
    let precip_mm = if random.next() < wet_chance {
        0.4 + random.next().powi(3) * (28.0 + 36.0 * climate.wet_day_chance)
    } else {
        0.0
    };

    Weather {
        high_c,
        low_c,
        precip_mm: Some(precip_mm),
    }
}

/// A small SplitMix64 generator, seeded from the place and date.
struct Random(u64);

impl Random {
    fn seeded(place_id: &str, date: NaiveDate) -> Self {
        let place_hash = place_id.bytes().fold(2_166_136_261_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(16_777_619)
        });
        Self(place_hash ^ (date.num_days_from_ce() as u64).wrapping_mul(GOLDEN_GAMMA))
    }

    /// The next value, between 0 and 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(GOLDEN_GAMMA);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
    }
}
