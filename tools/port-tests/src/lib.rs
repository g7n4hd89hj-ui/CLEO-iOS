//! Includes the pure modules of the port verbatim and runs their unit tests on the host.

#[path = "../../../src/addr.rs"]
pub mod addr;

#[path = "../../../src/sections.rs"]
pub mod sections;

#[path = "../../../src/meta/native_button_logic.rs"]
pub mod native_button_logic;

pub mod game {
    #[path = "../../../../src/game/cxx_string.rs"]
    pub mod cxx_string;

    #[path = "../../../../src/game/cheat_map.rs"]
    pub mod cheat_map;

    #[path = "../../../../src/game/paths.rs"]
    pub mod paths;

    pub mod streaming {
        #[path = "../../../../../src/game/streaming/archive.rs"]
        pub mod archive;
    }
}
