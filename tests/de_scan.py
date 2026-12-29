#!/usr/bin/env python3
"""Check de_scan on an installed MHGU Definitive Edition: the quest table it reads from the mod's code.

    tests/de_scan.py DE_FOLDER                 the quest table built with the scan equals the one built with
                                               definitive_edition.rs (for the release that table was made from)
    tests/de_scan.py DE_FOLDER --source DIR    the scan equals the mod's allocations.toml in its source
                                               checkout DIR, read with the mod's rules (module/main.c, module/port.c),
                                               its guest adds and upgrades too, its frenzy rows module/frenzy.c's,
                                               and its event quests shared/mhxx/events/events.toml's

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
from quest_table import CRYSTALS,Table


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


def lines(stdout,kind):
    """The example's `KIND ...` lines, without the kind."""
    return sorted(line.split(' ',1)[1] for line in stdout.splitlines() if line.startswith(kind+' '))


def frenzy_rows(source):
    """module/frenzy.c s_quests without its TEST_FRENZY rows, as the example prints them."""
    body=(source/'module/frenzy.c').read_text().split('s_quests[] = {',1)[1].split('{ 0 },',1)[0]
    # The test rows: TEST_FRENZY's block holds a TEST_APEX block, so it ends at the second #endif.
    if '#ifdef TEST_FRENZY' in body:
        head,tail=body.split('#ifdef TEST_FRENZY',1)
        body=head+tail.split('#endif',2)[2]
    body=re.sub(r'/\*.*?\*/','',body,flags=re.S)
    rows=re.findall(r'\{\s*(\d+),\s*0x([0-9a-f]+),\s*(\w+),\s*(\d+)\s*\}',body)
    return sorted('%s %x %s %s'%(q,int(em,16),255 if st=='FRENZY_ARC_ONLY' else st,slot) for q,em,st,slot in rows)


def table_checks(table,frenzy):
    """The built table over the mod's files: every quest's icons match its monsters' lists, every list adds up to 100,
    each Apex Deviant quest reads its own level and has no crystals, and a frenzied monster has them."""
    assert all(table.given(q)==[q['lists'][2],q['lists'][3],q['lists'][4]] for q in table.quests.values())
    assert all(sum(rows.values())==100 for lists in table.monsters.values() for _,rows in lists)
    crystals=0
    for row in frenzy:
        quest,monster,state,slot=row.split()
        quest,monster=table.quests.get(int(quest)),int(monster,16)
        slots=[i for i,m in enumerate(quest['monsters'] if quest else ()) if m==monster and slot in ('0',str(i+1))]
        for i in slots:
            if quest['frenzy']>>i&1:
                assert state!='255' and (monster,quest['hagi'],CRYSTALS) in table.monsters,row
                crystals+=1
    # 6.1.0's Apex Deviant quests: 2040112, 14 and 16 for the first of the 18 Deviants, 2041812 to 16 for the last.
    apex=[(q,f) for q,f in table.quests.items() if q//10000==204 and q%100 in (12,14,16)]
    for q,f in apex:
        assert f['frenzy']==0 and f['levels'][0]==(q%100-12)//2 and f['monsters'][0]>>8==4,(q,f)
    print('PASS: quest table: %d monster lists, %d crystal rolls, %d Apex Deviant quests at their levels, no crystals'
          %(sum(map(len,table.monsters.values())),crystals,len(apex)))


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
            names=[m.get('map') or (stage_map(m) if 'stage_alias' in m else None)]
            names+=[name for _,name in m.get('quest_maps',[])]
            for name in names:
                if not name or name in maps:
                    continue
                # maps/NAME until 5.0.0, maps/GAME/NAME from 6.0.0.
                path=next(p for p in (*Path('maps').glob(name),*Path('maps').glob(f'*/{name}')))
                package=tomllib.load(open(path/'package.toml','rb'))
                maps[name]=(package['gu_stage'],package['folder'])
    finally:
        os.chdir(cwd)
        sys.modules['paths']=ours
    exists=lambda path: any((root/'nativeNX'/path).exists() for root in roots)
    # Guest adds and upgrades of installed entries: quests only for upgrades (the scan's slot is its frenzy row's).
    guests=lambda: sorted('%d %d %x %d'%(g['quest'],g['slot'],m['standin_id'],g['weight'])
                          for m in monsters if installed(m) for g in m.get('guest_add',[]))
    upgrades=lambda: sorted((q,m['em_id']) for m in monsters if installed(m) for q in m.get('upgrade_in',[]))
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
        # A dropped quest (6.1.0) keeps its list place but ships no file.
        if t.get('map') and not t.get('dropped'):
            table.setdefault(t['quest'],([],maps[t['map']]))
    return table,guests(),upgrades()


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
        table_checks(Table((tmp/'scanned.bin').read_bytes()),lines(out,'frenzy'))
        found=scanned(out)
        if not found:
            sys.exit('FAIL: the scan found no table')
        if args.source:
            want,guests,upgrades=reference(args.source,[args.de/'romfs',romfs])
            diff=[q for q in sorted(set(want)|set(found)) if want.get(q)!=found.get(q)]
            for q in diff:
                print(q,'allocations.toml',want.get(q),'scan',found.get(q))
            ups=sorted((int(q),int(em,16)) for q,em,_ in map(str.split,lines(out,'upgrade')))
            rows=frenzy_rows(args.source)
            toml=args.source/'shared/mhxx/events/events.toml'
            events=sorted(str(q['id']) for q in tomllib.loads(toml.read_text())['quest']) if toml.exists() else []
            checks=[('guest adds',guests,lines(out,'guest')),('upgrades',upgrades,ups),
                    ('frenzy rows',rows,lines(out,'frenzy')),('event quests',events,lines(out,'event'))]
            for name,source_side,scan_side in checks:
                if source_side!=scan_side:
                    print(name,'source',source_side,'scan',scan_side)
            if diff or any(a!=b for _,a,b in checks):
                sys.exit('FAIL: %d quests differ from allocations.toml, or the other tables differ'%len(diff))
            print('PASS: %d quests, %d guest adds, %d upgrades, %d frenzy rows and %d event quests equal '
                  'the source'%(len(found),len(guests),len(upgrades),len(rows),len(events)))
        else:
            build(romfs,args.de,tmp/'builtin.bin')
            if (tmp/'scanned.bin').read_bytes()!=(tmp/'builtin.bin').read_bytes():
                sys.exit('FAIL: the scanned table builds other bytes than definitive_edition.rs')
            print('PASS: the scanned table builds the same %d bytes'%(tmp/'scanned.bin').stat().st_size)


if __name__=='__main__':
    main()
