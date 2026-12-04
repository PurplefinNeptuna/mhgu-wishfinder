#!/usr/bin/env python3
"""Check de_scan on an installed MHGU Definitive Edition: the quest table it reads from the mod's code.

    tests/de_scan.py DE_FOLDER                 the quest table built with the scan equals the one built with
                                               definitive_edition.rs (for the release that table was made from)
    tests/de_scan.py DE_FOLDER --source DIR    the scan equals the mod's allocations.toml in its source
                                               checkout DIR, read with the mod's rules (module/main.c, module/port.c)

DE_FOLDER holds the mod's exefs/subsdk1 and romfs/. The base RomFS is build.local.json's romfs.
"""
import argparse
import ctypes
import ctypes.util
import os
import re
import struct
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import CONFIG,MOD
from build import environment


def module_image(nso):
    """The NSO's three segments at their addresses, linked at 0 as the mod's loader sees them before relocation."""
    assert nso[:4]==b'NSO0','not an NSO'
    lz4=ctypes.CDLL(ctypes.util.find_library('lz4'))
    flags,=struct.unpack_from('<I',nso,12)
    segments=[]
    for i in range(3):
        offset,address,size=struct.unpack_from('<III',nso,16+i*16)
        packed,=struct.unpack_from('<I',nso,96+i*4)
        raw=nso[offset:offset+(packed if flags&(1<<i) else size)]
        if flags&(1<<i):
            out=ctypes.create_string_buffer(size)
            assert lz4.LZ4_decompress_safe(raw,out,len(raw),size)==size,'segment does not unpack'
            raw=out.raw
        segments.append((address,raw))
    image=bytearray(segments[-1][0]+len(segments[-1][1]))
    for address,raw in segments:
        image[address:address+len(raw)]=raw
    return bytes(image)


def build(romfs,de,out,image=None):
    """Run the plugin's quest builder (core/examples/build_quests.rs) over the base RomFS with the mod's on top."""
    env,rust=environment()
    args=[rust/'cargo','run','-q','--release','--locked','--config',MOD/'.cargo/vendor.toml','--manifest-path',
          MOD/'core/Cargo.toml','--target','x86_64-unknown-linux-gnu','--example','build_quests','--',
          romfs,out,'--layer',de/'romfs']
    if image:
        args+=['--de-image',image]
    return subprocess.run(list(map(str,args)),cwd=MOD.parent,env=env,check=True,capture_output=True,text=True).stdout


def scanned(stdout):
    """The `de QUEST [swaps] area` lines: quest -> (sorted swaps, (stage, folder) or None)."""
    table={}
    for line in stdout.splitlines():
        m=re.match(r'de (\d+) \[(.*)\] (.*)',line)
        if m:
            swaps=sorted((int(a,16),int(b,16)) for a,b in re.findall(r'\(([0-9a-f]+), ([0-9a-f]+)\)',m[2]))
            table[int(m[1])]=(swaps,None if m[3]=='None' else tuple(map(int,re.findall(r'\d+',m[3]))))
    return table


def reference(source,roots):
    """The mod's own rules over its allocations.toml: owner and companion swaps (standin_alt in its quests), guests
    while installed, quest_maps before stage_alias_quests, and tours on their maps. Installed: the monster's
    arc/enemy file and its map's stage file exist in one of `roots`."""
    sys.path.insert(0,str(source/'tools'))
    cwd=os.getcwd()
    os.chdir(source)
    # The mod's tools import their own `paths`, which ours shadows.
    ours=sys.modules.pop('paths')
    try:
        import alloc
        monsters=tomllib.load(open('allocations.toml','rb'))['monster']
        tours=alloc.pkg_quests() if hasattr(alloc,'pkg_quests') else []
        stage_map=alloc.stage_map
        maps={}
        for m in list(monsters)+[{'map':t['map']} for t in tours if t.get('map')]:
            name=m.get('map') or (stage_map(m) if 'stage_alias' in m else None)
            if name and name not in maps:
                package=tomllib.load(open(f'maps/{name}/package.toml','rb'))
                maps[name]=(package['gu_stage'],package['folder'])
    finally:
        os.chdir(cwd)
        sys.modules['paths']=ours
    exists=lambda path: any((root/'nativeNX'/path).exists() for root in roots)
    def installed(m):
        em=m['em_id']
        if not exists(f'arc/enemy/em{em&0xff:03d}_{em>>8:02d}.arc'):
            return False
        name=stage_map(m) if 'stage_alias' in m else None
        return name is None or exists('arc/stage/m%02dd/m%02dd.arc'%(maps[name][1],maps[name][1]))
    index={m['name']:i for i,m in enumerate(monsters)}
    owner=lambda i: index[monsters[i]['companion_of']] if 'companion_of' in monsters[i] else i
    quest_maps={q:name for m in monsters for q,name in m.get('quest_maps',[])}
    table={}
    for o,om in enumerate(monsters):
        if owner(o)!=o or not installed(om):
            continue
        for q in om.get('quests',[]):
            swaps=[]
            for i,m in enumerate(monsters):
                alt=m.get('standin_alt',[0])
                if owner(i)==o:
                    stand=alt[0] if alt[0] and q in alt[1:] else m.get('standin_id',0)
                elif q in m.get('guest_in',[]) and installed(m):
                    stand=m.get('standin_id',0)
                else:
                    stand=0
                if stand:
                    swaps.append((stand,m['em_id']))
            on_alias='stage_alias' in om and q in om.get('stage_alias_quests',om['quests'])
            name=quest_maps.get(q) or (stage_map(om) if on_alias else None)
            if swaps or name:
                table.setdefault(q,(sorted(swaps),maps[name] if name else None))
    for t in tours:
        if t.get('map'):
            table.setdefault(t['quest'],([],maps[t['map']]))
    return table


def main():
    parser=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('de',type=Path)
    parser.add_argument('--source',type=Path)
    args=parser.parse_args()
    romfs=Path(CONFIG['romfs'])
    with tempfile.TemporaryDirectory() as tmp:
        tmp=Path(tmp)
        image=tmp/'subsdk1.img'
        image.write_bytes(module_image((args.de/'exefs/subsdk1').read_bytes()))
        out=build(romfs,args.de,tmp/'scanned.bin',image)
        print(out.splitlines()[0])
        found=scanned(out)
        if not found:
            sys.exit('FAIL: the scan found no table')
        if args.source:
            want=reference(args.source,[args.de/'romfs',romfs])
            diff=[q for q in sorted(set(want)|set(found)) if want.get(q)!=found.get(q)]
            for q in diff:
                print(q,'allocations.toml',want.get(q),'scan',found.get(q))
            if diff:
                sys.exit('FAIL: %d quests differ from allocations.toml'%len(diff))
            print('PASS: %d quests equal allocations.toml'%len(found))
        else:
            build(romfs,args.de,tmp/'builtin.bin')
            if (tmp/'scanned.bin').read_bytes()!=(tmp/'builtin.bin').read_bytes():
                sys.exit('FAIL: the scanned table builds other bytes than definitive_edition.rs')
            print('PASS: the scanned table builds the same %d bytes'%(tmp/'scanned.bin').stat().st_size)


if __name__=='__main__':
    main()
