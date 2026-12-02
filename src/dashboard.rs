use chrono::NaiveDate;

use crate::{
    cities::{City, find_city},
    evening::{
        EveningEvents, EveningSettings, EveningState, evening_events, evening_state, routine_day,
    },
    solar::{SolarSchedule, schedule},
    time::{Timestamp, local_time},
};

pub struct Dashboard {
    city: &'static City,
    settings: EveningSettings,
    solar_days: Option<(NaiveDate, SolarSchedule, SolarSchedule)>,
    routine: Option<(NaiveDate, EveningEvents)>,
}

impl Dashboard {
    pub fn new(city_id: &str, settings: EveningSettings) -> Self {
        Self {
            city: find_city(city_id),
            settings,
            solar_days: None,
            routine: None,
        }
    }

    pub fn select_city(&mut self, city_id: &str) -> &'static City {
        self.city = find_city(city_id);
        self.solar_days = None;
        self.city
    }

    pub fn settings(&self) -> EveningSettings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: EveningSettings) {
        self.settings = settings;
        self.routine = None;
    }

    pub fn frame(&mut self, now: Timestamp) -> Frame {
        let local_date = local_time(now, self.city.timezone).date_naive();
        let (_, today, tomorrow) = match self.solar_days {
            Some(days) if days.0 == local_date => days,
            _ => {
                let tomorrow = local_date.succ_opt().expect("next calendar day");
                let days = (
                    local_date,
                    schedule(local_date, self.city),
                    schedule(tomorrow, self.city),
                );
                self.solar_days = Some(days);
                days
            }
        };

        let day = routine_day(now);
        let (_, events) = match self.routine {
            Some(routine) if routine.0 == day => routine,
            _ => {
                let routine = (day, evening_events(day, self.settings));
                self.routine = Some(routine);
                routine
            }
        };

        Frame {
            now,
            city: self.city,
            today,
            tomorrow,
            settings: self.settings,
            rest: evening_state(now, events),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub now: Timestamp,
    pub city: &'static City,
    pub today: SolarSchedule,
    pub tomorrow: SolarSchedule,
    pub settings: EveningSettings,
    pub rest: EveningState,
}

#[derive(Clone, Copy, Debug)]
pub struct NextEvent {
    pub time: f64,
    pub today: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkyPhase {
    BeforeSunrise,
    Daylight,
    CivilTwilight,
    NauticalTwilight,
    AstronomicalTwilight,
    Night,
}

impl Frame {
    pub fn next_dawn(self) -> NextEvent {
        self.next_event(self.today.dawn, self.tomorrow.dawn)
    }

    pub fn next_sunset(self) -> NextEvent {
        self.next_event(self.today.sunset, self.tomorrow.sunset)
    }

    fn next_event(self, today: f64, tomorrow: f64) -> NextEvent {
        if (self.now as f64) < today {
            NextEvent {
                time: today,
                today: true,
            }
        } else {
            NextEvent {
                time: tomorrow,
                today: false,
            }
        }
    }

    pub fn morning(self) -> (bool, SolarSchedule) {
        if (self.now as f64) < self.today.sunrise {
            (true, self.today)
        } else {
            (false, self.tomorrow)
        }
    }

    pub fn sky_phase(self) -> SkyPhase {
        let now = self.now as f64;
        let times = self.today;
        if now < times.sunrise {
            SkyPhase::BeforeSunrise
        } else if now < times.sunset {
            SkyPhase::Daylight
        } else if now < times.civil_dusk {
            SkyPhase::CivilTwilight
        } else if now < times.nautical_dusk {
            SkyPhase::NauticalTwilight
        } else if times.astronomical_dark.is_none_or(|dark| now < dark) {
            SkyPhase::AstronomicalTwilight
        } else {
            SkyPhase::Night
        }
    }
}
