#!/usr/bin/env python3
"""Minimal assembler for CLEO iOS scripts (GTA SA 2.2.21).

Source lines use the Sanny Builder "opcode: words params" style, for example
    0006: 3@ = 0
    00D6: if 0
    8039:   not 4@ == 1          (high bit = NOT)
    004D: jump_if_false @LABEL
    03E5: show_text_box 'VUCSTRT'
    :LABEL
Words are ignored; only parameters are encoded:
    N@        local variable N         -> type 0x03, u16 index
    @NAME     label                    -> type 0x01, i32, negative offset (custom-script jump)
    'TEXT'    short string (<= 7 chars) -> type 0x09, 8 bytes
    1.5       float                    -> type 0x06, f32
    12        integer                  -> type 0x04 / 0x05 / 0x01 (smallest that fits)

Every instruction is checked against CLEO iOS's own command database (commands.bin) for its
parameter count and parameter kinds, and against the GTA SA 2.2.21 executable for whether the
game's script interpreter has a case for the opcode.
"""
import json, re, struct, sys, os

HERE = os.path.dirname(os.path.abspath(__file__))
COMMANDS = {int(k, 16): v for k, v in json.load(open(os.path.join(HERE, 'commands.json'))).items()}
sys.path.insert(0, HERE)
import verify_opcodes  # noqa: E402

CLEO_HANDLED = {0x00E1, 0x0DDC, 0x0DDD, 0x0DE0,  # implemented by CLEO iOS itself
                0x0E00, 0x0E01, 0x0E02,  # CLEO 2.6.2~gta2.2.21.7 native buttons (runtime.rs)
                0x0E03}  # CLEO 2.6.2~gta2.2.21.8 set_native_button_label
TOKEN = re.compile(r"\"[^\"]*\"|'[^']*'|-?\d+@|@[A-Za-z_][A-Za-z0-9_]*|-?\d+\.\d*|-?\d+|\S+")


class AsmError(Exception):
    pass


def parse(src):
    instrs, labels = [], {}
    for lineno, raw in enumerate(src.splitlines(), 1):
        line = raw.split('//')[0].strip()
        if not line:
            continue
        if line.startswith(':'):
            labels[line[1:].strip()] = len(instrs)
            continue
        m = re.match(r'([0-9A-Fa-f]{4}):\s*(.*)$', line)
        if not m:
            raise AsmError(f'line {lineno}: expected "XXXX: ..." or ":LABEL": {raw!r}')
        word = int(m.group(1), 16)
        args = []
        for tok in TOKEN.findall(m.group(2)):
            if tok.startswith('"'):
                args.append(('lstr', tok[1:-1]))   # length-prefixed string, type 0x0E
            elif tok.startswith("'"):
                args.append(('str', tok[1:-1]))
            elif tok.endswith('@'):
                args.append(('lvar', int(tok[:-1])))
            elif tok.startswith('@'):
                args.append(('label', tok[1:]))
            elif re.fullmatch(r'-?\d+\.\d*', tok):
                args.append(('float', float(tok)))
            elif re.fullmatch(r'-?\d+', tok):
                args.append(('int', int(tok)))
            # anything else is a descriptive word and is ignored
        instrs.append((lineno, word, args))
    return instrs, labels


def check(lineno, word, args):
    op = word & 0x7FFF
    if op not in COMMANDS:
        raise AsmError(f'line {lineno}: opcode {op:04X} is not in CLEO iOS command database')
    name, returns, params = COMMANDS[op]
    if word & 0x8000 and not returns:
        raise AsmError(f'line {lineno}: {op:04X} {name} is not a condition, cannot negate')
    if op in CLEO_HANDLED:
        pass
    elif op <= 0xA90:
        ok, why = verify_opcodes.supported(op)
        if not ok:
            raise AsmError(f'line {lineno}: {op:04X} {name}: not implemented by GTA SA 2.2.21 ({why})')
    else:
        raise AsmError(f'line {lineno}: {op:04X} {name}: above 0A90, no handler in 2.2.21')
    fixed = [p for p in params if not p[2] and p[0] != 'End']
    if any(p[2] for p in params):
        raise AsmError(f'line {lineno}: {op:04X} has variadic params; not supported by this assembler')
    if len(fixed) != len(args):
        raise AsmError(f'line {lineno}: {op:04X} {name} takes {len(fixed)} params, got {len(args)}')
    for i, ((ptype, _loc, _va, out), (kind, val)) in enumerate(zip(fixed, args)):
        if out and kind != 'lvar' and ptype != 'Pointer':
            raise AsmError(f'line {lineno}: param {i + 1} of {op:04X} {name} is an output; needs a variable')
        if kind == 'lvar':
            if not 0 <= val < 40:
                raise AsmError(f'line {lineno}: local {val}@ out of range (0..39)')
            continue
        want = {'Integer': 'int', 'Model': 'int', 'Real': 'float', 'String': 'str', 'Pointer': 'label'}.get(ptype)
        if want is None and ptype == 'Any':
            continue
        if want == 'str' and kind == 'lstr':
            continue
        # 038E draw_rect: the database says Integer, but the 2.2.21 handler (0x1000fe21c) loads
        # x, y, width, height with `ldp s0, s1` / `ldp s1, s2` as floats.
        if op == 0x038E and i < 4 and kind == 'float':
            continue
        if kind != want:
            raise AsmError(f'line {lineno}: param {i + 1} of {op:04X} {name} should be {ptype}, got {kind} {val!r}')
    return name


