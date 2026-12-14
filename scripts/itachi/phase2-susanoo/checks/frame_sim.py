#!/usr/bin/env python3
"""Frame-accurate model of how CLEO iOS 2.6.2~gta2.2.21.7 runs a script (commit 774a92e), used to
measure in which rendered frames a script's rectangles exist. SIMULATION, not a device test.

Per game frame, in the order the 2.2.21 game + CLEO .7 use:
  1. CTheScripts::Process (0x1000dc3b4): if use_text_commands (0x1007239fe) != 0, every script
     rectangle is cleared (type = 0, count = 0); a value of 1 is then reset to 0.
  2. CLEO update_all (runtime.rs script_update, after the original): if wakeup_time <= game time,
     the script runs from where it stopped until update_once() returns true:
       - game opcodes: the handler's return value (0001 wait and 004E return 1)
       - every opcode CLEO handles itself (update_override: 004E 0DDC 0DDD 00E1 0DE0 0E00 0E01 0E02)
         returns true -> the script stops for this frame after that one opcode
       - anti-lag (default BreakMode::Break): stop after a backwards jump to an offset seen 5 times
  3. Render: DrawScriptSpritesAndRectangles (0x1000db164) draws every slot whose type != 0.
03F0 v: flag = 2 if v else 1 (0x100104868). 038E appends a type-3 slot (0x1000fe21c)."""
import struct

CLEO_OPS = {0x004E, 0x0DDC, 0x0DDD, 0x00E1, 0x0DE0, 0x0E00, 0x0E01, 0x0E02}

class Game:
    def __init__(s):
        s.t = 0; s.frame = 0; s.text_flag = 0; s.rects = []; s.coronas = []
        s.zones = set(); s.player = True; s.control = True; s.in_car = False
        s.fading = False; s.msgs = []; s.proofs = None; s.rendered = []   # (frame, rects, coronas)
        s.mutex = {}; s.events = []; s.requests = []; s.labels = []; s.gas = False; s.brake = False
        s.speed = 0.0
    def process(s):
        if s.text_flag:
            s.rects = []
            if s.text_flag == 1: s.text_flag = 0
        s.coronas = []                       # coronas are registered per frame as well

class Script:
    def __init__(s, code, g):
        s.code, s.g = code, g; s.ip = 0; s.L = [0] * 34; s.stack = []; s.wake = 0; s.done = False
        s.cond = False; s.need = 1; s.mode = 'and'; s.cl = []; s.not_flag = False
    def arg(s):
        c = s.code; t = c[s.ip]; s.ip += 1
        if t == 1: v = struct.unpack_from('<i', c, s.ip)[0]; s.ip += 4; return v
        if t == 3: v = struct.unpack_from('<H', c, s.ip)[0]; s.ip += 2; return ('L', v)
        if t == 4: v = struct.unpack_from('<b', c, s.ip)[0]; s.ip += 1; return v
        if t == 5: v = struct.unpack_from('<h', c, s.ip)[0]; s.ip += 2; return v
        if t == 6: v = struct.unpack_from('<f', c, s.ip)[0]; s.ip += 4; return v
        if t == 9: v = c[s.ip:s.ip + 8].rstrip(b'\0').decode(); s.ip += 8; return v
        raise RuntimeError(f'type {t}')
    def v(s, a): return s.L[a[1]] if isinstance(a, tuple) else a
    def set(s, a, x): s.L[a[1]] = x
    @staticmethod
    def f(x): return struct.unpack('<f', struct.pack('<f', x))[0]

    def update(s):
        """One CLEO update_all() call for this script (anti-lag mode, the default)."""
        g = s.g
        if s.done or s.wake > g.t: return
        seen = {}; prev = 0
        while True:
            off = s.ip; back = off < prev; prev = off
            seen[off] = seen.get(off, 0) + 1
            if seen[off] >= 5 and back: return                    # anti-lag break
            if s.once(): return

    def once(s):
        g = s.g; a = s.arg; v = s.v; f = s.f
        word = struct.unpack_from('<H', s.code, s.ip)[0]; s.ip += 2
        op, neg = word & 0x7FFF, bool(word & 0x8000)
        def cond(r):
            r = (not r) if neg else r; s.cl.append(r)
            if len(s.cl) == s.need:
                s.cond = all(s.cl) if (s.need == 1 or s.mode == 'and') else any(s.cl)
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
        if op in (0x0006, 0x0007): d, x = a(), a(); s.set(d, x); return False
        if op in (0x0085, 0x0087): d, x = a(), a(); s.set(d, v(x)); return False
        if op in (0x000A, 0x000B): d, x = a(), a(); s.set(d, v(d) + x); return False
        if op == 0x0062: d, x = a(), a(); s.set(d, v(d) - v(x)); return False
        if op == 0x0013: d, x = a(), a(); s.set(d, f(v(d) * x)); return False
        if op == 0x0017: d, x = a(), a(); s.set(d, f(v(d) / x)); return False
        if op == 0x0093: d, x = a(), a(); s.set(d, f(float(v(x)))); return False
        if op == 0x0019: x, y = a(), a(); cond(v(x) > y); return False
        if op == 0x001D: x, y = a(), a(); cond(v(x) > v(y)); return False
        if op == 0x002D: x, y = a(), a(); cond(v(x) >= v(y)); return False
        if op == 0x0039: x, y = a(), a(); cond(v(x) == y); return False
        if op == 0x0029: x, y = a(), a(); cond(v(x) >= y); return False
        if op == 0x003B: x, y = a(), a(); cond(v(x) == v(y)); return False
        if op == 0x01BD: s.set(a(), g.t); return False
        if op == 0x0256: a(); cond(g.player); return False
        if op == 0x01F5: a(); s.set(a(), 1); return False
        if op == 0x09E7: a(); cond(g.control); return False
        if op == 0x00DF: a(); cond(g.in_car); return False
        if op == 0x03E5: g.msgs.append((g.t, a())); return False
        if op == 0x02AB: c = a(); g.proofs = tuple(v(a()) for _ in range(5)); g.__dict__.setdefault('plog', []).append((g.t, g.proofs)); return False
        if op == 0x0003: a(); return False
        if op == 0x016B: cond(g.fading); return False
        if op == 0x0169: a(); a(); a(); return False
        if op == 0x016A: a(); a(); return False
        if op == 0x00A0: a(); [s.set(a(), 0.0) for _ in range(3)]; return False
        if op == 0x024F:
            at = s.ip - 2; vals = [v(a()) for _ in range(9)]; g.coronas.append(vals + [at]); return False
        if op == 0x03F0: g.text_flag = 2 if v(a()) else 1; return False
        if op == 0x038E:
            vals = [v(a()) for _ in range(8)]; g.rects.append(vals); return False
        if op == 0x00E1:
            pad, zone = v(a()), v(a()); cond(zone in g.zones); return True      # CLEO opcode: stops
        raise RuntimeError(f'unhandled opcode {op:04X} at {s.ip - 2}')

def run(code, g, frames, ms_per_frame=33, script=lambda g, sc: None):
    sc = Script(code, g)
    for _ in range(frames):
        script(g, sc)
        g.process()
        sc.update()
        g.rendered.append((g.frame, list(g.rects), list(g.coronas)))
        g.frame += 1; g.t += ms_per_frame
    return sc
