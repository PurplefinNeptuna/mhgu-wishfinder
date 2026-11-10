#!/usr/bin/env python3
"""Check weaponPath.bin against the game's own smithy rows.

One row per weapon-list step: the craft rows of the create files, the upgrade and derive rows of the
process files, that a create row is never merged with the base-weapon process row of the same level,
that a level-1 step names the weapon it derives from only when nothing crafts it directly, the
0x8000 flag naming the rows that are the create file's own step, that no row lists a Scrap piece, and
that every row fits a WishFinder entry's four material slots.
"""
import struct,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import CONFIG, input_path
SCRAPS={2158,2164,2187}  # Ore Scrap, Bone Scrap, Velociprey Scrap+ (Item-IDs.md), which sit only in the rows' piece slots: the four item slots of both files hold no ID any piece slot holds.
data=input_path('weaponPath.bin').read_bytes()
assert data[:4]==b'WLWP' and struct.unpack_from('<I',data,4)[0]==5
classes, parent_rows, crafted_rows = {}, {}, {}
for i in range(struct.unpack_from('<I',data,8)[0]):
    table,_,count,at=struct.unpack_from('<HHII',data,12+i*16)
    rows,parents,crafted={},{},set()
    for _ in range(count):
        number,row_level,n=struct.unpack_from('<HHB',data,at); parent=data[at+5:at+8]; at+=8+4*n
        level=row_level&0x7fff
        assert 0<level<=15,(table,number,row_level)
        if row_level&0x8000: crafted_rows.setdefault(table,set()).add((number,level))
        pairs=struct.unpack_from('<%dH'%(2*n),data,at-4*n) if n else ()
        rows.setdefault(number,{})[level]={pairs[i]:pairs[i+1] for i in range(0,len(pairs),2)}
        if parent!=(b'\0'*3): parents[(number,level)]=tuple(parent)
    classes[table]=rows; parent_rows[table]=parents
assert sorted(classes)==[0,1,2,3,4,6,7,8,9,10,11,12,13,14,0x101,0x102,0x103,0x104,0x105],sorted(classes)
# Armor: one level-1 craft per piece, its armorCreateA0N item slots. Number 1 of types 1 and 2 is
# Leather Headgear (527 x1, 318 x1) and Leather Vest (519 x1, 407 x1), which the game's own forge rows
# showed in the 2026-11-09 MHGURecomp run.
assert classes[0x101][1]=={1:{527:1,318:1}} and classes[0x102][1]=={1:{519:1,407:1}},(classes[0x101][1],classes[0x102][1])
assert all(list(levels)==[1] and (n,1) in crafted_rows[t] for t in range(0x101,0x106) for n,levels in classes[t].items())
assert all(len(classes[t])>500 for t in range(0x101,0x106)),[len(classes[t]) for t in range(0x101,0x106)]
# A craft record lists every series that shares its recipe: Bnahabra X blademaster 798 and its gunner
# twin 799 (armorSeriesData: Bnahabra Hat X / Headpiece X) both craft from record (798, 799, 0, 0).
assert all(classes[t][798]==classes[t][799] and classes[t][799] for t in range(0x101,0x106)),[classes[t].get(799) for t in range(0x101,0x106)]
# The rows of a class are written in (number, level) order.
for table,rows in classes.items():
    assert list(rows)==sorted(rows),table
    for number,levels in rows.items():
        assert list(levels)==sorted(levels),(table,number)