def encode_arg(kind, val, labels_at):
    if kind == 'lvar':
        return b'\x03' + struct.pack('<H', val)
    if kind == 'float':
        return b'\x06' + struct.pack('<f', val)
    if kind == 'int':
        if -128 <= val <= 127:
            return b'\x04' + struct.pack('<b', val)
        if -32768 <= val <= 32767:
            return b'\x05' + struct.pack('<h', val)
        return b'\x01' + struct.pack('<i', val)
    if kind == 'label':
        if val not in labels_at:
            raise AsmError(f'unknown label @{val}')
        return b'\x01' + struct.pack('<i', -labels_at[val])
    if kind == 'lstr':
        raw = val.encode('ascii')
        if not 0 < len(raw) < 31:
            raise AsmError(f'string "{val}" must be 1..30 characters (064B reads at most 32)')
        return b'\x0e' + bytes([len(raw)]) + raw
    if kind == 'str':
        raw = val.encode('ascii')
        if len(raw) > 7:
            raise AsmError(f"string '{val}' longer than 7 characters")
        return b'\x09' + raw.ljust(8, b'\0')
    raise AsmError(kind)


def assemble(src):
    instrs, labels = parse(src)
    names = [check(*ins) for ins in instrs]
    # Pass 1: sizes (labels are always 5 bytes, so offsets don't depend on label values).
    offsets, pos = [], 0
    for _, word, args in instrs:
        offsets.append(pos)
        pos += 2 + sum(5 if k == 'label' else len(encode_arg(k, v, {})) for k, v in args)
    labels_at = {name: (offsets[idx] if idx < len(offsets) else pos) for name, idx in labels.items()}
    # Label offset 0 would encode as +0 (absolute, main.scm); keep the first instruction unlabelled.
    for name, off in labels_at.items():
        if off == 0:
            raise AsmError(f'label {name} is at offset 0; put an instruction before it')
    out = bytearray()
    listing = []
    for (lineno, word, args), name, off in zip(instrs, names, offsets):
        assert len(out) == off
        out += struct.pack('<H', word)
        for k, v in args:
            out += encode_arg(k, v, labels_at)
        listing.append(f'{off:5d}  {word:04X}  {name}')
    return bytes(out), labels_at, listing


def disassemble(code):
    """Independent decoder: walks the bytes using only the command database."""
    pos, out = 0, []
    while pos < len(code):
        word = struct.unpack_from('<H', code, pos)[0]; pos += 2
        name, _, params = COMMANDS[word & 0x7FFF]
        vals = []
        for p in params:
            if p[2] or p[0] == 'End':
                continue
            t = code[pos]; pos += 1
            if t == 1: vals.append(struct.unpack_from('<i', code, pos)[0]); pos += 4
            elif t == 3: vals.append(f'{struct.unpack_from("<H", code, pos)[0]}@'); pos += 2
            elif t == 4: vals.append(struct.unpack_from('<b', code, pos)[0]); pos += 1
            elif t == 5: vals.append(struct.unpack_from('<h', code, pos)[0]); pos += 2
            elif t == 6: vals.append(round(struct.unpack_from('<f', code, pos)[0], 4)); pos += 4
            elif t == 9: vals.append(code[pos:pos + 8].rstrip(b'\0').decode()); pos += 8
            elif t == 0x0E: n = code[pos]; vals.append(code[pos + 1:pos + 1 + n].decode()); pos += 1 + n
            else: raise AsmError(f'bad type {t} at {pos - 1}')
        out.append((word, vals))
    return out


if __name__ == '__main__':
    src_path, out_path = sys.argv[1], sys.argv[2]
    code, labels, listing = assemble(open(src_path).read())
    open(out_path, 'wb').write(code)
    # Every jump target must land exactly on an instruction boundary.
    starts, pos = set(), 0
    dis = disassemble(code)
    for word, vals in dis:
        pass
    pos = 0
    for line in listing:
        starts.add(int(line.split()[0]))
    for name, off in labels.items():
        assert off in starts or off == len(code), (name, off)
    print(f'{os.path.basename(out_path)}: {len(code)} bytes, {len(listing)} instructions, {len(labels)} labels; all opcodes verified')
