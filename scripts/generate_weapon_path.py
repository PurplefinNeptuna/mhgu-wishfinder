#!/usr/bin/env python3
"""Build weaponPath.bin from a dumped RomFS: the smithy's own craft and upgrade rows.

One row per `(number, level)` per weapon class, holding the **cumulative** materials to reach
that level from nothing. A level whose `weaponCreateW<table>.wcd` row (`rWeaponCreateData`, 38
bytes, key `mLevel, mNo`, items at +6 as {u16 item, u8 count, u8 key}, pieces at +26/+32) has
materials is the game's **craft** row for that number; every other level takes its
`weaponProcessW<table>.wpd` row (`rWeaponProcessData`, 32 bytes, key `mNo, mLevel`, items at +4
as {u16 item, u8 count}, pieces at +20/+26) as the **upgrade** step. Both sizes are exact for all
14 classes: `8 + 38*entries` and `8 + 32*entries`. The `.wpd` row of a level the create file also
lists is the create-from-a-base-weapon path and is skipped, so nothing is counted twice. A level
with no materials anywhere is a chain of zero, which the mod reads as a refusal, never a free
craft. Field names come from the DTI classes; layouts and the rule are in DEVELOPMENT.md.
"""
import argparse, struct
from pathlib import Path
TABLES = ['00', '01', '02', '03', '04', '06', '07', '08', '09', '10', '11', '12', '13', '14']

def steps(table, dir):
    """Return {(number, level): {item: count}}, craft row first, process row for the rest."""
    out, create = {}, {}
    for name, size, kind in ((f'weaponCreateW{table}.wcd', 38, 'create'), (f'weaponProcessW{table}.wpd', 32, 'process')):
        path = dir / name
        if not path.exists():
            raise ValueError(f'Missing {name} in {dir}')
        data = path.read_bytes()
        _, count = struct.unpack_from('<fI', data, 0)
        if len(data) != 8 + size * count:
            raise ValueError(f'{name}: {len(data)} bytes, {count} rows of {size} claimed')
        for i in range(count):
            o = 8 + size * i
            if kind == 'create':
                level, number = struct.unpack_from('<HH', data, o)
                pairs = struct.iter_unpack('<HBB', data[o + 6:o + 22])
                pieces = struct.iter_unpack('<HH', data[o + 26:o + 38])
            else:
                number, level = struct.unpack_from('<HH', data, o)
                ids, counts = struct.unpack_from('<4H', data, o + 4), struct.unpack_from('<4B', data, o + 12)
                pairs = zip(ids, counts, [0] * 4)
                pieces = struct.iter_unpack('<HH', data[o + 20:o + 32])
            step = {}
            for item, count, _ in pairs:
                if item and count:
                    step[item] = step.get(item, 0) + count
            for item, count in pieces:
                if item and count:
                    step[item] = step.get(item, 0) + count
            if kind == 'create':
                if step:
                    create[(number, level)] = step
            elif step:
                out[(number, level)] = step
    for key, step in create.items():
        out[key] = step
    return out

def pack(classes):
    head = bytearray(b'WLWP') + struct.pack('<II', 1, len(classes))
    body, index = bytearray(), []
    for table, steps_of_class in classes:
        start, rows_out, total, number = 12 + 16 * len(classes) + len(body), [], {}, None
        for (number_, level) in sorted(steps_of_class):
            if number_ != number:
                total, number = {}, number_
            for item, count in steps_of_class[(number_, level)].items():
                total[item] = total.get(item, 0) + count
            rows_out.append((number_, level, sorted(total.items())))
        for number_, level, items in rows_out:
            body += struct.pack('<HHB', number_, level, len(items))
            body += b''.join(struct.pack('<HH', item, count) for item, count in items)
        index.append((table, len(rows_out), start))
    for table, count, start in index:
        head += struct.pack('<HHII', table, 0, count, start) + b'\0' * 4  # 16 bytes per class
    return bytes(head + body)

def build(romfs):
    dir = Path(romfs) / 'nativeNX' / 'table'
    classes = [(int(table), steps(table, dir)) for table in TABLES]
    for table, steps_of_class in classes:
        if not steps_of_class:
            raise ValueError(f'weaponCreateW{table}/weaponProcessW{table} carry no rows')
    return pack(classes)

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('romfs', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    table = build(args.romfs)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(table)
    print('Wrote', args.output, len(table), 'bytes')
