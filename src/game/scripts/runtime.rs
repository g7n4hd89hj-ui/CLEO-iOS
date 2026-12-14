//! Modifies the game's script system to run CLEO scripts alongside vanilla scripts, and provides
//! an API for interfacing with the script system.

use once_cell::sync::Lazy;

use super::check::{self, ScriptIssue};
use crate::{
    call_original, hook,
    meta::{
        language::{self, Message, MessageKey},
        menu::{self, MenuMessage, TabData},
        resources,
        settings::{BreakMode, Options},
        touch,
    },
    targets,
};
use std::{
    collections::HashMap,
    hash::{Hash, Hasher},
    sync::Mutex,
};

#[repr(C, align(8))]
#[derive(Debug)]
struct GameScript {
    // Do not use these: scripts should never be linked.
    next: usize,
    previous: usize,

    name: [u8; 8],

    base_ip: *const u16,
    ip: *const u16,

    call_stack: [usize; 8],
    stack_pos: u16,

    locals: [u32; 40],
    timers: [i32; 2],

    active: bool,
    bool_flag: bool,

    use_mission_cleanup: bool,
    is_external: bool,
    ovr_textbox: bool,

    attach_type: u8,

    wakeup_time: u32,
    condition_count: u16,
    not_flag: bool,

    checking_game_over: bool,
    game_over: bool,

    skip_scene_pos: i32,
    is_mission: bool,
}

impl GameScript {
    fn new(ip: *const u16, active: bool) -> GameScript {
        GameScript {
            next: 0,
            previous: 0,
            name: *b"unnamed!",
            base_ip: ip,
            ip,
            call_stack: [0; 8],
            stack_pos: 0,
            locals: [0; 40],
            timers: [0; 2],
            active,
            bool_flag: false,
            use_mission_cleanup: false,
            is_external: false,
            ovr_textbox: false,
            attach_type: 0,
            wakeup_time: 0,
            condition_count: 0,
            not_flag: false,
            checking_game_over: false,
            game_over: false,
            skip_scene_pos: 0,
            is_mission: false,
        }
    }
}

/// A wrapper for game-compatible script structures that allows use with both game code and CLEO
/// code.
///
/// `repr(C)` keeps `game_script` at offset 0 as a second line of defence: game code is always
/// given `&mut self.game_script`, but if a `CleoScript*` ever reaches the game again it will still
/// point at a valid `CRunningScript`.
#[repr(C)]
#[derive(Debug)]
pub struct CleoScript {
    game_script: GameScript,

    /// The source of the script's data. This is kept with the game script because the pointers in
    /// the game script are to positions within this vector, so the vector can only be safely
    /// dropped once those pointers are not needed anymore.
    pub bytes: Vec<u8>,

    /// The name shown to the user in the menu.
    pub name: String,

    /// A problem found with the script. Multiple may be reported during checking, but only one is
    /// kept.
    pub issue: Option<check::ScriptIssue>,

    /// A hash of the script's bytes. This hash can be used to identify the script.
    pub hash: u64,
}

// Compile-time checks of the layout the game relies on (offsets verified against the 2.2.21
// interpreter: ip at +0x20, locals at +0x6c, bool flag +0x115, condition count +0x120,
// not flag +0x122, is_mission +0x12c).
const _: () = {
    assert!(std::mem::offset_of!(CleoScript, game_script) == 0);
    assert!(std::mem::offset_of!(GameScript, ip) == 0x20);
    assert!(std::mem::offset_of!(GameScript, locals) == 0x6c);
    assert!(std::mem::offset_of!(GameScript, bool_flag) == 0x115);
    assert!(std::mem::offset_of!(GameScript, condition_count) == 0x120);
    assert!(std::mem::offset_of!(GameScript, not_flag) == 0x122);
    assert!(std::mem::offset_of!(GameScript, is_mission) == 0x12c);
};

impl CleoScript {
    fn new(bytes: Vec<u8>, name: String) -> CleoScript {
        let mut script = CleoScript {
            game_script: GameScript::new(bytes.as_ptr().cast(), false),
            bytes,
            name,
            issue: None,
            hash: 0,
        };

        script.hash = script.generate_hash();
        script
    }

