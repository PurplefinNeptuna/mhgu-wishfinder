#!/usr/bin/env python3
"""Build weaponPath.bin from a dumped RomFS: the Smithy's own weapon steps.

One row per step per weapon class, holding **that step's** items and nothing else: no running sum
over the chain and no piece slots. A **forge** row is a `weaponCreateW<table>.wcd` row
(`rWeaponCreateData`, 38 bytes, key `mLevel, mNo`, items at +6 as four {u16 item, u8 count, u8 key},
pieces at +26 as three {u16 piece, u16 count}): the Forge list makes that level directly, and `mLevel`
is that level, not always 1 (table 02 number 5's only create row is level 5: Great Nova's forge makes
Super Nova Lv5, seen in game). An **upgrade** row is a `weaponProcessW<table>.wpd` row
(`rWeaponProcessData`, 32 bytes, key `mNo, mLevel`, items at +4 as four {u16 item, u8 count} of three
bytes each, u16 mCategory and u16 mRank at +16, pieces at +20 as three {u16 piece, u16 count}): the
Upgrade Equipment screen's step from the level below, or at level 1 the derive from another weapon.
Both sizes are exact for all 14 classes, `8 + 38*entries` and `8 + 32*entries`. A level both files
price keeps both rows, the forge first: the 127 create rows above level 1 (table 00 number 8
'Defender' at level 6 among them) all have a process row at their level, and 253 level-1 create rows
belong to numbers some weapon also derives into. Level 1's process row of a number the create file
prices and nothing derives into is dropped: no screen offers it. A level with neither row is absent,
which the mod reads as a refusal, never a free craft. The row head's level word carries bit 15 on a
forge row and 0 on an upgrade row, which is what decides whether `wishfinder_weapon_step` keys it as
a craft or as the upgrade the game's Upgrade Equipment screen reports.

A level-1 upgrade row carries the weapon that step derives from, from
`weaponNNBaseData.wNNd`
(`cWeaponNNBaseData` minus its vft pointer: `mIndex u32` then the fields packed, one record per
number in index order, the record size being `(len - 8) / entries` and varying per class between 32
and 34). Its last ten bytes are five `{u8 deriveLv, u8 deriveID}` pairs: this weapon at `deriveLv`
derives into number `deriveID` at its level 1. Inverting that gives the parent of a level-1 row,
which is the only way to reach the numbers with no path of their own: table 11 number 6 has no
create row, and Kiranico's own tree says 'Petrified Daggers LV3 ↓ Type 51 Macerators LV1', which is
what table 11 number 1's pair (3, 6) says. Where several weapons derive into the same number, the
parent is the one with the lowest level, then the lowest number, so the chain is the shortest one the
game lists.

The piece slots are left out on purpose. Measured over all 14 classes, the three piece slots hold 337
distinct item IDs and the four item slots hold 1,733, with no ID in common: the pieces are not another
copy of what a step charges, and the three Scrap IDs (2158 Ore Scrap, 2164 Bone Scrap, 2187
Velociprey Scrap+) appear only in piece slots. The game's own runtime row carries four items and no
piece slots, and 22 of the 25 distinct material groups KatSmithy logged equal the row this script
builds for the same number and level (work/wishfinder-katsmithy-bridge/FINDINGS.md, "The smithy
tables"). One step per row because the game shows one step per screen and a WishFinder entry holds four
materials, so a row is its eight-byte head plus four bytes per item, and the four-item limit per row is
checked here and in tests/weapon_path.py.
Armor pieces follow as five more classes, `ARMOR_CLASS + type` for types 1..5 (head to legs), from
`armorCreateA00..04.acrd` (42-byte records after the 8-byte header: u16 number at +0, four
{u16 item, u8 count, u8} at +10, piece slots after them, left out like the weapons'). A piece has one
step, its level-1 craft, flagged as a create row. Number 1 of types 1 and 2 hold 527 x1, 318 x1
(Leather Headgear) and 519 x1, 407 x1 (Leather Vest), which the game's own forge rows showed in the
2026-11-09 MHGURecomp run.
Field names come from the DTI classes; layouts and the rules are in DEVELOPMENT.md.
"""
import argparse
import struct
from pathlib import Path
TABLES = ['00', '01', '02', '03', '04', '06', '07', '08', '09', '10', '11', '12', '13', '14']
MAX_ITEMS = 4  # both rows have four item slots, and a WishFinder entry holds four materials.
ARMOR_CLASS = 0x100  # class id of armor type t is ARMOR_CLASS + t, clear of the weapon tables 0..14
VERSION = 6
FORGE, UPGRADE = 0, 1  # a row's kind, the last part of its key; the forge row sorts first

