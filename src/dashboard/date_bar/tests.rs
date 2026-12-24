use super::{Resolution, comparison_title, long_date};
use chrono::NaiveDate;

#[test]
fn the_long_date_uses_english_ordinals_including_the_teens() {
    for day in [
        "1st", "2nd", "3rd", "11th", "12th", "13th", "14th", "21st", "22nd", "23rd", "31st",
    ] {
        let number = day[..day.len() - 2].parse().unwrap();
        let date = NaiveDate::from_ymd_opt(2013, 12, number).unwrap();
        assert_eq!(long_date(date), format!("December {day}, 2013"));
    }
}

#[test]
fn comparison_titles_name_the_selected_calendar_period() {
    for (resolution, year, month, day, expected) in [
        (
            Resolution::Day,
            2026,
            12,
            23,
            "Dec 23rd 2026 vs the average Dec 23rd",
        ),
        (
            Resolution::Day,
            2024,
            2,
            29,
            "Feb 29th 2024 vs the average Feb 29th",
        ),
        (
            Resolution::Week,
            2009,
            1,
            7,
            "Jan 1–7 2009 vs the average Jan 1–7",
        ),
        (
            Resolution::Week,
            2024,
            3,
            26,
            "Mar 25–31 2024 vs the average Mar 25–31",
        ),
        (
            Resolution::Week,
            2026,
            12,
            31,
            "Dec 24–31 2026 vs the average Dec 24–31",
        ),
        (
            Resolution::Month,
            2026,
            12,
            23,
            "December 2026 vs the average December",
        ),
        (
            Resolution::Season,
            2026,
            11,
            30,
            "Fall 2026 vs the average Fall",
        ),
        (
            Resolution::Season,
            2026,
            12,
            1,
            "Winter 2027 vs the average Winter",
        ),
    ] {
        let date = NaiveDate::from_ymd_opt(year, month, day).unwrap();
        assert_eq!(comparison_title(resolution, date), expected);
    }
}
