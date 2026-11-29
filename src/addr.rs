//! Every game address CLEO uses, for one specific game executable.
//!
//! These are unslid virtual addresses in the GTA: San Andreas 2.2.21 iOS executable `gtasa` with
//! LC_UUID 0E42E8F2-6992-3EE9-A745-B3FD6569A9FD. They were found by static analysis of that
//! executable (see the CLEO-2.2.21-mapping-batch1..5.csv files that accompany this port) and are
//! only valid for that exact file. `compat::check` refuses to let CLEO install anything unless the
//! running executable has this UUID and every entry below lies inside the section it is declared
//! to live in.
//!
//! No other module may use a raw game address. Every `hook::slide`, `hook::deref_global` and hook
//! target goes through a constant from this file, so the validation in `compat` covers all of them.
//!
//! Runtime behaviour on the device has NOT been verified. Static mapping is not proof that the
//! hooks behave correctly at runtime.

#![allow(clippy::unreadable_literal)]

/// LC_UUID of the only executable these addresses belong to, as 32 upper-case hex digits.
pub const SUPPORTED_UUID: &str = "0E42E8F269923EE9A745B3FD6569A9FD";

/// File name of the game executable inside the app bundle.
pub const GAME_EXECUTABLE: &str = "gtasa";

/// Which part of the executable an address must lie in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Machine code in `__TEXT,__text` (functions and Objective-C method implementations).
    Code,

    /// An import stub in `__TEXT,__stubs` (calls into a system library such as libc++).
    Stub,

    /// A C string in `__TEXT,__cstring`.
    CString,

    /// Read-only data in `__DATA_CONST,__const`.
    ConstData,

    /// Writable data in `__DATA,__data`, `__DATA,__bss` or `__DATA,__common`.
    Data,
}

impl Kind {
    /// The (segment, section) pairs an address of this kind may be in.
    pub fn sections(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Kind::Code => &[("__TEXT", "__text")],
            Kind::Stub => &[("__TEXT", "__stubs")],
            Kind::CString => &[("__TEXT", "__cstring")],
            Kind::ConstData => &[("__DATA_CONST", "__const")],
            Kind::Data => &[
                ("__DATA", "__data"),
                ("__DATA", "__bss"),
                ("__DATA", "__common"),
            ],
        }
    }
}

/// One address with the number of bytes CLEO touches from it.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    pub name: &'static str,
    pub addr: usize,
    /// Bytes from `addr` that must all lie inside one allowed section. For code this is the
    /// number of bytes a hook may overwrite (16) or 4 for an address that is only called.
    pub size: usize,
    pub kind: Kind,
}

macro_rules! addresses {
    ($($name:ident = $addr:literal, $size:expr, $kind:ident;)*) => {
        $(pub const $name: usize = $addr;)*

        /// Every address in this file, for validation.
        pub const ALL: &[Entry] = &[
            $(Entry { name: stringify!($name), addr: $addr, size: $size, kind: Kind::$kind },)*
        ];
    };
}

/// Bytes a Dobby inline hook may write at a target: 12 (ADRP+ADD+BR) or 16 (LDR+BR+literal).
pub const HOOK_PATCH_SIZE: usize = 16;

/// Bytes CLEO needs from a function it only calls.
const CALL: usize = 4;

const STREAM_SIZE: usize = 0x30;
const STREAMING_INFO_COUNT: usize = 26316;
const STREAMING_INFO_SIZE: usize = 20;

