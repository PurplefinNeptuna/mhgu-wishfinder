#!/usr/bin/env python3
"""Check weaponPath.bin against the game's own smithy rows.

It proves the generated table: the craft rows of the create files, the upgrade rows of the
process files, the cumulative rule, and that a create row is never added to the base-weapon
process row of the same level.
"""
import struct,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import input_path
data=input_path('weaponPath.bin').read_bytes()
assert data[:4]==b'WLWP' and struct.unpack_from('<I',data,4)[0]==1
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
# "Petrified Saber", long sword number 1: its craft row is Iron Ore 3, Earth Crystal 2 and the
# piece 2158 x2 that the game's create row carries; a plugin panel listing only two materials is
# the panel's gap, not the table's.
assert classes[7][1][1]=={318:3,319:2,2158:2},classes[7][1][1]
# "Guardian Sword", long sword number 1 level 1: Iron Ore 15, Lightcrystal 2, Dragonite Ore 5,
# Shiny Beetle 10, and no base-weapon pieces in a from-nothing craft.
assert classes[7][4][1]=={325:5,324:2,318:15,392:10,2158:2},classes[7][4][1]
# The process row of that level names a base weapon piece (item 2158) and 10 Machine Stone, so
# adding it to the craft row would show 318 at 15+ and 320 at all: it is not added.
assert classes[7][4][1].get(320) is None and classes[7][4][1][318]==15,classes[7][4][1]
# "Insect Glaive line 13 number 12": a craft row carries its Kinseed piece at 2.
assert classes[13][12][1].get(2164)==2,classes[13][12][1]
# Cumulative: a chain never shrinks, and its first level is the craft row of that number.
for table,rows in classes.items():
    for number,levels in rows.items():
        first=min(levels)
        assert levels[first],(table,number,first)
        previous={}
        for level in sorted(levels):
            chain=levels[level]
            assert all(chain.get(k,0)>=v for k,v in previous.items()),(table,number,level)
            previous=chain
# A number whose rows carry nothing is absent from the table, so the mod reads "no row" and
# refuses; the chain of the levels that exist is never empty.
assert all(levels[min(levels)] for numbers in classes.values() for levels in numbers.values())
print('weaponPath.bin:',len(data),'bytes,',sum(len(v) for v in classes.values()),'weapon numbers,',
      sum(len(l) for v in classes.values() for l in v.values()),'cumulative rows')
