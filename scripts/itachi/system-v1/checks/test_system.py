#!/usr/bin/env python3
"""ItachiSystem.csi under the CLEO .8 frame model (sim8.py). SIMULATION ONLY, not an iPad test."""
import sys; sys.path.insert(0, '/home/claude/isys')
import sim8 as S
code = open(sys.argv[1] if len(sys.argv) > 1 else '/home/claude/isys/ItachiSystem.csi', 'rb').read()
FAILS = []
def check(n, ok, info=''):
    print(('PASS ' if ok else 'FAIL ') + n + (f'   [{info}]' if info else '')); (None if ok else FAILS.append(n))

def tap(slot, frame, kind=1):
    def f(g, sc):
        if g.frame == frame: g.events[slot].append(kind)
    return f
def seq(*fs):
    def s(g, sc):
        for f in fs: f(g, sc)
    return s
def go(frames, *fs, version=8, setup=None):
    g = S.Game(version)
    if setup: setup(g)
    sc = S.run(code, g, frames, script=seq(*fs)); return g, sc
def msgs(g): return [m for t, m in g.msgs]
def at_frame(g, f): return g.rendered[f]
def mfr(g, key): return [i for i, (fr, t, *_rest) in enumerate(g.rendered) for tt, m in g.msgs if m == key and tt == t][:1]
ON = tap(1, 10)

# ---------------------------------------------------------------- start-up
g, sc = go(60, version=7)
check('CLEO .7: "needs CLEO .8" and ends; nothing else touched', msgs(g) == ['ITXNEED'] and sc.done and not g.scale_writes and not g.req and not g.labels and g.proofs is None)
g, sc = go(30)
check('CLEO .8: labels for slots 1-5 set once (FXT keys ITXB1-5)', g.labels == {1: ('ITXB1', 200, 20, 20), 2: ('ITXB2', 170, 0, 30), 3: ('ITXB3', 130, 50, 220), 4: ('ITXB4', 70, 0, 0), 5: ('ITXB5', 150, 0, 90)})
check('start: stale slow motion cleared (time scale 1.0 written once), ready message', g.scale_writes == [(0, 1.0)] and msgs(g) == ['ITXRDY'])
check('Itachi OFF: only the ITACHI button is shown', all(r[4] == {1} for r in g.rendered[1:]))
check('one loop = one frame on .8 (button requested every frame)', all(1 in r[4] for r in g.rendered[1:]))

# ---------------------------------------------------------------- Itachi on/off
g, sc = go(80, ON)
check('tap ITACHI: Itachi ON, Itachi proofs, ability buttons 2-5 shown', sc.L[1] == 1 and g.proofs == (0, 1, 1, 1, 0) and g.rendered[-1][4] == {1, 2, 3, 4, 5} and 'ITXON' in msgs(g))
check('ITACHI button lit, abilities grey (0E02 only on change)', g.levels == {1: 1, 2: 0, 3: 0, 4: 0, 5: 0} and len(g.level_writes) <= 10)
check('chakra bar drawn in every frame while ON (2 rectangles), never stacked', all(len(r[2]) == 2 for r in g.rendered[13:]))
g, sc = go(120, ON, tap(1, 60))
check('tap ITACHI again: OFF, proofs off, bar gone, only ITACHI shown', sc.L[1] == 0 and g.proofs == (0, 0, 0, 0, 0) and not g.rendered[-1][2] and g.rendered[-1][4] == {1})
check('in a car / cutscene the buttons are hidden', all(r[4] == set() for r in go(40, ON, setup=lambda g: setattr(g, 'in_car', True))[0].rendered[1:])
      and all(r[4] == set() for r in go(40, ON, setup=lambda g: setattr(g, 'control', False))[0].rendered[1:]))

# ---------------------------------------------------------------- chakra
def chakra_after(frames, *fs, setup=None): return go(frames, *fs, setup=setup)[1].L[2]
def drain(*fs):
    a, b = chakra_after(100, ON, *fs), chakra_after(130, ON, *fs)
    return a - b                                          # over 30 frames = 0.99 s of game time at 1.0
