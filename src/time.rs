use chrono::{DateTime, Utc};
use chrono_tz::Tz;

pub type Timestamp = i64;

pub const SECOND_MS: i64 = 1_000;
pub const SECONDS_PER_MINUTE: i64 = 60;
pub const MINUTES_PER_HOUR: i64 = 60;
pub const HOURS_PER_DAY: i64 = 24;
pub const MINUTE_MS: i64 = SECONDS_PER_MINUTE * SECOND_MS;
pub const HOUR_MS: i64 = MINUTES_PER_HOUR * MINUTE_MS;
pub const DAY_MS: i64 = HOURS_PER_DAY * HOUR_MS;

pub fn local_time(timestamp: Timestamp, timezone: Tz) -> DateTime<Tz> {
    DateTime::<Utc>::from_timestamp_millis(timestamp)
        .expect("timestamps must fit the supported calendar")
        .with_timezone(&timezone)
}

pub fn clock_text(timestamp: Timestamp, timezone: Tz) -> String {
    local_time(timestamp, timezone).format("%H:%M").to_string()
}

pub fn countdown(remaining_ms: f64) -> String {
    let minutes = (remaining_ms / MINUTE_MS as f64).ceil().max(0.0) as i64;
    format!(
        "{:02}:{:02}",
        minutes / MINUTES_PER_HOUR,
        minutes % MINUTES_PER_HOUR
    )
}

pub fn milestone_relative(remaining_ms: f64) -> String {
    if remaining_ms <= 0.0 {
        return "Already passed".into();
    }

    let minutes = (remaining_ms / MINUTE_MS as f64).ceil() as i64;
    if minutes < MINUTES_PER_HOUR {
        return format!("In {minutes} min");
    }
    format!(
        "In {}h {:02}m",
        minutes / MINUTES_PER_HOUR,
        minutes % MINUTES_PER_HOUR
    )
}

pub fn point_relative(remaining_ms: f64) -> String {
    if remaining_ms.abs() < SECOND_MS as f64 {
        "Happening now".into()
    } else if remaining_ms > 0.0 {
        format!("In {}", countdown(remaining_ms))
    } else {
        format!("{} ago", countdown(-remaining_ms))
    }
}