def steps(table, dir):
    """Return {(number, level, kind): ({item: count}, (parent_table, parent_number, parent_level))}."""
    create = crafts(table, dir)
    path = dir / f'weaponProcessW{table}.wpd'
    if not path.exists():
        raise ValueError(f'Missing weaponProcessW{table}.wpd in {dir}')
    data = path.read_bytes()
    _, count = struct.unpack_from('<fI', data, 0)
    if len(data) != 8 + 32 * count:
        raise ValueError(f'{path.name}: {len(data)} bytes, {count} rows of 32 claimed')
    out = {}
    for i in range(count):
        o = 8 + 32 * i
        number, level = struct.unpack_from('<HH', data, o)
        step = {}
        for item, cnt in struct.iter_unpack('<HB', data[o + 4:o + 16]):  # u16 item, u8 count
            if item and cnt:
                step[item] = step.get(item, 0) + cnt
        # A row the game gives no materials is a real step the player still performs, and stays
        # unless a create row prices its level. Only a level no file lists is absent.
        if len(step) > MAX_ITEMS:
            raise ValueError(f'{path.name} {number} level {level}: {len(step)} items')
        out[(number, level, UPGRADE)] = (step, (0, 0, 0))
    for (number, level), step in create.items():
        out[(number, level, FORGE)] = (step, (0, 0, 0))
    for number, parent in parents(table, dir).items():
        forged = (number, 1, FORGE) in out
        if (number, 1, UPGRADE) in out:
            if parent[0] > 255:  # a parent past one byte: the forge stands alone, as in weapon_build.rs
                if forged:
                    continue
                raise ValueError(f'weapon{table}BaseData: parent number {parent[0]} past one byte')
            out[(number, 1, UPGRADE)] = (out[(number, 1, UPGRADE)][0], (int(table), parent[0], parent[1]))
        elif not forged:  # a derive with no process row is priced by its forge alone
            raise ValueError(f'weapon{table}BaseData derives into number {number}, which has no level 1 row')
    forged = {number for (number, level, kind) in out if level == 1 and kind == FORGE}
    return {k: v for k, v in out.items() if not (k[1] == 1 and k[2] == UPGRADE and v[1] == (0, 0,
            0) and k[0] in forged)}


def crafts(table, dir):
    """{(number, level): {item: count}} of the Create screen's rows."""
    path = dir / f'weaponCreateW{table}.wcd'
    if not path.exists():
        raise ValueError(f'Missing weaponCreateW{table}.wcd in {dir}')
    data = path.read_bytes()
    _, count = struct.unpack_from('<fI', data, 0)
    if len(data) != 8 + 38 * count:
        raise ValueError(f'{path.name}: {len(data)} bytes, {count} rows of 38 claimed')
    out = {}
    for i in range(count):
        o = 8 + 38 * i
        level, number = struct.unpack_from('<HH', data, o)
        step = {}
        for item, cnt, _ in struct.iter_unpack('<HBB', data[o + 6:o + 22]):
            if item and cnt:
                step[item] = step.get(item, 0) + cnt
        if len(step) > MAX_ITEMS:
            raise ValueError(f'{path.name} {number} level {level}: {len(step)} items')
        if step:
            out[(number, level)] = step
    return out

def parents(table, dir):
    """{number: (parent_number, parent_level)}: the shortest derive the game lists for that number."""
    path = dir / f'weapon{table}BaseData.w{table}d'
    if not path.exists():
        raise ValueError(f'Missing {path.name} in {dir}')
    data = path.read_bytes()
    _, count = struct.unpack_from('<fI', data, 0)
    record, rest = divmod(len(data) - 8, count)
    if rest or record < 10:
        raise ValueError(f'{path.name}: {len(data)} bytes is not {count} packed records')
    best = {}
    for i in range(count):
        pairs = data[8 + record * i + record - 10:8 + record * i + record]
        for level, target in struct.iter_unpack('<BB', pairs):
            if level == 0 or target == 0:
                continue
            if target not in best or (level, i) < best[target]:
                best[target] = (level, i)
    return {target: (number, level) for target, (level, number) in best.items()}

def armor(piece, dir):
    """{(number, 1, FORGE): ({item: count}, (0, 0, 0))} of armorCreateA0<piece>: one craft per armor piece."""
    path = dir / f'armorCreateA0{piece}.acrd'
    if not path.exists():
        raise ValueError(f'Missing {path.name} in {dir}')
    data = path.read_bytes()
    _, count = struct.unpack_from('<fI', data, 0)
    if len(data) != 8 + 42 * count:
        raise ValueError(f'{path.name}: {len(data)} bytes, {count} rows of 42 claimed')
    out = {}
    for i in range(count):
        o = 8 + 42 * i
        # A record lists up to four series that share its recipe: a blademaster set and its gunner
        # twin (798, 799 for Bnahabra X), each crafted under its own number.
        numbers = [n for n in struct.unpack_from('<4H', data, o) if n]
        step = {}
        for item, cnt, _ in struct.iter_unpack('<HBB', data[o + 10:o + 26]):
            if item and cnt:
                step[item] = step.get(item, 0) + cnt
        for number in numbers:
            if (number, 1, FORGE) in out:
                raise ValueError(f'{path.name}: number {number} twice')
            if step:
                out[(number, 1, FORGE)] = (step, (0, 0, 0))
    return out

def pack(classes):
    head = bytearray(b'WLWP') + struct.pack('<II', VERSION, len(classes))
    body, index = bytearray(), []
    for table, steps_of_class in classes:
        start, rows = 12 + 16 * len(classes) + len(body), 0
        for (number, level, kind) in sorted(steps_of_class):
            items, parent = steps_of_class[(number, level, kind)]
            body += struct.pack('<HHB', number, level | (0x8000 if kind == FORGE else 0), len(items)) + bytes(parent)
            body += b''.join(struct.pack('<HH', item, count) for item, count in sorted(items.items()))
            rows += 1
        index.append((table, rows, start))
    for table, count, start in index:
        head += struct.pack('<HHII', table, 0, count, start) + b'\0' * 4  # 16 bytes per class
    return bytes(head + body)

def build(romfs):
    dir = Path(romfs) / 'nativeNX' / 'table'
    classes = [(int(table), steps(table, dir)) for table in TABLES]
    classes += [(ARMOR_CLASS + 1 + piece, armor(piece, dir)) for piece in range(5)]
    for table, steps_of_class in classes:
        if not steps_of_class:
            raise ValueError(f'class {table} carries no rows')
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
