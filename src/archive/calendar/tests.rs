use super::*;

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

#[test]
fn numbered_weeks_cover_each_year_without_gaps_or_overlap() {
    for (year, year_days) in [(1965, 365), (2024, 366), (2100, 365)] {
        let weeks: Vec<_> = CalendarWeek::all().collect();
        assert_eq!(weeks.len(), 52);
        let days: Vec<_> = weeks
            .into_iter()
            .flat_map(|week| {
                let span = week.in_year(year).unwrap();
                if week.number() < 52 {
                    assert_eq!(span.len(), 7);
                } else {
                    assert_eq!(span.len(), year_days - 51 * 7);
                }
                span.days()
                    .inspect(move |&day| assert_eq!(CalendarWeek::from(day), week))
            })
            .collect();
        assert_eq!(days.len(), year_days);
        assert_eq!(days.first(), Some(&date(year, 1, 1)));
        assert_eq!(days.last(), Some(&date(year, 12, 31)));
        assert!(
            days.windows(2)
                .all(|pair| pair[0].succ_opt() == Some(pair[1]))
        );
    }
}

#[test]
fn week_numbers_are_counted_from_january_first_not_iso_mondays() {
    let first = CalendarWeek::from(date(2026, 1, 7));
    let second = CalendarWeek::from(date(2026, 1, 8));
    let thirteenth = CalendarWeek::from(date(2026, 3, 26));
    assert_eq!(first.number(), 1);
    assert_eq!(second.number(), 2);
    assert_eq!(thirteenth.number(), 13);
    let leap_year_span = thirteenth.in_year(2024).unwrap();
    assert_eq!(leap_year_span.start, date(2024, 3, 25));
    assert_eq!(leap_year_span.end, date(2024, 3, 31));
}

#[test]
fn months_include_their_actual_last_day_in_each_year() {
    let february = date(2024, 2, 29);
    assert_eq!(Resolution::Month.span(february).len(), 29);
    let past = Resolution::Month.in_year(february, 2025).unwrap();
    assert_eq!(
        (past.start, past.end),
        (date(2025, 2, 1), date(2025, 2, 28))
    );
    let months: Vec<_> = Resolution::Month.spans_in_year(2024).collect();
    assert_eq!(months.len(), 12);
    assert_eq!(months.iter().map(|span| span.len()).sum::<usize>(), 366);
}

#[test]
fn meteorological_winter_has_one_year_label_on_both_sides_of_new_year() {
    let december = date(2023, 12, 31);
    let february = date(2024, 2, 29);
    let winter = Resolution::Season.span(december);
    assert_eq!(winter, Resolution::Season.span(february));
    assert_eq!(winter.year(), 2024);
    assert_eq!(winter.start, date(2023, 12, 1));
    assert_eq!(winter.end, february);
    assert_eq!(winter.len(), 91);

    let seasons: Vec<_> = Resolution::Season.spans_in_year(2024).collect();
    assert_eq!(
        seasons,
        [
            winter,
            DateSpan {
                start: date(2024, 3, 1),
                end: date(2024, 5, 31)
            },
            DateSpan {
                start: date(2024, 6, 1),
                end: date(2024, 8, 31)
            },
            DateSpan {
                start: date(2024, 9, 1),
                end: date(2024, 11, 30)
            },
        ]
    );
    assert!(
        seasons
            .windows(2)
            .all(|pair| pair[0].end.succ_opt() == Some(pair[1].start))
    );
}