addresses! {
    // ---------------------------------------------------------------- hook targets (batch 1-5)
    // Every hook target is a function start in LC_FUNCTION_STARTS and at least 24 bytes long.
    SCRIPT_TICK            = 0x1000dc3b4, HOOK_PATCH_SIZE, Code; // CTheScripts::Process
    PROCESS_TOUCH          = 0x100038ba4, HOOK_PATCH_SIZE, Code;
    GET_GXT_STRING         = 0x1003d7444, HOOK_PATCH_SIZE, Code; // CText::Get
    BUTTON_HACK            = 0x100039158, HOOK_PATCH_SIZE, Code; // +[IOSReachability reachabilityWithHostName:]
    GEN_PLATE              = 0x1002d68c0, HOOK_PATCH_SIZE, Code; // CCustomCarPlateMgr::GeneratePlateText
    IDLE                   = 0x100159fe4, HOOK_PATCH_SIZE, Code;
    // CTimer::GetCurrentTimeInCycles (52 bytes). Replaces the 2.2 GetCyclesPerMillisecond hook
    // point: GetCyclesPerMillisecond (0x10017fbe4) is only 12 bytes, too small for a 16-byte patch.
    CURRENT_TIME_IN_CYCLES = 0x10017fbf0, HOOK_PATCH_SIZE, Code;
    DO_CHEATS              = 0x1000af124, HOOK_PATCH_SIZE, Code; // CCheat::DoCheats
    // CGame::InitialiseWhenRestarting. Replacement hook point for 2.2 reset_before_start.
    RESET_BEFORE_START     = 0x10015197c, HOOK_PATCH_SIZE, Code;
    FIND_ABSOLUTE_PATH     = 0x1000341a0, HOOK_PATCH_SIZE, Code;
    DISPLAY_FPS            = 0x100159060, HOOK_PATCH_SIZE, Code; // CGame::DisplayFPS
    UPDATE_PADS            = 0x10015b534, HOOK_PATCH_SIZE, Code; // CPad::UpdatePads
    LOAD_CD_DIRECTORY      = 0x10014d5cc, HOOK_PATCH_SIZE, Code; // CStreaming::LoadCdDirectory
    LOADING_MESSAGES       = 0x100159780, HOOK_PATCH_SIZE, Code; // LoadingScreen (24 bytes)
    RESET_CHEATS           = 0x1000af3a8, HOOK_PATCH_SIZE, Code; // CCheat::ResetCheats
    INIT_STAGE_THREE       = 0x100156654, HOOK_PATCH_SIZE, Code; // CGame::Init3
    CD_STREAM_INIT         = 0x10021991c, HOOK_PATCH_SIZE, Code;
    CD_STREAM_READ         = 0x100219abc, HOOK_PATCH_SIZE, Code;
    CD_STREAM_OPEN         = 0x100219cec, HOOK_PATCH_SIZE, Code;

    // ---------------------------------------------------------------- functions CLEO calls
    OS_THREAD_LAUNCH       = 0x10003b814, CALL, Code;
    OS_SEMAPHORE_CREATE    = 0x10003bb78, CALL, Code;
    OS_SEMAPHORE_WAIT      = 0x10003bbe4, CALL, Code;
    OS_SEMAPHORE_POST      = 0x10003bbbc, CALL, Code;
    OS_MUTEX_CREATE        = 0x10003bad0, CALL, Code;
    OS_FILE_OPEN           = 0x1000345bc, CALL, Code;
    OS_FILE_READ           = 0x100034a00, CALL, Code;
    OS_FILE_SEEK           = 0x100034818, CALL, Code;
    OS_TIME_MS             = 0x10003bd24, CALL, Code;
    FONT_SET_BACKGROUND        = 0x1002f3830, CALL, Code;
    FONT_SET_BACKGROUND_COLOUR = 0x1002f3844, CALL, Code;
    FONT_SET_SCALE             = 0x1002f3670, CALL, Code;
    FONT_SET_ORIENTATION       = 0x1002f387c, CALL, Code;
    FONT_SET_JUSTIFY           = 0x1002f3870, CALL, Code;
    FONT_SET_CENTRE_SIZE       = 0x1002f3754, CALL, Code;
    FONT_SET_PROPORTIONAL      = 0x1002f3824, CALL, Code;
    FONT_SET_FONT_STYLE        = 0x1002f36b4, CALL, Code;
    FONT_SET_EDGE              = 0x1002f37f8, CALL, Code;
    FONT_SET_COLOUR            = 0x1002f3430, CALL, Code;
    FONT_PRINT_STRING          = 0x1002f235c, CALL, Code;
    SCRIPT_HIGH_OPCODE_HANDLER = 0x1000f4be0, CALL, Code; // also opcode table entry 26
    SCRIPT_COLLECT_PARAMETERS  = 0x1000da8f8, CALL, Code;
    SCRIPT_GET_VARIABLE_PTR    = 0x1000daf90, CALL, Code;
    SCRIPT_UPDATE_COMPARE_FLAG = 0x100100428, CALL, Code;

    // libc++ import stubs, used to build std::string values the game will free.
    CXX_OPERATOR_NEW       = 0x10043dd84, 12, Stub; // __Znwm
    CXX_OPERATOR_DELETE    = 0x10043dd6c, 12, Stub; // __ZdlPv

    // ---------------------------------------------------------------- strings
    CD_STREAM_THREAD_NAME  = 0x1004817d5, 9, CString; // "CdStream\0"

    // ---------------------------------------------------------------- read-only data
    SCRIPT_OPCODE_HANDLERS = 0x10049ab08, 27 * 16, ConstData; // 27 pointer-to-member entries

    // ---------------------------------------------------------------- writable data
    STREAM_COUNT           = 0x1005094c8, 4, Data;
    STREAM_QUEUE_HEAD      = 0x1005094d0, 4, Data;
    STREAM_QUEUE_TAIL      = 0x1005094d8, 4, Data;
    STREAM_QUEUE_CAPACITY  = 0x1005094e0, 4, Data;
    STREAM_GLOBAL_POSITION = 0x1005094e4, 4, Data;
    STREAM_ARRAY           = 0x1005094e8, 8, Data;
    STREAM_QUEUE_ITEMS     = 0x1005094f0, 8, Data;
    STREAM_THREAD          = 0x1005094f8, 8, Data;
    STREAM_IMAGE_HANDLES   = 0x100509500, 32 * 8, Data;
    STREAM_IMAGE_NAMES     = 0x1007ae520, 32 * 64, Data;
    STREAM_SEMAPHORE       = 0x1007aed20, 8, Data;
    STREAMING_INFO         = 0x10086761c, STREAMING_INFO_COUNT * STREAMING_INFO_SIZE, Data;
    STREAMING_BUFFER_SIZE  = 0x1008e8048, 4, Data;
    SCRIPT_PARAMS          = 0x100727170, 4 * 32, Data;
    CHEAT_FUNCTIONS        = 0x1004e18d0, 111 * 8, Data;
    CHEAT_ACTIVE_FLAGS     = 0x1006a7890, 111, Data;
    PADS                   = 0x100734a3c, 0x60, Data; // CPad::Pads[0] NewState + OldState
    SHOW_FPS               = 0x10078f2a9, 1, Data;
    FPS_RING_INDEX         = 0x1007349dc, 4, Data; // u32 in 2.2.21 (isize in 2.2)
    FPS_RING_BUFFER        = 0x10073493c, 40 * 4, Data;
    SCREEN_WIDTH           = 0x100918a70, 4, Data;
    SCREEN_HEIGHT          = 0x100918a74, 4, Data;
    FPS_CAP                = 0x100918a78, 4, Data; // RsGlobal.frameLimit
    GAME_TIME_MS           = 0x100741a10, 4, Data;
    TIMER_USER_PAUSE       = 0x100741a4c, 1, Data;
    GAME_STATE             = 0x100928adc, 4, Data;
}

