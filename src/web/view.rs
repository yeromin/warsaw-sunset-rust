use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CssStyleDeclaration, Document, Element, HtmlElement, HtmlTemplateElement};

use super::element;
use crate::{
    cities::{City, WARSAW_TIMEZONE},
    dashboard::{Frame, SkyPhase},
    evening::{EveningPhase, EveningSettings},
    solar::SolarEvent,
    time::{clock_text, countdown, local_time, milestone_relative, point_relative},
};

struct Milestone {
    event: SolarEvent,
    id: &'static str,
    title: &'static str,
    color: &'static str,
    evening_title: Option<&'static str>,
}

const MILESTONES: [Milestone; 7] = [
    Milestone {
        event: SolarEvent::FaintDawn,
        id: "dawnFaint",
        title: "First faint glow",
        color: "#a59be2",
        evening_title: None,
    },
    Milestone {
        event: SolarEvent::Dawn,
        id: "dawn",
        title: "Getting light outdoors",
        color: "#98dce6",
        evening_title: None,
    },
    Milestone {
        event: SolarEvent::Sunrise,
        id: "rise",
        title: "Sunrise",
        color: "#ffe0a8",
        evening_title: None,
    },
    Milestone {
        event: SolarEvent::Sunset,
        id: "sunset",
        title: "Sunset",
        color: "#ffbe78",
        evening_title: Some("Sunset"),
    },
    Milestone {
        event: SolarEvent::CivilDusk,
        id: "civil",
        title: "Looks dark · civil dusk",
        color: "#e58c9a",
        evening_title: Some("Looks dark"),
    },
    Milestone {
        event: SolarEvent::NauticalDusk,
        id: "nautical",
        title: "Very dark · nautical dusk",
        color: "#9478dc",
        evening_title: Some("Very dark"),
    },
    Milestone {
        event: SolarEvent::AstronomicalDark,
        id: "dark",
        title: "Complete astronomical dark",
        color: "#7796e9",
        evening_title: Some("Fully dark"),
    },
];

const SOLAR_REFERENCE_URL: &str = "https://www.timeanddate.com/sun/";
const STAR_COUNT: usize = 65;
const STAR_SEED: u64 = 54;
const STAR_MODULUS: u64 = 2_147_483_647;
const SUN_START_X: f64 = 7.0;
const SUN_TRAVEL_X: f64 = 86.0;
const HORIZON_Y: f64 = 76.0;
const SUN_ARC_HEIGHT: f64 = 53.0;
const SUN_DESCENT: f64 = 65.0;

struct Point {
    model: &'static Milestone,
    button: HtmlElement,
    time: HtmlElement,
    remaining: HtmlElement,
    evening: Option<EveningRow>,
}

struct EveningRow {
    container: HtmlElement,
    time: HtmlElement,
    remaining: HtmlElement,
}

pub(super) struct View {
    document: Document,
    points: Vec<Point>,
}

impl View {
    pub(super) fn new(document: Document) -> Result<Self, JsValue> {
        let track: HtmlElement = element(&document, "track")?;
        let rows: HtmlElement = element(&document, "evening-milestones")?;
        let point_template: HtmlTemplateElement = element(&document, "timeline-point-template")?;
        let row_template: HtmlTemplateElement = element(&document, "milestone-template")?;
        let mut points = Vec::with_capacity(MILESTONES.len());
        for model in &MILESTONES {
            let button = clone_template(&point_template)?;
            button.set_id(&format!("point-{}", model.id));
            let edge = if model.evening_title.is_some() {
                "edge-end"
            } else {
                "edge-start"
            };
            button.class_list().add_1(edge)?;
            button.style().set_property("--point-color", model.color)?;
            button.set_attribute("aria-label", model.title)?;
            within(&button, ".tip-title")?.set_text_content(Some(model.title));
            let time = within(&button, ".tip-time")?;
            let remaining = within(&button, ".tip-relative")?;
            time.set_id(&format!("tip-time-{}", model.id));
            remaining.set_id(&format!("tip-relative-{}", model.id));
            track.append_child(&button)?;

            let evening = if let Some(title) = model.evening_title {
                let container = clone_template(&row_template)?;
                container.set_id(&format!("mile-{}", model.id));
                within(&container, ".m-dot")?
                    .style()
                    .set_property("--color", model.color)?;
                within(&container, ".m-title")?.set_text_content(Some(title));
                let time = within(&container, ".m-time")?;
                let remaining = within(&container, ".m-relative")?;
                time.set_id(&format!("time-{}", model.id));
                remaining.set_id(&format!("rel-{}", model.id));
                rows.append_child(&container)?;
                Some(EveningRow {
                    container,
                    time,
                    remaining,
                })
            } else {
                None
            };
            points.push(Point {
                model,
                button,
                time,
                remaining,
                evening,
            });
        }

        let stars: HtmlElement = element(&document, "stars")?;
        create_stars(&document, &stars)?;
        Ok(Self { document, points })
    }