    fn generate_hash(&self) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.bytes.hash(&mut hasher);
        hasher.finish()
    }

    fn reset(&mut self) {
        let base_ip = self.game_script.base_ip;
        let active = self.game_script.active;

        self.game_script = GameScript::new(base_ip, active);
    }

    fn update_with_anti_lag(&mut self) {
        // Create a shared map for offset encounters. This does not need to be shared (and it gets
        // cleared every time this function runs), but a shared map removes the requirement for a
        // new map to be created every update, and also means that there is enough capacity for
        // most updates to go without extending the map. The shared map reduces the time taken for
        // each script update by about 40%.
        static mut OFFSET_MAP_SHARED: once_cell::unsync::Lazy<HashMap<usize, usize>> =
            once_cell::unsync::Lazy::new(HashMap::new);

        // Clear the offset map and obtain a reference to it.
        let offset_encounters = unsafe {
            OFFSET_MAP_SHARED.clear();
            &mut OFFSET_MAP_SHARED
        };

        let mut previous_offset = 0usize;

        loop {
            let (offset, jumped_backwards) = {
                let offset = self.find_ip_offset();
                let jumped_backwards = offset < previous_offset;
                previous_offset = offset;

                (offset, jumped_backwards)
            };

            let encounters = if let Some(encounters) = offset_encounters.get_mut(&offset) {
                encounters
            } else {
                offset_encounters.insert(offset, 1);
                offset_encounters.get_mut(&offset).unwrap()
            };

            *encounters += 1;

            if *encounters >= 5 && jumped_backwards {
                // We've found a single offset in this run of instructions at least five times, and
                // just jumped backwards to get to it. This must mean we are in some kind of loop.
                //
                // Loops are fine most of the time, but if they run for a long time and don't have
                // any 'wait' instructions, they cause the rest of the game to stop for a long
                // period. This can cause a little bit of lag at best, and obvious stuttering at
                // worst.
                //
                // Since we don't get a chance to break up these loops naturally (because there are
                // no 'wait' instructions, remember?) we need to force them to stop every now and
                // then in order to let other scripts (and the rest of the game) get a chance to
                // work.
                //
                // Interrupting a loop after a jump is one of the better ways of doing this,
                // because it is the point least likely to sit between two instructions that work
                // best running together. No solution is perfect, but we have to find some place to
                // break the flow up. A backwards jump is also a good place to break because it
                // suggests we're at the start of the loop body.

                // bug: The script interrupt system stops some scripts working properly.
                break;
            }

            let can_interrupt = self.update_once();

            if can_interrupt {
                break;
            }
        }
    }

    fn update(&mut self) {
        if !self.game_script.active {
            return;
        }

        let game_time: u32 = hook::deref_global(crate::addr::GAME_TIME_MS);

        if self.game_script.wakeup_time > game_time {
            // Don't wake up yet.
            return;
        }

        if let BreakMode::Break = Options::get().loop_break {
            self.update_with_anti_lag();
            return;
        }

        while !self.update_once() {}
    }

    fn find_ip_offset(&self) -> usize {
        self.game_script.ip as usize - self.game_script.base_ip as usize
    }

    fn update_once(&mut self) -> bool {
        let opcode = {
            let op_as_written = unsafe {
                let op = self.game_script.ip.read();
                self.game_script.ip = self.game_script.ip.add(1);
                op
            };

            self.game_script.not_flag = op_as_written & 0x8000 != 0;

            op_as_written & 0x7fff
        };

        if self.update_override(opcode) {
            // We're done here. Every command CLEO runs itself ends the script's turn for this frame,
            // except the native button commands (2.2.21.8): a script that shows several buttons
            // calls them several times per loop, and ending the frame after each one would spread
            // one loop over many frames, past the buttons' 0.25 s request timeout.
            return !matches!(opcode, 0x0e00..=0x0e03);
        }

        type Handler = fn(*mut GameScript, u16) -> u8;

        // All opcodes >= 0xa8c are handled by a single function.
        if opcode >= 0xa8c {
            return hook::slide::<Handler>(crate::addr::SCRIPT_HIGH_OPCODE_HANDLER)(
                &mut self.game_script,
                opcode,
            ) != 0;
        }

        let handler = {
            let handler_table: *const Handler = hook::slide(crate::addr::SCRIPT_OPCODE_HANDLERS);

            // Each function handles 100 commands.
            let handler_index = opcode / 100;

            // Multiply by two because the table alternates between null pointers and function pointers,
            //  so each entry is actually 16 bytes (two pointers = 2 * 8).
            let handler_offset = handler_index as usize * 2;

            unsafe { handler_table.add(handler_offset).read() }
        };

        handler(&mut self.game_script, opcode) != 0
    }

    // The game's helpers below take a `CRunningScript*` (our `GameScript`): they read and advance
    // the instruction pointer at +0x20 and write the condition result at +0x115. They must be given
    // a pointer to `game_script`, never to `CleoScript` itself. Before 2.2.21.5 they were given
    // `&mut *self` (a `CleoScript*`). Without `#[repr(C)]`, rustc placed `game_script` at +0x48
    // (verified in the 2.2.21.4 and unmodified 2.6.1 dylibs). The game therefore parsed the
    // script's *name* string as bytecode, overwrote that string's heap pointer, and left the real
    // instruction pointer on the arguments of 00E1/0DDC/0DDD/0DE0, which were then executed as
    // opcodes. Every script using one of those four opcodes crashed or corrupted memory.
    fn game_script_ptr(&mut self) -> *mut GameScript {
        &mut self.game_script
    }

    fn collect_value_args(&mut self, count: u32) {
        let script = self.game_script_ptr();
        hook::slide::<fn(*mut GameScript, u32)>(crate::addr::SCRIPT_COLLECT_PARAMETERS)(
            script, count,
        );
    }

    fn read_variable_arg<T: Copy>(&mut self) -> T {
        let script = self.game_script_ptr();
        hook::slide::<fn(*mut GameScript) -> T>(crate::addr::SCRIPT_GET_VARIABLE_PTR)(script)
    }

    fn update_bool_flag(&mut self, value: bool) {
        let script = self.game_script_ptr();
        hook::slide::<fn(*mut GameScript, bool)>(crate::addr::SCRIPT_UPDATE_COMPARE_FLAG)(
            script, value,
        )
    }

    /// Runs any extra code associated with the opcode. Returns true if the extra code
    /// should replace the original code completely, or false if the original code should
    /// run as well.
    fn update_override(&mut self, opcode: u16) -> bool {
        // 32 should be enough. I've only ever seen index 0 used, but since there
        //  are no details on the true number of "mutex vars" there should be, it's
        //  safest to go higher and hope we waste some memory.
        lazy_static::lazy_static! {
            static ref MUTEX_VARS: Mutex<[u32; 32]> = Mutex::new([0; 32]);
        }

        match opcode {
            // Intercept 'terminate' calls because the game's implementation will try to
            //  free our script data (which we don't want).
            0x004e => {
                // Release any native button this script was showing (2.2.21.7).
                crate::meta::native_button::script_ended(self as *const Self as usize);
                self.reset();
                self.game_script.active = false;
                true
            }

            0xdd0..=0xdd4 | 0xdde | 0xdd8..=0xdda | 0xdd7 => {
                log::error!("Opcode {:#x} unsupported on iOS", opcode);

                // We know that continuing any further would lead to a crash at best, or strange behaviour caused by
                //  the script (and therefore game) being in an invalid and uncontrolled state at worst. It is best
                //  to preempt both of these things and exit the app ourselves.
                // This isn't really an issue, since to get to this point the user must have ignored the warnings
                //  about this script being incompatible with iOS.
                // todo: In the future, we should show an alert informing the user that the game will exit and telling them which script is at fault.
                crate::meta::gui::exit_to_homescreen();

                true
            }

            0x0ddc => {
                self.collect_value_args(2);

                let (index, value) = {
                    let args: *const u32 = hook::slide(crate::addr::SCRIPT_PARAMS);
                    (unsafe { args.read() }, unsafe { args.add(1).read() })
                };

                MUTEX_VARS.lock().unwrap()[index as usize] = value;
                true
            }

            0xddd => {
                let dest = self.read_variable_arg::<*mut u32>();
                self.collect_value_args(1);

                let index = {
                    let args: *const u32 = hook::slide(crate::addr::SCRIPT_PARAMS);
                    unsafe { args.read() }
                };

                unsafe {
                    dest.write(MUTEX_VARS.lock().unwrap()[index as usize]);
                    true
                }
            }

            0x00e1 => {
                self.collect_value_args(2);

                let zone = unsafe { *hook::slide::<*const u32>(crate::addr::SCRIPT_PARAMS).add(1) }
                    as usize;

                let state = if let Some(zone) = touch::Zone::by_number(zone) {
                    touch::TouchInterface::shared().is_zone_pressed(zone)
                } else {
                    log::warn!("Returning invalid touch state for zone {}", zone);
                    false
                };

                self.update_bool_flag(state);
                true
            }

            0x0de0 => {
                let destination: *mut i32 = self.read_variable_arg();
                self.collect_value_args(2);

                let zone =
                    unsafe { *hook::slide::<*const u32>(crate::addr::SCRIPT_PARAMS) as usize };

                let out = if let Some(zone) = touch::Zone::by_number(zone) {
                    touch::TouchInterface::shared().is_zone_pressed(zone) as i32
                } else {
                    log::warn!("Returning invalid touch state for zone {}", zone);
                    0
                };

                unsafe {
                    *destination = out;
                }

                true
            }

            // Native on-screen buttons (2.2.21.7). These numbers are not used by the 2.2.21
            //  interpreter or by the command database; CLEO handles them completely here, so they
            //  never reach the game. Only slot 0 (Turbo) is accepted in this version.
            //
            // 0E00 request_native_button {slot}            - keep the slot visible this frame
            // 0E01 get_native_button_event {slot} {var}    - var = 0 none, 1 tap, 2 hold, 3 close
            // 0E02 set_native_button_level {slot} {level} {active}
            0x0e00 => {
                self.collect_value_args(1);
                let slot = unsafe { *hook::slide::<*const i32>(crate::addr::SCRIPT_PARAMS) };

                if let Some(slot) = crate::meta::native_button_logic::script_slot(slot) {
                    crate::meta::native_button::request(slot, self as *const Self as usize);
                } else {
                    log::warn!("0E00: native button slot {slot} is not available");
                }

                true
            }

            0x0e01 => {
                self.collect_value_args(1);
                let slot = unsafe { *hook::slide::<*const i32>(crate::addr::SCRIPT_PARAMS) };
                let destination: *mut i32 = self.read_variable_arg();

                let event = if slot == crate::meta::native_button_logic::VERSION_QUERY_SLOT {
                    // 2.2.21.7 answers 0 here (unknown slot); 2.2.21.8 reports its button API.
                    crate::meta::native_button_logic::API_VERSION
                } else {
                    match crate::meta::native_button_logic::script_slot(slot) {
                        Some(slot) => crate::meta::native_button::take_event(slot),
                        None => {
                            log::warn!("0E01: native button slot {slot} is not available");
                            0
                        }
                    }
                };

                unsafe {
                    *destination = event;
                }

                true
            }

            0x0e02 => {
                self.collect_value_args(3);

                let (slot, level, active) = unsafe {
                    let args: *const i32 = hook::slide(crate::addr::SCRIPT_PARAMS);
                    (args.read(), args.add(1).read(), args.add(2).read())
                };

                if let Some(slot) = crate::meta::native_button_logic::script_slot(slot) {
                    crate::meta::native_button::set_level(slot, level, active != 0);
                } else {
                    log::warn!("0E02: native button slot {slot} is not available");
                }

                true
            }

            // 0E03 set_native_button_label {slot} {'FXT key'} {r} {g} {b}   (2.2.21.8)
            //   Label = the key's text from a loaded .fxt file (the key itself if there is none);
            //   r g b = colour while the button is active. Slots 1..=7 only.
            0x0e03 => {
                self.collect_value_args(1);
                let slot = unsafe { *hook::slide::<*const i32>(crate::addr::SCRIPT_PARAMS) };
                let key = self.read_short_string_arg();
                self.collect_value_args(3);

                let (r, g, b) = unsafe {
                    let args: *const i32 = hook::slide(crate::addr::SCRIPT_PARAMS);
                    (args.read(), args.add(1).read(), args.add(2).read())
                };

                match (key, crate::meta::native_button_logic::script_slot(slot)) {
                    (Some(key), Some(slot)) => {
                        use crate::meta::native_button_logic::colour_component as c;
                        let text = crate::game::text::get_custom_text(&key).unwrap_or(key);
                        crate::meta::native_button::set_label(slot, text, (c(r), c(g), c(b)));
                    }
                    (None, _) => log::warn!("0E03: label must be a short string ('KEY')"),
                    (_, None) => log::warn!("0E03: native button slot {slot} is not available"),
                }

                true
            }

            _ => false,
        }
    }

    /// Reads one string argument written as a short string literal (type 0x09, 8 bytes) or a
    /// length-prefixed string (type 0x0E), and moves the instruction pointer past it. Any other
    /// type cannot be skipped safely; it is reported and None is returned (the argument bytes of
    /// other types are skipped by their known sizes so the script stays aligned).
    fn read_short_string_arg(&mut self) -> Option<String> {
        unsafe {
            let mut p = self.game_script.ip as *const u8;
            let kind = p.read();
            p = p.add(1);

            let (bytes, size): (Vec<u8>, usize) = match kind {
                0x09 => ((0..8).map(|i| p.add(i).read()).collect(), 8),
                0x0e => {
                    let len = p.read() as usize;
                    ((0..len).map(|i| p.add(1 + i).read()).collect(), 1 + len)
                }
                0x01 | 0x06 => (vec![], 4),
                0x02 | 0x03 | 0x05 | 0x0a | 0x0b => (vec![], 2),
                0x04 => (vec![], 1),
                _ => (vec![], 0),
            };

            self.game_script.ip = p.add(size) as *const u16;

            if kind != 0x09 && kind != 0x0e {
                return None;
            }

            let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
            Some(String::from_utf8_lossy(&bytes[..end]).into_owned())
        }
    }
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
enum CsaState {
    EnabledNormally,
    Disabled,
    Forced,
}

