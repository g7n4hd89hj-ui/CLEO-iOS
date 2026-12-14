#!/usr/bin/env python3
"""Checks every instruction of a compiled .csi against the GTA SA 2.2.21 executable itself,
not against the command database.

For each opcode used, it finds the interpreter's case code (from the opcode jump tables), follows
that code (fall-through and unconditional branches, up to a limit), and records how the case
reads its arguments:
  C<n>  CollectParameters(script, n)          0x1000da8f8  -> n input values
  V     GetPointerToScriptVariable(script, _) 0x1000daf90  -> one variable (output) argument
  S     ReadTextLabelFromScript(script, _, 8) 0x1000da470  -> one 8-byte string argument
  O<n>  StoreParameters(script, n)            0x1000dac28  -> n output variables
It then compares, argument by argument, what the game reads with what the .csi encodes: every
C value may be an immediate or a variable, every V and O argument must be a variable (type 2
or 3), every S argument must be an inline string (type 9), and the totals must be equal. Opcodes CLEO handles itself (00E1 0DDC 0DDD 0DE0 004E) are
checked against CLEO's own code instead (see REPORT.md).

usage: handler_check.py file.csi [...]
"""
import os, re, struct, subprocess, sys
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
from verify_opcodes import G, supported, info
from asm import COMMANDS

COLLECT, VARPTR, TEXT, STORE = 0x1000da8f8, 0x1000daf90, 0x1000da470, 0x1000dac28
# Manually verified where the tracer stops at the first CollectParameters:
# 073E: CollectParameters(5) at 0x1000e355c; loop exit 0x1000e35b8 -> 0x1000e4910
# 'str w23,[ScriptParams]' -> b 0x1000e4e24 'StoreParameters(x19, 1)' (bl 0x1000dac28).
MANUAL = {0x01E5: (['S', 'C3'], 'manual: ReadTextLabel 0x1000f7a98, CollectParameters(3) 0x1000f7ab8, then AddMessageWithNumber 0x1003d62a8 (C6 was the next case)'),
          0x01EC: (['C2'], 'manual: CollectParameters(2) 0x1000f80a4; on 0x1000f80f8, off 0x1000f89bc; exit 0x1000f8998 (C6 was the stack-guard branch 0x1000f8994)'),
          0x073E: (['C5', 'O1'], 'manual: 0x1000e4910 -> StoreParameters 0x1000e4e2c'),
          0x073F: (['C7', 'O1'], 'manual: CollectParameters(7) 0x1000e36a4; loop exit 0x1000e4918 / none 0x1000e4ab8 -> str w20,[ScriptParams] 0x1000e4e20, StoreParameters(1) 0x1000e4e2c')}
CLEO_HANDLED = {0x00E1: ['C2'], 0x0DDC: ['C2'], 0x0DDD: ['V', 'C1'], 0x0DE0: ['V', 'C2'], 0x004E: [],
                # CLEO 2.6.2~gta2.2.21.7 runtime.rs: collect_value_args / read_variable_arg order
                0x0E00: ['C1'], 0x0E01: ['C1', 'V'], 0x0E02: ['C3'],
                0x0E03: ['C1', 'S', 'C3']}  # .8: slot, string key (read by CLEO), r g b

_cache = {}
def disasm(start, length=0x1400):
    key = start
    if key not in _cache:
        out = subprocess.run(['llvm-objdump', '-d', '--no-show-raw-insn', f'--start-address={start:#x}',
                              f'--stop-address={start + length:#x}', G], capture_output=True, text=True).stdout
        ins = {}
        for line in out.splitlines():
            m = re.match(r'\s*([0-9a-f]+):\s+(\S+)\s*(.*)$', line)
            if m:
                ins[int(m.group(1), 16)] = (m.group(2), m.group(3).split(';')[0].strip())
        _cache[key] = ins
    return _cache[key]

def handler_default(op):
    i = 26 if op >= 0xa8c else op // 100
    return info[i][2]

