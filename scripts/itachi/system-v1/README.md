# Itachi System v1 (GTA SA iOS 2.2.21 + CLEO 2.6.2~gta2.2.21.8)

One script, **ItachiSystem.csi**, with one text file, **ItachiSystem.fxt**. It brings Itachi Mode, Sharingan, Susanoo, Amaterasu and Tsukuyomi together on five labelled, movable native buttons.

**Status: built, checked and simulated. Nothing in this package has run on your iPad yet.** Every ability below is listed with what is verified in the game code and what still needs your device.

## 1. What you need
| Part | Status |
|---|---|
| **CLEO 2.6.2~gta2.2.21.8** (labelled buttons, branch `gta-2.2.21.8`) | required; built by CI (see the release notes for hashes). Installing it is your decision. Keep your .7 and .5 debs for rollback. |
| ItachiSystem.csi + ItachiSystem.fxt | this package |
| Your old Itachi files (T1-Core, T1-Fix, P2-Susanoo, Itachi.fxt) | unchanged; keep them for rollback. Don't run them **together** with ItachiSystem. |

On CLEO .7 the system shows "needs CLEO .8" and ends without changing anything. It finds out with a version query (`0E01 -1`) that .7 already understands.

## 2. Controls
Five native buttons in a column on the left. They are shown on foot while you have control, and hidden in cars, cutscenes and the CLEO menu.

| Button | Tap | Hold 2 s |
|---|---|---|
| **ITACHI** | Itachi Mode on / off | switch everything off and end the system |
| **SHARINGAN** | on / off | – |
| **SUSANOO** | on / off | – |
| **AMATERASU** | burn the target | – |
| **TSUKUYOMI** | freeze the target | – |

* **Ability buttons:** they appear only while Itachi Mode is on.
* **Colours:** a button is coloured while its ability is active and grey otherwise.
* **Moving buttons:** drag a button to move it. Positions are saved. A button dropped on another one goes back to where it was, and buttons never overlap.
* **GTA controls:** a finger that starts on a button never reaches GTA. Fingers elsewhere on the screen work as normal.

## 3. Abilities: gameplay effect vs visual, and how sure we are
| Ability | Real gameplay effect (game command → verified handler) | Visual | Cost |
|---|---|---|---|
| **Itachi Mode** | proof against fire, explosions and collisions/falls (02AB) | red flash, shake, red glow, chakra bar | regenerates 5/s |
| **Sharingan** | **slow motion** for the whole game world, ×0.5. 015D writes the game's time scale (0x100741a30). | red screen border and eye glow | 5/s of game time (≈2.5 per real second) |
| **Susanoo** | **proof against bullets, melee, fire, explosions, falls** (02AB 1 1 1 1 1) | purple flash, ring of 7 purple lights | 10/s |
| **Amaterasu** | **real fire** on the target: it burns, panics and takes damage (0326 → fire manager 0x100150aa0). Removed after 8 s. | black flash, dark smoke effect `riot_smoke` (064B). There is no black flame in GTA; the fire is normal orange. | 35 once |
| **Tsukuyomi** | **target puts its hands up for 6 s** and cannot fight (05C4, a real game task) | red screen tint and slow motion ×0.3 for ~2 s | 50 once |

* **Target (Amaterasu, Tsukuyomi):** the closest living person on foot within about 13 m in front of CJ (073F around a point 6 m ahead, 04C4).
  * **Never chosen:** police, medics, firemen, mission characters, people in cars, the dead or dying. This filter is in the game's own code (0x1000e369c / 0x1001046cc).
  * **No target:** "No target in front of you", and no chakra is spent.
* **At 0 chakra:** Sharingan and Susanoo switch off by themselves.
* **Not enough chakra:** abilities need at least 20 chakra to start (Amaterasu 35, Tsukuyomi 50).

**Not yet seen on a device:**
* Susanoo blocking bullets and melee. Your iPad has so far confirmed Susanoo's activation and look, not its protection.
* Sharingan's slow motion.
* Amaterasu's fire and smoke.
* Tsukuyomi's hands-up.
* How the five buttons look.

## 4. How the parts work together (one manager each)
* **Chakra:** one value, one 200 ms tick on a fixed schedule.
  * Drains add up: Sharingan + Susanoo = 15/s.
  * There is no regeneration while one of them is on, or within 1 s after spending.
  * After a pause it resyncs instead of draining all at once.
* **Protection:** one place writes it. Itachi gives fire, explosions and falls; Susanoo adds bullets and melee; when off, everything is off.
* **Time scale:** one place writes it, and only when it changes.
  * Normal speed is 1.0, Sharingan 0.5, the Tsukuyomi window 0.3. The lowest wins, so Tsukuyomi during Sharingan goes 0.5 → 0.3 → back to 0.5.
  * Speed is set to 1.0 on Itachi OFF, death/busted (immediately), cutscenes, the end of the system, and when the system starts (clearing a leftover slow motion).