# Table 07 number 1 level 1 is its .wcd item slots: 318 x3, 319 x2. The two pieces of that row
# (2158 Ore Scrap) are Scraps, not a hunter cost, and the game's own smithy row leaves them out.
assert classes[7][1][1]=={318:3,319:2},classes[7][1][1]
# Table 07 number 4 level 1 is its .wcd row without its 2158 x2 piece; the .wpd row of the same
# level (325 x3, 324 x2, 320 x10, piece 2158 x2) is the skipped create-from-base path, so 320 is
# absent and 318 is 15.
assert classes[7][4][1]=={325:5,324:2,318:15,392:10},classes[7][4][1]
# Upgrade steps are the .wpd rows on their own, read as four interleaved {u16 item, u8 count}:
# table 13 number 12 level 2 is 599 x4, 409 x2 and level 3 is 710 x3, 602 x1.
assert classes[13][12][2]=={599:4,409:2},classes[13][12][2]
assert classes[13][12][3]=={710:3,602:1},classes[13][12][3]
# A parent is a level-1 step only, of the same class, and the weapon it names has a step of its own:
# Kiranico's tree agrees, 'Petrified Blade LV2 down to Defender LV1' and 'Petrified Daggers LV3 down
# to Type 51 Macerators LV1', which are the two rows the game charges as derives rather than crafts.
for table,parents in parent_rows.items():
    for (number,level),(parent_table,parent_number,parent_level) in parents.items():
        assert level==1 and parent_table==table,(table,number,level)
        assert parent_number in classes[table] and parent_level in classes[table][parent_number],(table,number)
        assert (parent_number,parent_level)!=(number,level),(table,number)
assert (8,1) in parent_rows[0] and parent_rows[0][(8,1)][1:]==(1,2),parent_rows[0].get((8,1))
assert parent_rows[11][(6,1)][1:]==(1,3),parent_rows[11].get((6,1))
# A level-1 step that some weapon derives from has no parent of its own: the list prices its craft.
assert (1,1) not in parent_rows[0] and (1,1) not in parent_rows[11]
# A step the game charges nothing for is a row with no items, not an absent level: table 00 number 1
# has an empty process row at LV2, and the line runs unbroken from its craft to LV11.
assert classes[0][1][2]=={},classes[0][1]
assert all(level in classes[0][1] for level in range(1,12)),classes[0][1]
# No row holds a Scrap. A level neither file lists is absent, so the mod reads "no row" and refuses
# it, while a row with no items at all is a step the game charges nothing for.
assert all(not set(m)&SCRAPS for rows in classes.values() for levels in rows.values() for m in levels.values())
# Every step fits one WishFinder entry: both row kinds have four item slots.
assert all(len(m)<=4 for rows in classes.values() for levels in rows.values() for m in levels.values())
# Level 1 of a number the create file lists is the create row, never the process row of that level:
# the craft row of table 07 number 4 holds no 320, which only its .wpd row carries.
assert 320 not in classes[7][4][1],classes[7][4][1]
# Above level 1 a chain pays the upgrade: table 00 number 8 has a create row at level 6 (329 x20 ...),
# which is a separate shortcut to that level, and its process row stays the step.
assert classes[0][8][6]=={1774:1,332:2,324:5},classes[0][8][6]
# The level word's 0x8000 flag says the shipped row is the create file's own, which is what
# `wishfinder_weapon_step` keys as a craft and the panel shows as one. A level above 1 whose create
# row loses to its priced process row keeps that process row and no flag: table 00 number 8
# 'Defender' level 6.
from generate_weapon_path import TABLES, crafts
from paths import CONFIG
romfs=Path(CONFIG['romfs'])/'nativeNX'/'table'
priced={int(table):crafts(table,romfs) for table in TABLES}
for table,rows in priced.items():
    for (number,level),step in rows.items():
        shipped=classes[table].get(number,{}).get(level)
        flagged=(number,level) in crafted_rows.get(table,set())
        assert shipped is not None or level==1,(table,number,level)
        if shipped is not None:
            assert flagged==(shipped==step),(table,number,level,sorted(step.items()))
assert (1,1) in crafted_rows[0], "Petrified Blade 1 is priced by the create file"
assert (1,2) not in crafted_rows[0], "its level 2 is the upgrade screen's step"
assert classes[0][1][2]=={} and (1,2) not in crafted_rows[0], "the free step keeps its process row and reads as an upgrade"
assert (8,1) not in crafted_rows[0], "Defender 1 derives, so the panel calls it an upgrade"
assert (8,6) not in crafted_rows[0], "and its level 6 keeps the upgrade row the chain pays"
weapons={t:v for t,v in classes.items() if t<0x100}
print('weaponPath.bin:',len(data),'bytes,',sum(len(v) for v in weapons.values()),'weapon numbers,',
      sum(len(l) for v in weapons.values() for l in v.values()),'weapon step rows,',
      sum(len(v) for t,v in classes.items() if t>=0x100),'armor pieces')
