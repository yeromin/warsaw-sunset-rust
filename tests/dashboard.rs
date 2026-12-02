use chrono::{DateTime, NaiveDate};
use warsaw_sunset_rust::{
    cities::{CITIES, WARSAW_TIMEZONE, find_city},
    dashboard::{Dashboard, SkyPhase},
    evening::{
        DEFAULT_EVENING, EveningPhase, EveningSettings, evening_events, evening_state, routine_day,
    },
    solar::{SolarEvent, schedule},
    time::{
        HOUR_MS, MINUTE_MS, clock_text, countdown, local_time, milestone_relative, point_relative,
    },
};

const EVENTS: [SolarEvent; 7] = [
    SolarEvent::FaintDawn,
    SolarEvent::Dawn,
    SolarEvent::Sunrise,
    SolarEvent::Sunset,
    SolarEvent::CivilDusk,
    SolarEvent::NauticalDusk,
    SolarEvent::AstronomicalDark,
];

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

fn utc(time: &str) -> i64 {
    DateTime::parse_from_rfc3339(time)
        .unwrap()
        .timestamp_millis()
}

#[test]
fn warsaw_reference_schedule_has_all_seven_timeline_times() {
    let times = schedule(date(2026, 11, 9), find_city("warsaw"));
    let actual = EVENTS.map(|event| clock_text(times.time(event).unwrap() as i64, WARSAW_TIMEZONE));
    assert_eq!(
        actual,
        [
            "05:28", "06:08", "06:45", "15:53", "16:29", "17:10", "17:50"
        ]
    );
    assert_eq!(
        countdown(times.sunset - utc("2026-11-09T14:00:00Z") as f64),
        "00:53"
    );
}

#[test]
fn warsaw_midnight_refreshes_both_days() {
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let before = dashboard.frame(utc("2026-11-09T22:59:59Z"));
    let after = dashboard.frame(utc("2026-11-09T23:00:00Z"));
    assert_eq!(before.today.sunset, utc("2026-11-09T14:53:00Z") as f64);
    assert_eq!(after.today.sunset, before.tomorrow.sunset);
    assert_eq!(
        clock_text(after.morning().1.dawn as i64, WARSAW_TIMEZONE),
        "06:10"
    );
    assert!(after.tomorrow.sunset > after.today.sunset);
}

#[test]
fn dawn_and_sunset_roll_forward_as_soon_as_the_event_occurs() {
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let just_before = dashboard.frame(utc("2026-11-09T05:07:59Z"));
    assert!(just_before.next_dawn().today);
    assert_eq!(
        countdown(just_before.next_dawn().time - just_before.now as f64),
        "00:01"
    );
    let dawn = dashboard.frame(utc("2026-11-09T05:08:00Z"));
    assert!(!dawn.next_dawn().today);
    assert_eq!(countdown(dawn.next_dawn().time - dawn.now as f64), "24:02");
    let sunset = dashboard.frame(utc("2026-11-09T14:53:00Z"));
    assert!(!sunset.next_sunset().today);
    assert_eq!(
        countdown(sunset.next_sunset().time - sunset.now as f64),
        "23:58"
    );
}

#[test]
fn forecast_switches_from_today_to_tomorrow_at_sunrise() {
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let before = dashboard.frame(utc("2026-11-09T05:44:59Z"));
    assert!(before.morning().0);
    let sunrise = dashboard.frame(utc("2026-11-09T05:45:00Z"));
    assert!(!sunrise.morning().0);
    assert_eq!(
        clock_text(sunrise.morning().1.dawn as i64, WARSAW_TIMEZONE),
        "06:10"
    );
}

#[test]
fn summer_solar_schedule_handles_the_utc_boundary_and_absent_darkness() {
    let day = date(2027, 6, 21);
    let tokyo = find_city("tokyo");
    let tokyo_dawn = schedule(day, tokyo).faint_dawn as i64;
    assert!(tokyo_dawn < utc("2027-06-21T00:00:00Z"));
    assert_eq!(local_time(tokyo_dawn, tokyo.timezone).date_naive(), day);
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let frame = dashboard.frame(utc("2027-06-21T21:59:00Z"));
    assert!(frame.today.astronomical_dark.is_none());
    assert_eq!(frame.sky_phase(), SkyPhase::AstronomicalTwilight);
}