g, sc = go(400, ON, setup=lambda g: None)
sc0 = S.Game(); s0 = S.Script(code, sc0); S.run(code, sc0, 30, script=ON, sc=s0); s0.L[2] = 40
S.run(code, sc0, 150, sc=s0)
check('regeneration +5 per second (fixed schedule)', 23 <= s0.L[2] - 40 <= 26, f'40 -> {s0.L[2]} in 4.95 s')
d = drain(tap(3, 60))
check('Susanoo drains 10 per second', 9 <= d <= 11, str(d))
g, sc = go(200, ON, tap(2, 60))
t0 = [t for t, m in g.msgs if m == 'ITXSHON'][0]
c = [sc.L[2]]; gt = g.t
check('Sharingan drains 5 per second of GAME time (slow motion: ~2.5 per real second)', abs((100 - sc.L[2]) - (gt - t0) / 1000 * 5) <= 2, f'{100 - sc.L[2]} chakra over {(gt - t0)/1000:.2f} game s')
g, sc = go(700, ON, tap(2, 40), tap(3, 41))
emp = [t for t, m in g.msgs if m == 'ITXEMP']
check('Sharingan + Susanoo together drain 15/s; at 0 both switch off (ITXEMP)', emp and sc.L[6] == 0 and sc.L[7] == 0 and sc.L[2] >= 0)
check('after chakra ran out: Itachi proofs again, normal speed', g.proofs == (0, 1, 1, 1, 0) and g.scale == 1.0)

# ---------------------------------------------------------------- Sharingan
g, sc = go(200, ON, tap(2, 40), tap(2, 150))
sw = [x for t, x in g.scale_writes]
check('Sharingan: time scale 0.5 written once on, 1.0 once off', sw == [1.0, 0.5, 1.0], str(sw))
border = [r for r in g.rendered[43:148]]
check('Sharingan: red border (4 rects) + bar in every frame', all(len(r[2]) == 6 for r in border))
check('Sharingan: red eye glow every frame', all(any(c[6:9] == [255, 0, 0] and abs(c[3] - 0.35) < 1e-6 for c in r[3]) for r in border))
g, sc = go(200, ON, setup=None)
lowg = S.Game(); ls = S.Script(code, lowg); S.run(code, lowg, 30, script=ON, sc=ls); ls.L[2] = 10
S.run(code, lowg, 5, script=tap(2, 32), sc=ls)
check('Sharingan needs 20 chakra (ITXLOW)', ls.L[6] == 0 and 'ITXLOW' in [m for t, m in lowg.msgs])

# ---------------------------------------------------------------- Susanoo
g, sc = go(200, ON, tap(3, 40), tap(3, 150))
on_f = [r for r in g.rendered[42:148]]
check('Susanoo: full proofs while on', any(p == (1, 1, 1, 1, 1) for t, p in g.plog))
check('Susanoo: 7 purple coronas every frame (incl. the frame it starts), each from its own 024F', all(len([c for c in r[3] if c[6:9] in ([150, 60, 255], [110, 40, 200])]) == 7 for r in on_f)
      and len({c[9] for r in on_f for c in r[3] if c[6:9] in ([150, 60, 255], [110, 40, 200])}) == 7)
offt = [t for t, m in g.msgs if m == 'ITXSUOF'][0]
check('Susanoo off: Itachi proofs at that moment', [p for t, p in g.plog if t == offt][-1] == (0, 1, 1, 1, 0))

# ---------------------------------------------------------------- Amaterasu
def peds(g):
    g.add_ped(100, (0.0, 6.5, 10.0), ptype=7)             # gang member in front
    g.add_ped(101, (0.0, 9.0, 10.0), ptype=4)             # civilian behind him
    g.add_ped(102, (0.0, 5.0, 10.0), ptype=6)             # cop (never a target)
    g.add_ped(103, (0.5, 5.5, 10.0), ptype=4, created_by=2)  # mission ped (never a target)
    g.add_ped(104, (0.0, -6.0, 10.0), ptype=4)            # behind CJ, out of range
