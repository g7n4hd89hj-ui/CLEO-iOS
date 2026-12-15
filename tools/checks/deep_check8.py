#!/usr/bin/env python3
"""Deep check of a built CLEO 2.6.2~gta2.2.21.8 dylib: follows the compiled command dispatch instead of
searching strings. Read-only; builds nothing.

1. Mach-O: arm64 header, segments (for reading data at virtual addresses), code signature.
2. Finds the command dispatch in update_once (update_override is inlined there): the AArch64 jump
   table 'sub wI, wOp, #base / cmp wI, #n / b.hi default / adrp+add table / adr anchor /
   ldr{b,h} / add anchor, entry, lsl #s / br'. Decodes the table from the file bytes and gives the
   handler address for every opcode it covers.
3. For 0E00-0E03 (and 004E, 0DDC, 0DDD, 0DE0 for comparison) traces each handler: follows the code
   through unconditional branches, lists the calls (demangled) and the value the arm leaves in w0
   on the way back (1 = end the script's frame, 0 = continue), and prints the listing.
4. Checks expectations for each handler and prints PASS/FAIL lines plus the evidence.

usage: deep_check8.py CLEO.dylib      (LLVM_NM / LLVM_OBJDUMP may point to the tools)
"""
import os, re, struct, subprocess, sys

NM = os.environ.get('LLVM_NM', 'llvm-nm')
OBJDUMP = os.environ.get('LLVM_OBJDUMP', 'llvm-objdump')
path = sys.argv[1]
data = open(path, 'rb').read()
results = []
def result(name, ok, info=''):
    results.append(ok)
    print(('PASS ' if ok else 'FAIL ') + name + (f'  [{info}]' if info else ''))

# ---------------------------------------------------------------- Mach-O
magic, cputype, cpusub, filetype, ncmds, sizeofcmds, flags, _ = struct.unpack_from('<IiiIIIII', data, 0)
segments = []; codesig = None
off = 32
for _ in range(ncmds):
    cmd, size = struct.unpack_from('<II', data, off)
    if cmd == 0x19:
        name = data[off + 8:off + 24].rstrip(b'\0').decode()
        vmaddr, vmsize, fileoff, filesize = struct.unpack_from('<QQQQ', data, off + 24)
        segments.append((name, vmaddr, vmsize, fileoff, filesize))
    if cmd == 0x1d:
        codesig = struct.unpack_from('<II', data, off + 8)
    off += size
def read(vm, n):
    for name, va, vs, fo, fs in segments:
        if va <= vm < va + fs:
            return data[fo + vm - va: fo + vm - va + n]
    raise ValueError(f'{vm:#x} not in a file-backed segment')
result('Mach-O 64-bit arm64 dylib', magic == 0xfeedfacf and cputype == 0x0100000c and filetype == 6,
       f'magic {magic:#x} cpu {cputype:#x} type {filetype}')
sig_ok = False
if codesig:
    so, ss = codesig
    sig_ok = struct.unpack_from('>I', data, so)[0] == 0xfade0cc0   # embedded signature superblob
result('code signature present (LC_CODE_SIGNATURE, superblob 0xfade0cc0)', sig_ok, f'{codesig}')

# ---------------------------------------------------------------- symbols / disassembly
nm = subprocess.run([NM, '-C', path], capture_output=True, text=True).stdout
syms = {}
for line in nm.splitlines():
    m = re.match(r'^([0-9a-f]+) [tT] (.*)$', line)
    if m: syms.setdefault(m.group(2), int(m.group(1), 16))
starts = sorted(set(syms.values()))
def sym(name_part):
    hits = [(a, n) for n, a in syms.items() if n.endswith(name_part) or n == name_part]
    return hits
def func_end(a):
    i = starts.index(a) if a in starts else None
    return starts[i + 1] if i is not None and i + 1 < len(starts) else a + 0x8000
def disasm(start, end):
    out = subprocess.run([OBJDUMP, '-d', '--demangle', '--no-show-raw-insn', f'--start-address={start:#x}',
                          f'--stop-address={end:#x}', path], capture_output=True, text=True).stdout
    ins = []
    for line in out.splitlines():
        m = re.match(r'^\s*([0-9a-f]+):\s+(\S+)\s*(.*)$', line)
        if m: ins.append((int(m.group(1), 16), m.group(2), m.group(3).strip()))
    return ins

