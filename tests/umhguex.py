#!/usr/bin/env python3
"""Check the quest table built beside the expansion mod umhguex against scripts/generate_quests.py's own reading.

    tests/umhguex.py DATA UMHGUEX_FOLDER

UMHGUEX_FOLDER holds the mod's romfs/. DATA holds what its plugin makes while it runs, from an emulated start: mem.bin
(the plugin's memory, loaded at 0x40000000), rows.bin (its reward rows), quests/q*.arc (the archives it hands the game).
The base RomFS is build.local.json's romfs.
"""
import struct
import sys
import tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
import generate_quests as plain
from paths import CONFIG
from definitive_edition import run_builder

ROW=468
ENEMIES='plugins/extend/enemies'


def records(rows):
    """(monster, quest level) -> the game's 462-byte record, from umhguex's loaded rows, five to a monster."""
    out={}
    for i in range(len(rows)//ROW):
        r=rows[i*ROW:(i+1)*ROW]
        monster=struct.unpack_from('<H',r,4)[0]
        if monster:
            pairs=b''.join(bytes(pair) for pair in zip(r[6:24],r[24:42]))
            out[monster,i%5]=struct.pack('<H',monster)+pairs+r[42:42+106*4]
    return out


def main():
    if len(sys.argv)!=3:
        sys.exit(__doc__)
    data,mod=(Path(arg).resolve() for arg in sys.argv[1:])
    rows=records((data/'rows.bin').read_bytes())
    quests=sorted((data/'quests').glob('q*.arc'))
    game=Path(CONFIG['romfs'])/'nativeNX'
    with tempfile.TemporaryDirectory() as tmp:
        out=Path(tmp)/'quests.bin'
        said=run_builder(Path(CONFIG['romfs']),out,'--layer',mod/'romfs','--umhguex',data)
        built=out.read_bytes()
        # The same quests and monsters as if they were the game's own files.
        merged=Path(tmp)/'romfs/nativeNX'
        for folder in ['loc/arc/quest','arc/enemy']:
            (merged/folder).mkdir(parents=True)
        for folder,sources in [('loc/arc/quest',[*(game/'loc/arc/quest').iterdir(),*quests]),
                               ('arc/enemy',[*(game/'arc/enemy').iterdir(),
                                             *(mod/'romfs/nativeNX'/ENEMIES).glob('*.arc')])]:
            for path in sources:
                link=merged/folder/path.name
                link.unlink(missing_ok=True)
                link.symlink_to(path.resolve())
        for path in ['loc/arc/quest.arc','loc/arc/result.arc','loc/arc/stage']:
            (merged/path).symlink_to((game/path).resolve())
        game_record=plain.Sources.breaks_table
        def breaks_table(self,monster,level):
            return rows.get((monster,level)) or game_record(self,monster,level)
        plain.Sources.breaks_table=breaks_table
        expected=plain.build(merged.parent)
    assert ' 0 skipped, 0 mismatched, 0 missed' in said,said
    assert built==expected,'the two tables differ'
    table=plain_table(built)
    for path in quests:
        assert int(path.stem[1:]) in table,path.name
    print(said.strip())
    print('PASS: %d umhguex quests and %d reward rows, equal to the generator byte for byte'%(len(quests),len(rows)))


def plain_table(data):
    """The quest IDs in the table."""
    return {struct.unpack_from('<I',data,24+i*8)[0] for i in range(struct.unpack_from('<I',data,8)[0])}


if __name__=='__main__':
    main()