impl CsaState {
    fn active(&self) -> bool {
        !matches!(self, CsaState::Disabled)
    }
}

#[derive(Debug)]
enum Script {
    /// CSI scripts. These do not run until the user tells them to using the menu.
    Csi(CleoScript),

    // todo: Add support for PC CS scripts.
    /// CSA scripts. These start when the game has finished loading.
    Csa { script: CleoScript, state: CsaState },
}

impl Script {
    pub fn get_cleo_script_mut(&mut self) -> &mut CleoScript {
        match self {
            Script::Csi(script) => script,
            Script::Csa { script, state: _ } => script,
        }
    }
}

// hack: Scripts should be properly thread-safe.
unsafe impl Sync for Script {}
unsafe impl Send for Script {}

impl Script {
    fn update_all(scripts: &mut [Script]) {
        for script in scripts.iter_mut() {
            let script = match script {
                Script::Csi(script) => script,
                Script::Csa { script, state } => {
                    if let CsaState::Disabled = state {
                        continue;
                    }

                    script
                }
            };

            // bug: Memory corruption caused by some scripts can make reading the bytes vector impossible.
            script.update();
        }
    }
}

lazy_static::lazy_static! {
    static ref SCRIPTS: Mutex<Vec<Script>> = Mutex::new(vec![]);
}

