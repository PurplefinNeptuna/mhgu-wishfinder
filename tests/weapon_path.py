#!/usr/bin/env python3
"""Check weaponPath.bin against the game's own smithy rows.

One row per Smithy step: every create row as a forge row (flag 0x8000) at its own level, every process
row as an upgrade row, both kept where a level has both (the forge first), the level-1 process row of a
number the create file prices dropped only when nothing derives into it. A parent sits on a level-1
upgrade row only, and every derive the game lists has one unless the number has no process row. No row
lists a Scrap piece, and every row fits a WishFinder entry's four material slots.
"""
import struct
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import CONFIG, input_path
# Ore Scrap, Bone Scrap, Velociprey Scrap+ (Item-IDs.md), which sit only in the rows' piece slots:
# the four item slots of both files hold no ID any piece slot holds.
SCRAPS={2158,2164,2187}
F,U='F','U'  # forge row, upgrade row
data=input_path('weaponPath.bin').read_bytes()
assert data[:4]==b'WLWP' and struct.unpack_from('<I',data,4)[0]==6
# classes[table][number][level][kind] = {item: count}; parents[table][(number, level)] on upgrade rows.
classes, parent_rows = {}, {}
for i in range(struct.unpack_from('<I',data,8)[0]):
    table,_,count,at=struct.unpack_from('<HHII',data,12+i*16)
    rows,parents,order={},{},[]
    for _ in range(count):
        number,row_level,n=struct.unpack_from('<HHB',data,at)
        parent=data[at+5:at+8]
        at+=8+4*n
        level,kind=row_level&0x7fff,(F if row_level&0x8000 else U)
        assert 0<level<=15,(table,number,row_level)
        order.append((number,level,kind!=F))
        pairs=struct.unpack_from('<%dH'%(2*n),data,at-4*n) if n else ()
        rows.setdefault(number,{}).setdefault(level,{})[kind]={pairs[i]:pairs[i+1] for i in range(0,len(pairs),2)}
        if parent!=(b'\0'*3):
            assert kind==U and level==1,(table,number,level,kind)
            parents[(number,level)]=tuple(parent)
    # The rows of a class are written in (number, level) order, the forge before the upgrade.
    assert order==sorted(order) and len(set(order))==len(order),table
    classes[table]=rows
    parent_rows[table]=parents
assert sorted(classes)==[0,1,2,3,4,6,7,8,9,10,11,12,13,14,0x101,0x102,0x103,0x104,0x105],sorted(classes)
# Armor: one level-1 forge per piece, its armorCreateA0N item slots. Number 1 of types 1 and 2 is
# Leather Headgear (527 x1, 318 x1) and Leather Vest (519 x1, 407 x1), which the game's own forge rows
# showed in a MHGURecomp run.
assert classes[0x101][1]=={1:{F:{527:1,318:1}}} and classes[0x102][1]=={1:{F:{519:1,407:1}}},(classes[0x101][1],
        classes[0x102][1])
assert all(list(levels)==[1] and list(levels[1])==[F] for t in range(0x101,0x106) for levels in classes[t].values())
assert all(len(classes[t])>500 for t in range(0x101,0x106)),[len(classes[t]) for t in range(0x101,0x106)]
# A craft record lists every series that shares its recipe: Bnahabra X blademaster 798 and its gunner
# twin 799 (armorSeriesData: Bnahabra Hat X / Headpiece X) both craft from record (798, 799, 0, 0).
assert all(classes[t][798]==classes[t][799] and classes[t][799] for t in range(0x101,
        0x106)),[classes[t].get(799) for t in range(0x101,0x106)]
