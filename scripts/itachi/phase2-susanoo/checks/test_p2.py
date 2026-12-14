#!/usr/bin/env python3
"""ItachiP2-Susanoo: frame-accurate simulation (CLEO .7 scheduling model, frame_sim.py). NOT an iPad test."""
import sys; sys.path.insert(0, '/home/claude/p2')
import frame_sim as F
code = open(sys.argv[1] if len(sys.argv) > 1 else '/home/claude/p2/ItachiP2-Susanoo.csi', 'rb').read()
FAILS = []
def check(n, ok, info=''):
    print(('PASS ' if ok else 'FAIL ') + n + (f'   [{info}]' if info else '')); (None if ok else FAILS.append(n))
def hold(zs, a, b):
    def f(g, sc):
        if a <= g.frame < b: g.zones |= set(zs)
    return f
def seq(*fs):
    def s(g, sc):
        g.zones = set()
        for f in fs: f(g, sc)
    return s
def go(frames, *fs, extra=None):
    g = F.Game(); g.proof_log = []
    def sc(g, scr):
        seq(*fs)(g, scr)
        if extra: extra(g, scr)
    old = F.Game.process
    scr = F.run(code, g, frames, script=sc); return g, scr
def msgs(g): return [m for t, m in g.msgs]
def frame_of(g, key): return [t // 33 for t, m in g.msgs if m == key]
PURPLE = lambda c: c[6:9] in ([150, 60, 255], [110, 40, 200])
ITON = hold([1, 7], 30, 110)               # Itachi ON (1.5 s hold)
SU = lambda a: hold([4, 7], a, a + 30)     # Susanoo gesture (0.6 s hold)

# start / Itachi ON
g, s = go(200, ITON)
check('start: ISURDY, then Itachi ON with ISUITON, Itachi proofs (fire, explosion, collision)', msgs(g) == ['ISURDY', 'ISUITON'] and g.proofs == (0, 1, 1, 1, 0) and s.L[12] == 0)
g, s = go(200, SU(40))
check('Susanoo gesture while Itachi is OFF: nothing happens', msgs(g) == ['ISURDY'] and s.L[12] == 0 and g.proofs is None)

# Susanoo ON
g, s = go(400, ITON, SU(150))
on = frame_of(g, 'ISUON')
check('Susanoo ON: message, full proofs (bullet, fire, explosion, collision, melee)', on and g.proofs == (1, 1, 1, 1, 1) and s.L[12] == 1)
ring = [[c for c in cs if PURPLE(c)] for f, r, cs in g.rendered if f > on[0] + 1]
check('ring drawn in EVERY frame while active: 7 purple coronas per frame', ring and all(len(x) == 7 for x in ring), f'{len(ring)} frames')
ids = {c[9] for x in ring for c in x}
check('each corona comes from its own 024F instruction (own corona id)', len(ids) == 7)
check('bar still drawn in every frame (2 rectangles), never stacked', all(len(r) == 2 for f, r, cs in g.rendered if f > 120))
check('at most 8 coronas per frame (ring + red glow)', max(len(cs) for f, r, cs in g.rendered) <= 8)

# drain
g, s = go(700, ITON, SU(150))
on = frame_of(g, 'ISUON')[0]
def chakra_at(fr):
    g2, s2 = go(fr, ITON, SU(150)); return s2.L[2]
c1, c2 = chakra_at(on + 31), chakra_at(on + 61)
check('chakra drains ~10 per second while active (no regeneration)', 8 <= c1 - c2 <= 12, f'{c1} -> {c2} in 1 s')
emp = frame_of(g, 'ISUEMP')
check('at 0 chakra Susanoo switches off by itself (ISUEMP), ~10 s after ON', emp and 280 <= (emp[0] - on) <= 330 and s.L[12] == 0 and s.L[2] >= 0, f'{(emp[0]-on)*33/1000 if emp else None:.1f} s')
check('after auto-off: back to Itachi proofs, ring gone', g.proofs == (0, 1, 1, 1, 0) and all(not [c for c in cs if PURPLE(c)] for f, r, cs in g.rendered if f > emp[0] + 2))
g3, s3 = go(emp[0] + 30 + 1, ITON, SU(150)); g4, s4 = go(emp[0] + 90, ITON, SU(150))
check('regeneration resumes after the 1 s pause', s3.L[2] <= 1 and s4.L[2] > s3.L[2], f'{s3.L[2]} -> {s4.L[2]}')

# off by gesture
g, s = go(500, ITON, SU(150), SU(300))
check('same gesture again: Susanoo OFF (ISUOFF), Itachi proofs back, ring gone', 'ISUOFF' in msgs(g) and s.L[12] == 0 and g.proofs == (0, 1, 1, 1, 0)
      and all(not [c for c in cs if PURPLE(c)] for f, r, cs in g.rendered if f > frame_of(g, 'ISUOFF')[0] + 1))
offt = [tt for tt, m in g.msgs if m == 'ISUOFF'][0]
first = [pp for tt, pp in g.plog if tt >= offt][0]
check('at the moment of OFF the proofs are set back at once (not 0.2 s later)', first == (0, 1, 1, 1, 0), str(first))
check('one hold = one switch (no on/off repeat while held)', msgs(g).count('ISUON') == 1 and msgs(g).count('ISUOFF') == 1)

# low chakra
g0, _ = go(800, ITON, SU(150)); e = frame_of(g0, 'ISUEMP')[0]
g, s = go(e + 120, ITON, SU(150), SU(e + 20))
check('right after chakra ran out (<20): ISULOW, Susanoo stays off', msgs(g)[-1] == 'ISULOW' and s.L[12] == 0 and s.L[2] < 20, f'{msgs(g)}, chakra {s.L[2]}')

# Itachi OFF while Susanoo on
g, s = go(500, ITON, SU(150), hold([1, 7], 250, 330))
check('Itachi OFF while Susanoo is on: ALL proofs off, Susanoo off, no ring/bar', 'ITCOFF' in msgs(g) and g.proofs == (0, 0, 0, 0, 0) and s.L[12] == 0
      and all(not cs and not r for f, r, cs in g.rendered if f > 345))

# wasted / busted while Susanoo on
def die(g, sc):
    g.player = not (250 <= g.frame < 280)
g, s = go(400, ITON, SU(150), extra=die)
check('wasted/busted while Susanoo is on: all proofs off when the player is back, Susanoo off', g.proofs == (0, 0, 0, 0, 0) and s.L[12] == 0 and s.L[1] == 0)

# in a car: no gesture, effect continues
def car(g, sc): g.in_car = g.frame >= 200
g, s = go(300, ITON, SU(150), extra=car)
check('in a car: Susanoo keeps working (proofs, ring); touches are not read', s.L[12] == 1 and g.proofs == (1, 1, 1, 1, 1))
g, s = go(400, ITON, SU(250), extra=car)
check('in a car the Susanoo gesture does nothing (VehicleControl zones stay free)', s.L[12] == 0 and 'ISUON' not in msgs(g))

# cutscene: bar hides, ring stays (like the red glow)
def cut(g, sc): g.control = not (250 <= g.frame < 280)
g, s = go(320, ITON, SU(150), extra=cut)
check('cutscene / no control: bar hidden, Susanoo protection kept', all(not r for f, r, cs in g.rendered if 252 <= f < 280) and g.proofs == (1, 1, 1, 1, 1))

# exit only while off
g, s = go(600, ITON, SU(150), hold([1, 4], 200, 320))
check('exit gesture ignored while Itachi is ON', 'ITCEND' not in msgs(g) and not s.done)
g, s = go(700, ITON, SU(150), hold([1, 7], 250, 330), hold([1, 4], 400, 520))
check('Itachi OFF then exit: script ends with all proofs off', s.done and g.proofs == (0, 0, 0, 0, 0) and msgs(g)[-1] == 'ITCEND')
for ms in (16, 50):
    g = F.Game()
    F.run(code, g, 600, ms_per_frame=ms, script=seq(hold([1, 7], 10, 10 + 2200 // ms), hold([4, 7], 10 + 2400 // ms, 10 + 3400 // ms)))
    on = [t // ms for t, m in g.msgs if m == 'ISUON']
    ring = [[c for c in cs if PURPLE(c)] for f, r, cs in g.rendered if on and on[0] + 2 < f < on[0] + 100]
    check(f'{ms} ms frames: Susanoo on, ring in every frame', on and ring and all(len(x) == 7 for x in ring))
# long gap (pause / CLEO menu): no burst drain
snap = {}
def gap(g, sc):
    if g.frame == 250: snap['before'] = sc.L[2]; g.t += 5000
    if g.frame == 311: snap['after'] = sc.L[2]
g, s = go(320, ITON, SU(150), extra=gap)
check('after a 5 s gap the drain resyncs: about 20 chakra in the next 2 s, no catch-up', snap['before'] - snap['after'] <= 24, f"{snap['before']} -> {snap['after']}")
print('\nresult:', 'OK' if not FAILS else 'FAILED: ' + ', '.join(FAILS))
