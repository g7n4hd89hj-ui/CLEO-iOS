//! Which CLEO cheats may run on GTA SA 2.2.21, and the executable evidence for each decision.
//!
//! # Index mapping
//!
//! CLEO's cheat index *is* the game's index into both cheat tables of 2.2.21:
//!
//! * function table `addr::CHEAT_FUNCTIONS` (0x1004e18d0, 111 pointers)
//! * active-flag table `addr::CHEAT_ACTIVE_FLAGS` (0x1006a7890, 111 bytes)
//!
//! This is the order CLEO 2.6.1 already used. Evidence from the 2.2.21 executable (UUID
//! 0E42E8F2-6992-3EE9-A745-B3FD6569A9FD), checked by the tests below:
//!
//! 1. The 27 NULL entries of the function table are exactly the CLEO cheats that are pure on/off
//!    switches (WHEELSONLYPLEASE, STICKLIKEGLUE, FLYINGFISH, KANGAROO, NOONECANHURTME, FULLCLIP,
//!    ...). The game toggles the flag at the same index when the function is NULL.
//! 2. 20 handlers toggle the active flag at their own index (e.g. slot 39 PINKISTHENEWCOOL toggles
//!    flag 39 and clears flag 40, SOLONGASITSBLACK), which ties the flag table to the same order.
//! 3. Handler behaviour matches CLEO's name at the same index: 16 vehicle spawns pass the right
//!    model (TIMETOKICKASS 432 Rhino, JUMPJET 520 Hydra, OHDUDE 425 Hunter, ...), 7 weather
//!    cheats pass the right weather id, SPEEDITUP doubles and SLOWITDOWN halves the time scale,
//!    weapon sets give the right weapon types (Weapons4: 44, 38, 11), stat cheats set the right
//!    stats.
//!
//! The game's *hash key* table (0x1004e1c48) is in a different order (PC order). The game's own
//! typed-cheat lookup (`CCheat::AddToCheatString`, 0x1000af190) indexes both tables with the key
//! index, so typed codes trigger the wrong cheats — that is the broken cheat system CLEO replaces.
//! The previous port commit (fe66986) wrongly remapped CLEO's indices through that key table; this
//! module replaces that mapping. The key table must never be used for indexing.
//!
//! # Execution policy
//!
//! A cheat may be shown, run, toggled or have its saved state restored only if it is `Verified`.
//! `Blocked` cheats are hidden and every entry point refuses them (see `cheats.rs`).