fn load_script(path: &impl AsRef<std::path::Path>) -> eyre::Result<CleoScript> {
    log::info!("Loading script {}", path.as_ref().display());
    Ok(CleoScript::new(
        std::fs::read(path)?,
        path.as_ref()
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string(),
    ))
}

pub fn load_running_script(path: &impl AsRef<std::path::Path>) -> eyre::Result<()> {
    let mut script = load_script(path)?;

    // Set the script to inactive until we've checked it.
    script.game_script.active = false;

    SCRIPTS.lock().unwrap().push(Script::Csa {
        script,
        state: CsaState::Disabled,
    });

    Ok(())
}

pub fn load_invoked_script(path: &impl AsRef<std::path::Path>) -> eyre::Result<()> {
    SCRIPTS
        .lock()
        .unwrap()
        .push(Script::Csi(load_script(path)?));

    Ok(())
}

fn script_update() {
    // The game's own scripts run first, then CLEO's. `CTheScripts::Process` begins by emptying the
    // script rectangle/sprite/text lists whenever `use_text_commands` (03F0) is set
    // (0x1000dc6e0..0x1000dc7e0 in 2.2.21). Before 2.2.21.6 CLEO scripts ran before it, so anything
    // they drew was erased in the same frame and never rendered. Running them afterwards matches
    // PC CLEO, where custom scripts run inside the game's script loop after that step.
    call_original!(targets::script_tick);
    Script::update_all(&mut SCRIPTS.lock().unwrap());
}

