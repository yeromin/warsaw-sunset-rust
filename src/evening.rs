use chrono::{
    LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeDelta, TimeZone, Timelike,
};

use crate::{
    cities::WARSAW_TIMEZONE,
    time::{HOURS_PER_DAY, MINUTES_PER_HOUR, Timestamp, local_time},
};

const RESET_HOUR: u32 = 6;
const PROGRESS_START_HOUR: i64 = 18;
const TIME_FORMAT: &str = "%H:%M";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EveningSettings {
    wind_down: NaiveTime,
    bedtime: NaiveTime,
}

pub const DEFAULT_EVENING: EveningSettings = EveningSettings {
    wind_down: NaiveTime::from_hms_opt(21, 30, 0).unwrap(),
    bedtime: NaiveTime::from_hms_opt(22, 0, 0).unwrap(),
};

impl EveningSettings {
    pub fn parse(wind_down: &str, bedtime: &str) -> Option<Self> {
        let wind_down = parse_clock_time(wind_down)?;
        let bedtime = parse_clock_time(bedtime)?;
        (routine_minutes(wind_down) < routine_minutes(bedtime))
            .then_some(Self { wind_down, bedtime })
    }

    pub fn decode(saved: &str) -> Option<Self> {
        let (wind_down, bedtime) = saved.split_once(',')?;
        Self::parse(wind_down, bedtime)
    }

    pub fn encode(self) -> String {
        format!("{},{}", self.wind_down_text(), self.bedtime_text())
    }

    pub fn wind_down_text(self) -> String {
        self.wind_down.format(TIME_FORMAT).to_string()
    }

    pub fn bedtime_text(self) -> String {
        self.bedtime.format(TIME_FORMAT).to_string()
    }
}

fn parse_clock_time(value: &str) -> Option<NaiveTime> {
    let [h1, h2, b':', m1, m2] = value.as_bytes() else {
        return None;
    };
    if ![h1, h2, m1, m2].into_iter().all(u8::is_ascii_digit) {
        return None;
    }
    NaiveTime::parse_from_str(value, TIME_FORMAT).ok()
}

fn routine_minutes(time: NaiveTime) -> i64 {
    let minutes = i64::from(time.hour()) * MINUTES_PER_HOUR + i64::from(time.minute());
    if time.hour() < RESET_HOUR {
        minutes + HOURS_PER_DAY * MINUTES_PER_HOUR
    } else {
        minutes
    }
}

pub fn routine_day(now: Timestamp) -> NaiveDate {
    let local = local_time(now, WARSAW_TIMEZONE);
    if local.hour() < RESET_HOUR {
        local
            .date_naive()
            .pred_opt()
            .expect("previous calendar day")
    } else {
        local.date_naive()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EveningEvents {
    pub wind_down: Timestamp,
    pub bedtime: Timestamp,
    pub progress_start: Timestamp,
}

pub fn evening_events(day: NaiveDate, settings: EveningSettings) -> EveningEvents {
    let midnight = day.and_hms_opt(0, 0, 0).unwrap();
    let bedtime = warsaw_instant(midnight + TimeDelta::minutes(routine_minutes(settings.bedtime)));
    let wind_down =
        warsaw_instant(midnight + TimeDelta::minutes(routine_minutes(settings.wind_down)))
            .min(bedtime);
    let progress_start =
        warsaw_instant(midnight + TimeDelta::hours(PROGRESS_START_HOUR)).min(wind_down);
    EveningEvents {
        wind_down,
        bedtime,
        progress_start,
    }
}

fn warsaw_instant(wall_time: NaiveDateTime) -> Timestamp {
    match WARSAW_TIMEZONE.from_local_datetime(&wall_time) {
        LocalResult::Single(time) => time.timestamp_millis(),
        // A repeated time uses its first occurrence.
        LocalResult::Ambiguous(a, b) => a.min(b).timestamp_millis(),
        LocalResult::None => {
            // Interpret skipped times with the pre-transition offset to move
            // them forward by the size of the clock change.
            let before = wall_time - TimeDelta::days(1);
            let offset = WARSAW_TIMEZONE
                .offset_from_utc_datetime(&before)
                .fix()
                .local_minus_utc();
            (wall_time - TimeDelta::seconds(i64::from(offset)))
                .and_utc()
                .timestamp_millis()
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EveningPhase {
    Normal,
    WindDown,
    Bedtime,
}

#[derive(Clone, Copy, Debug)]
pub struct EveningState {
    pub phase: EveningPhase,
    pub remaining: i64,
    pub progress: f64,
}

pub fn evening_state(now: Timestamp, events: EveningEvents) -> EveningState {
    if now >= events.bedtime {
        return EveningState {
            phase: EveningPhase::Bedtime,
            remaining: 0,
            progress: 100.0,
        };
    }

    EveningState {
        phase: if now >= events.wind_down {
            EveningPhase::WindDown
        } else {
            EveningPhase::Normal
        },
        remaining: events.bedtime - now,
        progress: if now > events.progress_start {
            (now - events.progress_start) as f64 / (events.bedtime - events.progress_start) as f64
                * 100.0
        } else {
            0.0
        },
    }
}
