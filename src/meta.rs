//! CLEO's own systems that are added to the game. These do not modify game systems other than to
//! integrate CLEO into the game.

mod github;
pub mod gui;
pub mod language;
pub mod menu;
pub mod native_button;
pub mod native_button_logic;
pub mod resources;
pub mod settings;
pub mod touch;

pub const COPYRIGHT_NAMES: &str =
    "squ1dd13, AYZM, Bruno Melo, Flylarb, ODIN, RAiZOK, tharryz, wewewer1";

pub fn init() {
    settings::init();
    language::init();
    gui::init();
    menu::init();
    touch::init();
    resources::init();

    // The 2.6.1 update check and update prompt are removed in the 2.2.21 port: the prompt hooked
    // 2.2-only menu code (init_for_title and four menu functions with no 2.2.21 mapping), and any
    // update it offered would be a build for a different game version.
}
