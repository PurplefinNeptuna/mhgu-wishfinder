#!/usr/bin/env python3
"""Build weaponPath.bin from a dumped RomFS: the smithy's own craft and upgrade rows.

One row per `(number, level)` per weapon class, holding **that step's** items and nothing else:
no running sum over the chain and no piece slots. A level whose `weaponCreateW<table>.wcd` row
(`rWeaponCreateData`, 38 bytes, key `mLevel, mNo`, items at +6 as {u16 item, u8 count, u8 key},
pieces at +26/+32) has materials is the game's **craft** row for that number; every other level
takes its `weaponProcessW<table>.wpd` row (`rWeaponProcessData`, 32 bytes, key `mNo, mLevel`,
items at +4 as four interleaved {u16 item, u8 count}, pieces at +20/+26) as the **upgrade** step.
Both sizes are exact for all 14 classes: `8 + 38*entries` and `8 + 32*entries`. The `.wpd` row of
a level the create file also lists is the create-from-a-base-weapon path and is skipped, so
nothing is counted twice. A level with no materials is absent, which the mod reads as a refusal,
never a free craft.

The piece slots are left out on purpose. Measured over all 14 classes, the three piece slots hold 337
distinct item IDs and the four item slots hold 1,733, with no ID in common: the pieces are not another
copy of what a step charges. The three Scrap IDs (2158 Ore Scrap, 2164 Bone Scrap, 2187 Velociprey
Scrap+) appear only in piece slots. The game's own runtime row carries four items and no piece slots,
and all 700 material groups KatSmithy logged equal a create row's four items
(work/wishlist-katsmithy-bridge/FINDINGS.md, "KatSmithy's material panel"). One step per
row because the game shows one step per screen and a Wishlist entry holds four materials, which is
one step: `rows` x 10, and the four-item limit per row is checked here and in tests/weapon_path.py.
Field names come from the DTI classes; layouts and the rule are in DEVELOPMENT.md.
"""
import argparse, struct
from pathlib import Path
TABLES = ['00', '01', '02', '03', '04', '06', '07', '08', '09', '10', '11', '12', '13', '14']
MAX_ITEMS = 4  # both rows have four item slots, and a Wishlist entry holds four materials.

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
            else:
                number, level = struct.unpack_from('<HH', data, o)
                pairs = ((item, count, 0) for item, count in struct.iter_unpack('<HB', data[o + 4:o + 16]))
            step = {}
            for item, count, _ in pairs:
                if item and count:
                    step[item] = step.get(item, 0) + count
            if len(step) > MAX_ITEMS:
                raise ValueError(f'{name} {kind} {number} level {level}: {len(step)} items')
            if kind == 'create':
                if step:
                    create[(number, level)] = step
            elif step:
                out[(number, level)] = step
    for key, step in create.items():
        out[key] = step
    return out

def pack(classes):
    head = bytearray(b'WLWP') + struct.pack('<II', 2, len(classes))
    body, index = bytearray(), []
    for table, steps_of_class in classes:
        start, rows = 12 + 16 * len(classes) + len(body), 0
        for (number, level) in sorted(steps_of_class):
            items = sorted(steps_of_class[(number, level)].items())
            body += struct.pack('<HHB', number, level, len(items))
            body += b''.join(struct.pack('<HH', item, count) for item, count in items)
            rows += 1
        index.append((table, rows, start))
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