    fn node(&self, id: &str) -> HtmlElement {
        element(&self.document, id).expect("dashboard markup contains the view element")
    }

    fn text(&self, id: &str, value: &str) {
        self.node(id).set_text_content(Some(value));
    }

    fn style(&self, id: &str) -> CssStyleDeclaration {
        self.node(id).style()
    }

    pub(super) fn set_city(&self, city: &City) -> Result<(), JsValue> {
        self.document
            .set_title(&format!("{} Sunset · Live Countdown", city.name));
        self.text(
            "local-time-note",
            &format!(
                "Live countdown · {} local time · Updated every second",
                city.name
            ),
        );
        self.node("solar-reference")
            .set_attribute("href", &format!("{SOLAR_REFERENCE_URL}{}", city.reference))
    }

    pub(super) fn set_schedule(&self, settings: EveningSettings) {
        let bedtime = settings.bedtime_text();
        self.text("sleep-wind-down-time", &settings.wind_down_text());
        self.text("sleep-bedtime", &bedtime);
        self.text("sleep-target-time", &bedtime);
    }

    pub(super) fn render(&self, frame: Frame) -> Result<(), JsValue> {
        self.render_solar(frame)?;
        self.render_evening(frame)?;
        self.render_sky(frame)?;
        self.render_timeline(frame)
    }

    fn render_solar(&self, frame: Frame) -> Result<(), JsValue> {
        let zone = frame.city.timezone;
        let now = frame.now as f64;
        let format_time = |time: f64| clock_text(time as i64, zone);
        let format_date = |time: f64| {
            local_time(time as i64, zone)
                .format("%a, %b %d")
                .to_string()
                .to_uppercase()
        };
        self.text("clock", &clock_text(frame.now, zone));
        self.text("date-label", &format_date(now));
        self.text(
            "rise-label",
            &format!("✧ First glow {}", format_time(frame.today.faint_dawn)),
        );

        let dawn = frame.next_dawn();
        let sunset = frame.next_sunset();
        let day_label = |today| if today { "Today" } else { "Tomorrow" };
        self.text("dawn-count", &countdown(dawn.time - now));
        self.text(
            "dawn-sub",
            &format!(
                "Civil dawn · {} {}",
                day_label(dawn.today),
                format_time(dawn.time)
            ),
        );
        self.text("sun-count", &countdown(sunset.time - now));
        self.text(
            "sun-sub",
            &format!("{} {}", day_label(sunset.today), format_time(sunset.time)),
        );

        let (dark_count, dark_sub, words) = match frame.today.astronomical_dark {
            Some(dark) => {
                let passed = now >= dark;
                let text = if passed {
                    "Night is here".into()
                } else {
                    countdown(dark - now)
                };
                (
                    text,
                    format!("Astronomical night begins at {}", format_time(dark)),
                    passed,
                )
            }
            None => (
                "No full darkness".into(),
                "The Sun stays above −18° tonight".into(),
                true,
            ),
        };
        self.text("dark-count", &dark_count);
        self.text("dark-sub", &dark_sub);
        self.node("dark-count")
            .class_list()
            .toggle_with_force("words", words)?;

        let (this_morning, morning) = frame.morning();
        let heading = if this_morning {
            "THIS MORNING"
        } else {
            "TOMORROW"
        };
        self.text(
            "morning-date",
            &format!("{heading} · {}", format_date(morning.sunrise)),
        );
        self.text("morning-faint", &format_time(morning.faint_dawn));
        self.text("morning-light", &format_time(morning.dawn));
        self.text("morning-sunrise", &format_time(morning.sunrise));
        if now >= morning.dawn {
            self.text("morning-count-label", "It is getting light outside now");
            self.text("morning-count", "Now");
        } else {
            self.text("morning-count-label", "Until outdoor light");
            self.text("morning-count", &countdown(morning.dawn - now));
        }
        Ok(())
    }

