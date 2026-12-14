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

CLEO's cheat index is the game's index into both 2.2.21 cheat tables: the function table at
0x1004e18d0 and the active flags at 0x1006a7890. This is CLEO 2.6.1's original order.

Evidence:

- **NULL function slots.** The 27 NULL slots are exactly CLEO's on/off cheats.
- **Own-flag toggles.** 20 handlers toggle the flag at their own index.
- **Vehicle spawns.** 16 handlers spawn the vehicle CLEO's name says, e.g. TIMETOKICKASS 432 Rhino
  and OHDUDE 425 Hunter.
- **Weather.** 7 handlers set the matching weather.
- **Time scale.** SPEEDITUP doubles it and SLOWITDOWN halves it.
- **Weapons and stats.** Weapon sets give the right weapon types, and stat cheats set the right
  stats.

The game's hash-key table is in a different (PC) order, and the game's own typed-code lookup uses
it to index both tables. That is the broken cheat system CLEO replaces. Commit fe66986 wrongly
remapped CLEO through that key table; commit "Fix cheat mapping…" reverted that.

| Status | Count | Cheats |
|---|---|---|
| Verified, shown and runnable | 94 | each has a recorded piece of handler evidence |
| Blocked, hidden and never run | 17 | see below |

Blocked cheats:

- **100–109 (weapon slots):** shared debug-menu handler that reads a possibly NULL pointer and
  pauses the game.
- **5–9 (debug cheats):** effect not identified.
- **67 Predator:** the handler is an empty `ret`.
- **110 XboxHelper:** stats with an unidentified purpose.

Every entry point checks `cheat_map::may_execute()`: the menu list, queueing, `run()`, flag access
and restoring saved states.

## Archive replacement folders

The game opens `TEXDB\GTA3.IMG`, `TEXDB\GTA_INT.IMG`, `TEXDB\PLAYER.IMG` and
`DATA\SCRIPT\SCRIPTV1.IMG`.

`CFileLoader::LoadLevel` handles other paths as follows:

- `MODELS\GTA_INT.IMG`: skipped.
- other `MODELS\<x>`: rewritten to `TEXDB\<x>`.
- `SCRIPT.IMG`: replaced by `SCRIPTV1.IMG`.

A folder can name an archive in three ways:

| Folder | Archive it applies to |
|---|---|
| `CLEO/texdb/gta3.img/…` | that exact archive |
| `CLEO/models/gta3.img/…` | the `texdb` archive, because the game opens MODELS paths as TEXDB |
| `CLEO/gta3.img/…` | only if exactly one opened archive has that file name; otherwise it is ignored with an error |

## Replace folder

`CLEO/Replace/<path>` replaces the game file `<path>` inside the app bundle. Files in subfolders
work too, e.g. `Replace/data/gta.dat`.

The game builds its path as `resourcePath + "/" + normalised path`: it converts `\` to `/`, strips
`./` and applies a locale case conversion (0x1000276dc). Both sides are therefore compared as
lower-case paths relative to the bundle with `/` separators, so a `/private/var` vs `/var` prefix
or a difference in case does not matter.

## Tests that exist

`tools/port-tests` (no dependencies) includes the pure modules verbatim and checks:

- every address against the real 2.2.21 section table, and stubs only as stubs;
- the `std::string` short/long layout, the allocation sizes the game uses (`(len | 0xf) + 1`) and
  ownership;
- archive-key resolution, the MODELS→TEXDB alias and the ambiguity rule;
- Replace-path keys;
- cheat table semantics, against the function table and handler facts extracted from the
  executable:
  - the NULL slots are the on/off cheats;
  - car spawns use the right models;
  - SPEEDITUP and SLOWITDOWN, Weapons4, weapon sets and weather are at the right indices;
  - exactly 17 cheats are blocked, including all 10 weapon slots;
  - the hash-key order would misroute cheats.

Run them with `cargo test --manifest-path tools/port-tests/Cargo.toml`. The CI workflow runs them
before building. None of these tests run inside the game.

## Not done (deferred)

- **Hook-install failures:** a hook that fails to install still panics, which aborts the game at
  launch (2.6.1 behaviour). Dobby cannot install hooks as one all-or-nothing step, and a partial
  install of interdependent hooks (for example only some of the streaming hooks) is worse than not
  starting. The abort happens on every launch, so removing the package restores the game.
- **CLEO's splash-screen version plate:** no 2.2.21 hook point.
- **Rust-ABI `fn` types:** game functions are still called through these where the arguments are
  scalars (2.6.1 practice). Only `find_absolute_path` needed the C ABI.
- **Log file:** creating it is no longer fatal before the safety gate. Other panics still abort the
  game through the panic hook (2.6.1 behaviour).

## 2.6.2~gta2.2.21.3: system-log startup messages and package ownership

On the target iPad neither 2.6.1 nor this port left a `cleo.log`, and nothing in the system log
(searched for CLEO, TweakInject, deny, AMFI, dyld) explained why. ElleKit does not log when it
skips or fails to load a tweak, and CLEO's own log file needs the game's Documents folder.

CLEO now also writes short `CLEO: ...` messages to the system log (NSLog), visible in macOS
Console with the device connected:

- first thing in the constructor: version, executable path, pid, HOME, TMPDIR;
- whether `cleo.log` could be created, and where;
- the executable/UUID gate result (validated, or the reason CLEO disabled itself);
- the hook test result, and `started` once initialisation has finished;
- any panic message and location.

If no `CLEO:` line appears when the game starts, CLEO was not loaded into the process.

Packaging: the workflow now builds the .deb with `chmod 0755` on the package root and
`dpkg-deb --root-owner-group`, so installed files are owned by root instead of the CI user.

## 2.6.2~gta2.2.21.4: hook self-test fixed (first on-device result)

First on-device run of .3 (system log):

    CLEO: 2.6.2 (port gta2.2.21.3) loaded into .../gtasa.app/gtasa
    CLEO: log file: /private/var/mobile/Containers/Data/Application/1A17B690-.../Documents/CLEO/cleo.log
    CLEO: game executable validated (UUID matches 2.2.21)
    CLEO: disabled: hook test failed; no hooks installed

So ElleKit injects CLEO, the log file is created, and the UUID gate passes on the real device.

The hook test failure was a false negative in the test itself. Disassembly of the .3 dylib
showed that `can_hook` never calls `test_function`: the compiler inlined both direct calls, so
hooking the out-of-line copy could not change their result. `dobby_rs::hook` returned Ok (an
error would have panicked and been logged). The test now uses `#[inline(never)]` and calls the
function through a `black_box`-ed pointer.

