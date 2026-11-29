//! Code for game systems.

mod cheat_map;
pub mod cheats;
mod controller;
mod cxx_string;
mod extras;
pub mod loader;
mod paths;
pub mod scripts;
mod sound;
pub mod streaming;
pub mod text;

pub fn init() {
    streaming::init();
    loader::init();
    text::init();
    extras::init();
    scripts::init();
    cheats::init();
    controller::init();
}
