#!/usr/bin/env python3
"""Check the quest table built over an installed MHGU Definitive Edition (6.1.0 or later) against the mod's own list.

    tests/definitive_edition.py DE_FOLDER

DE_FOLDER holds the mod's romfs/. The base RomFS is build.local.json's romfs. Every quest in quest_spawns.bin must have
its monsters, stage, area, intruder roll and frenzy crystals, and every quest's icons must match its monsters' lists.
A map with its own fish (FI3U, from 7.0.0) must have those, at each bait and level, on the page and in the icons.
"""
import struct
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import CONFIG,MOD
from build import environment
from generate_quests import BAITS
from quest_table import CRYSTALS,FRENZY,Table


def build(romfs,de,out):
    """Run the plugin's quest builder (core/examples/build_quests.rs) over the base RomFS with the mod's on top."""
    env,rust=environment()
    args=[rust/'cargo','run','-q','--release','--locked','--config',MOD/'.cargo/vendor.toml','--manifest-path',
          MOD/'core/Cargo.toml','--target','x86_64-unknown-linux-gnu','--example','build_quests','--',
          romfs,out,'--layer',de/'romfs']
    return subprocess.run(list(map(str,args)),cwd=MOD.parent,env=env,check=True,capture_output=True,text=True).stdout


def quest_list(data):
    """(release, quest -> (stage, folder, chance), quest -> slot -> (monster, drops, weight), crystal lists)."""
    sections={tag:data[at:at+size] for tag,at,size in struct.iter_unpack('<4sII',data[32:32+12*data[6]])}
    def rows(tag,form):
        _,count,size=struct.unpack_from('<III',sections[tag])
        return [struct.unpack_from(form,sections[tag],12+i*size) for i in range(count)]
    spawns=defaultdict(dict)
    for quest,monster,_,drops,slot,_,weight in rows(b'SPWN','<IHHHBBB'):
        spawns[quest][slot]=(monster,drops,weight)
    crystals=[]
    for row in rows(b'DROP','<'+'BBH'*5):
        # One item can have two entries, for one and for two of it.
        chances=defaultdict(int)
        for k in range(0,15,3):
            if row[k]:
                chances[row[k+2]]+=row[k]
        assert sum(chances.values())==100,row
        crystals.append(dict(chances))
    return sections[b'RELE'][:-1].decode(),{q:rest for q,*rest in rows(b'QUST','<IBBB')},spawns,crystals


def own_fish(folder):
    """(area folder, level | bait << 4) -> [(area bit, {item: weight})] of the packages' FI3U chunks, hunter's baits."""
    out=defaultdict(list)
    for path in sorted(folder.glob('*.bin')):
        data=path.read_bytes()
        if data[:4]!=b'MH4P':
            continue
        count=struct.unpack_from('<H',data,6)[0]
        for tag,at,size in struct.iter_unpack('<4sII',data[32:32+12*count]):
            for row in range(at+4,at+size if tag==b'FI3U' else 0,36):
                place,area,bait,levels=data[row:row+4]
                weights=defaultdict(int)
                for percent,_,item in struct.iter_unpack('<BBH',data[row+4:row+36]):
                    if percent==255:
                        break
                    weights[item]+=percent
                if bait<BAITS and set(weights)-{0}:
                    for level in range(8):
                        if levels>>level&1:
                            out[place,level|bait<<4].append((1<<area,weights))
    return out


def main():
    if len(sys.argv)!=2:
        sys.exit(__doc__)
    de=Path(sys.argv[1])
    release,quests,spawns,crystals=quest_list((de/'romfs/nativeNX/mhgu_de/quest_spawns.bin').read_bytes())
    with tempfile.TemporaryDirectory() as tmp:
        out=Path(tmp)/'quests.bin'
        said=build(Path(CONFIG['romfs']),de,out)
        table=Table(out.read_bytes())
    assert ' 0 skipped, 0 mismatched' in said,said
    assert all(table.given(q)==[q['lists'][2],q['lists'][3],q['lists'][4]] for q in table.quests.values())
    assert all(sum(rows.values())==100 for lists in table.monsters.values() for _,rows in lists)
    rolls=0
    for quest,(stage,folder,chance) in quests.items():
        got,want=table.quests[quest],spawns[quest]
        slots=[want.get(slot,(0,0,0)) for slot in range(5)]
        assert got['monsters']==tuple(monster for monster,_,_ in slots),quest
        assert (got['map'],got['roll'],got['weights'])==(stage,chance,tuple(weight for *_,weight in slots)),quest
        assert not folder or got['gather_map']==folder,quest
        for slot,(monster,drops,_) in enumerate(slots):
            assert bool(drops)==bool(got['frenzy']>>slot&1),(quest,slot)
            if drops:
                assert table.monsters[monster,got['hagi'],CRYSTALS]==[(FRENZY,crystals[drops-1])],(quest,slot)
                rolls+=1
    fish=own_fish(de/'romfs/nativeNX/mhgu_de')
    for key,lists in fish.items():
        # A map no quest uses, or a level none has, still has its lists.
        got=table.fishing[key]
        assert [(area,set(rows)) for area,rows in got]==[(area,set(weights)-{0}) for area,weights in lists],key
        for (_,rows),(_,weights) in zip(got,lists):
            total=sum(weights.values())
            assert all(abs(percent-weights[item]*100/total)<=1 for item,percent in rows.items()),key
    own=0
    for quest in table.quests.values():
        if any(place==quest['gather_map'] for place,_ in fish):
            lists=[rows for bait in range(BAITS) for _,rows in fish[quest['gather_map'],quest['fish']|bait<<4]]
            assert quest['lists'][6]==set().union(*lists)-{0},quest
            own+=1
    print('PASS: %d quests on maps with their own fish, %d lists'%(own,sum(map(len,fish.values()))))
    print('PASS: Definitive Edition %s: %d quests, %d monsters and %d crystal rolls equal its list'
          %(release,len(quests),sum(map(len,spawns.values())),rolls))


if __name__=='__main__':
    main()