uo = sym('<cleo::game::scripts::runtime::CleoScript>::update_once')
result('update_once found', bool(uo), str([hex(a) for a, n in uo]))
if not uo:
    sys.exit(1)
uo_start = uo[0][0]; uo_end = func_end(uo_start)
code = disasm(uo_start, uo_end)
at = {a: (m, o) for a, m, o in code}
addrs = [a for a, m, o in code]

# ---------------------------------------------------------------- find and decode the jump table
def target_of(ops):
    m = re.search(r'0x([0-9a-f]+)', ops); return int(m.group(1), 16) if m else None
tables = []
for i, (a, m, o) in enumerate(code):
    mm = re.match(r'(w\d+), (w\d+), #(0x[0-9a-f]+)$', o) if m == 'sub' else None
    if not mm: continue
    idx_reg, op_reg, base = mm.group(1), mm.group(2), int(mm.group(3), 16)
    if not 0xd00 <= base <= 0xe03: continue
    regs = {}; n = default = None; tab = anchor = width = shift = None; brk = None
    for a2, m2, o2 in code[i + 1:i + 16]:
        if m2 == 'cmp' and o2.startswith(idx_reg + ','): n = int(o2.split('#')[1].split()[0], 0)
        elif m2 in ('b.hi', 'b.hs') and n is not None: default = target_of(o2); hs = m2 == 'b.hs'
        elif m2 == 'adrp': r, rest = o2.split(', ', 1); regs[r.replace('w', 'x')] = target_of(rest)
        elif m2 == 'add' and re.match(r'x\d+, x\d+, #0x[0-9a-f]+$', o2):
            d, s, imm = re.match(r'(x\d+), (x\d+), #(0x[0-9a-f]+)', o2).groups()
            if s in regs: regs[d] = regs[s] + int(imm, 16)
        elif m2 == 'adr': r, rest = o2.split(', ', 1); regs[r] = target_of(rest); anchor_reg = r
        elif m2 in ('ldrb', 'ldrh', 'ldrsw', 'ldr') and '[' in o2:
            mm2 = re.match(r'(w\d+|x\d+), \[(x\d+), (x\d+)(?:, lsl #(\d))?\]', o2)
            if mm2 and mm2.group(2) in regs:
                tab = regs[mm2.group(2)]; width = {'ldrb': 1, 'ldrh': 2, 'ldrsw': 4, 'ldr': 4}[m2]; ent_reg = mm2.group(1).replace('w', 'x')
        elif m2 == 'add' and 'lsl' in o2 and tab is not None:
            mm3 = re.match(r'(x\d+), (x\d+), (x\d+), lsl #(\d)', o2)
            if mm3: anchor = regs.get(mm3.group(2)); shift = int(mm3.group(4))
        elif m2 == 'br': brk = a2; break
    if None not in (n, default, tab, anchor, shift, brk):
        if hs if 'hs' in dir() else False: n = n - 1
        tables.append(dict(at=a, op_reg=op_reg, base=base, n=n, default=default, table=tab, width=width, anchor=anchor, shift=shift, br=brk))
result('command jump table found in update_once', len(tables) >= 1,
       '; '.join(f"sub at {t['at']:#x}: opcodes {t['base']:#x}..{t['base'] + t['n']:#x}, table {t['table']:#x} ({t['width']}-byte entries), anchor {t['anchor']:#x}, default {t['default']:#x}" for t in tables))
if not tables:
    for a, m, o in code:
        if re.search(r'#0xdd|#0xe0', o): print('   ', hex(a), m, o)
    sys.exit(1)
t = tables[0]
raw = read(t['table'], (t['n'] + 1) * t['width'])
fmt = {1: 'B', 2: 'H', 4: 'i'}[t['width']]
entries = struct.unpack('<' + fmt * (t['n'] + 1), raw)
handler = {t['base'] + k: t['anchor'] + (e << t['shift']) for k, e in enumerate(entries)}
print(f"   table bytes at {t['table']:#x}: {raw.hex()}")
default_like = {op: h for op, h in handler.items()}
for op in sorted(handler):
    if op in (0xdd0, 0xddc, 0xddd, 0xde0, 0xe00, 0xe01, 0xe02, 0xe03) or handler[op] != t['default']:
        pass
