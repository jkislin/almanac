use super::long_date;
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
