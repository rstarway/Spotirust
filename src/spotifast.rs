//! Spotifast desktop command.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod entrypoint;

#[cfg(all(windows, feature = "demo-memory"))]
#[global_allocator]
static METER: spotifast::demo::runtime::Meter = spotifast::demo::runtime::Meter;

fn main() -> eframe::Result<()> {
    entrypoint::run()
}
