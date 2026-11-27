#![cfg_attr(not(test), windows_subsystem = "windows")]

mod model;
mod ui;

fn main() {
    if let Err(err) = ui::app::run() {
        eprintln!("SplitSpace failed to start: {err:?}");
    }
}
