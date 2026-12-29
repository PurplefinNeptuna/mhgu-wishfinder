#!/usr/bin/env python3
"""Run the plugin's own readers over the game files in $MHGU_ROMFS and check values known from the game."""
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
import build
ROMFS=os.environ['MHGU_ROMFS']
env,rust=build.environment()
def example(name,*args):
    command=[rust/'cargo','run','-q','--release','--locked','--config',build.MOD/'.cargo/vendor.toml',
             '--manifest-path',build.MOD/'core/Cargo.toml','--target','x86_64-unknown-linux-gnu','--example',name,
             '--',*args]
    return subprocess.run(list(map(str,command)),cwd=build.MOD.parent,env=env,check=True,capture_output=True,
                          text=True).stdout
with tempfile.TemporaryDirectory(prefix='wishfinder-files-') as folder:
    # Quest files: every quest of 1.4.0, and "URGENT: COAL MINERS NEEDED" (1011012) giving item 448 at 100%.
    out=Path(folder)/'quests.bin'
    example('build_quests',ROMFS,out)
    data=out.read_bytes()
    count,=struct.unpack_from('<I',data,8)
    index=dict(struct.unpack_from('<II',data,24+i*8) for i in range(count))
    assert count==1849 and 1011012 in index,count
    at=index[1011012]
    lists=[]
    for _ in range(8):
        n,=struct.unpack_from('<H',data,at)
        lists.append(struct.unpack_from(f'<{n}H',data,at+2))
        at+=2+n*2
    percents=data[at+18+data[at+17]*2:]
    assert percents[lists[1].index(448)]==100 and percents[lists[1].index(327)]==30
    # Smithy tables: the builder's bytes for 1.4.0.
    out=Path(folder)/'weapons.bin'
    # Every recipe that asks for a material type, one per piece of armor.
    assert '9459 recipes with a material type' in example('build_weapon_path',ROMFS,out)
    assert out.stat().st_size==356452,out.stat().st_size
    # The game's own English text is not the Korean patch's.
    assert example('korean',ROMFS).strip()=='false'
with tempfile.TemporaryDirectory(prefix='wishfinder-files-') as folder:
    # The welcome window's icon sheets and names: visible pixels, and the game's English word.
    out=Path(folder)/'atlas.rgba'
    names=example('imitation',ROMFS,out)
    assert any(out.read_bytes()[3::4]) and 'Hunt' in names,names[:300]
print('PASS: the quest, smithy and message readers on the real files:',count,'quests')