static SAVED_STATES: Lazy<Mutex<HashMap<u64, CsaState>>> = Lazy::new(|| Mutex::new(HashMap::new()));

fn load_csa_states() {
    let bytes = match std::fs::read(resources::get_documents_path("cleo_csa_states.bin")) {
        Ok(bytes) => bytes,
        Err(err) => {
            log::warn!("Unable to read CSA states: {}", err);
            return;
        }
    };

    let deserialised = match bincode::deserialize::<HashMap<u64, CsaState>>(&bytes) {
        Ok(deserialised) => deserialised,
        Err(err) => {
            log::error!("Error while deserialising CSA states: {}", err);
            return;
        }
    };

    *SAVED_STATES.lock().unwrap() = deserialised;

    log::info!("CSA states loaded successfully.");
}

fn save_csa_states() {
    let mut states = SAVED_STATES.lock().unwrap();
    states.clear();

    for script in SCRIPTS.lock().unwrap().iter() {
        if let Script::Csa { script, state } = script {
            if let Some(ScriptIssue::Duplicate(orig_name)) = &script.issue {
                log::info!(
                    "Not saving state for duplicate '{}' of script '{}'.",
                    script.name,
                    orig_name
                );
            } else {
                states.insert(script.hash, *state);
            }
        }
    }

    let bytes = bincode::serialize(&states as &HashMap<u64, CsaState>).unwrap();

    if let Err(err) = std::fs::write(resources::get_documents_path("cleo_csa_states.bin"), bytes) {
        log::error!("Error while saving CSA script states: {}", err);
    } else {
        log::info!("CSA script states saved successfully.");
    }
}

