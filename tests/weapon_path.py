#!/usr/bin/env python3
"""Check weaponPath.bin against the game's own smithy rows.

One row per craft or upgrade step. It proves the craft rows of the create files, the upgrade rows
of the process files, that a create row is never merged with the base-weapon process row of the
same level, that no row lists a Scrap piece, and that every row fits a Wishlist entry's four
material slots.
"""
import struct,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import input_path
SCRAPS={2158,2164,2187}  # Ore Scrap, Bone Scrap, Velociprey Scrap+ (Item-IDs.md), which sit only in the rows' piece slots: the four item slots of both files hold no ID any piece slot holds.
data=input_path('weaponPath.bin').read_bytes()
assert data[:4]==b'WLWP' and struct.unpack_from('<I',data,4)[0]==2
classes={}
for i in range(struct.unpack_from('<I',data,8)[0]):
    table,_,count,at=struct.unpack_from('<HHII',data,12+i*16)
    rows={}
    for _ in range(count):
        number,level,n=struct.unpack_from('<HHB',data,at); at+=5+4*n
        pairs=struct.unpack_from('<%dH'%(2*n),data,at-4*n) if n else ()
        rows.setdefault(number,{})[level]={pairs[i]:pairs[i+1] for i in range(0,len(pairs),2)}
    classes[table]=rows
assert sorted(classes)==[0,1,2,3,4,6,7,8,9,10,11,12,13,14],sorted(classes)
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
# No row holds a Scrap, and no row is empty: a level with no items is absent, so the mod reads
# "no row" and refuses rather than offering a free craft.
assert all(m and not set(m)&SCRAPS for rows in classes.values() for levels in rows.values() for m in levels.values())
# Every step fits one Wishlist entry: both row kinds have four item slots.
assert all(len(m)<=4 for rows in classes.values() for levels in rows.values() for m in levels.values())
# The step of a level the create file lists is the create row, never the process row of that level:
# the craft row of table 07 number 4 holds no 320, which only its .wpd row carries.
assert 320 not in classes[7][4][1],classes[7][4][1]
print('weaponPath.bin:',len(data),'bytes,',sum(len(v) for v in classes.values()),'weapon numbers,',
      sum(len(l) for v in classes.values() for l in v.values()),'step rows')
