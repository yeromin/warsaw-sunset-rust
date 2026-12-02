# Warsaw Sunset in Rust

[Open the dashboard](https://yeromin.github.io/warsaw-sunset-rust/) to see live countdowns for sunrise, sunset, and twilight across 12 cities. The evening schedule and the larger clock follow Warsaw time. This is a Rust and WebAssembly port of [Warsaw Sunset](https://github.com/yeromin/warsaw-sunset).

Select a city to update the solar timeline and forecast. Select **Edit** in the evening card to set wind-down and bedtime. A bedtime after midnight counts toward the previous evening until 06:00 Warsaw time. The Rust edition stores its own city and schedule preferences in the browser.

## Run locally

Use [Rustup](https://rustup.rs/) to install Rust. The repository requests stable Rust, Rustfmt, and the WebAssembly target through `rust-toolchain.toml`. From the repository root, install Trunk and start the development server.

```sh
cargo install trunk --version 0.22.2 --locked
trunk serve
```

Open [the local dashboard](http://127.0.0.1:8080/).

## Test and build

- `cargo test --locked` checks the solar schedule, city dates, daylight-saving transitions, and evening routine.
- `cargo fmt --all -- --check` checks Rust formatting.
- `trunk build --release` produces the static site in `dist/`. Use `--public-url /warsaw-sunset-rust/` for the GitHub Pages project path.

GitHub Actions runs the tests and builds the site on pull requests. A merge to `main` publishes Trunk’s `dist/` output to GitHub Pages.

## Source layout

- `index.html` and `assets/styles.css` provide the dashboard markup and styling.
- `src/cities.rs` holds coordinates and time zones. `src/solar.rs` computes the sun and twilight events.
- `src/evening.rs` handles schedule validation and Warsaw clock changes.
- `src/dashboard.rs` refreshes the selected day’s solar events and the Warsaw routine.
- `src/web/` connects the Rust state to the browser. Trunk generates the JavaScript loader and WebAssembly file.
