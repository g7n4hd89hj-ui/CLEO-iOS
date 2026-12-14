//! Sets up CLEO when the library is loaded.

#![feature(map_try_insert)]

use ctor::ctor;
use objc::runtime::Object;
use objc::runtime::Sel;
use std::os::raw::c_char;

mod addr;
mod compat;
mod sections;
mod game;
mod hook;
mod logging;
mod syslog;
mod meta;

mod targets {
    //! Hook targets. Every address comes from `crate::addr` and is validated by `compat::check`
    //! before any `install` is called.
    //!
    //! Targets that 2.6.1 declared but never installed in a release build (legal splash, store
    //! crash fix, do_game_state, shader writers, load_settings, end_dragging,
    //! height_above_ceiling) and the obsolete update prompt hook (init_for_title) are removed:
    //! their 2.2 addresses do not belong to 2.2.21 and must never be hooked.

    use super::{c_char, create_hard_target, create_soft_target, Object, Sel};
    use crate::addr;
    use crate::game::loader::CxxString;

    create_soft_target!(script_tick, addr::SCRIPT_TICK, fn());

    create_soft_target!(process_touch, addr::PROCESS_TOUCH, fn(f32, f32, f64, f32, u64));

    create_soft_target!(
        get_gxt_string,
        addr::GET_GXT_STRING,
        fn(usize, *const c_char) -> *const u16
    );

    create_soft_target!(
        button_hack,
        addr::BUTTON_HACK,
        fn(*const Object, Sel, *mut Object) -> *mut Object
    );

    create_soft_target!(gen_plate, addr::GEN_PLATE, fn(*mut u8, i32) -> bool);

    create_soft_target!(idle, addr::IDLE, fn(u64, u64));

    // 2.2 hooked GetCyclesPerMillisecond. In 2.2.21 that function is 12 bytes long, too short for
    // a 16-byte hook patch, so CLEO hooks GetCurrentTimeInCycles (same `fn() -> u32` shape), which
    // the frame limiter also calls between setting the cap and enforcing it.
    create_soft_target!(cycles_per_millisecond, addr::CURRENT_TIME_IN_CYCLES, fn() -> u32);

    create_hard_target!(do_cheats, addr::DO_CHEATS, fn());

    // CGame::InitialiseWhenRestarting in 2.2.21 (not the same function as the 2.2 target).
    create_soft_target!(reset_before_start, addr::RESET_BEFORE_START, fn());

    // 2.2.21 signature: std::string find_absolute_path(int location, std::string& path, int flag).
    // The std::string result is returned through x8, which only the C ABI guarantees.
    create_soft_target!(
        find_absolute_path,
        addr::FIND_ABSOLUTE_PATH,
        extern "C" fn(i32, *mut CxxString, i32) -> CxxString
    );

    create_hard_target!(display_fps, addr::DISPLAY_FPS, fn());

    create_soft_target!(update_pads, addr::UPDATE_PADS, fn());

    create_soft_target!(
        load_cd_directory,
        addr::LOAD_CD_DIRECTORY,
        fn(*const i8, archive_id: u32)
    );

    // 2.2.21: LoadingScreen(msg1, msg2, msg3). Any of them may be NULL. Soft hook: the original
    // always updates the loading screen and must keep running.
    create_soft_target!(
        loading_messages,
        addr::LOADING_MESSAGES,
        fn(*const c_char, *const c_char, *const c_char)
    );

    create_soft_target!(reset_cheats, addr::RESET_CHEATS, fn());

    // CGame::Init3(const char *datFile). Called exactly once per launch.
    create_soft_target!(init_stage_three, addr::INIT_STAGE_THREE, fn(usize));
}

#[ctor]
fn load() {
    // Announce in the system log first, before anything that could fail, so that it is always
    // possible to tell whether CLEO was loaded into the game at all.
    syslog::write(&format!(
        "{} (port gta2.2.21.8) loaded into {} (pid {}); HOME={}; TMPDIR={}",
        env!("CARGO_PKG_VERSION"),
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "(unknown executable)".into()),
        std::process::id(),
        std::env::var("HOME").unwrap_or_else(|_| "(not set)".into()),
        std::env::var("TMPDIR").unwrap_or_else(|_| "(not set)".into()),
    ));

    // Load the logging system before everything else so we can log from constructors.
    logging::init();

    log::info!(
        r#"

                         Welcome to CLEO iOS!
             Written by @squ1dd13 (squ1dd13dev@gmail.com).
        Made with ❤️ in Great Britain. Proudly written in Rust.
  Check out the GitHub repo at https://github.com/squ1dd13/CLEO-iOS.
 Need support? Join the Discord server! https://discord.gg/cXwkTUasJU

  UNOFFICIAL PORT for GTA: San Andreas 2.2.21 (executable UUID {}).
  Not made or supported by squ1dd13. Runtime behaviour is untested.
"#,
        addr::SUPPORTED_UUID
    );

    log::info!("Cargo package version is {}", env!("CARGO_PKG_VERSION"));
    log::info!("Port build: gta2.2.21.8 (CLEO scripts run after CTheScripts::Process; native buttons 0E00-0E03, labelled slots 1-7)");

    // Gate: identify the game executable and validate every address before anything touches the
    // game. On failure, install nothing.
    match compat::check() {
        Ok(image) => {
            log::info!("game executable validated; slide {:#x}", image.slide);
            syslog::write("game executable validated (UUID matches 2.2.21)");
        }
        Err(reason) => {
            log::error!("CLEO is disabled: {reason}");
            syslog::write(&format!("disabled, no hooks installed: {reason}"));
            log::error!("No hooks were installed and no game memory was modified.");
            return;
        }
    }

    if hook::can_hook() {
        log::info!("hook test successful! CLEO should work ok :)");
        syslog::write("hook test passed; installing hooks");
    } else {
        log::error!("hook test failed! CLEO is disabled; no game hooks were installed.");
        syslog::write("disabled: hook test failed; no hooks installed");
        return;
    }

    // Set up CLEO first.
    meta::init();

    // Load all of our game systems.
    game::init();

    syslog::write("started");
}
