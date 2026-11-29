# CLEO 2.6.1 → GTA: San Andreas 2.2.21 (unofficial port)

Branch `gta-2.2.21-port`, based on commit 7f207e5. Not made or supported by squ1dd13.

**Status: implemented from static analysis only. Nothing in this branch has been run on a device.
A successful build would show only that it compiles, not that it works in the game.**

## Which game it runs on

Only the GTA SA 2.2.21 executable `gtasa` with LC_UUID `0E42E8F2-6992-3EE9-A745-B3FD6569A9FD`.

At start-up `compat::check()`:

1. finds the loaded MH_EXECUTE image named `gtasa` (not an image index);
2. requires its LC_UUID to match exactly (there is no version-string fallback);
3. checks every address in `src/addr.rs` against the section it is declared to be in:

   | Kind | Sections |
   |---|---|
   | Code | `__TEXT,__text` |
   | Stub | `__TEXT,__stubs` (e.g. `operator new` 0x10043dd84, `operator delete` 0x10043dd6c) |
   | CString | `__TEXT,__cstring` |
   | ConstData | `__DATA_CONST,__const` |
   | Data | `__DATA,__data` / `__bss` / `__common` |

   The check covers the full byte range CLEO uses at each address: 16 bytes for a hook patch, the
   whole table for tables.

If any step fails, CLEO logs the reason, installs **no** hooks and does not touch game memory.

All game addresses live in `src/addr.rs`; no other file contains a raw game address.

## What changed

| Area | Change |
|---|---|
| Addresses | All 73 active entries remapped (mapping batches 1–5). Unused 2.2 targets deleted |
| ASLR slide | Taken from the validated `gtasa` image instead of `min(slide(0), slide(1))` |
| 60 FPS lock | Hook moved to `CTimer::GetCurrentTimeInCycles` (0x10017fbf0); `GetCyclesPerMillisecond` is only 12 bytes |
| Script reset | Hook on `CGame::InitialiseWhenRestarting` (0x10015197c). CLEO resets its scripts first, releases the `SCRIPTS` lock, then calls the original (which runs `CTheScripts::Process`) |
| Script scan | `CGame::Init3` (0x100156654); runs once (guard), lock released before the original |
| Loading screen | Soft hook with 3 arguments; NULL-safe; original always runs |
| Streaming | Request queue is four separate globals in 2.2.21; 32 image slots instead of 8 |
| FPS counter | Ring index is a `u32` in 2.2.21 |
| `find_absolute_path` | `extern "C"`, libc++ `std::string` in and out (`src/game/cxx_string.rs`) |
| Game state | "Playing" is 10 in 2.2.21 (was 9) |
| Cheats | 2.2.21 table order differs; see below |
| Archives | Identified by full path; see below |
| Objective-C | `LegalSplash` and `SCAppDelegate` no longer exist; those hooks are not installed. `hook_objc` refuses missing classes instead of crashing |
| Removed | Update check, update prompt (`init_for_title` and 4 menu calls), release-channel row, debug shader hooks |
| Package | `com.unofficial.cleo-gtasa2221` 2.6.2~gta2.2.21.1; conflicts with `com.squ1dd13.cleo` |

## Cheats (`src/game/cheat_map.rs`)

| Status | Count | Meaning |
|---|---|---|
| `Hash` | 87 | Verified: the code's hash matches exactly one 2.2.21 key |
| `Position` | 16 | **Not verified.** No code, so no hash; the slot is inferred from neighbours or a shared handler. These are shown, and running one logs a warning |
| `Unresolved` | 8 | CLEO 3–9 and 45. Hidden; never called or toggled |

`cleo_saved_cheats.u8` keeps CLEO's order; each byte is written to the 2.2.21 slot.

## Archive replacement folders

2.2.21 has `MODELS\GTA_INT.IMG` and `TEXDB\GTA_INT.IMG`. A folder can name an archive two ways:

- `CLEO/texdb/gta_int.img/…`: qualified by the archive's directory, so always unambiguous.
- `CLEO/gta_int.img/…`: file name only. Used only if exactly one archive has that file name. If
  more than one does, the folder is ignored and an error is logged.

CLEO now creates qualified folders (`CLEO/<dir>/<name>.img`).

## Tests that exist

`tools/port-tests` (no dependencies) includes the pure modules verbatim and checks:

- every address against the real 2.2.21 section table;
- that stubs are accepted only as stubs;
- the `std::string` short/long layout and ownership;
- archive-key resolution and ambiguity;
- all 87 cheat hashes, recomputed from `cheats.rs`.

Run them with `cargo test --manifest-path tools/port-tests/Cargo.toml`. The CI workflow runs them
before building. None of these tests run inside the game.

## Not done (deferred)

- `Replace` folder swaps still match by file name in the bundle root (2.6.1 behaviour). Files in
  subfolders are not swapped.
- A hook that fails to install still panics, which aborts the game at launch (2.6.1 behaviour). It
  was not changed into partial installation, because the hooks depend on each other.
- CLEO's splash-screen version plate has no 2.2.21 hook point.
- Game functions are still called through Rust-ABI `fn` types where the arguments are scalars
  (2.6.1 practice). Only `find_absolute_path` needed the C ABI.
