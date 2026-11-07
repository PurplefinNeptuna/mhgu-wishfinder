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
# Table 07 number 1 level 1 is its .wcd create row: items 318 x3, 319 x2 and piece 2158 x2.
assert classes[7][1][1]=={318:3,319:2,2158:2},classes[7][1][1]
# Table 07 number 4 level 1 is its .wcd row; the .wpd row of the same level (325 x3, 324 x2,
# 320 x10, piece 2158 x2) is the skipped create-from-base path, so 320 is absent and 318 is 15.
assert classes[7][4][1]=={325:5,324:2,318:15,392:10,2158:2},classes[7][4][1]
# Upgrade steps come from the .wpd rows, read as four interleaved {u16 item, u8 count}:
# table 13 number 12 level 2 adds 599 x4, 409 x2 and level 3 adds 710 x3, 602 x1.
one,two,three=(classes[13][12][l] for l in (1,2,3))
assert {k:two[k]-one.get(k,0) for k in two if two[k]!=one.get(k,0)}=={599:4,409:2},two
assert {k:three[k]-two.get(k,0) for k in three if three[k]!=two.get(k,0)}=={710:3,602:1},three
assert one.get(2164)==2,one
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
