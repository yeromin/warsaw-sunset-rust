mod view;

use std::{cell::RefCell, rc::Rc};

use js_sys::{Date, Function, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    Document, Event, EventTarget, HtmlDialogElement, HtmlElement, HtmlInputElement,
    HtmlSelectElement, Storage, Window, console,
};

use self::view::View;
use crate::{
    cities::{CITIES, find_city},
    dashboard::Dashboard,
    evening::{DEFAULT_EVENING, EveningSettings},
    time::{SECOND_MS, Timestamp},
};

const CITY_STORAGE_KEY: &str = "warsaw-sunset-rust:city";
const EVENING_STORAGE_KEY: &str = "warsaw-sunset-rust:evening";
const FULLSCREEN_UNAVAILABLE: &str = "Full screen is unavailable in this browser window";

struct App {
    view: View,
    dashboard: RefCell<Dashboard>,
    storage: Option<Storage>,
}

impl App {
    fn tick(&self) -> Result<(), JsValue> {
        let frame = self.dashboard.borrow_mut().frame(Date::now() as Timestamp);
        self.view.render(frame)
    }

    fn save(&self, key: &str, value: &str) -> bool {
        self.storage
            .as_ref()
            .is_some_and(|storage| storage.set_item(key, value).is_ok())
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("missing browser window")?;
    let document = window.document().ok_or("missing browser document")?;
    let storage = window.local_storage().ok().flatten();
    let get_saved = |key| {
        storage
            .as_ref()
            .and_then(|storage| storage.get_item(key).ok().flatten())
    };
    let city = find_city(&get_saved(CITY_STORAGE_KEY).unwrap_or_default());
    let settings = get_saved(EVENING_STORAGE_KEY)
        .and_then(|value| EveningSettings::decode(&value))
        .unwrap_or(DEFAULT_EVENING);

    let view = View::new(document.clone())?;
    view.set_city(city)?;
    view.set_schedule(settings);
    let app = Rc::new(App {
        view,
        dashboard: RefCell::new(Dashboard::new(city.id, settings)),
        storage,
    });

    let select: HtmlSelectElement = element(&document, "city-select")?;
    setup_city_selector(&document, &select, &app)?;
    select.set_value(city.id);
    setup_evening_editor(&document, &app)?;
    setup_fullscreen(&document)?;
    app.tick()?;
    start_clock(&window, &document, app)
}

fn setup_city_selector(
    document: &Document,
    select: &HtmlSelectElement,
    app: &Rc<App>,
) -> Result<(), JsValue> {
    select.set_text_content(None);
    for city in &CITIES {
        let option = document.create_element("option")?;
        option.set_attribute("value", city.id)?;
        option.set_text_content(Some(&format!("{}, {}", city.name, city.country)));
        select.append_child(&option)?;
    }
    let select_input = select.clone();
    let app = Rc::clone(app);
    listen(select, "change", move |_| {
        let city = app
            .dashboard
            .borrow_mut()
            .select_city(&select_input.value());
        select_input.set_value(city.id);
        app.view.set_city(city)?;
        app.tick()?;
        app.save(CITY_STORAGE_KEY, city.id);
        Ok(())
    })
}

fn setup_evening_editor(document: &Document, app: &Rc<App>) -> Result<(), JsValue> {
    let edit: HtmlElement = element(document, "sleep-edit")?;
    let dialog: HtmlDialogElement = element(document, "sleep-settings")?;
    let form: HtmlElement = element(document, "sleep-settings-form")?;
    let cancel: HtmlElement = element(document, "sleep-settings-cancel")?;
    let wind_down: HtmlInputElement = element(document, "sleep-wind-down-input")?;
    let bedtime: HtmlInputElement = element(document, "sleep-bedtime-input")?;
    let error: HtmlElement = element(document, "sleep-settings-error")?;
    let save_note: HtmlElement = element(document, "sleep-save-note")?;

    let edit_app = Rc::clone(app);
    let edit_dialog = dialog.clone();
    let edit_wind_down = wind_down.clone();
    let edit_bedtime = bedtime.clone();
    let edit_error = error.clone();
    listen(&edit, "click", move |_| {
        let settings = edit_app.dashboard.borrow().settings();
        edit_wind_down.set_value(&settings.wind_down_text());
        edit_bedtime.set_value(&settings.bedtime_text());
        clear_error(&edit_error, &edit_bedtime)?;
        edit_dialog.show_modal()
    })?;
    edit.set_hidden(false);

    let cancel_dialog = dialog.clone();
    listen(&cancel, "click", move |_| {
        cancel_dialog.close();
        Ok(())
    })?;
    let input_error = error.clone();
    let input_bedtime = bedtime.clone();
    listen(&form, "input", move |_| {
        clear_error(&input_error, &input_bedtime)
    })?;

    let app = Rc::clone(app);
    listen(&form, "submit", move |event| {
        event.prevent_default();
        let Some(settings) = EveningSettings::parse(&wind_down.value(), &bedtime.value()) else {
            error.set_hidden(false);
            bedtime.set_attribute("aria-invalid", "true")?;
            bedtime.focus()?;
            return Ok(());
        };
        let remembered = app.save(EVENING_STORAGE_KEY, &settings.encode());
        app.dashboard.borrow_mut().set_settings(settings);
        app.view.set_schedule(settings);
        app.tick()?;
        dialog.close();
        save_note.set_hidden(remembered);
        Ok(())
    })
}

fn clear_error(error: &HtmlElement, bedtime: &HtmlInputElement) -> Result<(), JsValue> {
    error.set_hidden(true);
    bedtime.remove_attribute("aria-invalid")
}

fn setup_fullscreen(document: &Document) -> Result<(), JsValue> {
    let button: HtmlElement = element(document, "fullscreen")?;
    button.set_hidden(!document.fullscreen_enabled());
    let click_button = button.clone();
    let click_document = document.clone();
    listen(&button, "click", move |_| {
        toggle_fullscreen(&click_document, &click_button);
        Ok(())
    })?;

    let state_document = document.clone();
    listen(document, "fullscreenchange", move |_| {
        let label = if state_document.fullscreen_element().is_some() {
            "Exit full screen"
        } else {
            "Enter full screen"
        };
        button.set_title(label);
        button.set_attribute("aria-label", label)
    })
}

fn toggle_fullscreen(document: &Document, button: &HtmlElement) {
    let result = if document.fullscreen_element().is_some() {
        call_method(document.as_ref(), "exitFullscreen")
    } else {
        document
            .document_element()
            .ok_or(JsValue::UNDEFINED)
            .and_then(|root| call_method(root.as_ref(), "requestFullscreen"))
    };
    match result {
        Ok(value) => {
            if let Ok(promise) = value.dyn_into::<Promise>() {
                let button = button.clone();
                spawn_local(async move {
                    if JsFuture::from(promise).await.is_err() {
                        button.set_title(FULLSCREEN_UNAVAILABLE);
                    }
                });
            }
        }
        Err(_) => button.set_title(FULLSCREEN_UNAVAILABLE),
    }
}

fn call_method(receiver: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    let method = Reflect::get(receiver, &JsValue::from_str(name))?.dyn_into::<Function>()?;
    method.call0(receiver)
}

fn start_clock(window: &Window, document: &Document, app: Rc<App>) -> Result<(), JsValue> {
    let timer_app = Rc::clone(&app);
    let timer = Closure::<dyn FnMut()>::new(move || {
        if let Err(error) = timer_app.tick() {
            console::error_1(&error);
        }
    });
    window.set_interval_with_callback_and_timeout_and_arguments_0(
        timer.as_ref().unchecked_ref(),
        SECOND_MS as i32,
    )?;
    timer.forget();

    let page = document.clone();
    listen(document, "visibilitychange", move |_| {
        if !page.hidden() {
            app.tick()?;
        }
        Ok(())
    })
}

fn listen(
    target: &EventTarget,
    event: &str,
    mut handler: impl FnMut(Event) -> Result<(), JsValue> + 'static,
) -> Result<(), JsValue> {
    let callback = Closure::<dyn FnMut(Event)>::new(move |event| {
        if let Err(error) = handler(event) {
            console::error_1(&error);
        }
    });
    target.add_event_listener_with_callback(event, callback.as_ref().unchecked_ref())?;
    // The dashboard mounts once and owns its listeners for the page's lifetime.
    callback.forget();
    Ok(())
}

fn element<T: JsCast>(document: &Document, id: &str) -> Result<T, JsValue> {
    document
        .get_element_by_id(id)
        .ok_or_else(|| JsValue::from_str(&format!("missing dashboard element {id}")))?
        .dyn_into::<T>()
        .map_err(|_| JsValue::from_str(&format!("unexpected element type for {id}")))
}