Not yet verified: that the patched code runs on this device (the fixed test checks exactly
that), and every game hook's runtime behaviour.

## 2.6.2~gta2.2.21.5: CLEO-handled script opcodes passed the wrong pointer to the game

On-device report (gta2.2.21.4): the game crashed as soon as a CSI script using touch input was
started from the menu. Scripts without these opcodes ran normally.

Cause, verified by disassembling the installed .4 dylib (sha256 afd1c43a…) and the 2.2.21
executable:

- `CleoScript` had no `#[repr(C)]`. rustc placed `bytes` at +0x00, `name` at +0x18 and `issue` at
  +0x30, so `game_script` sits at +0x48 (`update_once` reads the instruction pointer at
  `[x0+0x68]`). The unmodified upstream 2.6.1 source built with the same toolchain has the same
  layout, so this is an upstream bug exposed by the compiler, not a port regression.
- For 00E1, 0DDC, 0DDD and 0DE0, CLEO calls the game's `CollectParameters` (0x1000da8f8),
  `GetPointerToScriptVariable` (0x1000daf90) and `UpdateCompareFlag` (0x100100428) with
  `x0 = CleoScript*`, not `&game_script`.
- The game reads and advances the instruction pointer at `[x0+0x20]`, which is the heap pointer of
  the script's name string. So it parses the name text as bytecode, overwrites the string's
  pointer, and writes the condition result into the script's local variables.
- The real instruction pointer stays on the opcode's arguments, and the next update executes them
  as opcodes. 0DDD and 0DE0 also write their result through a pointer decoded from the name text.

Fix: the three helpers now pass `&mut self.game_script`. `CleoScript` is `#[repr(C)]` with
`game_script` first. Compile-time assertions check `game_script` at offset 0 and the
`CRunningScript` offsets the game uses (ip 0x20, locals 0x6c, bool flag 0x115, condition count
0x120, not flag 0x122, is_mission 0x12c).

Not yet verified: on-device behaviour of the rebuilt dylib. After the CI build, the dylib should be
disassembled to confirm that the 00E1 path passes the same pointer `update_once` uses for the
instruction pointer.

## 2.6.2~gta2.2.21.6: CLEO scripts run after CTheScripts::Process

On-device report (gta2.2.21.5): a CLEO script's `draw_rect` (038E) never appeared, although the
script ran and its help messages showed.

Cause, verified by disassembling the 2.2.21 executable and the installed .5 dylib:

- `draw_rect` adds an entry to the script rectangle list: 128 slots at 0x100723a04, count at
  0x100725804. `DrawScriptSpritesAndRectangles` (0x1000db164, called from the HUD every frame) draws
  every slot of type 1-5.
- At its start, `CTheScripts::Process` (0x1000dc3b4) empties that list, and the script text list,
  whenever the `use_text_commands` flag (0x1007239fe) is set (0x1000dc6e0..0x1000dc7e0). Scripts must
  set that flag to draw, because `draw_rect` has no limit check and an uncleared list would overflow.
- CLEO's `script_update` ran all CLEO scripts first and then called the original `Process` (.5:
  loop at 0x61440.., then `blr` to `script_tick::ORIGINAL` at 0x617a4). Everything a CLEO script
  drew was erased before the frame was rendered.

Fix: `script_update` calls the original `Process` first, then runs CLEO scripts. Only the order
changes:
- `script_reset` still resets CLEO scripts before `CGame::InitialiseWhenRestarting` re-enters
  `Process`;
- the `SCRIPTS` lock is still not held while the original runs.