/// `GAME_STATE` value while a game is being played. It was 9 in 2.2; 2.2.21 added a state.
pub const GAME_STATE_PLAYING: u32 = 10;

/// Number of entries the game reserves for image (IMG archive) handles and names.
pub const IMAGE_SLOTS: usize = 32;

/// Size of the game's streaming channel structure.
pub const STREAM_STRUCT_SIZE: usize = STREAM_SIZE;

/// Number of `CStreamingInfo` entries.
pub const STREAMING_INFO_ENTRIES: usize = STREAMING_INFO_COUNT;

/// IMG archives the 2.2.21 game opens through CdStreamOpen, as named in the executable. Used to
/// detect archives that share a file name before the game has opened all of them (archives added
/// at runtime are tracked separately).
///
/// * `TEXDB\\GTA3.IMG`, `TEXDB\\GTA_INT.IMG`: `CStreaming::InitImageList` (0x100303fa8, 0x100304094).
/// * `TEXDB\\PLAYER.IMG`: `AddImageToList` call at 0x100086744.
/// * `DATA\\SCRIPT\\SCRIPTV1.IMG`: `CFileLoader::LoadLevel` replaces `SCRIPT.IMG` with it (0x100147de4).
///
/// Not listed, because the game never opens them:
/// * `MODELS\\GTA_INT.IMG`: `LoadLevel` skips that "IMG" line (`strcmp` at 0x100147c24).
/// * other `MODELS\\<x>`: `LoadLevel` rewrites them to `TEXDB\\<x>` (0x100147db8) before opening.
/// * `DATA\\SCRIPT\\SCRIPT.IMG`: replaced by `SCRIPTV1.IMG` (above).
/// * `ANIM\\CUTS.IMG`: used by the cutscene code, not through CdStreamOpen.
pub const KNOWN_ARCHIVES: &[&str] = &[
    "DATA\\SCRIPT\\SCRIPTV1.IMG",
    "TEXDB\\GTA3.IMG",
    "TEXDB\\GTA_INT.IMG",
    "TEXDB\\PLAYER.IMG",
];
