# Checks, from the GTA SA 2.2.21 executable, whether the game's script interpreter has a
# case for each opcode (i.e. its jump-table entry differs from the "unknown opcode" default).
import struct, subprocess, re, sys, os
G = os.environ.get('GTASA', '/mnt/user-data/uploads/17f916e5-gtasa')  # path to the 2.2.21 gtasa executable
d = open(G, 'rb').read()
n = struct.unpack_from('<I', d, 16)[0]; o = 32; segs = []
while n:
    c, s = struct.unpack_from('<II', d, o)
    if c == 0x19:
        vm, vs, fo, fs = struct.unpack_from('<QQQQ', d, o + 24); segs.append((vm, vs, fo))
    o += s; n -= 1
def off(va):
    for vm, vs, fo in segs:
        if vm <= va < vm + vs: return va - vm + fo
    raise ValueError(hex(va))
TABLE = 0x10049ab08
handlers = [struct.unpack_from('<Q', d, off(TABLE) + 16 * i)[0] for i in range(27)]
info = {}
for i, h in enumerate(handlers):
    out = subprocess.run(['llvm-objdump', '-d', '--no-show-raw-insn', f'--start-address={h:#x}',
                          f'--stop-address={h + 0x90:#x}', G], capture_output=True, text=True).stdout
    base = rng = default = page = add = adr = width = None
    for line in out.splitlines():
        m = re.search(r'sub\s+w(\d+), w1, #0x([0-9a-f]+)$', line)
        if m and base is None: base = int(m.group(2), 16); continue
        m = re.search(r'cmp\s+w1, #0x([0-9a-f]+)$', line)
        if m and base is None and rng is None: base = 0; rng = int(m.group(1), 16); continue
        m = re.search(r'cmp\s+w\d+, #0x([0-9a-f]+)$', line)
        if m and base is not None and rng is None: rng = int(m.group(1), 16); continue
        m = re.search(r'b\.hi\s+0x([0-9a-f]+)', line)
        if m and rng is not None and default is None: default = int(m.group(1), 16); continue
        m = re.search(r'adrp\s+x\d+, 0x([0-9a-f]+)', line)
        if m and default is not None and page is None: page = int(m.group(1), 16); continue
        m = re.search(r'add\s+x\d+, x\d+, #0x([0-9a-f]+)$', line)
        if m and page is not None and add is None: add = int(m.group(1), 16); continue
        m = re.search(r'\badr\s+x\d+, 0x([0-9a-f]+)', line)
        if m and add is not None and adr is None: adr = int(m.group(1), 16); continue
        m = re.search(r'ldr(h|b)\s+w\d+, \[x\d+, x\d+', line)
        if m and adr is not None and width is None: width = 2 if m.group(1) == 'h' else 1; break
    info[i] = (base, rng, default, page + add if page else None, adr, width)
def supported(op):
    if op >= 0xa8c: i = 26
    else: i = op // 100
    if i > 26: return False, 'no handler'
    base, rng, default, tab, adr, width = info[i]
    if None in (base, rng, default, tab, adr, width): return None, f'handler {i}: pattern not recognised'
    k = op - base
    if k < 0 or k > rng: return False, f'outside switch {base:#x}..{base + rng:#x}'
    e = struct.unpack_from('<H' if width == 2 else '<B', d, off(tab) + k * width)[0]
    target = adr + e * 4
    return target != default, f'case target {target:#x} (default {default:#x})'
if __name__ == '__main__':
    for a in sys.argv[1:]:
        op = int(a, 16); ok, why = supported(op); print(f'{op:04X}', ok, why)