fn get_csa_state(script: &CleoScript) -> CsaState {
    // If there is a state saved for the script, we use it (even if there are issues with the script).
    // This allows the user to judge whether or not they want to ignore the errors in a script.
    if let Some(state) = SAVED_STATES.lock().unwrap().get(&script.hash) {
        if let Some(ScriptIssue::Duplicate(_)) = script.issue {
            // If the script is a duplicate of another, then matching by hash won't work (because it would
            //  enable all versions of the script if the user enabled a single one), so we ignore saved states
            //  for versions marked as duplicates.
            CsaState::Disabled
        } else {
            *state
        }
    } else if script.issue.is_some() {
        CsaState::Disabled
    } else {
        CsaState::EnabledNormally
    }
}

/// Hook for `CGame::InitialiseWhenRestarting` (2.2.21 replacement for the 2.2 `reset_before_start`
/// target). Runs on every in-game new game, load game and load from the title screen after the
/// first game of a launch.
///
/// Order inside the original (static analysis of 0x10015197c, not runtime-verified):
///
/// 1. 0x1001519ac  `CTimer::Initialise` — zeroes game time (0x100741a10) and the user-pause flag.
/// 2. 0x100151a00  `ReInitGameObjectVariables`, which itself
///    - 0x100151684 calls `CTimer::Initialise` again,
///    - 0x100151728 calls `CTheScripts::StartTestScript`,
///    - 0x10015172c calls `CTheScripts::Process` — this reaches CLEO's `script_tick` hook, so
///      CLEO scripts run here.
/// 3. 0x100151a48  `GenericLoad` when a save is being loaded (game time comes from the save);
///    on failure: `ShutDownForRestart`, `CTimer::Stop`, `CTimer::Initialise`,
///    `ReInitGameObjectVariables` again (another `Process` call).
/// 4. 0x100151af8  `CTimer::Update`.
///
/// CLEO's scripts must therefore be reset *before* the original runs; otherwise they would run once
/// at their stale instruction pointers in step 2. `Script::reset` does not depend on game time
/// (it rebuilds the script state with wakeup time 0), so resetting before the timer is
/// re-initialised is safe. The `SCRIPTS` lock must be released before calling the original,
/// because step 2 re-enters `script_update`, which locks it again (deadlock otherwise).
fn script_reset() {
    load_csa_states();

    // A game is being (re)loaded: no script owns a native button any more (2.2.21.7).
    crate::meta::native_button::reset_all();

    {
        let mut scripts = SCRIPTS.lock().unwrap();

        for script in scripts.iter_mut() {
            match script {
                Script::Csi(script) => {
                    script.game_script.active = false;
                    script.reset();
                }
                Script::Csa { script, state } => {
                    *state = get_csa_state(script);
                    script.game_script.active = state.active();

                    script.reset();
                }
            }
        }

        // The guard is dropped here, before the original runs.
    }

    call_original!(targets::reset_before_start);
}