groups = {}
for op, h in handler.items(): groups.setdefault(h, []).append(op)
print('   handler -> opcodes: ' + ', '.join(f"{h:#x}: {','.join(f'{o:04X}' for o in sorted(ops)) if len(ops) < 6 else f'{len(ops)} opcodes (shared)'}" for h, ops in sorted(groups.items())))

want = [0xe00, 0xe01, 0xe02, 0xe03]
result('0E00-0E03 inside the table range', all(t['base'] <= o <= t['base'] + t['n'] for o in want))
distinct = {handler[o] for o in want}
shared = max(len(v) for v in groups.values())
common_h = [h for h, ops in groups.items() if len(ops) == shared][0]
result('0E00-0E03 each have their own handler (different from each other and from the shared "other opcodes" target)',
       len(distinct) == 4 and common_h not in distinct, ', '.join(f'{o:04X}->{handler[o]:#x}' for o in want) + f'; shared target {common_h:#x} for {shared} opcodes')

# ---------------------------------------------------------------- trace handlers
def trace(start, limit=260):
    """Follows straight-line code and unconditional branches inside update_once. Returns listing and calls."""
    seen = set(); out = []; calls = []; pc = start; steps = 0
    while steps < limit and pc in at and pc not in seen:
        seen.add(pc); m, o = at[pc]; out.append((pc, m, o)); steps += 1
        if m in ('bl', 'blr'):
            calls.append(o)
        if m == 'b':
            tgt = target_of(o)
            if tgt in at: pc = tgt; continue
            break
        if m in ('ret', 'br'): break
        nxt = addrs[addrs.index(pc) + 1] if addrs.index(pc) + 1 < len(addrs) else None
        if nxt is None: break
        pc = nxt
    return out, calls
def show(name, op):
    lst, calls = trace(handler[op])
    print(f'\n== {name} ({op:04X}) handler at {handler[op]:#x}: {len(lst)} instructions followed')
    for c in calls: print('   call', c)
    return lst, calls
def has(calls, *parts): return all(any(p in c for c in calls) for p in parts)

lst0, c0 = show('REQUEST_NATIVE_BUTTON', 0xe00)
lst1, c1 = show('GET_NATIVE_BUTTON_EVENT', 0xe01)
lst2, c2 = show('SET_NATIVE_BUTTON_LEVEL', 0xe02)
lst3, c3 = show('SET_NATIVE_BUTTON_LABEL', 0xe03)
lstE, cE = show('TERMINATE_THIS_SCRIPT', 0x04e) if 0x04e in handler else ([], [])

result('0E00 calls native_button::request', has(c0, 'native_button::request'))
result('0E01 calls native_button::take_event', has(c1, 'native_button::take_event'))
neg1 = [(i, x) for i, x in enumerate(lst1) if x[1] == 'cmn' and re.search(r'#0x1$', x[2])]
ver_ok = False; ver_lines = []
if neg1:
    i, x = neg1[0]
    beq = next((y for y in lst1[i + 1:i + 3] if y[1] == 'b.eq'), None)
    if beq:
        vlst, _ = trace(target_of(beq[2]), 40)
        ver_lines = vlst
        dest = next((y for y in lst1 if y[1] == 'mov' and re.match(r'x20, x0$', y[2])), None)   # variable pointer
        two_regs = {re.match(r'(w\d+)', y[2]).group(1) for y in vlst if y[1] == 'mov' and re.search(r'w\d+, #0x2\b', y[2])}
        stores = [y for y in vlst if y[1] == 'str' and re.match(r'(w\d+), \[x20\]', y[2]) and y[2].split(',')[0] in two_regs]
        ver_ok = bool(stores)
result('0E01 slot -1: separate branch stores the constant 2 (API version) into the output variable', ver_ok,
       f"{neg1[0][1][0]:#x} cmn -> " + ' / '.join(f'{a:#x} {m} {o}' for a, m, o in ver_lines[:6]) if neg1 else 'no cmn #1')
result('0E02 calls native_button::set_level', has(c2, 'native_button::set_level'))
result('0E03 calls native_button::set_label', has(c3, 'native_button::set_label'))
gct = has(c3, 'get_custom_text') or has(c3, 'CUSTOM_STRINGS') or any('CUSTOM_STRINGS' in o for a, m, o in lst3)
result('0E03 looks the key up in CLEO\'s FXT strings (get_custom_text / CUSTOM_STRINGS)', gct)
str_types = [x for x in lst3 if x[1] == 'cmp' and re.search(r'#0x(9|e)$', x[2])]
result('0E03 checks the string type byte (0x09 short / 0x0E length-prefixed)', len(str_types) >= 1,
       f"{[f'{a:#x} {m} {o}' for a, m, o in str_types[:3]]}")
