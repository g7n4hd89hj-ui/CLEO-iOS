import os, subprocess, sys, tempfile
sys.path.insert(0, '/home/claude/isys'); import asm
src = open('/home/claude/isys/ItachiSystem.txt').read()
M = [
 ('runs on .7', '0039:   24@ == 2\n004D: jump_if_false @IS_NEED8', '0039:   24@ == 24@\n004D: jump_if_false @IS_NEED8'),
 ('time scale not restored on Sharingan off', '0007: 30@ = 1.0', '0007: 30@ = 0.5'),
 ('Sharingan survives Itachi OFF', ':IS_ABILITIES_OFF\n0006: 6@ = 0', ':IS_ABILITIES_OFF\n0006: 6@ = 6@'),
 ('Susanoo no full proofs', '02AB: set_char 0@ proofs 1 1 1 1 1', '02AB: set_char 0@ proofs 0 1 1 1 0'),
 ('no drain for Susanoo', '000A: 24@ += 2', '000A: 24@ += 0'),
 ('no auto-off at 0', '0019:   2@ > 0\n004D: jump_if_false @IS_T_EMPTY', '0019:   2@ > -999\n004D: jump_if_false @IS_T_EMPTY'),
 ('fire not removed on Itachi OFF', ':IS_AC_FIRE\n02D1: remove_script_fire 8@', ':IS_AC_FIRE\n0006: 24@ = 0'),
 ('target never released', ':IS_AC_REL\n01C2: mark_char_as_no_longer_needed 18@', ':IS_AC_REL\n0006: 24@ = 0'),
 ('Tsukuyomi target never released', ':IS_TR_GO\n01C2: mark_char_as_no_longer_needed 13@', ':IS_TR_GO\n0006: 24@ = 0'),
 ('gang members not targetable', 'radius 7.0 civ 1 gang 1 criminal 1', 'radius 7.0 civ 1 gang 0 criminal 1'),
 ('no cost for Amaterasu', '0006: 24@ = 35', '0006: 24@ = 0'),
 ('no slowmo off in cutscene', ':IS_NO_CONTROL\n0050: gosub @IS_SLOWMO_OFF', ':IS_NO_CONTROL\n0006: 24@ = 0'),
 ('death keeps abilities', ':IS_NP_TS\n0050: gosub @IS_ABILITIES_OFF', ':IS_NP_TS\n0006: 24@ = 0'),
 ('ability buttons shown while OFF', '0039:   1@ == 1\n004D: jump_if_false @IS_B_DONE\n0E00: request_native_button 2', '0039:   1@ == 1\n004D: jump_if_false @IS_BXX\n:IS_BXX\n0E00: request_native_button 2'),
 ('hold ITACHI ignored', '0039:   24@ == 2\n004D: jump_if_false @IS_B_ABIL\n0002: jump @IS_END', '0039:   24@ == 2\n004D: jump_if_false @IS_B_ABIL\n0002: jump @IS_B_ABIL'),
 ('chakra drops in a burst after pause', '0019:   24@ > 1000', '0019:   24@ > 100000'),
 ('Tsukuyomi slow motion never ends', '000A: 11@ += 600', '000A: 11@ += 600000'),
]
caught = 0
for name, a, b in M:
    assert src.count(a) == 1, (name, src.count(a))
    code, _, _ = asm.assemble(src.replace(a, b))
    f = tempfile.NamedTemporaryFile(suffix='.csi', delete=False); f.write(code); f.close()
    r = subprocess.run([sys.executable, '-I', '/home/claude/isys/test_system.py', f.name], capture_output=True, text=True); os.unlink(f.name)
    hit = 'result: OK' not in r.stdout; caught += hit
    first = next((l for l in r.stdout.splitlines() if l.startswith('FAIL')), (r.stderr.strip().splitlines() or ['-'])[-1])
    print(('CAUGHT  ' if hit else 'MISSED  ') + f'{name:52s} {first[:90]}')
print(f'\n{caught}/{len(M)} mutations caught')