#[test]
fn changing_city_refreshes_the_schedule_and_keeps_the_warsaw_clock() {
    let now = utc("2026-11-09T14:00:00Z");
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let before = dashboard.frame(now);
    dashboard.select_city("new-york");
    let after = dashboard.frame(now);
    assert_eq!(clock_text(now, after.city.timezone), "09:00");
    assert_eq!(clock_text(now, WARSAW_TIMEZONE), "15:00");
    assert_ne!(before.today.sunset, after.today.sunset);
    assert_ne!(before.tomorrow.dawn, after.tomorrow.dawn);
    assert_eq!(before.rest.remaining, after.rest.remaining);
}

#[test]
fn unknown_saved_city_falls_back_to_warsaw() {
    let mut dashboard = Dashboard::new("obsolete", DEFAULT_EVENING);
    assert_eq!(
        dashboard.frame(utc("2027-01-01T12:00:00Z")).city.id,
        "warsaw"
    );
    assert_eq!(dashboard.select_city("tokyo").id, "tokyo");
    assert_eq!(dashboard.select_city("invalid").id, "warsaw");
}

#[test]
fn cities_use_their_own_calendar_day() {
    let now = utc("2027-01-01T00:30:00Z");
    let mut dashboard = Dashboard::new("los-angeles", DEFAULT_EVENING);
    let la = dashboard.frame(now);
    assert_eq!(
        local_time(now, la.city.timezone).date_naive(),
        date(2026, 12, 31)
    );
    assert_eq!(clock_text(now, la.city.timezone), "16:30");
    dashboard.select_city("tokyo");
    let tokyo = dashboard.frame(now);
    assert_eq!(
        local_time(now, tokyo.city.timezone).date_naive(),
        date(2027, 1, 1)
    );
    assert_eq!(clock_text(now, tokyo.city.timezone), "09:30");
}

#[test]
fn local_clocks_follow_their_daylight_saving_transitions() {
    for (city, before, after, expected_before, expected_after) in [
        (
            "warsaw",
            "2027-03-28T00:59:59Z",
            "2027-03-28T01:00:00Z",
            "01:59",
            "03:00",
        ),
        (
            "warsaw",
            "2027-10-31T00:59:59Z",
            "2027-10-31T01:00:00Z",
            "02:59",
            "02:00",
        ),
        (
            "new-york",
            "2027-03-14T06:59:59Z",
            "2027-03-14T07:00:00Z",
            "01:59",
            "03:00",
        ),
    ] {
        let zone = find_city(city).timezone;
        assert_eq!(clock_text(utc(before), zone), expected_before);
        assert_eq!(clock_text(utc(after), zone), expected_after);
    }
}

#[test]
fn all_cities_keep_a_valid_solar_event_order_for_three_years() {
    for city in &CITIES {
        let mut day = date(2026, 1, 1);
        while day < date(2029, 1, 1) {
            let times = schedule(day, city);
            let events: Vec<_> = EVENTS
                .into_iter()
                .filter_map(|event| times.time(event))
                .collect();
            assert!(
                events.iter().all(|time| time.is_finite()),
                "{} {day}",
                city.id
            );
            assert!(
                events.windows(2).all(|pair| pair[0] < pair[1]),
                "{} {day}",
                city.id
            );
            assert_eq!(
                local_time(times.sunrise as i64, city.timezone).date_naive(),
                day
            );
            assert_eq!(
                local_time(times.sunset as i64, city.timezone).date_naive(),
                day
            );
            day = day.succ_opt().unwrap();
        }
    }
}

