import os, subprocess, sys, tempfile
sys.path.insert(0, '/home/claude/p2'); import asm
src = open('/home/claude/p2/ItachiP2-Susanoo.txt').read()
M = [
 ('no full proofs while active', '02AB: set_char 0@ proofs 1 1 1 1 1\n000A: 2@ += -2', '02AB: set_char 0@ proofs 0 1 1 1 0\n000A: 2@ += -2'),
 ('no drain', '000A: 2@ += -2', '000A: 2@ += 0'),
 ('no auto-off at 0', '0019:   2@ > 0\n004D: jump_if_false @IT_SU_EMPTY', '0019:   2@ > -1000\n004D: jump_if_false @IT_SU_EMPTY'),
 ('Itachi OFF keeps Susanoo', '02AB: set_char 0@ proofs 0 0 0 0 0\n0006: 12@ = 0\n0006: 1@ = 0\n0050: gosub @IT_TEXT_OFF\n0006: 26@ = 2', '02AB: set_char 0@ proofs 0 0 0 0 0\n0006: 1@ = 0\n0050: gosub @IT_TEXT_OFF\n0006: 26@ = 2'),
 ('death keeps Susanoo', ':IT_FORCE_OFF\n02AB: set_char 0@ proofs 0 0 0 0 0\n0006: 12@ = 0', ':IT_FORCE_OFF\n02AB: set_char 0@ proofs 0 0 0 0 0'),
 ('OFF keeps full proofs', ':IT_SU_OFF\n0006: 12@ = 0\n02AB: set_char 0@ proofs 0 1 1 1 0', ':IT_SU_OFF\n0006: 12@ = 0\n02AB: set_char 0@ proofs 1 1 1 1 1'),
 ('no chakra minimum', '0029:   2@ >= 20', '0029:   2@ >= 0'),
 ('one corona id for the ring (loop-like)', '024F: draw_corona 13@ 14@ 15@ radius 0.9 type 0 flare 0 rgb 150 60 255\n0087: 13@ = 21@\n000B: 13@ += -1.2', '0087: 13@ = 21@\n000B: 13@ += -1.2'),
 ('ring only once per loop (T1 flicker bug)', '0050: gosub @IT_DRAW\n00D6: if 0\n00E1:   touch 0 zone 4 pressed', '00D6: if 0\n00E1:   touch 0 zone 4 pressed'),
 ('drift-prone drain timer', '000A: 31@ += 200\n0085: 22@ = 3@', '0085: 31@ = 3@\n000A: 31@ += 200\n0085: 22@ = 3@'),
 ('no resync after gap', '0019:   22@ > 1000', '0019:   22@ > 1000000'),
 ('Susanoo usable with Itachi OFF', '0039:   1@ == 1\n004D: jump_if_false @IT_SP_UP', '0039:   1@ == 1\n004D: jump_if_false @IT_SPX\n:IT_SPX'),
]
caught = 0
for name, a, b in M:
    assert src.count(a) == 1, (name, src.count(a))
    code, _, _ = asm.assemble(src.replace(a, b))
    f = tempfile.NamedTemporaryFile(suffix='.csi', delete=False); f.write(code); f.close()
    r = subprocess.run([sys.executable, '-I', '/home/claude/p2/test_p2.py', f.name], capture_output=True, text=True); os.unlink(f.name)
    hit = 'result: OK' not in r.stdout; caught += hit
    first = next((l for l in r.stdout.splitlines() if l.startswith('FAIL')), (r.stderr.strip().splitlines() or ['-'])[-1])
    print(('CAUGHT  ' if hit else 'MISSED  ') + f'{name:42s} {first[:100]}')
print(f'\n{caught}/{len(M)} mutations caught')
