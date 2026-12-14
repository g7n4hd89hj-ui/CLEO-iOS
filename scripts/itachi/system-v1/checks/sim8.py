#!/usr/bin/env python3
"""Frame-accurate model of CLEO iOS 2.6.2~gta2.2.21.8 (c31fd41) running ItachiSystem, with a mocked
game world. SIMULATION ONLY: it checks the script's logic and timing, not GTA's real behaviour.

Per frame: CTheScripts::Process clears script rectangles (use_text_commands != 0) and coronas are
registered per frame; then CLEO runs the script until update_once() returns true:
  * 0001 wait / 004E end, and CLEO-run 004E 0DDC 0DDD 00E1 0DE0 end the frame (as in .7);
  * .8: 0E00-0E03 do NOT end the frame (runtime.rs c31fd41); .7 mode: they do;
  * anti-lag: stop after a backwards jump to an offset seen 5 times in this update.
Game time advances by frame_ms x time scale (015D writes CTimer's scale, 0x100741a30).
Buttons: a slot is shown while requested within 0.25 s; 0E01 -1 = 2 on .8, 0 on .7.
Peds (073F, 0x1000e369c): closest within radius, created_by == 1, alive, on foot, type allowed
(civ 4-5, gang 7-15, criminal 20/22); the found ped becomes created_by 2. 01C2: back to 1.
"""
import math, struct

class Ped:
    def __init__(s, h, pos, ptype=4, created_by=1, alive=True, in_car=False):
        s.h, s.pos, s.ptype, s.created_by, s.alive, s.in_car = h, list(pos), ptype, created_by, alive, in_car
        s.task = None; s.task_until = 0; s.burning = None

class Game:
    def __init__(s, version=8):
        s.version = version
        s.t = 0; s.frame = 0; s.scale = 1.0; s.scale_writes = []
        s.text_flag = 0; s.rects = []; s.coronas = []; s.rendered = []
        s.player = True; s.control = True; s.in_car = False
        s.cj = [0.0, 0.0, 10.0]; s.heading_y = 1.0          # CJ looks along +y
        s.proofs = None; s.plog = []; s.msgs = []; s.fading = False; s.fades = []
        s.peds = {}; s.fires = {}; s.next_fire = 1; s.fx = {}; s.next_fx = 1; s.fx_known = {'riot_smoke'}
        s.req = {}; s.events = {i: [] for i in range(8)}; s.labels = {}; s.levels = {}; s.level_writes = []
        s.reads = 0; s.wall = 0.0
    def add_ped(s, *a, **k): p = Ped(*a, **k); s.peds[p.h] = p; return p
    def process(s):
        if s.text_flag:
            s.rects = []
            if s.text_flag == 1: s.text_flag = 0
        s.coronas = []
    def shown(s, slot): return slot in s.req and s.wall - s.req[slot] <= 0.25 + 1e-9

YIELD7 = {0x004E, 0x0DDC, 0x0DDD, 0x00E1, 0x0DE0, 0x0E00, 0x0E01, 0x0E02, 0x0E03}
YIELD8 = {0x004E, 0x0DDC, 0x0DDD, 0x00E1, 0x0DE0}