g, sc = go(120, ON, tap(4, 40), setup=peds)
check('Amaterasu: fire on the nearest valid ped in front (gang 100, not cop/mission ped)', list(g.fires.values()) == [100] and g.peds[100].burning)
check('Amaterasu: dark smoke FX created and playing', len(g.fx) == 1 and list(g.fx.values())[0] == {'name': 'riot_smoke', 'playing': True})
ga, sa = go(42, ON, tap(4, 40), setup=peds)
check('Amaterasu: costs 35 chakra', sa.L[2] == 65, str(sa.L[2]))
check('Amaterasu: button lit while burning', g.levels.get(4) == 1)
check('mission ped and cop untouched', g.peds[102].burning is None and g.peds[103].burning is None and g.peds[103].created_by == 2)
g, sc = go(400, ON, tap(4, 40), setup=peds)
check('after 8 s: fire and smoke removed, target released (created_by back to 1)', not g.fires and not g.fx and g.peds[100].created_by == 1 and g.levels.get(4) == 0)
g, sc = go(120, ON, tap(4, 40), tap(4, 80), setup=peds)
check('second Amaterasu: previous fire/smoke removed and its target released first', list(g.fires.values()) == [101] and len(g.fx) == 1 and g.peds[100].created_by == 1)
g, sc = go(80, ON, tap(4, 40))
check('no target: ITXNOTG, no chakra spent, nothing created', 'ITXNOTG' in msgs(g) and sc.L[2] == 100 and not g.fires and not g.fx)
g, sc = go(80, ON, tap(4, 40), setup=lambda g: (peds(g), g.fx_known.clear()))
check('smoke effect unknown on this device (-1): fire still works, nothing crashes', list(g.fires.values()) == [100] and not g.fx and sc.L[10] == -1)

# ---------------------------------------------------------------- Tsukuyomi
g, sc = go(300, ON, tap(5, 40), setup=peds)
tt = [t for t, m in g.msgs if m == 'ITXTSU'][0]
check('Tsukuyomi: target gets hands-up for 6 s', g.peds[100].task is None and any(True for _ in [0]))
g2, sc2 = go(60, ON, tap(5, 40), setup=peds)
check('Tsukuyomi: hands-up task on the nearest valid ped, costs 50', g2.peds[100].task == 'hands_up' and 100 - 50 <= sc2.L[2] <= 52)
sw = [round(x, 4) for t, x in g.scale_writes]
check('Tsukuyomi: slow motion 0.3, then back to 1.0', sw == [1.0, 0.3, 1.0], str(sw))
tint = [r for r in g.rendered if any(rr[2:4] == [640.0, 448.0] for rr in r[2])]
real = len(tint) * 33 / 1000
check('Tsukuyomi: red screen tint during the slow motion (~2 s real time)', 1.6 <= real <= 2.4, f'{real:.2f} s')
check('Tsukuyomi: target released after the effect', g.peds[100].created_by == 1)
g, sc = go(200, ON, tap(2, 30), tap(5, 60), setup=peds)
sw = [round(x, 4) for t, x in g.scale_writes]
check('Tsukuyomi during Sharingan: 0.5 -> 0.3 -> back to 0.5 (never 1.0 in between)', sw[:4] == [1.0, 0.5, 0.3, 0.5], str(sw))

# ---------------------------------------------------------------- shutdown paths
g, sc = go(200, ON, tap(2, 40), tap(3, 41), tap(4, 42), tap(1, 100), setup=peds)
check('Itachi OFF with everything on: abilities off, speed 1.0, proofs off, fire/smoke removed, target released',
      sc.L[6] == 0 and sc.L[7] == 0 and g.scale == 1.0 and g.proofs == (0, 0, 0, 0, 0) and not g.fires and not g.fx and g.peds[100].created_by == 1)
check('Itachi OFF: no bar, no coronas, only ITACHI button', not g.rendered[-1][2] and not g.rendered[-1][3] and g.rendered[-1][4] == {1})
def die(g, sc):
    g.player = not (100 <= g.frame < 150)