* **Drawing:** one draw per frame. It draws one chakra bar, the glows, the Susanoo ring and the red tints. No other script should draw an Itachi bar, so don't run T1/P2 with it.
* **Effects cleanup:**
  * Amaterasu's fire and smoke are removed after 8 s, on Itachi OFF, on death and at the end.
  * Targets are released back to the game: 073F turns them into script characters, and 01C2 releases them. Without that they would never be cleaned up.
  * A new Amaterasu first removes the previous one.
* **Restrictions:**
  * In a car, the buttons are hidden, but Sharingan/Susanoo keep running.
  * In a cutscene, Sharingan stops; Susanoo stays on.
  * Slow motion also slows chakra timing and other scripts (it is the game's global time scale).
  * Avoid Sharingan during missions: a mission's own slow motion could be overwritten while it is on.

## 5. Install (only when you decide to try CLEO .8)
1. Keep `cleo-rootless-deb` of .7 and your .5 deb somewhere safe.
2. Install the CLEO .8 rootless deb (`com.unofficial.cleo-gtasa2221`, version 2.6.2~gta2.2.21.8). It replaces .7: same package name.
3. Copy **ItachiSystem.csi** and **ItachiSystem.fxt** into your CLEO folder:
   `/private/var/mobile/Containers/Data/Application/1A17B690-3FE7-4723-95A2-3F916322B746/Documents/CLEO/`
4. Restart GTA fully. cleo.log should say `(port gta2.2.21.8) loaded`.
5. In the CLEO menu, start **ItachiSystem** (not T1/P2 at the same time).

TurboControl and TurboButtonTest work on .8 too: slot 0 is unchanged.

## 6. Rollback
* **Only the Itachi System:** delete ItachiSystem.csi and ItachiSystem.fxt.
* **Back to CLEO .7:** reinstall the .7 rootless deb. ItachiSystem would then just say "needs CLEO .8".
* **Back to .5:** reinstall your .5 deb, as before.

Your Phase 1/2 Itachi files, Speed2x/10x, VehicleControl and TurboControl were never changed.

## 7. iPad test plan (please report each line)
1. Start: the "ready" text, then the **ITACHI** button on the left. Drag it, restart the game: is the position kept?
2. Tap ITACHI: Itachi ON, a steady blue bar, 4 more buttons below ITACHI, none overlapping.
3. **SUSANOO:** purple ring. Let someone shoot or punch you, fall from a roof: **does health stay?** Tap again: protection back to Itachi level.
4. **SHARINGAN:** is the world clearly in slow motion, with a red border? Tap again: normal speed.
5. **AMATERASU**, with a pedestrian or gang member in front: **do they catch fire?** Is there dark smoke? After ~8 s the fire is gone.
6. **TSUKUYOMI**, with someone in front: **do they put their hands up for ~6 s?** Brief slow motion and red tint.
7. Run chakra down with Sharingan + Susanoo: both switch off at 0, normal speed again.
8. Get wasted with Sharingan on: is speed normal right away?
9. Hold ITACHI 2 s: everything off, buttons gone, normal speed.
10. Get in a car: the buttons hide; driving controls are unaffected.

## 8. Checks done (not iPad tests)
| Check | Result |
|---|---|
| Every opcode vs the 2.2.21 game's own handlers | OK (handler-check.txt). 073F checked by hand: it reads 7 values and stores the result at 0x1000e4e20. |
| CLEO .8 load-time scan (emulated, incl. the 0E03 definition) | 542 instructions, all reachable, nothing flagged |
| Frame-accurate simulation of CLEO .8 + game time scale | **52/52 PASS** (sim-results.txt) |
| Mutation test (one rule broken at a time) | **17/17 caught** (mutation-results.txt) |

What the simulation covers:
* .7 refusal;
* button visibility and states;
* chakra rates;
* every ability, including its cost and target filtering;
* all shutdown paths;
* conflicts (Tsukuyomi during Sharingan, all four at once);
* rendering in every frame at 16/33/50 ms;
* no CLEO anti-lag break inside a frame.

**Two problems found and fixed during development:**
* **073F leaks its target:** it turns the target into a permanent script character, so every target is now released with 01C2.
* **One-frame flicker when a button changed colour:** a loop in the button code hit CLEO's anti-lag rule. The per-frame code no longer contains loops.

## 9. Files
See SHA256SUMS.txt. The source is in ItachiSystem-source.txt; the tools and tests are in checks/.