    fn render_evening(&self, frame: Frame) -> Result<(), JsValue> {
        self.text("wall-clock", &clock_text(frame.now, WARSAW_TIMEZONE));
        self.text(
            "wall-date",
            &local_time(frame.now, WARSAW_TIMEZONE)
                .format("%A %-d %B")
                .to_string(),
        );
        let (state, label, hint) = match frame.rest.phase {
            EveningPhase::Normal => (
                "normal",
                "Normal",
                format!(
                    "At {}, dim the lights and start winding down.",
                    frame.settings.wind_down_text()
                ),
            ),
            EveningPhase::WindDown => (
                "wind-down",
                "Wind-down",
                "Time to wind down. Put screens away and get ready for bed.".into(),
            ),
            EveningPhase::Bedtime => (
                "sleep-now",
                "Bedtime",
                "Time to go to bed. Rest well — your next day can wait.".into(),
            ),
        };
        self.node("sleep-card").set_attribute("data-state", state)?;
        self.text("sleep-state", label);
        self.text("sleep-count", &countdown(frame.rest.remaining as f64));
        self.text("sleep-hint", &hint);
        let progress = self.node("sleep-progress");
        progress
            .style()
            .set_property("--sleep-progress", &format!("{}%", frame.rest.progress))?;
        progress.set_attribute("aria-valuenow", &frame.rest.progress.round().to_string())
    }

    fn render_sky(&self, frame: Frame) -> Result<(), JsValue> {
        let (name, dot, [top, mid, low]) = match frame.sky_phase() {
            SkyPhase::BeforeSunrise => (
                "Before sunrise",
                "#9daded",
                ["#030815", "#111c36", "#303553"],
            ),
            SkyPhase::Daylight => (
                "Daylight · approaching sunset",
                "#ffcd87",
                ["#183966", "#766185", "#f4a070"],
            ),
            SkyPhase::CivilTwilight => (
                "Civil twilight",
                "#f6a4a8",
                ["#121d46", "#553b76", "#b66a80"],
            ),
            SkyPhase::NauticalTwilight => (
                "Nautical twilight",
                "#a78be8",
                ["#0a1532", "#22234c", "#595075"],
            ),
            SkyPhase::AstronomicalTwilight => (
                "Astronomical twilight",
                "#8ea8ee",
                ["#060d22", "#151b3c", "#32395c"],
            ),
            SkyPhase::Night => (
                "Astronomical night",
                "#86a6ff",
                ["#030817", "#0c1530", "#1c2945"],
            ),
        };
        let sky = self.style("scene");
        sky.set_property("--top", top)?;
        sky.set_property("--mid", mid)?;
        sky.set_property("--low", low)?;
        self.text("phase-text", name);
        self.style("phase-dot").set_property("background", dot)?;

        let now = frame.now as f64;
        let times = frame.today;
        let before_sunrise = now < times.sunrise;
        let starlight = if before_sunrise {
            0.85
        } else {
            ((now - times.sunset) / (times.nautical_dusk - times.sunset)).clamp(0.0, 0.9)
        };
        self.style("stars")
            .set_property("opacity", &starlight.to_string())?;
        let daylight = ((now - times.sunrise) / (times.sunset - times.sunrise)).clamp(0.0, 1.0);
        let dusk = ((now - times.sunset) / (times.civil_dusk - times.sunset)).clamp(0.0, 1.0);
        let sun = self.style("sun");
        let sun_y = HORIZON_Y - SUN_ARC_HEIGHT * (std::f64::consts::PI * daylight).sin()
            + dusk * SUN_DESCENT;
        sun.set_property(
            "left",
            &format!("{}%", SUN_START_X + SUN_TRAVEL_X * daylight),
        )?;
        sun.set_property("top", &format!("{sun_y}%"))?;
        let opacity = if before_sunrise { 0.0 } else { 1.0 - dusk };
        sun.set_property("opacity", &opacity.to_string())
    }

