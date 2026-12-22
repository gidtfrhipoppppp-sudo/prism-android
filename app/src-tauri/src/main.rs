//! Prism desktop binary. The whole app lives in `lib.rs` so the same code builds the Android
//! app (the mobile entry point comes from the `prism_app_lib` cdylib).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    prism_app_lib::run();
}