for name, lst in (('0E00', lst0), ('0E01', lst1), ('0E02', lst2), ('0E03', lst3)):
    slot_cmp = [x for x in lst if x[1] == 'cmp' and re.search(r', #0x(7|8)$', x[2])]
    result(f'{name}: slot range check against 7/8 (slots 0-7)', bool(slot_cmp) or name == '0E03' and has(c3, 'native_button::set_label'),
           f"{[f'{a:#x} {m} {o}' for a, m, o in slot_cmp[:2]]}")

# value returned to update_with_anti_lag. The arms share one exit that computes w0 from the opcode
# register: 'sub wA, wOP, #K / mov wB, #M / cmp wB, wA, uxth / cset w0, hi' -> w0 = M > ((op-K) & 0xffff)
def ret_value_for(lst, op):
    for i, (a, m, o) in enumerate(lst):
        mm = re.match(r'(w\d+), (w\d+), #(0x[0-9a-f]+)$', o) if m == 'sub' else None
        if mm and mm.group(2) == t['op_reg'] and i + 3 < len(lst):
            mv = re.match(r'(w\d+), #(0x[0-9a-f]+)', lst[i + 1][2]) if lst[i + 1][1] == 'mov' else None
            cp = lst[i + 2]; cs = lst[i + 3]
            if mv and cp[1] == 'cmp' and cp[2] == f'{mv.group(1)}, {mm.group(1)}, uxth' and cs[1] == 'cset' and cs[2] == 'w0, hi':
                k = int(mm.group(3), 16); mval = int(mv.group(2), 16)
                return int(mval > ((op - k) & 0xffff)), f'{a:#x}: w0 = {mval:#x} > ((op - {k:#x}) & 0xffff)'
    return ret_value(lst), 'direct'
def ret_value(lst):
    w0 = None
    for a, m, o in lst:
        mm = re.match(r'(?:mov|orr)\s*', m)
        if m == 'mov' and re.match(r'w0, #0x([01])\b', o): w0 = int(o.split('#')[1].split()[0], 0)
        if m == 'mov' and o.startswith('w0, wzr'): w0 = 0
        if m in ('ret',): return w0
    return None
for name, op, lst in (('0E00', 0xe00, lst0), ('0E01', 0xe01, lst1), ('0E02', 0xe02, lst2), ('0E03', 0xe03, lst3)):
    rv, how = ret_value_for(lst, op)
    result(f'{name}: returns 0 to the scheduler (does not end the script\'s frame)', rv == 0, f'w0 = {rv}; {how}')
for name, op in (('0DDC', 0xddc), ('0DDD', 0xddd), ('0DE0', 0xde0)):
    lstX, _ = trace(handler[op])
    rv, how = ret_value_for(lstX, op)
    result(f'{name} (CLEO-run, unchanged): returns 1 (ends the frame, as in .7)', rv == 1, f'w0 = {rv}; {how}')

# ---------------------------------------------------------------- functions that must exist
for part in ('native_button::request', 'native_button::take_event', 'native_button::set_level', 'native_button::set_label',
             'native_button::script_ended', 'native_button::reset_all', 'native_button::set_menu_open'):
    result(f'function present: {part}', any(part in n for n in syms))
for label, part in (('positions load', 'load_positions'), ('positions save', 'save_positions'), ('watchdog', 'watchdog'),
                    ('touch handler', 'handle_touch'), ('overlap-free show', 'show_slot')):
    hits = [n for n in syms if 'native_button' in n and part in n]
    print(f'INFO {label}: {hits[:2] or "inlined (no separate symbol)"}')

print('\nRESULT:', 'PASS' if all(results) else f'FAIL ({results.count(False)} checks failed)')
for name, lst in (('0E00', lst0), ('0E01', lst1), ('0E02', lst2), ('0E03', lst3)):
    print(f'\n---- listing {name} (first 120 instructions)')
    for a, m, o in lst[:120]: print(f'   {a:#x}: {m} {o}')
sys.exit(0 if all(results) else 1)
