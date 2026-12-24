use super::*;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 17, 20, 0, 0).unwrap()
}

fn ready<T>(value: T) -> Feed<T> {
    Feed {
        value: Some(value),
        ..Feed::default()
    }
}

#[test]
fn collecting_an_expired_response_immediately_starts_a_new_request() {
    let agent = ureq::Agent::new_with_defaults();
    let (notify, finished) = mpsc::channel();
    let wake = move || notify.send(()).unwrap();
    let mut feed = Feed::default();
    feed.request(now(), &agent, &wake, |_| Ok(1));
    finished.recv_timeout(Duration::from_secs(5)).unwrap();

    let reopened = now() + TimeDelta::hours(2);
    feed.refresh(reopened, OBSERVATION_REFRESH, &agent, &wake, |_| Ok(2));
    assert_eq!(feed.value, Some(1));
    finished.recv_timeout(Duration::from_secs(5)).unwrap();
    feed.collect(OBSERVATION_REFRESH, |_, _| {});
    assert_eq!(feed.value, Some(2));
    assert_eq!(feed.next_request, Some(reopened + OBSERVATION_REFRESH));
}

#[test]
fn a_failed_refresh_keeps_the_previous_value_and_a_success_clears_the_error() {
    let (sender, receiver) = mpsc::channel();
    sender.send(None).unwrap();
    let mut feed = ready(42);
    feed.pending = Some(PendingRequest {
        requested_at: now(),
        receiver,
    });
    feed.refresh(
        now(),
        OBSERVATION_REFRESH,
        &ureq::Agent::new_with_defaults(),
        &|| {},
        |_| {
            unreachable!("should not retry immediately");
        },
    );
    assert!(matches!(
        feed.status(),
        Status::Ready {
            value: 42,
            refresh_failed: true
        }
    ));
    assert_eq!(feed.next_request, Some(now() + RETRY_DELAY));
    assert!(feed.pending.is_none());

    let (sender, receiver) = mpsc::channel();
    sender.send(Some(1)).unwrap();
    let retry = now() + RETRY_DELAY;
    feed.pending = Some(PendingRequest {
        requested_at: retry,
        receiver,
    });
    feed.collect(OBSERVATION_REFRESH, |updated, previous| {
        *updated += previous
    });
    assert!(matches!(
        feed.status(),
        Status::Ready {
            value: 43,
            refresh_failed: false
        }
    ));
    assert_eq!(feed.next_request, Some(retry + OBSERVATION_REFRESH));
}

#[test]
fn an_in_flight_archived_forecast_keeps_its_date_when_the_user_browses_away() {
    let first = date(2024, 15);
    let second = date(2025, 15);
    let (sender, receiver) = mpsc::channel();
    let mut forecasts = ArchivedForecasts {
        target: Some((
            first,
            Feed {
                pending: Some(PendingRequest {
                    requested_at: now(),
                    receiver,
                }),
                ..Feed::default()
            },
        )),
        ..ArchivedForecasts::default()
    };
    forecasts.collect();
    assert!(matches!(forecasts.status(first), Some(Status::Loading)));
    forecasts.request(
        second,
        now(),
        &ureq::Agent::new_with_defaults(),
        &|| {},
        |_| {
            unreachable!("the first request is still in flight");
        },
    );
    assert!(forecasts.status(second).is_none());

    let run = first
        .pred_opt()
        .unwrap()
        .and_hms_opt(12, 0, 0)
        .unwrap()
        .and_utc();
    sender
        .send(Some(Some(ArchivedForecast {
            run,
            high_c: Some(25.0),
            morning_low_c: None,
            source_url: String::new(),
        })))
        .unwrap();
    forecasts.collect();
    assert_eq!(forecasts.status(first).unwrap().value().unwrap().run, run);
    assert!(forecasts.target.is_none() && forecasts.status(second).is_none());
}

#[test]
fn a_lookup_failure_can_retry_but_a_successfully_checked_gap_is_cached() {
    let first = date(2025, 15);
    let today = date(2026, 17);
    let (sender, receiver) = mpsc::channel();
    sender.send(None).unwrap();
    let mut feeds = StationFeeds {
        archive: ready(DailyArchive::new()),
        recent: ready(DailyArchive::new()),
        archived_forecasts: ArchivedForecasts {
            target: Some((
                first,
                Feed {
                    pending: Some(PendingRequest {
                        requested_at: now(),
                        receiver,
                    }),
                    ..Feed::default()
                },
            )),
            ..ArchivedForecasts::default()
        },
        ..StationFeeds::default()
    };
    feeds.archived_forecasts.collect();
    assert!(matches!(
        feeds.archived_forecasts.status(first),
        Some(Status::Unavailable)
    ));
    assert!(feeds.archived_forecasts.cached(first).is_none());
    assert_eq!(
        archived_forecast_target(&feeds, seattle(), first, today),
        Some(first)
    );

    let agent = ureq::Agent::new_with_defaults();
    let (notify, finished) = mpsc::channel();
    let wake = move || notify.send(()).unwrap();
    let retry = now() + RETRY_DELAY;
    feeds
        .archived_forecasts
        .request(first, retry - TimeDelta::seconds(1), &agent, &wake, |_| {
            unreachable!("retry delay has not elapsed");
        });
    assert!(matches!(
        feeds.archived_forecasts.status(first),
        Some(Status::Unavailable)
    ));
    feeds
        .archived_forecasts
        .request(first, retry, &agent, &wake, |_| Ok(None));
    finished.recv_timeout(Duration::from_secs(5)).unwrap();
    feeds.archived_forecasts.collect();
    assert!(matches!(feeds.archived_forecasts.cached(first), Some(None)));
    assert_eq!(
        archived_forecast_target(&feeds, seattle(), first, today),
        Some(date(2026, 15))
    );
}

#[test]
fn a_recent_chart_gap_waits_for_observations_and_is_skipped_when_filled() {
    let selected = date(2016, 15);
    let recent = date(2026, 15);
    let today = date(2026, 17);
    let observation = Weather {
        high_c: 25.0,
        low_c: 15.0,
    };
    let mut feeds = StationFeeds {
        archive: ready(DailyArchive::from([(selected, observation)])),
        ..StationFeeds::default()
    };
    assert_eq!(
        archived_forecast_target(&feeds, seattle(), selected, today),
        None
    );
    feeds.recent = ready(DailyArchive::new());
    assert_eq!(
        archived_forecast_target(&feeds, seattle(), selected, today),
        Some(recent)
    );
    feeds.recent = ready(DailyArchive::from([(recent, observation)]));
    assert_eq!(
        archived_forecast_target(&feeds, seattle(), selected, today),
        None
    );
}

#[test]
fn the_archive_cache_evicts_the_oldest_check_even_when_it_was_a_gap() {
    let mut forecasts = ArchivedForecasts::default();
    for year in 2004..2050 {
        forecasts.store(date(year, 15), None);
    }
    assert_eq!(forecasts.cache.len(), 45);
    assert!(forecasts.cached(date(2004, 15)).is_none());
    assert!(matches!(forecasts.cached(date(2005, 15)), Some(None)));
    assert!(matches!(forecasts.cached(date(2049, 15)), Some(None)));
}
