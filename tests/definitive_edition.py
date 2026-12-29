#!/usr/bin/env python3
"""Check the quest table built over an installed MHGU Definitive Edition (6.1.0 or later) against the mod's own list.

    tests/definitive_edition.py DE_FOLDER

DE_FOLDER holds the mod's romfs/. The base RomFS is build.local.json's romfs. Every quest in quest_spawns.bin must have
its monsters, stage, area, intruder roll and frenzy crystals, and every quest's icons must match its monsters' lists.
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
    print('PASS: Definitive Edition %s: %d quests, %d monsters and %d crystal rolls equal its list'
          %(release,len(quests),sum(map(len,spawns.values())),rolls))


if __name__=='__main__':
    main()
