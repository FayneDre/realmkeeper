// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The launcher's own elevated run for a firewall change (ADR 0034):
    // done before anything else, no window.
    if let Some(code) = rk_winfw::elevated_entry() {
        std::process::exit(code);
    }
    realmkeeper_lib::run()
}