def case_reads(op):
    ok, why = supported(op)
    if not ok:
        return None, why
    target = int(re.search(r'case target (0x[0-9a-f]+)', why).group(1), 16)
    default = handler_default(op)
    ins = disasm(target)
    reads, pc, seen, w1, steps = [], target, set(), None, 0
    while pc in ins and pc not in seen and steps < 400:
        seen.add(pc); steps += 1
        mn, ops = ins[pc]
        m = re.match(r'w1, #0x([0-9a-f]+)$', ops) if mn == 'mov' else None
        if m: w1 = int(m.group(1), 16)
        if mn == 'mov' and ops == 'w1, wzr': w1 = 0
        if mn == 'bl':
            dest = int(re.match(r'0x([0-9a-f]+)', ops).group(1), 16)
            if dest == COLLECT: reads.append(f'C{w1}')
            elif dest == VARPTR: reads.append('V')
            elif dest == TEXT: reads.append('S')
            elif dest == STORE: reads.append(f'O{w1}')
        if mn == 'ret':
            break
        if mn == 'b':
            dest = int(re.match(r'0x([0-9a-f]+)', ops).group(1), 16)
            if dest == default:
                break
            if dest not in ins:
                ins.update(disasm(dest, 0x400))
            pc = dest
            continue
        pc += 4
    return reads, f'case {target:#x}'

def encoded_kinds(code, pos, op):
    """Argument kinds as the .csi encodes them: 'imm', 'var' or 'str'."""
    name, _, params = COMMANDS[op]
    kinds = []
    for p in params:
        if p[2] or p[0] == 'End':
            continue
        t = code[pos]; pos += 1
        pos += code[pos] + 1 if t == 0x0E else {1: 4, 2: 2, 3: 2, 4: 1, 5: 2, 6: 4, 9: 8}[t]
        kinds.append('var' if t in (2, 3) else 'str' if t in (9, 0x0E) else 'imm')
    return kinds, pos, name

def expected_kinds(reads):
    out = []
    for r in reads:
        if r[0] == 'C': out += ['any'] * int(r[1:])
        elif r[0] == 'O': out += ['var'] * int(r[1:])
        elif r == 'V': out.append('var')
        elif r == 'S': out.append('str')
    return out

def compatible(want, got):
    return want == got or (want == 'any' and got in ('imm', 'var'))

def check(path):
    code = open(path, 'rb').read()
    pos, problems, seen = 0, [], {}
    while pos < len(code):
        start = pos
        op = struct.unpack_from('<H', code, pos)[0] & 0x7FFF; pos += 2
        got, pos, name = encoded_kinds(code, pos, op)
        if op in CLEO_HANDLED:
            reads, src = CLEO_HANDLED[op], 'CLEO runtime.rs'
        elif op in MANUAL:
            reads, src = MANUAL[op]
        else:
            reads, src = case_reads(op)
            if reads is None:
                problems.append(f'{start:5d} {op:04X} {name}: NOT SUPPORTED ({src})'); continue
        want = expected_kinds(reads)
        ok = len(want) == len(got) and all(compatible(w, g) for w, g in zip(want, got))
        line = f'{op:04X} {name:<38} game reads [{" ".join(reads) or "-"}] ({src})'
        if not ok:
            problems.append(f'{start:5d} MISMATCH {line}; csi args {got}')
        seen.setdefault(op, line)
    return seen, problems

if __name__ == '__main__':
    bad = 0
    for p in sys.argv[1:]:
        seen, problems = check(p)
        print(f'== {os.path.basename(p)}: {len(seen)} distinct opcodes')
        for op in sorted(seen):
            print('   ' + seen[op])
        for pr in problems:
            print('  !! ' + pr)
        bad += len(problems)
        print(f'   result: {"OK" if not problems else str(len(problems)) + " problem(s)"}')
    sys.exit(1 if bad else 0)
