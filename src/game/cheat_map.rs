//! Maps CLEO's cheat indices to GTA SA 2.2.21's cheat table indices.
//!
//! CLEO's `CHEATS` list (cheats.rs) keeps the order of CLEO 2.6.1, which was correct for 2.2.
//! In 2.2.21 the game's cheat tables use a different order. `CCheat::AddToCheatString`
//! (0x1000af190) finds a cheat by comparing a hash of the typed code with the key table at
//! 0x1004e1c48 and then uses that same index for the function table (`addr::CHEAT_FUNCTIONS`)
//! and the active-flag table (`addr::CHEAT_ACTIVE_FLAGS`). So the key table gives the game index of
//! every cheat that has a code.
//!
//! Three kinds of mapping:
//!
//! * `Hash(i)`: verified. `!crc32(reverse(uppercase(code)))` equals key `i` of the 2.2.21 key
//!   table, and no other key matches. 87 cheats.
//! * `Position(i)`: NOT verified. The cheat has no code, so no hash exists; the game index is
//!   inferred from its position between hash-verified neighbours, or from identical handlers.
//!   16 cheats. Needs checking on the device.
//! * `Unresolved`: no code and no reliable position. These 8 cheats correspond to the game's
//!   slots 90..=97 in an unknown order. CLEO hides them and never calls or toggles them.
//!
//! The mapping was generated from the 2.2.21 executable (UUID 0E42E8F2-6992-3EE9-A745-B3FD6569A9FD)
//! and is checked by the unit tests below.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameIndex {
    /// Verified by code hash.
    Hash(u8),

    /// Inferred from position only; not verified.
    Position(u8),

    /// Unknown; the cheat must not be used.
    Unresolved,
}

impl GameIndex {
    /// The game index, if the cheat may be used.
    pub fn index(self) -> Option<usize> {
        match self {
            GameIndex::Hash(i) | GameIndex::Position(i) => Some(i as usize),
            GameIndex::Unresolved => None,
        }
    }

    pub fn is_verified(self) -> bool {
        matches!(self, GameIndex::Hash(_))
    }
}