#[test]
fn evening_defaults_follow_warsaw_in_both_seasons() {
    let mut dashboard = Dashboard::new("tokyo", DEFAULT_EVENING);
    let before = dashboard.frame(utc("2027-01-01T20:29:59Z"));
    assert_eq!(before.rest.phase, EveningPhase::Normal);
    let wind_down = dashboard.frame(utc("2027-01-01T20:30:00Z"));
    assert_eq!(wind_down.rest.phase, EveningPhase::WindDown);
    assert_eq!(wind_down.rest.remaining, 30 * MINUTE_MS);
    assert_eq!(wind_down.rest.progress, 87.5);
    let bedtime = dashboard.frame(utc("2027-01-01T21:00:00Z"));
    assert_eq!(
        (bedtime.rest.phase, bedtime.rest.progress),
        (EveningPhase::Bedtime, 100.0)
    );
    assert_eq!(
        dashboard.frame(utc("2027-07-01T19:30:00Z")).rest.phase,
        EveningPhase::WindDown
    );
    assert_eq!(
        dashboard.frame(utc("2027-07-01T20:00:00Z")).rest.phase,
        EveningPhase::Bedtime
    );
}

#[test]
fn evening_edits_validate_and_round_trip_through_storage() {
    let settings = EveningSettings::parse("23:30", "00:30").unwrap();
    assert_eq!(EveningSettings::decode(&settings.encode()), Some(settings));
    assert_eq!(settings.wind_down_text(), "23:30");
    assert_eq!(settings.bedtime_text(), "00:30");
    for (wind_down, bedtime) in [
        ("22:00", "21:00"),
        ("25:00", "22:00"),
        ("2:00", "03:00"),
        ("22:00", "22:00"),
    ] {
        assert!(EveningSettings::parse(wind_down, bedtime).is_none());
    }
    assert!(EveningSettings::decode("invalid saved value").is_none());
}

#[test]
fn an_evening_edit_refreshes_the_cached_routine_immediately() {
    let mut dashboard = Dashboard::new("warsaw", DEFAULT_EVENING);
    let now = utc("2027-01-01T19:00:00Z");
    assert_eq!(dashboard.frame(now).rest.remaining, 2 * HOUR_MS);
    let settings = EveningSettings::parse("20:15", "20:45").unwrap();
    dashboard.set_settings(settings);
    assert_eq!(dashboard.settings(), settings);
    assert_eq!(dashboard.frame(now).rest.remaining, 45 * MINUTE_MS);
}

#[test]
fn after_midnight_bedtime_belongs_to_the_previous_evening_until_six() {
    let settings = EveningSettings::parse("23:30", "00:30").unwrap();
    let mut dashboard = Dashboard::new("warsaw", settings);
    for (time, phase) in [
        ("2027-01-01T22:29:59Z", EveningPhase::Normal),
        ("2027-01-01T22:30:00Z", EveningPhase::WindDown),
        ("2027-01-01T23:00:00Z", EveningPhase::WindDown),
        ("2027-01-01T23:30:00Z", EveningPhase::Bedtime),
        ("2027-01-02T04:59:59Z", EveningPhase::Bedtime),
        ("2027-01-02T05:00:00Z", EveningPhase::Normal),
    ] {
        assert_eq!(dashboard.frame(utc(time)).rest.phase, phase);
    }
}

#[test]
fn evening_times_handle_skipped_and_repeated_hours() {
    let settings = EveningSettings::parse("23:30", "02:30").unwrap();
    let spring_now = utc("2027-03-28T00:45:00Z");
    let spring = evening_events(routine_day(spring_now), settings);
    assert_eq!(spring.bedtime, utc("2027-03-28T01:30:00Z"));
    assert_eq!(evening_state(spring_now, spring).remaining, 45 * MINUTE_MS);
    let autumn_now = utc("2027-10-31T00:29:59Z");
    let autumn = evening_events(routine_day(autumn_now), settings);
    assert_eq!(autumn.bedtime, utc("2027-10-31T00:30:00Z"));
    assert_eq!(
        evening_state(utc("2027-10-31T01:15:00Z"), autumn).phase,
        EveningPhase::Bedtime
    );
}

#[test]
fn countdown_and_milestone_labels_keep_their_rounding_rules() {
    assert_eq!(countdown(0.0), "00:00");
    assert_eq!(countdown(60_001.0), "00:02");
    assert_eq!(point_relative(999.0), "Happening now");
    assert_eq!(point_relative(-1_000.0), "00:01 ago");
    assert_eq!(milestone_relative(5_400_000.0), "In 1h 30m");
    assert_eq!(milestone_relative(-1.0), "Already passed");
}
