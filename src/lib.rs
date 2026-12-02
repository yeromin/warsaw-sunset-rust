pub mod cities;
pub mod dashboard;
pub mod evening;
pub mod solar;
pub mod time;

#[cfg(target_arch = "wasm32")]
mod web;