weapons={t:v for t,v in classes.items() if t<0x100}
# Table 07 number 1 level 1 is its .wcd item slots: 318 x3, 319 x2. The two pieces of that row
# (2158 Ore Scrap) are Scraps, not a hunter cost, and the game's own smithy row leaves them out.
assert classes[7][1][1]=={F:{318:3,319:2}},classes[7][1][1]
# Table 07 number 4 level 1 is forged (325 x5, 324 x2, 318 x15, 392 x10, its 2158 x2 piece left out)
# or derived from number 1 at level 4 (325 x3, 324 x2, 320 x10).
assert classes[7][4][1]=={F:{325:5,324:2,318:15,392:10},U:{325:3,324:2,320:10}},classes[7][4][1]
assert parent_rows[7][(4,1)]==(7,1,4),parent_rows[7].get((4,1))
# Upgrade steps are the .wpd rows on their own, read as four interleaved {u16 item, u8 count}:
# table 13 number 12 level 2 is 599 x4, 409 x2 and level 3 is 710 x3, 602 x1.
assert classes[13][12][2]=={U:{599:4,409:2}},classes[13][12][2]
assert classes[13][12][3]=={U:{710:3,602:1}},classes[13][12][3]
# The tester's two screens (hammer table 02). Bone Bludgeon (38) level 1: forged with Iron Ore 3 and
# Jumbo Bone 3, or upgraded from Bone Hammer (25) 2 with Iron Ore 2, Mystery Bone 2, Jumbo Bone 1.
assert classes[2][38][1]=={F:{318:3,424:3},U:{318:2,410:2,424:1}},classes[2][38][1]
assert parent_rows[2][(38,1)]==(2,25,2),parent_rows[2].get((38,1))
# Great Nova (5) level 1 is only the upgrade from Petrified Hammer 4; its one create row is level 5
# (Purecrystal 3, Commendation G 5, Eltalite Ore 5, Thunder Sac 6), which makes Super Nova 5 in game,
# and the upgrade from level 4 stays beside it.
assert classes[2][5][1]=={U:{324:2,325:5,387:6}} and parent_rows[2][(5,1)]==(2,1,4),classes[2][5][1]
assert classes[2][5][5]=={F:{333:3,1774:5,330:5,464:6},U:{332:6,1532:2,500:5}},classes[2][5][5]
# Above level 1 a forge is a shortcut beside the upgrade: table 00 number 8 'Defender' level 6.
assert classes[0][8][6]=={F:{329:20,330:7,1774:5,333:1},U:{1774:1,332:2,324:5}},classes[0][8][6]
# A parent is a level-1 step only, of the same class, and the weapon it names has a step of its own:
# Kiranico's tree agrees, 'Petrified Blade LV2 down to Defender LV1' and 'Petrified Daggers LV3 down
# to Type 51 Macerators LV1'.
for table,parents in parent_rows.items():
    for (number,level),(parent_table,parent_number,parent_level) in parents.items():
        assert level==1 and parent_table==table,(table,number,level)
        assert parent_number in classes[table] and parent_level in classes[table][parent_number],(table,number)
        assert (parent_number,parent_level)!=(number,level),(table,number)
assert parent_rows[0][(8,1)][1:]==(1,2),parent_rows[0].get((8,1))
assert parent_rows[11][(6,1)][1:]==(1,3),parent_rows[11].get((6,1))
# A level-1 step that nothing derives into has no parent: Petrified Blade 1 and Petrified Daggers 1.
assert (1,1) not in parent_rows[0] and (1,1) not in parent_rows[11]
# A step the game charges nothing for is a row with no items, not an absent level: table 00 number 1
# has an empty process row at LV2, and the line runs unbroken from its forge to LV11.
assert classes[0][1][2]=={U:{}},classes[0][1]
assert all(level in classes[0][1] for level in range(1,12)),classes[0][1]
# No row holds a Scrap, and every step fits one WishFinder entry: both row kinds have four item slots.
steps=[m for rows in classes.values() for levels in rows.values() for kinds in levels.values() for m in kinds.values()]
assert all(not set(m)&SCRAPS for m in steps) and all(len(m)<=4 for m in steps)
# Against the game's own files: every create row is a forge row with its items; every process row is
# an upgrade row, except level 1 of a number the create file prices and nothing derives into; every
# derive the game lists sits on its level-1 upgrade row.
from generate_weapon_path import TABLES, crafts, parents
romfs=Path(CONFIG['romfs'])/'nativeNX'/'table'
both=both_level_one=0
for t in TABLES:
    table,rows=int(t),weapons[int(t)]
    forged=crafts(t,romfs)
    derived=parents(t,romfs)
    for (number,level),step in forged.items():
        assert rows[number][level][F]==step,(table,number,level)
    data_p=(romfs/f'weaponProcessW{t}.wpd').read_bytes()
    for i in range(struct.unpack_from('<I',data_p,4)[0]):
        number,level=struct.unpack_from('<HH',data_p,8+32*i)
        dropped=level==1 and (number,1) in forged and number not in derived
        assert (U in rows.get(number,{}).get(level,{}))!=dropped,(table,number,level)
    for number,(parent_number,parent_level) in derived.items():
        if U in rows[number][1]:
            assert parent_rows[table][(number,1)]==(table,parent_number,parent_level),(table,number)
    for number,levels in rows.items():
        for level,kinds in levels.items():
            if len(kinds)==2:
                both+=1
                both_level_one+=level==1
# The counts the docs give: 380 levels made both ways, 253 of them level 1 and 127 above it.
assert (both,both_level_one)==(380,253),(both,both_level_one)
print('weaponPath.bin:',len(data),'bytes,',sum(len(v) for v in weapons.values()),'weapon numbers,',
      sum(len(k) for v in weapons.values() for l in v.values() for k in l.values()),'weapon step rows,',
      both,'levels with a forge and an upgrade,',
      sum(len(v) for t,v in classes.items() if t>=0x100),'armor pieces')
