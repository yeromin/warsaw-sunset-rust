use chrono_tz::{America, Asia, Australia, Europe, Tz};

#[derive(Debug)]
pub struct City {
    pub id: &'static str,
    pub name: &'static str,
    pub country: &'static str,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: Tz,
    pub reference: &'static str,
}

pub const WARSAW_TIMEZONE: Tz = Europe::Warsaw;

pub static CITIES: [City; 12] = [
    City {
        id: "warsaw",
        name: "Warsaw",
        country: "Poland",
        latitude: 52.2297,
        longitude: 21.0122,
        timezone: WARSAW_TIMEZONE,
        reference: "poland/warsaw",
    },
    City {
        id: "krakow",
        name: "Kraków",
        country: "Poland",
        latitude: 50.0647,
        longitude: 19.9450,
        timezone: WARSAW_TIMEZONE,
        reference: "poland/krakow",
    },
    City {
        id: "kyiv",
        name: "Kyiv",
        country: "Ukraine",
        latitude: 50.4501,
        longitude: 30.5234,
        timezone: Europe::Kyiv,
        reference: "ukraine/kyiv",
    },
    City {
        id: "lviv",
        name: "Lviv",
        country: "Ukraine",
        latitude: 49.8397,
        longitude: 24.0297,
        timezone: Europe::Kyiv,
        reference: "ukraine/lviv",
    },
    City {
        id: "berlin",
        name: "Berlin",
        country: "Germany",
        latitude: 52.5200,
        longitude: 13.4050,
        timezone: Europe::Berlin,
        reference: "germany/berlin",
    },
    City {
        id: "london",
        name: "London",
        country: "UK",
        latitude: 51.5074,
        longitude: -0.1278,
        timezone: Europe::London,
        reference: "uk/london",
    },
    City {
        id: "paris",
        name: "Paris",
        country: "France",
        latitude: 48.8566,
        longitude: 2.3522,
        timezone: Europe::Paris,
        reference: "france/paris",
    },
    City {
        id: "lisbon",
        name: "Lisbon",
        country: "Portugal",
        latitude: 38.7223,
        longitude: -9.1393,
        timezone: Europe::Lisbon,
        reference: "portugal/lisbon",
    },
    City {
        id: "new-york",
        name: "New York",
        country: "USA",
        latitude: 40.7128,
        longitude: -74.0060,
        timezone: America::New_York,
        reference: "usa/new-york",
    },
    City {
        id: "los-angeles",
        name: "Los Angeles",
        country: "USA",
        latitude: 34.0522,
        longitude: -118.2437,
        timezone: America::Los_Angeles,
        reference: "usa/los-angeles",
    },
    City {
        id: "tokyo",
        name: "Tokyo",
        country: "Japan",
        latitude: 35.6762,
        longitude: 139.6503,
        timezone: Asia::Tokyo,
        reference: "japan/tokyo",
    },
    City {
        id: "sydney",
        name: "Sydney",
        country: "Australia",
        latitude: -33.8688,
        longitude: 151.2093,
        timezone: Australia::Sydney,
        reference: "australia/sydney",
    },
];

pub fn find_city(id: &str) -> &'static City {
    CITIES
        .iter()
        .find(|city| city.id == id)
        .unwrap_or(&CITIES[0])
}
