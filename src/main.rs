#![cfg_attr(not(test), windows_subsystem = "windows")]

mod model;
mod ui;

const APP_NAME: &str = env!("CARGO_BIN_NAME");

fn main() {
    if let Err(err) = ui::app::run() {
        eprintln!("WindowWings failed to start: {err:?}");
        ui::preferences::log_error("Starting WindowWings", &err);
        std::process::exit(1);
    }
}