/// Hook for `CGame::Init3`. In 2.2.21 it has one caller (`CGame::Initialise`, 0x100151374), which
/// runs at most once per launch, but a guard makes the scan run once even if that changes.
fn init_stage_three(p: usize) {
    static SCANNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    if !SCANNED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        log::info!("Scanning scripts.");

        let mut scripts = SCRIPTS.lock().unwrap();

        crate::game::scripts::check::check_all(
            scripts
                .iter_mut()
                .map(|script| script.get_cleo_script_mut())
                .collect(),
        );

        // Add the states to CSA scripts. We have to do this after script checking is complete,
        //  because `get_csa_state` produces different states for scripts with issues.
        for script in scripts.iter_mut() {
            if let Script::Csa { script, state } = script {
                *state = get_csa_state(script);
                script.game_script.active = state.active();
            }
        }

        // Release the lock before the original runs: Init3 can reach CTheScripts::Process
        // (through the loading-screen path), whose hook locks SCRIPTS again.
        drop(scripts);

        log::info!("Finished scanning scripts. Allowing game to continue loading.");
    } else {
        log::warn!("Init3 called again; scripts were already scanned.");
    }

    call_original!(crate::targets::init_stage_three, p);
}

pub struct CsiMenuInfo {
    name: String,
    running: bool,
    warning: Option<Message>,
}

impl CsiMenuInfo {
    fn new(script: &Script) -> Option<CsiMenuInfo> {
        let script = if let Script::Csi(script) = script {
            script
        } else {
            return None;
        };

        Some(CsiMenuInfo {
            name: script.name.clone(),
            running: script.game_script.active,
            warning: script.issue.as_ref().map(|issue| issue.message()),
        })
    }

    fn activate(&mut self) {
        for script in SCRIPTS.lock().unwrap().iter_mut() {
            if let Script::Csi(script) = script {
                if script.name != self.name {
                    continue;
                }

                script.game_script.active = true;
                self.running = true;
                break;
            }
        }
    }
}

impl menu::RowData for CsiMenuInfo {
    fn title(&self) -> Message {
        MessageKey::ScriptCsiRowTitle
            .format(language::msg_args!["script_name" => self.name.clone()])
    }

    fn detail(&self) -> menu::RowDetail {
        let issues_msg = if let Some(message) = self.warning.clone() {
            message
        } else {
            MessageKey::ScriptNoProblems.to_message()
        };

        if self.warning.is_some() {
            menu::RowDetail::Warning(issues_msg)
        } else {
            // We don't have anything better to show, so just display the status.
            menu::RowDetail::Info(self.value())
        }
    }

    fn value(&self) -> Message {
        if self.running {
            MessageKey::ScriptRunning
        } else {
            MessageKey::ScriptNotRunning
        }
        .to_message()
    }

    fn tint(&self) -> Option<(u8, u8, u8)> {
        if self.running {
            Some(crate::meta::gui::colours::GREEN)
        } else {
            None
        }
    }

    fn handle_tap(&mut self) -> bool {
        self.activate();

        // We don't allow queueing of scripts because we don't want to make it easy to enable multiple at the same time.
        MenuMessage::Hide.send();

        false
    }
}

struct CsaMenuInfo {
    name: String,
    state: CsaState,
    warning: Option<Message>,
}

impl CsaMenuInfo {
    fn new(script: &Script) -> Option<CsaMenuInfo> {
        if let Script::Csa { script, state } = script {
            Some(CsaMenuInfo {
                name: script.name.clone(),
                state: *state,
                warning: script.issue.as_ref().map(|issue| issue.message()),
            })
        } else {
            None
        }
    }
}

impl menu::RowData for CsaMenuInfo {
    fn title(&self) -> Message {
        MessageKey::ScriptCsaRowTitle
            .format(language::msg_args!["script_name" => self.name.clone()])
    }

