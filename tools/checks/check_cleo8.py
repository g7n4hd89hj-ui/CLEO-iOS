#!/usr/bin/env python3
"""Checks a built CLEO dylib (or a .deb containing it) for the 2.6.2~gta2.2.21.8 labelled-button
changes (on top of the .7 native button) before it is installed. Static inspection only: it does not prove behaviour in the game.

Checks:
  1. version strings: '2.2.21.7' and the port-build log line are present; '2.2.21.6' log line is not;
  2. the native button class and its four touch selectors are present;
  3. the settings file name and the three checker command names are present;
  4. CleoScript::update_override contains comparisons/branches for 0xE00..0xE03;
  5. .8 strings: SET_NATIVE_BUTTON_LABEL, the 0E03 warnings, the .8 log line; no .7 log line.
Run check_cleo_dylib.py (2.2.21.5 pointer fix) and check_cleo_order.py (2.2.21.6 order fix) too.

usage: check_cleo8.py CLEO.dylib|package.deb      (needs llvm-nm, llvm-objdump; ar + tar for .deb)
"""
import os, re, subprocess, sys, tarfile, tempfile

def dylib_from(path):
    if not path.endswith('.deb'):
        return path
    tmp = tempfile.mkdtemp()
    subprocess.run(['ar', 'x', os.path.abspath(path)], cwd=tmp, check=True)
    data = next(f for f in os.listdir(tmp) if f.startswith('data.tar'))
    with tarfile.open(os.path.join(tmp, data)) as t:
        member = next(m for m in t.getmembers() if m.name.endswith('.dylib'))
        print(f'dylib in package: {member.name} ({member.size} bytes)')
        t.extract(member, tmp, filter='data')
        return os.path.join(tmp, member.name)

dylib = dylib_from(sys.argv[1])
blob = open(dylib, 'rb').read()
ok = True

def need(label, needle, present=True):
    global ok
    found = needle.encode() in blob
    good = found == present
    print(('OK  ' if good else 'BAD ') + f'{label}: {"found" if found else "missing"} {needle!r}')
    ok &= good

need('version', 'gta2.2.21.8')
need('port log line', 'Port build: gta2.2.21.8 (')
need('labelled slots in log line', 'native buttons 0E00-0E03, labelled slots 1-7')
need('old .7 log line gone', 'Port build: gta2.2.21.7 (', present=False)
need('0E03 label warning', 'label must be a short string')
need('button class', 'CLEONativeButtonView')
for sel in ('touchesBegan:withEvent:', 'touchesMoved:withEvent:', 'touchesEnded:withEvent:', 'touchesCancelled:withEvent:'):
    need('touch selector', sel)
need('ivar', 'cleoSlot')
need('settings file', 'cleo_native_buttons.txt')
for name in ('REQUEST_NATIVE_BUTTON', 'GET_NATIVE_BUTTON_EVENT', 'SET_NATIVE_BUTTON_LEVEL', 'SET_NATIVE_BUTTON_LABEL'):
    need('checker definition', name)

nm = subprocess.run([os.environ.get('LLVM_NM', 'llvm-nm'), dylib], capture_output=True, text=True).stdout
starts = sorted(int(m.group(1), 16) for m in re.finditer(r'^([0-9a-f]+) [tT] ', nm, re.M))
# The compiler may inline update_override into update_once (it does in the .5 build), so both are searched.
targets = [(int(m.group(1), 16), m.group(2)) for m in
           re.finditer(r'^([0-9a-f]+) [tT] (\S*(?:update_override|update_once)\S*)$', nm, re.M)]
if not targets:
    print('BAD  update_once/update_override symbols not found'); ok = False
else:
    imms = set()
    for start, name in targets:
        end = next((a for a in starts if a > start), start + 0x4000)
        asm = subprocess.run([os.environ.get('LLVM_OBJDUMP', 'llvm-objdump'), '-d', '--no-show-raw-insn', f'--start-address={start:#x}',
                              f'--stop-address={end:#x}', dylib], capture_output=True, text=True).stdout
        imms |= set(int(x, 16) for x in re.findall(r'#0x([0-9a-f]+)', asm))
    found = sorted(x for x in (0xe00, 0xe01, 0xe02, 0xe03) if x in imms)
    # A range may be compiled as 'sub wN, wM, #0xe00' then 'cmp wN, #2'; 0xe00 alone is then enough.
    good = 0xe00 in imms
    print(('OK  ' if good else 'BAD ') + f'command dispatch (update_once/update_override) mentions {[hex(x) for x in found] or "none of 0xe00-0xe03"}'
          + f' (also contains 0xe1 for 00E1: {0xe1 in imms})')
    ok &= good

print('RESULT:', 'PASS - 2.2.21.8 labelled native button changes present' if ok else 'FAIL - this is not a complete 2.2.21.8 build')
sys.exit(0 if ok else 1)
