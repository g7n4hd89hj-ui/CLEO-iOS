#!/usr/bin/env python3
"""Emulates CLEO iOS 2.6.2~gta2.2.21.8 (and .7 for scripts without 0E03)'s load-time script scan (src/game/scripts/check.rs, commit 774a92e):
commands.bin table (2817 commands) + the three .7 native-button definitions, flow-following disassembly
from offset 0 (follows 0002/004C/004D/0050/0871/0872 local jumps, stops after 0051), then the
scan_bytecode rules (0DD5/0DD6/0DE1-0DF6 NotImpl, 0DD0-0DDB/0DDE AndroidSpecific)."""
import json, struct, sys, os
here = os.path.dirname(os.path.abspath(__file__))
raw = json.load(open(os.path.join(here, 'commands.json')))
C = {int(k, 16): v for k, v in raw.items()}
for o in (0xE00, 0xE01, 0xE02, 0xE03): C.pop(o, None)
assert len(C) == 2817 and not [o for o in C if 0xE00 <= o <= 0xE0F]
C[0xE00] = ['REQUEST_NATIVE_BUTTON', False, [0]]
C[0xE01] = ['GET_NATIVE_BUTTON_EVENT', False, [0, 0]]
C[0xE02] = ['SET_NATIVE_BUTTON_LEVEL', False, [0, 0, 0]]
C[0xE03] = ['SET_NATIVE_BUTTON_LABEL', False, [0, 0, 0, 0, 0]]  # .8 (check.rs c31fd41): value, string, value x3
SZ = {1: 4, 2: 2, 3: 2, 4: 1, 5: 2, 6: 4, 7: 6, 8: 6, 9: 8, 0xA: 2, 0xB: 2, 0xC: 6, 0xD: 6, 0xF: 16, 0x10: 16, 0x11: 6, 0x12: 6}
def scan(b):
    def val(p):
        t = b[p]; p += 1
        if t == 0xE: return p + 1 + b[p], (t, None)
        v = struct.unpack_from('<i', b, p)[0] if t == 1 else None
        return p + SZ[t], (t, v)
    seen, todo, errs, flagged = {}, [0], [], []
    while todo:
        o = todo.pop()
        if o in seen: continue
        if o + 2 > len(b): errs.append(f'offset {o} past end'); continue
        op = struct.unpack_from('<H', b, o)[0] & 0x7FFF
        if op not in C: errs.append(f'{o:#x}: unknown opcode {op:#06x}'); continue
        p, args = o + 2, []
        for _ in C[op][2]: p, a = val(p); args.append(a)
        seen[o] = (op, p)
        if op in (0xDD5, 0xDD6) or 0xDE1 <= op <= 0xDF6 or 0xDD0 <= op <= 0xDDB or op == 0xDDE: flagged.append(f'{op:04X}')
        if op == 0x51: continue
        if op != 2: todo.append(p)
        if op in (2, 0x4C, 0x4D, 0x50, 0x871, 0x872):
            t, v = args[0]
            if t == 1 and v < 0: todo.append(-v)
            else: errs.append(f'{o:#x}: jump target not a local offset')
    return seen, errs, flagged
if __name__ == '__main__':
    for path in sys.argv[1:]:
        b = open(path, 'rb').read(); seen, errs, flagged = scan(b)
        end = max(p for _, p in seen.values())
        print(f'{os.path.basename(path)}: {len(seen)} reachable instructions, decoded to byte {end} of {len(b)}; '
              f'unknown/errors: {errs or "none"}; flagged by CLEO: {flagged or "none"}')
        print('result:', 'OK - CLEO enables it (no ScriptIssue)' if not errs and not flagged and end == len(b) else 'FAIL')