Not yet verified: on-device behaviour of the rebuilt dylib.

## 2.6.2~gta2.2.21.7: native on-screen buttons (Turbo, slot 0)

Includes 2.2.21.6. Adds a native iOS button that scripts can show and read, for the Turbo Control
project. Only slot 0 is accepted; slots 1-7 are reserved for later (for example Itachi technique
buttons) and are refused by the commands.

How GTA receives touches (2.2.21 executable): `touchesBegan/Moved/Ended/Cancelled` on GTA's view
call the touch handler 0x100038ba4 with event 2/3/0/0 (callers 0x10003308c, 0x10003325c,
0x100033428, 0x1000335f4) using `locationInView:`. The executable does not use `allTouches`,
`sendEvent:` or gesture recognisers. The handler has no touch identifiers: it pairs events with
its own active touches (0x1004bbc80) by nearest position within 1000 px.

Design:
- `src/meta/native_button.rs`: `CLEONativeButtonView`, a UIView subclass declared at runtime, with
  its own touch methods that do not call `super`. The main button and a separate close (✕) view
  are added to the key window above GTA's view. UIKit gives every phase of a touch that begins on
  one of them to that view, so such a finger never reaches GTA's view, the touch handler, or CLEO's
  touch hook and zones. Views are one-finger and not exclusive-touch, so other fingers keep going
  to GTA. Solid colours, alpha 1.0.
- `src/meta/native_button_logic.rs` (no dependencies, unit-tested in tools/port-tests): tap
  (release within 0.35 s, moved at most 12 points), hold (fires once at 2.0 s while still down,
  never also a tap), drag (beyond 12 points; never a tap or hold; moves the button, clamped on
  screen), event queue (16), request timeout (0.25 s), position file parsing.
- Threads: script commands change state under a mutex and queue UI work with `exec_async` on the
  main queue (never `exec_sync`). A watchdog on the main queue (50 ms, only while a slot is
  requested or shown) shows/hides views and fires holds.
- Visibility: shown only while a script requests it every frame; hidden 0.25 s after requests
  stop, at once when the CLEO menu opens (`MenuMessage::Show`) or the game is user-paused
  (`TIMER_USER_PAUSE`), and released at once when the owning script ends (004E) or scripts are
  reset on load.
- Position: dragged position saved to a new file `Documents/cleo_native_buttons.txt` (temporary
  file + rename). No other file is written.

Commands (handled entirely by CLEO; numbers absent from the interpreter, `commands.bin` and the
command database; definitions added to the checker in code):
- `0E00 {slot}`: request the button for this frame.
- `0E01 {slot} {var}`: var = 0 none, 1 tap, 2 hold (2 s), 3 close (✕). One event per call.
- `0E02 {slot} {level} {active}`: label "TURBO <level>X" (level clamped 1-10), orange when active,
  grey "TURBO <level>X IDLE" when not.

Not yet verified: compilation for iOS (CI), and everything on the device: touch isolation,
simultaneous touches, appearance, hide/show timing.

## 2.6.2~gta2.2.21.8: labelled native buttons (slots 1-7)

Includes 2.2.21.7 unchanged for slot 0 (Turbo, "TURBO nX" + close button). Made for the Itachi
system, usable by any script.

- **Slots 1-7** are labelled buttons: main button only (124 x 40 pt), no close button, tap / hold
  (2 s) / drag like Turbo. `0E01` returns 1 tap, 2 hold (never 3).
- **`0E03 set_native_button_label {slot} {'KEY'} {r} {g} {b}`**: the label is the text of `KEY`
  from a .fxt file loaded by CLEO (`text::get_custom_text`; the key itself if missing); r g b is the
  colour while the button is active (`0E02` active flag); inactive buttons are grey. The key is a
  short string (type 0x09) or a length-prefixed string (type 0x0E). Ignored for slot 0.
- **Version query:** `0E01 -1 var` stores `API_VERSION` (2). 2.2.21.7 stores 0 for any slot it
  does not accept, so a script can refuse to run on .7 without using a command .7 does not know.
- **Layout:** labelled slots start in a column near the left edge from 28% of the screen height,
  one button + 10 pt apart (`default_position`). When a slot is shown it is moved to the nearest
  place that does not overlap another button already on screen (`free_position`); a drag that ends
  on another button returns to where it began (`drop_position`). Positions are saved per slot in
  `Documents/cleo_native_buttons.txt` as before.
- **Scheduling:** `0E00`-`0E03` no longer end the script's turn for the frame (all other commands
  CLEO runs itself - 004E, 00E1, 0DDC, 0DDD, 0DE0 - still do, exactly as before). A script that
  shows five buttons calls these commands 10+ times per loop; ending the frame after each would
  spread one loop over many frames, past the 0.25 s request timeout. Turbo scripts written for .7
  keep working; their loops now take fewer frames.
- Host tests: `native_button_logic` +9 (63 total): slot range, Turbo layout unchanged, default
  column without overlap on iPad and phone screens, free placement on a crowded screen, drop on
  another button, label text, colour clamp, stored positions.