/// Game index for each CLEO cheat index (0..111).
pub const GAME_INDEX: [GameIndex; 111] = [
    GameIndex::Hash(0),       //   0 THUGSARMOURY
    GameIndex::Hash(1),       //   1 PROFESSIONALSKIT
    GameIndex::Hash(2),       //   2 NUTTERSTOYS
    GameIndex::Unresolved,    //   3 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   4 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   5 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   6 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   7 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   8 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Unresolved,    //   9 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Hash(3),       //  10 INEEDSOMEHELP
    GameIndex::Hash(4),       //  11 TURNUPTHEHEAT
    GameIndex::Hash(5),       //  12 TURNDOWNTHEHEAT
    GameIndex::Hash(6),       //  13 PLEASANTLYWARM
    GameIndex::Hash(7),       //  14 TOODAMNHOT
    GameIndex::Hash(8),       //  15 DULLDULLDAY
    GameIndex::Hash(9),       //  16 STAYINANDWATCHTV
    GameIndex::Hash(10),      //  17 CANTSEEWHEREIMGOING
    GameIndex::Hash(11),      //  18 TIMEJUSTFLIESBY
    GameIndex::Hash(12),      //  19 SPEEDITUP
    GameIndex::Hash(13),      //  20 SLOWITDOWN
    GameIndex::Hash(14),      //  21 ROUGHNEIGHBOURHOOD
    GameIndex::Hash(15),      //  22 STOPPICKINGONME
    GameIndex::Hash(16),      //  23 SURROUNDEDBYNUTTERS
    GameIndex::Hash(17),      //  24 TIMETOKICKASS
    GameIndex::Hash(18),      //  25 OLDSPEEDDEMON
    GameIndex::Position(19),  //  26 (no code)
    GameIndex::Hash(20),      //  27 NOTFORPUBLICROADS
    GameIndex::Hash(21),      //  28 JUSTTRYANDSTOPME
    GameIndex::Hash(22),      //  29 WHERESTHEFUNERAL
    GameIndex::Hash(23),      //  30 CELEBRITYSTATUS
    GameIndex::Hash(24),      //  31 TRUEGRIME
    GameIndex::Hash(25),      //  32 18HOLES
    GameIndex::Hash(26),      //  33 ALLCARSGOBOOM
    GameIndex::Hash(27),      //  34 WHEELSONLYPLEASE
    GameIndex::Hash(28),      //  35 STICKLIKEGLUE
    GameIndex::Hash(29),      //  36 GOODBYECRUELWORLD
    GameIndex::Hash(30),      //  37 DONTTRYANDSTOPME
    GameIndex::Hash(31),      //  38 ALLDRIVERSARECRIMINALS
    GameIndex::Hash(32),      //  39 PINKISTHENEWCOOL
    GameIndex::Hash(33),      //  40 SOLONGASITSBLACK
    GameIndex::Position(34),  //  41 (no code)
    GameIndex::Hash(35),      //  42 FLYINGFISH
    GameIndex::Hash(36),      //  43 WHOATEALLTHEPIES
    GameIndex::Hash(37),      //  44 BUFFMEUP
    GameIndex::Unresolved,    //  45 (no code) - one of game slots 90..=97, order unknown
    GameIndex::Hash(38),      //  46 LEANANDMEAN
    GameIndex::Hash(39),      //  47 BLUESUEDESHOES
    GameIndex::Hash(40),      //  48 ATTACKOFTHEVILLAGEPEOPLE
    GameIndex::Hash(41),      //  49 LIFESABEACH
    GameIndex::Hash(42),      //  50 ONLYHOMIESALLOWED
    GameIndex::Hash(43),      //  51 BETTERSTAYINDOORS
    GameIndex::Hash(44),      //  52 NINJATOWN
    GameIndex::Hash(45),      //  53 LOVECONQUERSALL
    GameIndex::Hash(46),      //  54 EVERYONEISPOOR
    GameIndex::Hash(47),      //  55 EVERYONEISRICH
    GameIndex::Hash(48),      //  56 CHITTYCHITTYBANGBANG
    GameIndex::Hash(49),      //  57 CJPHONEHOME
    GameIndex::Hash(50),      //  58 JUMPJET
    GameIndex::Hash(51),      //  59 IWANTTOHOVER
    GameIndex::Hash(52),      //  60 TOUCHMYCARYOUDIE
    GameIndex::Hash(53),      //  61 SPEEDFREAK
    GameIndex::Hash(54),      //  62 BUBBLECARS
    GameIndex::Hash(55),      //  63 NIGHTPROWLER
    GameIndex::Hash(56),      //  64 DONTBRINGONTHENIGHT
    GameIndex::Hash(57),      //  65 SCOTTISHSUMMER
    GameIndex::Hash(58),      //  66 SANDINMYEARS
    GameIndex::Position(59),  //  67 (no code)
    GameIndex::Hash(60),      //  68 KANGAROO
    GameIndex::Hash(61),      //  69 NOONECANHURTME
    GameIndex::Hash(62),      //  70 MANFROMATLANTIS
    GameIndex::Hash(63),      //  71 LETSGOBASEJUMPING
    GameIndex::Hash(64),      //  72 ROCKETMAN
    GameIndex::Hash(65),      //  73 IDOASIPLEASE
    GameIndex::Hash(66),      //  74 BRINGITON
    GameIndex::Hash(67),      //  75 STINGLIKEABEE
    GameIndex::Hash(68),      //  76 IAMNEVERHUNGRY
    GameIndex::Hash(69),      //  77 STATEOFEMERGENCY
    GameIndex::Hash(70),      //  78 CRAZYTOWN
    GameIndex::Hash(71),      //  79 TAKEACHILLPILL
    GameIndex::Hash(72),      //  80 FULLCLIP
    GameIndex::Hash(73),      //  81 IWANNADRIVEBY
    GameIndex::Hash(74),      //  82 GHOSTTOWN
    GameIndex::Hash(75),      //  83 HICKSVILLE
    GameIndex::Hash(76),      //  84 WANNABEINMYGANG
    GameIndex::Hash(77),      //  85 NOONECANSTOPUS
    GameIndex::Hash(78),      //  86 ROCKETMAYHEM
    GameIndex::Hash(79),      //  87 WORSHIPME
    GameIndex::Hash(80),      //  88 HELLOLADIES
    GameIndex::Hash(81),      //  89 ICANGOALLNIGHT
    GameIndex::Hash(82),      //  90 PROFESSIONALKILLER
    GameIndex::Hash(83),      //  91 NATURALTALENT
    GameIndex::Hash(84),      //  92 OHDUDE
    GameIndex::Hash(85),      //  93 FOURWHEELFUN
    GameIndex::Hash(86),      //  94 HITTHEROADJACK
    GameIndex::Hash(87),      //  95 ITSALLBULL
    GameIndex::Hash(88),      //  96 FLYINGTOSTUNT
    GameIndex::Hash(89),      //  97 MONSTERMASH
    GameIndex::Position(98),  //  98 (no code)
    GameIndex::Position(99),  //  99 (no code)
    GameIndex::Position(100), // 100 (no code)
    GameIndex::Position(101), // 101 (no code)
    GameIndex::Position(102), // 102 (no code)
    GameIndex::Position(103), // 103 (no code)
    GameIndex::Position(104), // 104 (no code)
    GameIndex::Position(105), // 105 (no code)
    GameIndex::Position(106), // 106 (no code)
    GameIndex::Position(107), // 107 (no code)
    GameIndex::Position(108), // 108 (no code)
    GameIndex::Position(109), // 109 (no code)
    GameIndex::Position(110), // 110 (no code)
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The 111 cheat hash keys from the 2.2.21 executable, file offset 0x4e1c48.
    const KEYS_2_2_21: [u32; 111] = [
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

    fn code_hash(code: &str) -> u32 {
        let rev: Vec<u8> = code.to_ascii_uppercase().bytes().rev().collect();
        !crc32(&rev)
    }

    /// (index, code) pairs parsed from cheats.rs, so the test checks the real list.
    fn cleo_codes() -> Vec<(usize, String)> {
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
            out.push((index, after[q1 + 1..q2].to_string()));
        }
        out
    }

    #[test]
    fn cleo_list_has_111_cheats_in_order() {
        let codes = cleo_codes();
        assert_eq!(codes.len(), 111);
        for (i, (index, _)) in codes.iter().enumerate() {
            assert_eq!(*index, i);
        }
    }

    #[test]
    fn every_coded_cheat_is_hash_verified() {
        let mut verified = 0;
        for (i, code) in cleo_codes() {
            if code.is_empty() {
                assert!(!GAME_INDEX[i].is_verified(), "cheat {i} has no code");
                continue;
            }
            let h = code_hash(&code);
            let matches: Vec<usize> = (0..111).filter(|&k| KEYS_2_2_21[k] == h).collect();
            assert_eq!(matches.len(), 1, "{code} must match exactly one key");
            assert_eq!(GAME_INDEX[i], GameIndex::Hash(matches[0] as u8), "{code}");
            verified += 1;
        }
        assert_eq!(verified, 87);
    }

    #[test]
    fn position_and_unresolved_counts() {
        let pos = GAME_INDEX
            .iter()
            .filter(|g| matches!(g, GameIndex::Position(_)))
            .count();
        let unres: Vec<usize> = (0..111)
            .filter(|&i| GAME_INDEX[i] == GameIndex::Unresolved)
            .collect();
        assert_eq!(pos, 16);
        assert_eq!(unres, vec![3, 4, 5, 6, 7, 8, 9, 45]);
    }

    #[test]
    fn position_mappings_use_codeless_slots() {
        for g in GAME_INDEX {
            if let GameIndex::Position(i) = g {
                assert_eq!(
                    KEYS_2_2_21[i as usize], 0,
                    "slot {i} has a code; cannot be position-only"
                );
            }
        }
    }

    #[test]
    fn game_indices_are_unique_and_leave_only_90_to_97() {
        let mut used: Vec<usize> = GAME_INDEX.iter().filter_map(|g| g.index()).collect();
        used.sort();
        let len = used.len();
        used.dedup();
        assert_eq!(used.len(), len, "duplicate game index");
        let free: Vec<usize> = (0..111).filter(|i| !used.contains(i)).collect();
        assert_eq!(free, (90..=97).collect::<Vec<_>>());
    }

    #[test]
    fn crc_matches_reference() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}
