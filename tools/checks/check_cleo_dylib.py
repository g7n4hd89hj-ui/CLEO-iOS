#!/usr/bin/env python3
"""Checks a built CLEO.dylib for the 2.2.21.5 script-pointer fix before it is installed.

Passes only if:
  1. CleoScript::update_once reads the script's instruction pointer at [x0+0x20], so x0 (the
     CleoScript*) is also a valid CRunningScript* (game_script at offset 0), and
  2. the path for opcode 0x00E1 calls the game's CollectParameters (slide + 0x1000da8f8) with
     x0 still equal to the update_once argument or to it plus the game_script offset (0).
On 2.2.21.4 and earlier, check 1 fails: the pointer is read at [x0+0x68] (game_script at +0x48).

usage: check_cleo_dylib.py CLEO.dylib      (needs llvm-nm and llvm-objdump)
"""
import os, re, subprocess, sys

dylib = sys.argv[1]
nm = subprocess.run([os.environ.get('LLVM_NM', 'llvm-nm'), dylib], capture_output=True, text=True).stdout
m = re.search(r'^([0-9a-f]+) t \S*10CleoScript11update_once\b', nm, re.M)
if not m:
    print('BAD: CleoScript::update_once symbol not found'); sys.exit(1)
start = int(m.group(1), 16)
asm = subprocess.run([os.environ.get('LLVM_OBJDUMP', 'llvm-objdump'), '-d', '--no-show-raw-insn', f'--start-address={start:#x}',
                      f'--stop-address={start + 0x1000:#x}', dylib], capture_output=True, text=True).stdout
lines = [l.split(';')[0].strip() for l in asm.splitlines() if re.match(r'\s*[0-9a-f]+:', l)]
ins = [re.sub(r'^[0-9a-f]+:\s*', '', l) for l in lines]

ok = True
first_ld = next((i for i in ins[:16] if re.match(r'ldr\s+x\d+, \[x0, #0x[0-9a-f]+\]', i)), None)
off = int(re.search(r'#0x([0-9a-f]+)', first_ld).group(1), 16) if first_ld else None
print(f'update_once reads the instruction pointer with: {first_ld}')
if off == 0x20:
    print('OK : game_script is at offset 0 of CleoScript (ip read at +0x20)')
else:
    print(f'BAD: ip read at +{off:#x}; game_script is at +{off - 0x20:#x}, so passing the CleoScript* to the game is wrong'
          if off is not None else 'BAD: could not find the ip load')
    ok = False

# 00E1 path: find "cmp w?, #0xe1", then the first blr after it, and check what x0 is at that point
idx = next((k for k, i in enumerate(ins) if re.match(r'cmp\s+w\d+, #0xe1$', i)), None)
if idx is None:
    print('BAD: 00E1 comparison not found'); ok = False
else:
    window = ins[idx: idx + 40]
    blr = next((k for k, i in enumerate(window) if i.startswith('blr')), None)
    writes_x0 = [i for i in window[:blr] if re.match(r'(mov|add|sub|ldr)\s+x0\b', i)]
    print(f'00E1 path before the CollectParameters call: x0 written by {writes_x0 or "nothing (x0 = update_once argument)"}')
    if off == 0x20 and all(re.match(r'(mov\s+x0, x\d+|add\s+x0, x\d+, #0x0)$', w) or w == 'mov x0, x0' for w in writes_x0):
        print('OK : 00E1 passes the CleoScript* which, with game_script at offset 0, is the CRunningScript*')
    elif off != 0x20 and any(re.match(rf'add\s+x0, x\d+, #{off - 0x20:#x}$', w) for w in writes_x0):
        print(f'OK : 00E1 passes CleoScript* + {off - 0x20:#x} = &game_script')
    else:
        print('BAD: 00E1 does not provably pass &game_script to the game')
        ok = False
print('RESULT:', 'PASS - fix present' if ok else 'FAIL - fix NOT present, do not use touch/mutex scripts with this build')
sys.exit(0 if ok else 1)
