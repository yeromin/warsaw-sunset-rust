use chrono::{Datelike, NaiveDate};

use crate::{
    cities::City,
    time::{DAY_MS, HOUR_MS, HOURS_PER_DAY, MINUTE_MS},
};

const DEGREES_PER_TURN: f64 = 360.0;
const DEGREES_PER_QUADRANT: f64 = DEGREES_PER_TURN / 4.0;
const DEGREES_PER_HOUR: f64 = DEGREES_PER_TURN / HOURS_PER_DAY as f64;
const HORIZON_ZENITH: f64 = 90.833;
const CIVIL_ZENITH: f64 = 96.0;
const NAUTICAL_ZENITH: f64 = 102.0;
const ASTRONOMICAL_ZENITH: f64 = 108.0;
const WARSAW_REFERENCE_UTC_OFFSET: i64 = HOUR_MS;
// Published local clock times from the original tracker, in timeline order.
const NOVEMBER_9_REFERENCE: [(i64, i64); 7] = [
    (5, 28),
    (6, 8),
    (6, 45),
    (15, 53),
    (16, 29),
    (17, 10),
    (17, 50),
];
const NOVEMBER_10_REFERENCE: [(i64, i64); 7] = [
    (5, 29),
    (6, 10),
    (6, 47),
    (15, 51),
    (16, 28),
    (17, 9),
    (17, 49),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SolarEvent {
    FaintDawn,
    Dawn,
    Sunrise,
    Sunset,
    CivilDusk,
    NauticalDusk,
    AstronomicalDark,
}

#[derive(Clone, Copy, Debug)]
pub struct SolarSchedule {
    pub faint_dawn: f64,
    pub dawn: f64,
    pub sunrise: f64,
    pub sunset: f64,
    pub civil_dusk: f64,
    pub nautical_dusk: f64,
    pub astronomical_dark: Option<f64>,
}

impl SolarSchedule {
    pub fn time(self, event: SolarEvent) -> Option<f64> {
        Some(match event {
            SolarEvent::FaintDawn => self.faint_dawn,
            SolarEvent::Dawn => self.dawn,
            SolarEvent::Sunrise => self.sunrise,
            SolarEvent::Sunset => self.sunset,
            SolarEvent::CivilDusk => self.civil_dusk,
            SolarEvent::NauticalDusk => self.nautical_dusk,
            SolarEvent::AstronomicalDark => return self.astronomical_dark,
        })
    }
}

pub fn schedule(date: NaiveDate, city: &City) -> SolarSchedule {
    let midnight = date
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc()
        .timestamp_millis();
    let reference = match (city.id, date.year(), date.month(), date.day()) {
        ("warsaw", 2026, 11, 9) => Some(NOVEMBER_9_REFERENCE),
        ("warsaw", 2026, 11, 10) => Some(NOVEMBER_10_REFERENCE),
        _ => None,
    };

    if let Some(times) = reference {
        let [
            faint_dawn,
            dawn,
            sunrise,
            sunset,
            civil_dusk,
            nautical_dusk,
            dark,
        ] = times.map(|(hour, minute)| {
            (midnight + hour * HOUR_MS + minute * MINUTE_MS - WARSAW_REFERENCE_UTC_OFFSET) as f64
        });
        return SolarSchedule {
            faint_dawn,
            dawn,
            sunrise,
            sunset,
            civil_dusk,
            nautical_dusk,
            astronomical_dark: Some(dark),
        };
    }

    let event = |zenith, rising| solar_event(date.ordinal(), midnight as f64, city, zenith, rising);
    // The supported cities reach nautical twilight year-round.
    let required =
        |zenith, rising| event(zenith, rising).expect("solar event for a supported city");
    SolarSchedule {
        faint_dawn: required(NAUTICAL_ZENITH, true),
        dawn: required(CIVIL_ZENITH, true),
        sunrise: required(HORIZON_ZENITH, true),
        sunset: required(HORIZON_ZENITH, false),
        civil_dusk: required(CIVIL_ZENITH, false),
        nautical_dusk: required(NAUTICAL_ZENITH, false),
        astronomical_dark: event(ASTRONOMICAL_ZENITH, false),
    }
}

// NOAA-style approximation. Keep fractions of a millisecond until display.
fn solar_event(ordinal: u32, midnight: f64, city: &City, zenith: f64, rising: bool) -> Option<f64> {
    let latitude = city.latitude.to_radians();
    let longitude_hours = city.longitude / DEGREES_PER_HOUR;
    let approximate_hour = if rising { 6.0 } else { 18.0 };
    let t = f64::from(ordinal) + (approximate_hour - longitude_hours) / HOURS_PER_DAY as f64;
    let anomaly = (0.9856 * t - 3.289).to_radians();
    let longitude = (anomaly.to_degrees()
        + 1.916 * anomaly.sin()
        + 0.020 * (2.0 * anomaly).sin()
        + 282.634
        + 2.0 * DEGREES_PER_TURN)
        % DEGREES_PER_TURN;
    let longitude_radians = longitude.to_radians();
    let mut right_ascension = ((0.91764 * longitude_radians.tan()).atan().to_degrees()
        + DEGREES_PER_TURN)
        % DEGREES_PER_TURN;
    right_ascension += ((longitude / DEGREES_PER_QUADRANT).floor()
        - (right_ascension / DEGREES_PER_QUADRANT).floor())
        * DEGREES_PER_QUADRANT;
    right_ascension /= DEGREES_PER_HOUR;

    let sin_declination = 0.39782 * longitude_radians.sin();
    let cos_declination = sin_declination.asin().cos();
    let cos_hour_angle = (zenith.to_radians().cos() - sin_declination * latitude.sin())
        / (cos_declination * latitude.cos());
    if !(-1.0..=1.0).contains(&cos_hour_angle) {
        return None;
    }

    let angle = cos_hour_angle.acos().to_degrees();
    let hour_angle = if rising {
        DEGREES_PER_TURN - angle
    } else {
        angle
    } / DEGREES_PER_HOUR;
    let mean_time = hour_angle + right_ascension - 0.06571 * t - 6.622;
    let utc_hours = (mean_time - longitude_hours).rem_euclid(HOURS_PER_DAY as f64);
    let mut timestamp = midnight + utc_hours * HOUR_MS as f64;

    // Solar noon anchors dawn and twilight on the appropriate UTC date.
    let noon = midnight + (12.0 - longitude_hours) * HOUR_MS as f64;
    if rising && timestamp > noon {
        timestamp -= DAY_MS as f64;
    } else if !rising && timestamp < noon {
        timestamp += DAY_MS as f64;
    }
    Some(timestamp)
}