    fn detail(&self) -> menu::RowDetail {
        let issue_msg = if let Some(warning) = self.warning.clone() {
            warning
        } else {
            MessageKey::ScriptNoProblems.to_message()
        };

        if self.warning.is_some() {
            menu::RowDetail::Warning(issue_msg)
        } else {
            menu::RowDetail::Info(issue_msg)
        }
    }

    fn value(&self) -> Message {
        match self.state {
            CsaState::EnabledNormally => MessageKey::ScriptRunning,
            CsaState::Disabled => MessageKey::ScriptNotRunning,
            CsaState::Forced => MessageKey::ScriptCsaForcedRunning,
        }
        .to_message()
    }

    fn tint(&self) -> Option<(u8, u8, u8)> {
        if let CsaState::Disabled = self.state {
            None
        } else {
            Some(crate::meta::gui::colours::GREEN)
        }
    }

    fn handle_tap(&mut self) -> bool {
        // How we switch modes depends on the script's properties. If there are no errors,
        //  the only available modes are "Enabled" and "Disabled" (in that order). If there
        //  are errors, the modes are "Disabled" and "Forced".
        let new_state = if self.warning.is_none() {
            match self.state {
                CsaState::EnabledNormally => CsaState::Disabled,
                CsaState::Disabled => CsaState::EnabledNormally,
                CsaState::Forced => {
                    log::warn!("Error-free scripts should never be in 'Forced' mode. Returning to 'Disabled'.");
                    CsaState::Disabled
                }
            }
        } else {
            match self.state {
                CsaState::EnabledNormally => {
                    log::warn!("Scripts with errors should never be 'EnabledNormally'. Returning to 'Disabled'.");
                    CsaState::Disabled
                }
                CsaState::Disabled => CsaState::Forced,
                CsaState::Forced => CsaState::Disabled,
            }
        };

        self.state = new_state;

        for script in SCRIPTS.lock().unwrap().iter_mut() {
            if let Script::Csa { script, state } = script {
                if script.name != self.name {
                    continue;
                }

                if script.name != self.name {
                    continue;
                }

                *state = new_state;
                script.game_script.active = !matches!(new_state, CsaState::Disabled);
            }
        }

        save_csa_states();

        true
    }
}

fn gen_warning_string(count: usize) -> Option<Message> {
    if count == 0 {
        return None;
    }

    Some(
        MessageKey::MenuScriptWarningOverview
            .format(language::msg_args!["num_scripts_with_errors" => count]),
    )
}

pub fn tab_data_csa() -> menu::TabData {
    let mut row_data = vec![];

    let mut errs = 0usize;

    for script in SCRIPTS.lock().unwrap().iter() {
        let (cleo_script, err_inc) = if let Script::Csa { script, state: _ } = script {
            (script, &mut errs)
        } else {
            continue;
        };

        if cleo_script.issue.is_some() {
            *err_inc += 1;
        }

        if let Some(info) = CsaMenuInfo::new(script) {
            row_data.push(Box::new(info) as Box<dyn menu::RowData>)
        }
    }

    row_data.sort_by_cached_key(|x| x.title().translate());

    TabData {
        name: MessageKey::MenuScriptCsaTabTitle.to_message(),
        warning: gen_warning_string(errs),
        row_data,
    }
}

pub fn tab_data_csi() -> menu::TabData {
    let mut row_data = vec![];

    let mut errs = 0usize;

    for script in SCRIPTS.lock().unwrap().iter() {
        let (cleo_script, err_inc) = if let Script::Csi(s) = script {
            (s, &mut errs)
        } else {
            continue;
        };

        if cleo_script.issue.is_some() {
            *err_inc += 1;
        }

        if let Some(info) = CsiMenuInfo::new(script) {
            row_data.push(Box::new(info) as Box<dyn menu::RowData>)
        }
    }

    row_data.sort_by_cached_key(|x| x.title().translate());

    TabData {
        name: MessageKey::MenuScriptCsiTabTitle.to_message(),
        warning: gen_warning_string(errs),
        row_data,
    }
}

pub fn init() {
    log::info!("installing script hooks...");

    targets::script_tick::install(script_update);
    targets::reset_before_start::install(script_reset);
    targets::init_stage_three::install(init_stage_three);
}
