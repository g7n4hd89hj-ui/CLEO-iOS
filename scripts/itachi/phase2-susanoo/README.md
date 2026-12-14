# Itachi Phase 2 test: Susanoo (ItachiP2-Susanoo)

GTA SA iOS 2.2.21 + CLEO 2.6.2~gta2.2.21.7. Built on ItachiT1-Fix.
**Status: built, checked and simulated. NOT yet tested on your iPad.**

## Files
| File | What it is |
|---|---|
| Install/ItachiP2-Susanoo.csi | the test script (CLEO menu: **ItachiP2-Susanoo**) |
| Install/ItachiP2.fxt | its new texts (keys ISU…) |
| ItachiP2-Susanoo-source.txt | readable source |
| checks/ | simulator, tests and results |

SHA-256 values are in SHA256SUMS.txt.
It also needs your existing **Itachi.fxt** (for "Itachi Mode OFF" and "script ended"), which stays as it is.

## What Susanoo does (and how)
| | |
|---|---|
| Needs | Itachi Mode ON, on foot, at least 20 chakra |
| On / off | hold **TOP-MIDDLE + TOP-RIGHT** for 0.6 s (the gesture of T1's test technique, which this replaces) |
| Protection | bullets, melee, fire, explosions, collisions/falls: `02AB set_char_proofs 1 1 1 1 1`, refreshed every 0.2 s. Phase 1 Itachi protects only against fire, explosions and falls. |
| Cost | 10 chakra per second, no regeneration while active; at 0 it switches off by itself ("Out of chakra"). Full chakra lasts about 10 s. |
| Visual | purple flash and camera shake when it starts. While active: 6 purple coronas in a ring 1.2 m around CJ plus a large one above him. They are drawn in every frame, the same way as the T1-Fix bar, and each one comes from its own instruction, so each has its own corona ID. |
| Off | Itachi protection only (fire, explosion, falls); chakra refills after 1 s |
| Itachi OFF / wasted / busted / script end | all protection off, Susanoo off |

* **Honest limits:**
  * There is no Susanoo body. GTA has no model for it; the ring of lights is the visual.
  * "Protected" means the game's own proof flags. Things those flags don't cover, such as drowning, can still hurt you.
  * Susanoo keeps working if you get into a car. You can only switch it on or off on foot, so VehicleControl's zones stay free.
* **Unchanged from T1-Fix:**
  * Itachi ON/OFF, the chakra bar, regeneration and the red glow;
  * the exit gesture (TOP-LEFT + TOP-MIDDLE 3 s, only while Itachi is OFF).

## Install (does not replace anything)
1. Copy **ItachiP2-Susanoo.csi** and **ItachiP2.fxt** into your CLEO folder:
   `/private/var/mobile/Containers/Data/Application/1A17B690-3FE7-4723-95A2-3F916322B746/Documents/CLEO/`
   Keep Itachi.fxt, ItachiT1-Fix.csi and ItachiT1-Core.csi there.
2. Close GTA completely and open it again (CLEO loads .fxt files at start).
3. Start **ItachiP2-Susanoo** from the CLEO menu. **Do not** start ItachiT1-Fix or ItachiT1-Core at the same time: they use the same gestures.

## Rollback
Delete **ItachiP2-Susanoo.csi** and **ItachiP2.fxt**. Phase 1 (ItachiT1-Fix) works exactly as before; nothing else was changed.

## iPad test (on foot, quiet place, outside missions)
| # | Do | Expected |
|---|---|---|
| 1 | Start the script | "Itachi + Susanoo test loaded…" |
| 2 | Hold TOP-LEFT + TOP-RIGHT 1.5 s | red flash, "Itachi Mode ON. Susanoo: …", steady blue bar |
| 3 | Hold TOP-MIDDLE + TOP-RIGHT 0.6 s | purple flash, shake, "Susanoo ON…", purple ring around CJ |
| 4 | Walk and run around | the ring follows CJ and stays steady (no flicker); the bar shrinks about 10 per second |
| 5 | Let a gang member or cop hit / shoot you, jump from a roof, stand near fire or an explosion | no health loss |
| 6 | Wait until the bar is empty (about 10 s from full) | "Out of chakra: Susanoo OFF", ring disappears |
| 7 | Get shot or punched again | health drops again (protection is back to Itachi level) |
| 8 | Try Susanoo right away | "Not enough chakra for Susanoo (needs 20)" |
| 9 | Wait for chakra, Susanoo ON, then the same hold again | "Susanoo OFF", ring disappears |
| 10 | Susanoo ON, then Itachi OFF (TOP-LEFT + TOP-RIGHT 1.5 s) | dark flash, everything off; shots and falls hurt normally |

Please report each row: pass or fail, plus a photo of anything odd (flicker, ring position, colours).

## Checks done (no iPad tests)
| Check | Result |
|---|---|
| Every opcode vs the 2.2.21 game's own handlers | OK (handler-check.txt) |
| CLEO .7 load-time scan, emulated | 344 instructions, 335 reachable, nothing flagged (cleo-scan.txt). The unreachable 9 are T1's chakra-cost subroutine, kept for the next abilities. |
| Character-handle check | OK, 13 uses over 602 paths |
| Frame-accurate simulation of CLEO .7 scheduling | **25/25 PASS** (sim-results.txt) |
| Mutation test (one rule broken at a time) | **12/12 caught** (mutation-results.txt) |

What the simulation covers:
* ring and bar in every frame, at 16, 33 and 50 ms frames, with 7 distinct corona IDs;
* drain of 10/s and auto-off after 10.1 s;
* proofs restored at the very moment Susanoo switches off;
* switching off on Itachi OFF and on wasted/busted;
* car, cutscene and low chakra;
* resync after a 5 s pause.

Two problems were found and fixed during development:
* The drain first ran at about 7.6/s, because the 0.2 s step drifts by one loop each time. Susanoo now uses a fixed schedule.
* T1's own regeneration has the same drift: it fills in about 26 s, not 20 s. It is left unchanged here, so Phase 1 behaves the same.

## Not verified until you test
* That proofs 1 1 1 1 1 really block bullets and melee on 2.2.21.
* How the 7 coronas look on iOS (size, brightness).
* That nothing else on your setup interferes.