    fn render_timeline(&self, frame: Frame) -> Result<(), JsValue> {
        let now = frame.now as f64;
        let times = frame.today;
        let (end, end_label) = match times.astronomical_dark {
            Some(dark) => (dark, "✦ Complete darkness"),
            None => (times.nautical_dusk, "✦ Nautical dusk"),
        };
        let start = times.faint_dawn;
        let position = |timestamp: f64| {
            format!(
                "{}%",
                ((timestamp - start) / (end - start) * 100.0).clamp(0.0, 100.0)
            )
        };
        self.text("timeline-end-label", end_label);
        self.style("track")
            .set_property("--progress", &position(now))?;

        let mut previous_evening_time = times.sunrise;
        for point in &self.points {
            let timestamp = times.time(point.model.event);
            point.button.set_hidden(timestamp.is_none());
            if let Some(timestamp) = timestamp {
                let time = clock_text(timestamp as i64, frame.city.timezone);
                let remaining = point_relative(timestamp - now);
                point
                    .button
                    .style()
                    .set_property("left", &position(timestamp))?;
                point
                    .button
                    .class_list()
                    .toggle_with_force("past", now >= timestamp)?;
                point.time.set_text_content(Some(&time));
                point.remaining.set_text_content(Some(&remaining));
                point.button.set_attribute(
                    "aria-label",
                    &format!("{} at {time}. {remaining}", point.model.title),
                )?;
                if let Some(row) = &point.evening {
                    row.time.set_text_content(Some(&time));
                    row.remaining
                        .set_text_content(Some(&milestone_relative(timestamp - now)));
                    row.container.class_list().toggle_with_force(
                        "active",
                        now >= previous_evening_time && now < timestamp,
                    )?;
                    previous_evening_time = timestamp;
                }
            } else if let Some(row) = &point.evening {
                row.time.set_text_content(Some("—"));
                row.remaining.set_text_content(Some("Not reached tonight"));
                row.container.class_list().remove_1("active")?;
            }
        }
        Ok(())
    }
}

fn clone_template(template: &HtmlTemplateElement) -> Result<HtmlElement, JsValue> {
    let node = template
        .content()
        .first_element_child()
        .ok_or("missing template content")?;
    Ok(node.clone_node_with_deep(true)?.dyn_into::<HtmlElement>()?)
}

fn within(element: &Element, selector: &str) -> Result<HtmlElement, JsValue> {
    let node = element
        .query_selector(selector)?
        .ok_or_else(|| JsValue::from_str(selector))?;
    Ok(node.dyn_into::<HtmlElement>()?)
}

fn create_stars(document: &Document, container: &HtmlElement) -> Result<(), JsValue> {
    let mut seed = STAR_SEED;
    let mut random = || {
        seed = (seed * 16_807) % STAR_MODULUS;
        seed as f64 / STAR_MODULUS as f64
    };
    for _ in 0..STAR_COUNT {
        let star = document.create_element("i")?.dyn_into::<HtmlElement>()?;
        star.set_class_name("star");
        let size = random() * 1.8 + 0.7;
        let left = random() * 99.0;
        let top = random() * 72.0;
        let delay = random() * 3.0;
        let duration = 2.0 + random() * 3.0;
        star.style().set_css_text(&format!(
            "left:{left}%;top:{top}%;width:{size}px;height:{size}px;animation-delay:{delay}s;animation-duration:{duration}s"
        ));
        container.append_child(&star)?;
    }
    Ok(())
}