class Script:
    def __init__(s, code, g):
        s.code, s.g = code, g; s.ip = 0; s.L = [0] * 32; s.stack = []; s.wake = 0; s.done = False
        s.cond = False; s.need = 1; s.mode = 'and'; s.cl = []
        s.yields = YIELD8 if g.version == 8 else YIELD7
    def arg(s):
        c = s.code; t = c[s.ip]; s.ip += 1
        if t == 1: v = struct.unpack_from('<i', c, s.ip)[0]; s.ip += 4; return v
        if t == 3:
            v = struct.unpack_from('<H', c, s.ip)[0]; s.ip += 2
            assert v < 32, f'{v}@: 32@/33@ are the game timers'; return ('L', v)
        if t == 4: v = struct.unpack_from('<b', c, s.ip)[0]; s.ip += 1; return v
        if t == 5: v = struct.unpack_from('<h', c, s.ip)[0]; s.ip += 2; return v
        if t == 6: v = struct.unpack_from('<f', c, s.ip)[0]; s.ip += 4; return v
        if t == 9: v = c[s.ip:s.ip + 8].rstrip(b'\0').decode(); s.ip += 8; return v
        if t == 0x0E: n = c[s.ip]; v = c[s.ip + 1:s.ip + 1 + n].decode(); s.ip += 1 + n; return v
        raise RuntimeError(f'type {t}')
    def v(s, a): return s.L[a[1]] if isinstance(a, tuple) else a
    def set(s, a, x): assert isinstance(a, tuple), 'output must be a variable'; s.L[a[1]] = x
    @staticmethod
    def f(x): return struct.unpack('<f', struct.pack('<f', x))[0]
    def ped(s, h):
        p = s.g.peds.get(h)
        if p is None: raise RuntimeError(f't={s.g.t}: ped command on invalid handle {h} (game would crash)')
        return p

    def update(s):
        g = s.g
        if s.done or s.wake > g.t: return
        seen = {}; prev = 0
        for _ in range(200000):
            off = s.ip; back = off < prev; prev = off
            seen[off] = seen.get(off, 0) + 1
            if seen[off] >= 5 and back:
                g.antilag = getattr(g, 'antilag', 0) + 1; return
            if s.once(): return
        raise RuntimeError('no wait')

    def once(s):
        g = s.g; a = s.arg; v = s.v; f = s.f
        word = struct.unpack_from('<H', s.code, s.ip)[0]; s.ip += 2
        op, neg = word & 0x7FFF, bool(word & 0x8000)
        def cond(r):
            r = (not r) if neg else r; s.cl.append(r)
            if len(s.cl) == s.need:
                s.cond = all(s.cl) if (s.need == 1 or s.mode == 'and') else any(s.cl)
        y = op in s.yields
        if op == 0x0001: s.wake = g.t + v(a()); return True
        if op == 0x004E: s.done = True; return True
        if op == 0x00D6:
            n = a(); s.cl = []
            if n == 0: s.need = 1
            elif 1 <= n <= 7: s.need, s.mode = n + 1, 'and'
            elif 21 <= n <= 27: s.need, s.mode = n - 19, 'or'
            return False
        if op == 0x004D:
            off = a()
            if not s.cond: s.ip = -off
            return False
        if op == 0x0002: s.ip = -a(); return False
        if op == 0x0050: off = a(); s.stack.append(s.ip); s.ip = -off; return False
        if op == 0x0051: s.ip = s.stack.pop(); return False
        if op in (0x0006, 0x0007): d, x = a(), a(); s.set(d, x if op == 6 else f(x)); return False
        if op in (0x0085, 0x0087): d, x = a(), a(); s.set(d, v(x)); return False
        if op in (0x000A, 0x000B): d, x = a(), a(); s.set(d, v(d) + x); return False
        if op == 0x0062: d, x = a(), a(); s.set(d, v(d) - v(x)); return False
        if op == 0x0013: d, x = a(), a(); s.set(d, f(v(d) * x)); return False
        if op == 0x0017: d, x = a(), a(); s.set(d, f(v(d) / x)); return False
        if op == 0x0093: d, x = a(), a(); s.set(d, f(float(v(x)))); return False
        if op == 0x0019: x, yv = a(), a(); cond(v(x) > yv); return False
        if op == 0x001D: x, yv = a(), a(); cond(v(x) > v(yv)); return False
        if op == 0x0029: x, yv = a(), a(); cond(v(x) >= yv); return False
        if op == 0x002D: x, yv = a(), a(); cond(v(x) >= v(yv)); return False
        if op == 0x0039: x, yv = a(), a(); cond(v(x) == yv); return False
        if op == 0x003B: x, yv = a(), a(); cond(v(x) == v(yv)); return False
        if op == 0x0045: x, yv = a(), a(); cond(v(x) == v(yv)); return False
        if op == 0x01BD: s.set(a(), g.t); return False
        if op == 0x0256: a(); cond(g.player); return False
        if op == 0x01F5: a(); s.set(a(), 1); return False
        if op == 0x09E7: a(); cond(g.control); return False
        if op == 0x00DF: assert v(a()) == 1; cond(g.in_car); return False
        if op == 0x03E5: g.msgs.append((g.t, a())); return False
        if op == 0x02AB:
            c = v(a()); assert c == 1, 'proofs only on the player'
            g.proofs = tuple(v(a()) for _ in range(5)); g.plog.append((g.t, g.proofs)); return False
        if op == 0x0003: a(); return False
        if op == 0x016B: cond(g.fading); return False
        if op == 0x0169: g.fades.append(('colour', a(), a(), a())); return False
        if op == 0x016A: g.fades.append(('fade', a(), a())); return False
        if op == 0x00A0:
            h = v(a()); pos = g.cj if h == 1 else s.ped(h).pos
            for k in range(3): s.set(a(), f(pos[k]))
            return False
        if op == 0x04C4:
            h = v(a()); assert h == 1; ox, oy, oz = a(), a(), a()
            s.set(a(), f(g.cj[0] + ox)); s.set(a(), f(g.cj[1] + oy * g.heading_y)); s.set(a(), f(g.cj[2] + oz)); return False
        if op == 0x073F:
            x, yy, z, r = v(a()), v(a()), v(a()), v(a()); civ, gang, crim = v(a()), v(a()), v(a()); out = a()
            best, bd = -1, 9999.9
            for p in g.peds.values():
                ok_type = (p.ptype in (4, 5) and civ) or (7 <= p.ptype <= 15 and gang) or (p.ptype in (20, 22) and crim)
                if p.created_by != 1 or not p.alive or p.in_car or not ok_type: continue
                d = math.dist((x, yy, z), p.pos)
                if d < r and d < bd: best, bd = p.h, d
            if best != -1: g.peds[best].created_by = 2
            s.set(out, best); return False
        if op == 0x0326:
            p = s.ped(v(a())); h = g.next_fire; g.next_fire += 1; g.fires[h] = p.h; p.burning = h
            s.set(a(), h); return False
        if op == 0x02D1:
            h = v(a()); g.fires.pop(h, None); return False
        if op == 0x064B:
            name = a(); x, yy, z, typ = v(a()), v(a()), v(a()), v(a()); out = a()
            if name in g.fx_known:
                h = g.next_fx; g.next_fx += 1; g.fx[h] = {'name': name, 'playing': False}; s.set(out, h)
            else: s.set(out, -1)
            return False
        if op == 0x064C:
            h = v(a())
            if h in g.fx: g.fx[h]['playing'] = True
            return False
        if op == 0x0650: h = v(a()); g.fx.pop(h, None); return False
        if op == 0x05C4:
            p = s.ped(v(a())); ms = v(a()); p.task = 'hands_up'; p.task_until = g.t + ms; return False
        if op == 0x01C2:
            h = v(a()); p = g.peds.get(h)
            if p is not None and p.created_by == 2: p.created_by = 1
            return False
        if op == 0x015D: x = v(a()); g.scale = x; g.scale_writes.append((g.t, x)); return False
        if op == 0x03F0: g.text_flag = 2 if v(a()) else 1; return False
        if op == 0x038E: vals = [v(a()) for _ in range(8)]; g.rects.append(vals); return False
        if op == 0x024F:
            at = s.ip - 2; vals = [v(a()) for _ in range(9)]; g.coronas.append(vals + [at]); return False
        if op == 0x0E00:
            slot = v(a())
            if g.version == 8 and 0 <= slot <= 7: g.req[slot] = g.wall
            return y
        if op == 0x0E01:
            slot = v(a()); out = a(); g.reads += 1
            if slot == -1: s.set(out, 2 if g.version == 8 else 0)
            elif g.version == 8 and 0 <= slot <= 7 and g.events[slot]: s.set(out, g.events[slot].pop(0))
            else: s.set(out, 0)
            return y
        if op == 0x0E02:
            slot, lv, act = v(a()), v(a()), v(a())
            if g.version == 8: g.levels[slot] = act; g.level_writes.append((g.t, slot, act))
            return y
        if op == 0x0E03:
            slot = v(a()); key = a(); r, gg, b = v(a()), v(a()), v(a())
            if g.version == 8: g.labels[slot] = (key, r, gg, b)
            return y
        raise RuntimeError(f'unhandled opcode {op:04X} at {s.ip - 2}')

def run(code, g, frames, ms=33, script=lambda g, sc: None, sc=None):
    sc = sc or Script(code, g)
    for _ in range(frames):
        script(g, sc)
        g.process()
        for p in g.peds.values():
            if p.task and g.t >= p.task_until: p.task = None
        sc.update()
        g.rendered.append((g.frame, g.t, list(g.rects), list(g.coronas), {k for k in range(8) if g.shown(k)}))
        g.frame += 1; g.wall += ms / 1000; g.t += int(round(ms * g.scale))
    return sc
