#!/usr/bin/env python3
"""Checks a built CLEO.dylib for the 2.2.21.6 execution-order fix before it is installed.

Follows `script_update` from its entry (fall-through and unconditional branches; the first branch
target of conditional branches that skip error paths is not taken) and records, in execution
order, the first call to the game's original CTheScripts::Process (a `blr` of the pointer loaded
from `targets::script_tick::ORIGINAL`) and the first call to std's Mutex lock (taking the SCRIPTS
lock before CLEO scripts run).

PASS: the original Process is called before the SCRIPTS lock is taken (.6 order).
FAIL: the lock is taken first (.5 and earlier order: CLEO scripts before Process).

usage: check_cleo_order.py CLEO.dylib      (needs llvm-nm and llvm-objdump)
"""
import os, re, subprocess, sys

dylib = sys.argv[1]
nm = subprocess.run([os.environ.get('LLVM_NM', 'llvm-nm'), dylib], capture_output=True, text=True).stdout
def sym(pattern):
    m = re.search(r'^([0-9a-f]+) \S (\S*' + pattern + r'\S*)$', nm, re.M)
    return (int(m.group(1), 16), m.group(2)) if m else (None, None)

start, _ = sym(r'7runtime13script_update')
orig, _ = sym(r'11script_tick8ORIGINAL')
lock_syms = {int(a, 16) for a, n in re.findall(r'^([0-9a-f]+) \S (\S*5Mutex\S*lock\S*)$', nm, re.M)}
if start is None or orig is None:
    print('BAD: script_update or script_tick::ORIGINAL symbol not found'); sys.exit(1)
out = subprocess.run([os.environ.get('LLVM_OBJDUMP', 'llvm-objdump'), '-d', '--no-show-raw-insn', f'--start-address={start:#x}',
                      f'--stop-address={start + 0x800:#x}', dylib], capture_output=True, text=True).stdout
ins = {}
for line in out.splitlines():
    m = re.match(r'\s*([0-9a-f]+):\s+(\S+)\s*([^;<]*)', line)
    if m: ins[int(m.group(1), 16)] = (m.group(2), m.group(3).strip())

events, pc, seen, regs = [], start, set(), {}
while pc in ins and pc not in seen and len(events) < 2:
    seen.add(pc); mn, ops = ins[pc]
    m = re.match(r'(x\d+), 0x([0-9a-f]+)$', ops)
    if mn == 'adrp' and m: regs[m.group(1)] = int(m.group(2), 16)
    m = re.match(r'(x\d+), \[(x\d+), #0x([0-9a-f]+)\]$', ops)
    if mn == 'ldr' and m and m.group(2) in regs:
        addr = regs[m.group(2)] + int(m.group(3), 16)
        regs[m.group(1)] = ('ptr', addr)
    if mn == 'blr' and regs.get(ops) == ('ptr', orig) and 'process' not in [e[0] for e in events]:
        events.append(('process', pc))
    if mn == 'bl':
        dest = int(ops.split()[0], 16)
        if dest in lock_syms and 'lock' not in [e[0] for e in events]:
            events.append(('lock', pc))
    if mn == 'ret': break
    if mn == 'b':
        pc = int(ops.split()[0], 16); continue
    pc += 4

print('script_update at %#x; call order found: %s' % (start, ', '.join(f'{k} at {a:#x}' for k, a in events) or 'none'))
if events and events[0][0] == 'process':
    print('RESULT: PASS - original CTheScripts::Process runs before CLEO scripts (2.2.21.6 order)'); sys.exit(0)
print('RESULT: FAIL - CLEO scripts run before CTheScripts::Process (pre-.6 order) or order not found'); sys.exit(1)