/// Why a cheat is allowed to run. Each variant names evidence taken from the 2.2.21 handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Evidence {
    /// Function pointer is NULL; the cheat is an on/off flag at the same index.
    NullFunctionToggle,
    /// Handler toggles the active flag at its own index.
    TogglesOwnFlag,
    /// Handler tail-calls the vehicle cheat (0x1000af4d4) with this model id.
    SpawnsVehicle(u16),
    /// Handler sets this weather id (0x100312b78).
    SetsWeather(u8),
    /// Handler multiplies the time scale (0x100741a30) by 2 (`true`) or 0.5 (`false`).
    ScalesTime(bool),
    /// Handler gives these weapon types (0x10023c654).
    GivesWeapons(&'static [u8]),
    /// Handler sets these stats (0x100175340).
    SetsStats(&'static [u16]),
    /// Handler sets the wanted level (0x100273bc8) to this value, or raises it (`None`).
    SetsWantedLevel(Option<u8>),
    /// Behaviour read from the handler, described in words.
    Inspected(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// May be shown and run.
    Verified(Evidence),
    /// Hidden; never run, toggled or restored.
    Blocked(&'static str),
}

const DEBUG_UNKNOWN: &str = "debug cheat; effect of the 2.2.21 handler not identified";
const WEAPON_SLOT: &str = "shared debug-menu handler 0x1000aee0c: reads [0x100795210] (may be \
                           NULL), opens a selection menu and calls CTimer::StartUserPause";

use Evidence::*;
use Status::*;

/// Status of each CLEO cheat (index = CLEO index = game index).
pub const STATUS: [Status; 111] = [
    /*   0 THUGSARMOURY        */
    Verified(GivesWeapons(&[1, 5, 18, 22, 25, 28, 30, 33, 35, 41])),
    /*   1 PROFESSIONALSKIT    */
    Verified(GivesWeapons(&[4, 16, 24, 26, 32, 31, 34, 37, 42])),
    /*   2 NUTTERSTOYS         */ Verified(GivesWeapons(&[9, 39, 23, 27, 29, 31, 36])),
    /*   3 Weapons4            */ Verified(GivesWeapons(&[44, 38, 11])),
    /*   4 ClockForward        */
    Verified(Inspected("sets the clock to hour + 4 (0x10013bc8c)")),
    /*   5 SkipMission         */ Blocked(DEBUG_UNKNOWN),
    /*   6 DebugMappings       */ Blocked(DEBUG_UNKNOWN),
    /*   7 FullInvincibility   */ Blocked(DEBUG_UNKNOWN),
    /*   8 DebugTapToTarget    */ Blocked(DEBUG_UNKNOWN),
    /*   9 DebugTargeting      */ Blocked(DEBUG_UNKNOWN),
    /*  10 INEEDSOMEHELP       */
    Verified(Inspected("0x1000af3f8: sets player health/armour fields")),
    /*  11 TURNUPTHEHEAT       */ Verified(SetsWantedLevel(None)),
    /*  12 TURNDOWNTHEHEAT     */ Verified(SetsWantedLevel(Some(0))),
    /*  13 PLEASANTLYWARM      */ Verified(SetsWeather(1)),
    /*  14 TOODAMNHOT          */ Verified(SetsWeather(0)),
    /*  15 DULLDULLDAY         */ Verified(SetsWeather(4)),
    /*  16 STAYINANDWATCHTV    */ Verified(SetsWeather(16)),
    /*  17 CANTSEEWHEREIMGOING */ Verified(SetsWeather(9)),
    /*  18 TIMEJUSTFLIESBY     */ Verified(NullFunctionToggle),
    /*  19 SPEEDITUP           */ Verified(ScalesTime(true)),
    /*  20 SLOWITDOWN          */ Verified(ScalesTime(false)),
    /*  21 ROUGHNEIGHBOURHOOD  */ Verified(TogglesOwnFlag),
    /*  22 STOPPICKINGONME     */ Verified(TogglesOwnFlag),
    /*  23 SURROUNDEDBYNUTTERS */ Verified(NullFunctionToggle),
    /*  24 TIMETOKICKASS       */ Verified(SpawnsVehicle(432)),
    /*  25 OLDSPEEDDEMON       */ Verified(SpawnsVehicle(504)),
    /*  26 TintedRancher       */ Verified(SpawnsVehicle(505)),
    /*  27 NOTFORPUBLICROADS   */ Verified(SpawnsVehicle(502)),
    /*  28 JUSTTRYANDSTOPME    */ Verified(SpawnsVehicle(503)),
    /*  29 WHERESTHEFUNERAL    */ Verified(SpawnsVehicle(442)),
    /*  30 CELEBRITYSTATUS     */ Verified(SpawnsVehicle(409)),
    /*  31 TRUEGRIME           */ Verified(SpawnsVehicle(408)),
    /*  32 18HOLES             */ Verified(SpawnsVehicle(457)),
    /*  33 ALLCARSGOBOOM       */
    Verified(Inspected(
        "calls the vehicle blow-up helpers 0x1000adca8/0x1000adc9c",
    )),
    /*  34 WHEELSONLYPLEASE    */ Verified(NullFunctionToggle),
    /*  35 STICKLIKEGLUE       */ Verified(NullFunctionToggle),
    /*  36 GOODBYECRUELWORLD   */ Verified(Inspected("kills the player ped")),
    /*  37 DONTTRYANDSTOPME    */ Verified(NullFunctionToggle),
    /*  38 ALLDRIVERSARECRIMINALS */ Verified(NullFunctionToggle),
    /*  39 PINKISTHENEWCOOL    */ Verified(TogglesOwnFlag),
    /*  40 SOLONGASITSBLACK    */ Verified(TogglesOwnFlag),
    /*  41 SidewaysWheels      */ Verified(NullFunctionToggle),
    /*  42 FLYINGFISH          */ Verified(NullFunctionToggle),
    /*  43 WHOATEALLTHEPIES    */ Verified(SetsStats(&[21])),
    /*  44 BUFFMEUP            */ Verified(SetsStats(&[23])),
    /*  45 MaxGambling         */ Verified(SetsStats(&[81])),
    /*  46 LEANANDMEAN         */ Verified(SetsStats(&[21, 23])),
    /*  47 BLUESUEDESHOES      */ Verified(TogglesOwnFlag),
    /*  48 ATTACKOFTHEVILLAGEPEOPLE */ Verified(TogglesOwnFlag),
    /*  49 LIFESABEACH         */ Verified(TogglesOwnFlag),
    /*  50 ONLYHOMIESALLOWED   */ Verified(TogglesOwnFlag),
    /*  51 BETTERSTAYINDOORS   */ Verified(TogglesOwnFlag),
    /*  52 NINJATOWN           */ Verified(TogglesOwnFlag),
    /*  53 LOVECONQUERSALL     */ Verified(TogglesOwnFlag),
    /*  54 EVERYONEISPOOR      */ Verified(TogglesOwnFlag),
    /*  55 EVERYONEISRICH      */ Verified(TogglesOwnFlag),
    /*  56 CHITTYCHITTYBANGBANG */ Verified(NullFunctionToggle),
    /*  57 CJPHONEHOME         */ Verified(NullFunctionToggle),
    /*  58 JUMPJET             */ Verified(SpawnsVehicle(520)),
    /*  59 IWANTTOHOVER        */ Verified(SpawnsVehicle(539)),
    /*  60 TOUCHMYCARYOUDIE    */ Verified(NullFunctionToggle),
    /*  61 SPEEDFREAK          */ Verified(NullFunctionToggle),
    /*  62 BUBBLECARS          */ Verified(NullFunctionToggle),
    /*  63 NIGHTPROWLER        */ Verified(TogglesOwnFlag),
    /*  64 DONTBRINGONTHENIGHT */ Verified(TogglesOwnFlag),
    /*  65 SCOTTISHSUMMER      */ Verified(SetsWeather(16)),
    /*  66 SANDINMYEARS        */ Verified(SetsWeather(19)),
    /*  67 Predator            */
    Blocked("handler is a bare `ret` in 2.2.21; it does nothing"),
    /*  68 KANGAROO            */ Verified(NullFunctionToggle),
    /*  69 NOONECANHURTME      */ Verified(NullFunctionToggle),
    /*  70 MANFROMATLANTIS     */ Verified(NullFunctionToggle),
    /*  71 LETSGOBASEJUMPING   */ Verified(GivesWeapons(&[46])),
    /*  72 ROCKETMAN           */
    Verified(Inspected("creates a ped task for the player (0x10033d4ac)")),
    /*  73 IDOASIPLEASE        */ Verified(TogglesOwnFlag),
    /*  74 BRINGITON           */ Verified(SetsWantedLevel(Some(6))),
    /*  75 STINGLIKEABEE       */ Verified(NullFunctionToggle),
    /*  76 IAMNEVERHUNGRY      */ Verified(NullFunctionToggle),
    /*  77 STATEOFEMERGENCY    */ Verified(TogglesOwnFlag),
    /*  78 CRAZYTOWN           */ Verified(TogglesOwnFlag),
    /*  79 TAKEACHILLPILL      */ Verified(TogglesOwnFlag),
    /*  80 FULLCLIP            */ Verified(NullFunctionToggle),
    /*  81 IWANNADRIVEBY       */ Verified(TogglesOwnFlag),
    /*  82 GHOSTTOWN           */ Verified(NullFunctionToggle),
    /*  83 HICKSVILLE          */ Verified(TogglesOwnFlag),
    /*  84 WANNABEINMYGANG     */ Verified(NullFunctionToggle),
    /*  85 NOONECANSTOPUS      */ Verified(NullFunctionToggle),
    /*  86 ROCKETMAYHEM        */ Verified(NullFunctionToggle),
    /*  87 WORSHIPME           */ Verified(NullFunctionToggle),
    /*  88 HELLOLADIES         */ Verified(NullFunctionToggle),
    /*  89 ICANGOALLNIGHT      */ Verified(SetsStats(&[22, 225])),
    /*  90 PROFESSIONALKILLER  */
    Verified(SetsStats(&[69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79])),
    /*  91 NATURALTALENT       */ Verified(SetsStats(&[160, 223, 229, 230])),
    /*  92 OHDUDE              */ Verified(SpawnsVehicle(425)),
    /*  93 FOURWHEELFUN        */ Verified(SpawnsVehicle(471)),
    /*  94 HITTHEROADJACK      */ Verified(SpawnsVehicle(514)),
    /*  95 ITSALLBULL          */ Verified(SpawnsVehicle(486)),
    /*  96 FLYINGTOSTUNT       */ Verified(SpawnsVehicle(513)),
    /*  97 MONSTERMASH         */ Verified(SpawnsVehicle(556)),
    /*  98 ProstitutesPay      */ Verified(NullFunctionToggle),
    /*  99 CoolTaxis           */ Verified(NullFunctionToggle),
    /* 100 SlotMelee           */ Blocked(WEAPON_SLOT),
    /* 101 SlotHandgun         */ Blocked(WEAPON_SLOT),
    /* 102 SlotSmg             */ Blocked(WEAPON_SLOT),
    /* 103 SlotShotgun         */ Blocked(WEAPON_SLOT),
    /* 104 SlotAssaultRifle    */ Blocked(WEAPON_SLOT),
    /* 105 SlotLongRifle       */ Blocked(WEAPON_SLOT),
    /* 106 SlotThrown          */ Blocked(WEAPON_SLOT),
    /* 107 SlotHeavy           */ Blocked(WEAPON_SLOT),
    /* 108 SlotEquipment       */ Blocked(WEAPON_SLOT),
    /* 109 SlotOther           */ Blocked(WEAPON_SLOT),
    /* 110 XboxHelper          */
    Blocked("sets stats 0x85, 0x1e, 0x79; purpose not identified"),
];

/// The single execution policy: `true` if the cheat with this CLEO index may be shown, run,
/// toggled or have its saved state restored.
pub fn may_execute(index: usize) -> bool {
    matches!(STATUS.get(index), Some(Status::Verified(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------------------------------------------------------------------------
    // Facts extracted from the 2.2.21 executable (SHA-256 6b91787eb204849a47bbbec5c04b6ebdf0266
    // 8fb3a856c6b1c70391761323417). Re-extract with tools/port-tests/extract_cheat_facts.py.
    // ------------------------------------------------------------------------------------------

    /// Function table, file offset 0x4e18d0 (unslid pointers; 0 = NULL).
    const FUNCTION_TABLE: [u64; 111] = [
        0x1000acc80,
        0x1000acf40,
        0x1000ad1c4,
        0x1000ad3d4,
        0x1000ad488,
        0x1000ad4b8,
        0x1000ad4d0,
        0x1000ad4e4,
        0x1000ad520,
        0x1000ad55c,
        0x1000ad598,
        0x1000ad5f0,
        0x1000ad66c,
        0x1000ad688,
        0x1000ad690,
        0x1000ad698,
        0x1000ad6a0,
        0x1000ad6a8,
        0x000000000,
        0x1000ad6b0,
        0x1000ad6d4,
        0x1000ad6fc,
        0x1000adb04,
        0x000000000,
        0x1000adc24,
        0x1000adc2c,
        0x1000adc34,
        0x1000adc3c,
        0x1000adc44,
        0x1000adc4c,
        0x1000adc54,
        0x1000adc5c,
        0x1000adc64,
        0x1000adc6c,
        0x000000000,
        0x000000000,
        0x1000adcec,
        0x000000000,
        0x000000000,
        0x1000addec,
        0x1000ade14,
        0x000000000,
        0x000000000,
        0x1000ade3c,
        0x1000ade84,
        0x1000adecc,
        0x1000adedc,
        0x1000adf2c,
        0x1000adfa0,
        0x1000ae050,
        0x1000ae1cc,
        0x1000ae240,
        0x1000ae264,
        0x1000ae398,
        0x1000ae454,
        0x1000ae4c4,
        0x000000000,
        0x000000000,
        0x1000ae534,
        0x1000ae53c,
        0x000000000,
        0x000000000,
        0x000000000,
        0x1000ae544,
        0x1000ae588,
        0x1000ae5d0,
        0x1000ae604,
        0x1000ae60c,
        0x000000000,
        0x000000000,
        0x000000000,
        0x1000ae610,
        0x1000ae658,
        0x1000ae71c,
        0x1000ae750,
        0x000000000,
        0x000000000,
        0x1000ae76c,
        0x1000ae784,
        0x1000ae960,
        0x000000000,
        0x1000ae9b8,
        0x000000000,
        0x1000aea18,
        0x000000000,
        0x000000000,
        0x000000000,
        0x000000000,
        0x000000000,
        0x1000aeb64,
        0x1000aeb98,
        0x1000aec38,
        0x1000aec84,
        0x1000aec8c,
        0x1000aec94,
        0x1000aedf4,
        0x1000aedfc,
        0x1000aee04,
        0x000000000,
        0x000000000,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000aee0c,
        0x1000af0e0,
    ];

    /// Hash key table, file offset 0x4e1c48 (PC order; NOT the function-table order).
    const KEY_TABLE: [u32; 111] = [
        0xde4b237d, 0xb22a28d1, 0x5a783fae, 0xeeccea2b, 0x42af1e28, 0x555fc201, 0x2a845345,
        0xe1ef01ea, 0x771b83fc, 0x5bf12848, 0x44453a17, 0xfcff1d08, 0xb69e8532, 0x8b828076,
        0xdd6ed9e9, 0xa290fd8c, 0x3484b5a7, 0x43db914e, 0xdbc0dd65, 0x00000000, 0xd08a30fe,
        0x37bf1b4e, 0xb5d40866, 0xe63b0d99, 0x675b8945, 0x4987d5ee, 0x2e8f84e8, 0x1a9aa3d6,
        0xe842f3bc, 0x0d5c6a4e, 0x74d4fcb1, 0xb01d13b8, 0x66516ebc, 0x4b137e45, 0x00000000,
        0x78520e33, 0x3a577325, 0xd4966d59, 0x5fd1b49d, 0xa7613f99, 0x1792d871, 0xcbc579df,
        0x4fedccff, 0x44b34866, 0x2ef877db, 0x2781e797, 0x2bc1a045, 0xb2afe368, 0xfa8dd45b,
        0x8ded75bd, 0x1a5526bc, 0xa48a770b, 0xb07d3b32, 0x80c1e54b, 0x5dad0087, 0x7f80b950,
        0x6c0fa650, 0xf46f2fa4, 0x70164385, 0x00000000, 0x885d0b50, 0x151bdcb3, 0xadfa640a,
        0xe57f96ce, 0x040cf761, 0xe1b33eb9, 0xfeda77f7, 0x8ca870dd, 0x9a629401, 0xf53ef5a5,
        0xf2aa0c1d, 0xf36345a8, 0x8990d5e1, 0xb7013b1b, 0xcaec94ee, 0x31f0c3cc, 0xb3b3e72a,
        0xc25cdbff, 0xd5cf4eff, 0x680416b1, 0xcf5fda18, 0xf01286e9, 0xa841cc0a, 0x31ea09cf,
        0xe958788a, 0x02c83a7c, 0xe49c3ed4, 0x171ba8cc, 0x86988dae, 0x2bdd2fa1, 0x00000000,
        0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
        0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000, 0x00000000,
    ];

    /// Handler facts read from the disassembly: (slot, handler address, fact).
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Fact {
        Vehicle(u16),
        Weather(u8),
        TimeScale(f32),
        OwnFlag,
        Weapons(&'static [u8]),
        Stats(&'static [u16]),
    }

    const HANDLER_FACTS: &[(usize, u64, Fact)] = &[
        // `mov w0, #model; b 0x1000af4d4`
        (24, 0x1000adc24, Fact::Vehicle(432)),
        (25, 0x1000adc2c, Fact::Vehicle(504)),
        (26, 0x1000adc34, Fact::Vehicle(505)),
        (27, 0x1000adc3c, Fact::Vehicle(502)),
        (28, 0x1000adc44, Fact::Vehicle(503)),
        (29, 0x1000adc4c, Fact::Vehicle(442)),
        (30, 0x1000adc54, Fact::Vehicle(409)),
        (31, 0x1000adc5c, Fact::Vehicle(408)),
        (32, 0x1000adc64, Fact::Vehicle(457)),
        (58, 0x1000ae534, Fact::Vehicle(520)),
        (59, 0x1000ae53c, Fact::Vehicle(539)),
        (92, 0x1000aec84, Fact::Vehicle(425)),
        (93, 0x1000aec8c, Fact::Vehicle(471)),
        (94, 0x1000aec94, Fact::Vehicle(514)), // plus trailer model 584
        (95, 0x1000aedf4, Fact::Vehicle(486)),
        (96, 0x1000aedfc, Fact::Vehicle(513)),
        (97, 0x1000aee04, Fact::Vehicle(556)),
        // `mov w0, #id; b 0x100312b78`
        (13, 0x1000ad688, Fact::Weather(1)),
        (14, 0x1000ad690, Fact::Weather(0)),
        (15, 0x1000ad698, Fact::Weather(4)),
        (16, 0x1000ad6a0, Fact::Weather(16)),
        (17, 0x1000ad6a8, Fact::Weather(9)),
        (65, 0x1000ae5d0, Fact::Weather(16)),
        (66, 0x1000ae604, Fact::Weather(19)),
        // time scale at 0x100741a30: `fadd s0, s0, s0` (x2, cap 4) / `fmul s0, s0, #0.5`
        (19, 0x1000ad6b0, Fact::TimeScale(2.0)),
        (20, 0x1000ad6d4, Fact::TimeScale(0.5)),
        // ldrb/strb on 0x1006a7890 + own index
        (21, 0x1000ad6fc, Fact::OwnFlag),
        (22, 0x1000adb04, Fact::OwnFlag),
        (39, 0x1000addec, Fact::OwnFlag),
        (40, 0x1000ade14, Fact::OwnFlag),
        (47, 0x1000adf2c, Fact::OwnFlag),
        (48, 0x1000adfa0, Fact::OwnFlag),
        (49, 0x1000ae050, Fact::OwnFlag),
        (50, 0x1000ae1cc, Fact::OwnFlag),
        (51, 0x1000ae240, Fact::OwnFlag),
        (52, 0x1000ae264, Fact::OwnFlag),
        (53, 0x1000ae398, Fact::OwnFlag),
        (54, 0x1000ae454, Fact::OwnFlag),
        (55, 0x1000ae4c4, Fact::OwnFlag),
        (63, 0x1000ae544, Fact::OwnFlag),
        (64, 0x1000ae588, Fact::OwnFlag),
        (73, 0x1000ae71c, Fact::OwnFlag),
        (77, 0x1000ae76c, Fact::OwnFlag),
        (78, 0x1000ae784, Fact::OwnFlag),
        (79, 0x1000ae960, Fact::OwnFlag),
        (81, 0x1000ae9b8, Fact::OwnFlag),
        (83, 0x1000aea18, Fact::OwnFlag),
        // weapon types passed in w1 to GiveWeapon 0x10023c654
        (
            0,
            0x1000acc80,
            Fact::Weapons(&[1, 5, 18, 22, 25, 28, 30, 33, 35, 41]),
        ),
        (
            1,
            0x1000acf40,
            Fact::Weapons(&[4, 16, 24, 26, 32, 31, 34, 37, 42]),
        ),
        (2, 0x1000ad1c4, Fact::Weapons(&[9, 39, 23, 27, 29, 31, 36])),
        // first weapon is `cinc` of 44: 44 (night vision) or 45 (thermal) depending on 0x1004f2d61
        (3, 0x1000ad3d4, Fact::Weapons(&[44, 38, 11])),
        (71, 0x1000ae610, Fact::Weapons(&[46])),
        // stat ids passed in w0 to 0x100175340
        (43, 0x1000ade3c, Fact::Stats(&[21])),
        (44, 0x1000ade84, Fact::Stats(&[23])),
        (45, 0x1000adecc, Fact::Stats(&[81])),
        (46, 0x1000adedc, Fact::Stats(&[21, 23])),
        (89, 0x1000aeb64, Fact::Stats(&[22, 225])),
        (
            90,
            0x1000aeb98,
            Fact::Stats(&[69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79]),
        ),
        (91, 0x1000aec38, Fact::Stats(&[160, 223, 229, 230])),
    ];

    const WEAPON_SLOT_HANDLER: u64 = 0x1000aee0c;
    const EMPTY_HANDLER: u64 = 0x1000ae60c; // a single `ret`

    /// (index, code, MessageKey name) parsed from cheats.rs, so the tests check the real list.
    fn cleo_cheats() -> Vec<(usize, String, String)> {
        let src = include_str!("cheats.rs");
        let mut out = vec![];
        let mut rest = src;
        while let Some(p) = rest.find("Cheat::new(") {
            rest = &rest[p + "Cheat::new(".len()..];
            let body = rest.trim_start();
            let comma = body.find(',').unwrap();
            let Ok(index) = body[..comma].trim().parse::<usize>() else {
                continue;
            };
            let after = &body[comma + 1..];
            let q1 = after.find('"').unwrap();
            let q2 = q1 + 1 + after[q1 + 1..].find('"').unwrap();
            let code = after[q1 + 1..q2].to_string();
            let mk = after.find("MessageKey::").unwrap() + "MessageKey::".len();
            let key: String = after[mk..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            out.push((index, code, key));
        }
        out
    }

    fn index_of(code: &str) -> usize {
        cleo_cheats()
            .into_iter()
            .find(|(_, c, _)| c == code)
            .unwrap_or_else(|| panic!("no cheat with code {code}"))
            .0
    }

    fn index_of_key(key: &str) -> usize {
        cleo_cheats()
            .into_iter()
            .find(|(_, _, k)| k == key)
            .unwrap_or_else(|| panic!("no cheat with key {key}"))
            .0
    }

    fn fact(slot: usize) -> Option<Fact> {
        HANDLER_FACTS
            .iter()
            .find(|(s, _, _)| *s == slot)
            .map(|(_, _, f)| *f)
    }

    #[test]
    fn cleo_list_has_111_cheats_in_index_order() {
        let cheats = cleo_cheats();
        assert_eq!(cheats.len(), 111);
        for (i, (index, _, _)) in cheats.iter().enumerate() {
            assert_eq!(*index, i);
        }
    }

    #[test]
    fn handler_facts_refer_to_the_function_table_entries() {
        for (slot, handler, _) in HANDLER_FACTS {
            assert_eq!(FUNCTION_TABLE[*slot], *handler, "slot {slot}");
        }
        for slot in 100..=109 {
            assert_eq!(FUNCTION_TABLE[slot], WEAPON_SLOT_HANDLER);
        }
        assert_eq!(FUNCTION_TABLE[67], EMPTY_HANDLER);
    }

    #[test]
    fn null_function_slots_are_exactly_the_on_off_cheats() {
        let null_slots: Vec<usize> = (0..111).filter(|&i| FUNCTION_TABLE[i] == 0).collect();
        assert_eq!(null_slots.len(), 27);

        let toggles: Vec<usize> = (0..111)
            .filter(|&i| STATUS[i] == Verified(NullFunctionToggle))
            .collect();
        assert_eq!(null_slots, toggles);

        // Representative on/off cheats sit on NULL slots at their CLEO index.
        for code in [
            "WHEELSONLYPLEASE",
            "STICKLIKEGLUE",
            "FLYINGFISH",
            "KANGAROO",
            "NOONECANHURTME",
            "FULLCLIP",
            "GHOSTTOWN",
            "WORSHIPME",
        ] {
            assert_eq!(FUNCTION_TABLE[index_of(code)], 0, "{code}");
        }
    }

    #[test]
    fn car_spawn_cheats_spawn_the_right_vehicle_at_their_cleo_index() {
        for (code, model) in [
            ("TIMETOKICKASS", 432u16), // Rhino
            ("OLDSPEEDDEMON", 504),    // Bloodring Banger
            ("NOTFORPUBLICROADS", 502),
            ("JUSTTRYANDSTOPME", 503),
            ("WHERESTHEFUNERAL", 442), // Romero
            ("CELEBRITYSTATUS", 409),  // Stretch
            ("TRUEGRIME", 408),        // Trashmaster
            ("18HOLES", 457),          // Caddy
            ("JUMPJET", 520),          // Hydra
            ("IWANTTOHOVER", 539),     // Vortex
            ("OHDUDE", 425),           // Hunter
            ("FOURWHEELFUN", 471),     // Quad
            ("HITTHEROADJACK", 514),   // Tanker
            ("ITSALLBULL", 486),       // Dozer
            ("FLYINGTOSTUNT", 513),    // Stunt plane
            ("MONSTERMASH", 556),      // Monster
        ] {
            let i = index_of(code);
            assert_eq!(fact(i), Some(Fact::Vehicle(model)), "{code}");
            assert_eq!(STATUS[i], Verified(SpawnsVehicle(model)), "{code}");
        }
        let rancher = index_of_key("CheatTintedRancher");
        assert_eq!(fact(rancher), Some(Fact::Vehicle(505)));
    }

    #[test]
    fn speeditup_and_slowitdown_scale_time() {
        assert_eq!(fact(index_of("SPEEDITUP")), Some(Fact::TimeScale(2.0)));
        assert_eq!(fact(index_of("SLOWITDOWN")), Some(Fact::TimeScale(0.5)));
        assert_eq!(STATUS[index_of("SPEEDITUP")], Verified(ScalesTime(true)));
        assert_eq!(STATUS[index_of("SLOWITDOWN")], Verified(ScalesTime(false)));
    }

    #[test]
    fn weapons4_and_weapon_sets_give_the_right_weapons() {
        let w4 = index_of_key("CheatWeapons4");
        assert_eq!(w4, 3);
        assert_eq!(fact(w4), Some(Fact::Weapons(&[44, 38, 11])));
        assert_eq!(
            fact(index_of("THUGSARMOURY")),
            Some(Fact::Weapons(&[1, 5, 18, 22, 25, 28, 30, 33, 35, 41]))
        );
        assert_eq!(
            fact(index_of("LETSGOBASEJUMPING")),
            Some(Fact::Weapons(&[46]))
        );
    }

    #[test]
    fn weather_cheats_set_the_right_weather() {
        for (code, id) in [
            ("PLEASANTLYWARM", 1u8),
            ("TOODAMNHOT", 0),
            ("DULLDULLDAY", 4),
            ("STAYINANDWATCHTV", 16),
            ("CANTSEEWHEREIMGOING", 9),
            ("SCOTTISHSUMMER", 16),
            ("SANDINMYEARS", 19),
        ] {
            assert_eq!(fact(index_of(code)), Some(Fact::Weather(id)), "{code}");
        }
    }

    #[test]
    fn every_verified_status_matches_the_executable_facts() {
        for i in 0..111 {
            match STATUS[i] {
                Verified(NullFunctionToggle) => assert_eq!(FUNCTION_TABLE[i], 0, "{i}"),
                Verified(e) => {
                    assert_ne!(FUNCTION_TABLE[i], 0, "{i}");
                    match (e, fact(i)) {
                        (SpawnsVehicle(m), Some(Fact::Vehicle(f))) => assert_eq!(m, f),
                        (SetsWeather(w), Some(Fact::Weather(f))) => assert_eq!(w, f),
                        (ScalesTime(up), Some(Fact::TimeScale(f))) => {
                            assert_eq!(up, f > 1.0)
                        }
                        (TogglesOwnFlag, Some(Fact::OwnFlag)) => {}
                        (GivesWeapons(w), Some(Fact::Weapons(f))) => assert_eq!(w, f),
                        (SetsStats(s), Some(Fact::Stats(f))) => assert_eq!(s, f),
                        (SetsWantedLevel(_), None) | (Inspected(_), None) => {}
                        other => panic!("cheat {i}: status and fact disagree: {other:?}"),
                    }
                }
                Blocked(_) => {}
            }
        }
    }

    #[test]
    fn weapon_slot_cheats_and_unidentified_cheats_are_blocked() {
        let blocked: Vec<usize> = (0..111).filter(|&i| !may_execute(i)).collect();
        let mut expected = vec![5, 6, 7, 8, 9, 67];
        expected.extend(100..=109);
        expected.push(110);
        assert_eq!(blocked, expected);
        for slot in 100..=109 {
            assert!(matches!(STATUS[slot], Blocked(r) if r == WEAPON_SLOT));
        }
        assert!(!may_execute(111), "out of range must be refused");
        assert!(!may_execute(usize::MAX));
    }

    #[test]
    fn counts() {
        let verified = (0..111).filter(|&i| may_execute(i)).count();
        assert_eq!(verified, 94);
        assert_eq!(111 - verified, 17);
    }

    /// Documents the bug fixed by this commit: the key table is in a different order, and
    /// using it for indexing sends cheats to the wrong handlers.
    #[test]
    fn key_table_order_differs_and_would_misroute_cheats() {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xffff_ffffu32;
            for &b in data {
                crc ^= b as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb8_8320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        let key_index = |code: &str| {
            let rev: Vec<u8> = code.to_ascii_uppercase().bytes().rev().collect();
            let h = !crc32(&rev);
            KEY_TABLE.iter().position(|&k| k == h)
        };

        // All 87 coded cheats are in the key table, but almost none at their CLEO index.
        let coded: Vec<(usize, String)> = cleo_cheats()
            .into_iter()
            .filter(|(_, c, _)| !c.is_empty())
            .map(|(i, c, _)| (i, c))
            .collect();
        assert_eq!(coded.len(), 87);
        let same = coded
            .iter()
            .filter(|(i, c)| key_index(c) == Some(*i))
            .count();
        assert!(
            same <= 3,
            "key order unexpectedly matches CLEO order ({same})"
        );

        // Through the key table, OHDUDE (Hunter spawn) would land on a NULL (toggle) slot and
        // SPEEDITUP would not reach the time-scale handler.
        assert_eq!(FUNCTION_TABLE[key_index("OHDUDE").unwrap()], 0);
        assert_ne!(key_index("SPEEDITUP"), Some(index_of("SPEEDITUP")));
    }
}