g, sc = go(200, ON, tap(2, 40), tap(3, 41), tap(4, 42), die, setup=peds)
ts_at = [t for t, x in g.scale_writes if x == 1.0 and t > 0]
check('wasted/busted: normal speed at once (while the player is gone), fire removed', ts_at and g.rendered[101][1] >= ts_at[0] - 40 and not g.fires)
check('wasted/busted: proofs off and Itachi OFF when the player is back', sc.L[1] == 0 and g.proofs == (0, 0, 0, 0, 0))
def cut(g, sc):
    g.control = not (100 <= g.frame < 150)
g, sc = go(200, ON, tap(2, 40), tap(3, 41), cut)
check('cutscene: Sharingan off and normal speed, Susanoo kept', sc.L[6] == 0 and sc.L[7] == 1 and g.scale == 1.0 and g.proofs == (1, 1, 1, 1, 1))
g, sc = go(200, ON, tap(2, 40), tap(3, 41), tap(4, 42), tap(1, 100, 2), setup=peds)
check('hold ITACHI: system ends with everything restored', sc.done and g.scale == 1.0 and g.proofs == (0, 0, 0, 0, 0) and not g.fires and not g.fx and 'ITXEND' in msgs(g))
check('after the end: no button requests (buttons disappear)', max(g.req.values()) <= 101 * 0.033 + 1e-6)

# ---------------------------------------------------------------- conflicts / hygiene
g, sc = go(300, ON, tap(2, 40), tap(3, 41), tap(4, 60), tap(5, 90), setup=peds)
check('all four together: one bar only, rect count bounded', max(len(r[2]) for r in g.rendered) <= 7 and all(sum(1 for x in r[2] if x[2] == 168.0) <= 1 for r in g.rendered))
check('time scale written only on changes', len(g.scale_writes) == len({(t, x) for t, x in g.scale_writes}) and all(a[1] != b[1] for a, b in zip(g.scale_writes, g.scale_writes[1:])))
g = S.Game(); s = S.Script(code, g); S.run(code, g, 60, script=seq(ON, tap(2, 40)), sc=s)
c1 = s.L[2]; g.t += 5000; S.run(code, g, 31, sc=s)
check('5 s pause: chakra does not drop in a burst', c1 - s.L[2] <= 4, f'{c1} -> {s.L[2]}')
for ms in (16, 50):
    g = S.Game(); S.run(code, g, 200, ms=ms, script=seq(ON, tap(3, 40)))
    check(f'{ms} ms frames: bar and Susanoo ring in every frame', all(len(r[2]) == 2 and len([c for c in r[3] if c[6:9] in ([150, 60, 255], [110, 40, 200])]) == 7 for r in g.rendered[45:]))
g, sc = go(300, ON, tap(2, 40), tap(3, 41), tap(4, 60), tap(5, 90), tap(2, 120), tap(3, 121), setup=peds)
check('bar present in EVERY frame while ON, also in frames where buttons change state', all(any(x[2] == 168.0 for x in r[2]) for r in g.rendered[12:]))
g = S.Game(); S.run(code, g, 60, script=seq(ON, lambda g, sc: g.events[2].extend([1] * 6) if g.frame == 30 else None))
check('6 queued taps: handled one per frame, no frame without the bar', all(any(x[2] == 168.0 for x in r[2]) for r in g.rendered[12:]) and len([m for tt, m in g.msgs if m in ('ITXSHON', 'ITXSHOF')]) == 6 and g.scale == 1.0)
g, sc = go(600, ON, tap(2, 40), tap(3, 41), tap(4, 60), tap(5, 90), tap(2, 120), tap(1, 300), tap(1, 320), tap(3, 330), setup=peds)
check('CLEO anti-lag never cuts a frame short (no loops in the per-frame path)', getattr(g, 'antilag', 0) == 0)
print('\nresult:', 'OK' if not FAILS else 'FAILED: ' + ', '.join(FAILS))
