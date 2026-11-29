#!/usr/bin/env python3
"""Re-extract the cheat tables embedded in src/game/cheat_map.rs from a GTA SA 2.2.21 executable.

Usage: python3 extract_cheat_facts.py /path/to/gtasa

Reads the file only (never modifies it). It checks the LC_UUID, then prints the function table
(file offset 0x4e18d0, 111 x u64) and the hash key table (0x4e1c48, 111 x u32) in the same format
as the FUNCTION_TABLE and KEY_TABLE constants, so they can be compared or pasted.

The per-handler facts (vehicle models, weather ids, own-flag toggles, weapon and stat ids) come
from disassembling the handler addresses listed in HANDLER_FACTS; this script does not
disassemble.
"""
import struct
import sys

EXPECTED_UUID = "0E42E8F269923EE9A745B3FD6569A9FD"
FUNCTION_TABLE_OFFSET = 0x4E18D0
KEY_TABLE_OFFSET = 0x4E1C48
COUNT = 111
LC_UUID = 0x1B


def uuid_of(data):
    magic, = struct.unpack_from("<I", data, 0)
    if magic != 0xFEEDFACF:
        raise SystemExit("not a 64-bit Mach-O file")
    ncmds, = struct.unpack_from("<I", data, 16)
    offset = 32
    for _ in range(ncmds):
        cmd, size = struct.unpack_from("<II", data, offset)
        if cmd == LC_UUID:
            return data[offset + 8:offset + 24].hex().upper()
        offset += size
    return None


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    with open(sys.argv[1], "rb") as f:
        data = f.read()

    uuid = uuid_of(data)
    if uuid != EXPECTED_UUID:
        raise SystemExit(f"UUID {uuid} is not the supported 2.2.21 build {EXPECTED_UUID}")

    functions = struct.unpack_from(f"<{COUNT}Q", data, FUNCTION_TABLE_OFFSET)
    keys = struct.unpack_from(f"<{COUNT}I", data, KEY_TABLE_OFFSET)

    print("const FUNCTION_TABLE: [u64; 111] = [")
    for i in range(0, COUNT, 4):
        print("    " + ", ".join(f"0x{x:09x}" for x in functions[i:i + 4]) + ",")
    print("];")
    print("const KEY_TABLE: [u32; 111] = [")
    for i in range(0, COUNT, 6):
        print("    " + ", ".join(f"0x{x:08x}" for x in keys[i:i + 6]) + ",")
    print("];")
    print(f"// NULL function slots: {[i for i, f in enumerate(functions) if f == 0]}")


if __name__ == "__main__":
    main()
