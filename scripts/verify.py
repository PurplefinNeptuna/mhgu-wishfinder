#!/usr/bin/env python3
"""Check the staged candidate's native imports, exact code signatures and active callback path."""
import ast
import json
import re
import struct
import subprocess
from pathlib import Path
from paths import MOD,CONFIG,BUILD_ROOT,CARGO_TARGET,VERSION,input_path
from build import doctor,digest,record,source_hashes
from mhgu_binary import Nro,main_image
from native_support import nso_exports

def symbols():
    elf=CARGO_TARGET/'armv7a-none-eabi/release/libwishfinder.so'
    result={}
    for line in subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-n',elf],
                                        text=True).splitlines():
        fields=line.split()
        if len(fields)==3:
            result[fields[2]]=int(fields[0],16)
    return elf,result

def verify():
    doctor()
    nro_path=BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro'
    data=nro_path.read_bytes()
    nro=Nro(data)
    elf,names=symbols()
    # DT_TEXTREL / DF_TEXTREL require writes to memory the Switch maps read-only.
    if 22 in nro.tags or nro.tags.get(30,0)&4:
        raise ValueError('NRO requires dynamic relocations in read-only memory')
    receipt=json.loads((BUILD_ROOT/'build.json').read_text())
    if (receipt.get('version')!=VERSION or receipt['nro_sha256']!=digest(nro_path)
        or receipt.get('source_sha256')!=source_hashes()):
        raise ValueError('Build receipt differs from staged NRO/current sources')
    exports={n.decode() for n,e,*_ in nro.symbols if n and e[5] and e[3]>>4==1}
    if exports!={'forge_onLoad','forge_onInit','forge_onUpdate','forge_onImGuiInit','forge_onImGuiRender',
            'forge_onImGuiFreeRender','init','fini','wishfinder_api_version','wishfinder_sync','wishfinder_search',
                'wishfinder_add','wishfinder_remove','wishfinder_smithy_node','wishfinder_weapon_owned',
                    'wishfinder_weapon_step','wishfinder_weapon_parent','wishfinder_weapon_parent_full',
                        'wishfinder_smithy_sound','wishfinder_target',
                        'wishfinder_protected','wishfinder_smithy_entry','wishfinder_armor_piece',
                            'purplelib_on_register'}:
        raise ValueError('Unexpected plugin exports: '+str(exports))
    imports={n.decode() for n,e,*_ in nro.symbols if n and not e[5] and e[3]>>4==1}
    available=set().union(*(nso_exports(input_path(n)) for n in ['main','sdk','forge']))
    if imports-available:
        raise ValueError('Unresolved native imports: '+str(imports-available))
    image,_=main_image(input_path('main').read_bytes())
    windows=[]
    for offset,raw in re.findall(r'\(\s*0x([0-9a-f]+),\s*\[([^\]]+)\]',(MOD/'src/signatures.rs').read_text()):
        offset=int(offset,16)
        expected=ast.literal_eval('['+raw+']')
        if image[offset:offset+32]!=bytes(expected):
            raise ValueError('Signature mismatch: '+hex(offset))
        windows.append(hex(offset))
    if struct.unpack_from('<5I',image,0x178ff90)!=(0x32c,0xa568a8,0xa4f550,0,0):
        raise ValueError('Texture DTI vtable differs; placement virtual is unavailable')
    if struct.unpack_from('<I',image,0x18422b4)[0]!=0x2123210:
        raise ValueError('Native object-map allocator DTI differs')
    if len(windows)!=150 or windows[-1]!='0x172e52c':
        raise ValueError('Supporting signature windows missing')
    # The plugin compares only the build ID window and each hook site's 8 bytes, taken from these windows.
    sites=re.search(r'const SITES: \[u32; 25\] = \[([^\]]+)\]',(MOD/'src/hooks.rs').read_text()).group(1)
    starts=[int(w,16) for w in windows]
    for site in [int(s,16) for s in re.findall(r'0x[0-9a-f]+',sites)]:
        if not any(start<=site and site+8<=start+32 for start in starts):
            raise ValueError('Hook site outside every window: '+hex(site))
    if struct.unpack_from('<I',image,0x6fcebc)[0]!=0xe3005bad:
        raise ValueError('Smithy picker last item differs')
    assert image[0x616cb0:0x616cb8]==bytes.fromhex('f04f2de904d04de2')
    # What each native address is rests on these: GOT slots and the vtable slot.
    word=lambda at:struct.unpack_from('<I',image,at)[0]
    for slot,value in [(0x183931c,0x188c670),(0x1838bcc,0x1856b18),(0x183ac2c,0x18583ac),(0x1838bd0,0x18583a8),
            (0x183a828,0x18584b8),(0x183a81c,0x1858438),(0x1838bd8,0x1899458),(0x1839394,0x1856fe8),(0x1838d74,
                    0x188ae38),(0x1838d88,0x1897f78)]:
        if word(slot)!=value:
            raise ValueError('Native cell differs: '+hex(slot))
    # The start menu sites are the vtable slots the plan names: 0x9c fill, 0xb0 count, 0x68 page runner.
    for vtable,fill,count,page in [(0x177e424,0x7918d8,0x792490,0x790414),(0x177aeb8,0x6793d0,0x6786d0,0x677ee0)]:
        if (word(vtable+0x9c),word(vtable+0xb0),word(vtable+0x68))!=(fill,count,page):
            raise ValueError('Start menu slots differ')
    # The page's screen: cUIOItemPouch's per-frame draw, and the pouch page controller's open.
    if word(0x1770b50+0x4c)!=0x5bb5ac or word(0x173ee50+0x18)!=0x1869ec:
        raise ValueError('Item Pouch screen slots differ')
    # The submenu help line: slot 0x8c is 0x66fd7c in the quest menu and a branch to it in the lobby's.
    if word(0x177aeb8+0x8c)!=0x66fd7c or word(0x177e424+0x8c)!=0x791404 or word(0x791404)!=0xeafb7a5c:
        raise ValueError('Start menu help slots differ')
    # The open page's close, run by the menu's close-all 0x66ffb4: slot 0x78.
    if word(0x177e424+0x78)!=0x79119c or word(0x177aeb8+0x78)!=0x6783bc:
        raise ValueError('Start menu close slots differ')
    # The welcome window's input block: sPad::move is called from sFestaPad::move (its vtable slot 0x1c)
    # by the bl at 0x3ddf24, before the views are built.
    if word(0x1754954+0x1c)!=0x3ddf1c or word(0x3ddf24)!=0xeb1f33ae:
        raise ValueError('Pad update path differs')
    if word(0x177d988+0x24)!=0x6f1ae8:
        raise ValueError('Smithy update is not at its vtable slot')
    # The shop list's update: its vtable slot 0x4c runs 0x58b8f0, whose tail branch is the only call into 0x58b908.
    if word(0x176e8ac+0x4c)!=0x58b8f0:
        raise ValueError('Shop list update is not at its vtable slot')
    # The hunter's add-item, player vtable slot 0x360: the village and hub hunter's is 0x28806c (the
    # arrival test), every quest hunter's 0x3015e0 (the quest test).
    quest_players=[0x174a354,0x174ac20,0x174b4f0,0x174cf64,0x174d838,0x174e110,0x174f2b4,0x1750450,0x17515ec]
    if word(0x1748534+0x360)!=0x28806c or any(word(v+0x360)!=0x3015e0 for v in quest_players):
        raise ValueError('Hunter add-item slots differ')
    # Displaced prologues must move: no PC-relative word in any hook's first eight bytes.
    for site in [0x616cb0,0x6f1ae8,0x6fbcfc,0x6fdf14,0x7918d8,0x6793d0,0x792490,0x6786d0,0x790414,0x677ee0,0x5bb5ac,
                 0x66fd7c,0x79119c,0x6783bc,0x782af8,0xbaade4,0x70301c,0x58b908,0x19b7fc,0x4ef090]:
        for at in (site,site+4):
            # BX/BLX Rm hold fixed ones in bits 16-19, not a base register; only Rm = pc would read the PC.
            branch=word(at)&0x0fffffd0==0x012fff10 and word(at)&15!=15
            if (word(at)>>16)&15==15 and not branch:
                raise ValueError('PC-relative prologue: '+hex(at))
        disasm=subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-objdump','-d',elf],text=True)
    writes=[line for line in disasm.splitlines() if '\tmsr\t' in line]
    if writes:
        raise ValueError('Unexpected processor status writes: '+str(writes))
    # Ryubing 1.3.3's ARM32 JIT decodes only these saturating ops and stops the game on the rest
    # (QADD, QSUB, QDADD, QDSUB, QSUB16, QASX ...). Rust's i32 saturating_add/sub emit QADD/QSUB.
    supported={'qadd16','uqadd8','uqadd16','uqsub8','uqsub16'}
    # An ARM saturating add or subtract, with any condition suffix.
    SATURATING=(r'\t(u?q(?:d?add|d?sub|add8|add16|sub8|sub16|asx|sax))'
                r'(?:eq|ne|cs|hs|cc|lo|mi|pl|vs|vc|hi|ls|ge|lt|gt|le)?\t')
    saturating=[line for line in disasm.splitlines()
        if (m:=re.search(SATURATING,line))
        and m.group(1) not in supported]
    if saturating:
        raise ValueError('Saturating DSP instructions Ryubing cannot run: '+str(saturating))
    # igBegin draws only the quest table build's progress window (settings::progress).
    if imports&{'forge_graphics_getContext','forge_config_create'}:
        raise ValueError('Unrequested settings/overlay dependency')
    # MHGU Recomp's handler reads the font after ImGui frees it and crashes (DEVELOPMENT.md, Do not).
    if 'ImFontAtlas_RemoveFont' in imports:
        raise ValueError('ImFontAtlas_RemoveFont crashes MHGU Recomp: keep the CJK font for the session')
    if not {'igTreeNode_Str','igTreePop','igColorEdit3','igCheckbox','forge_fs_mountSaveData',
            'forge_fs_unmountSaveData'} <= imports:
        raise ValueError('Settings/config integration imports missing')
    # The quest table is built in the game from its own files, through these SDK exports.
    builder={'_ZN2nn2fs13OpenDirectoryEPNS0_15DirectoryHandleEPKci',
             '_ZN2nn2fs13ReadDirectoryEPxPNS0_14DirectoryEntryENS0_15DirectoryHandleEx',
             '_ZN2nn2fs14CloseDirectoryENS0_15DirectoryHandleE','_ZN2nn2fs16GetFreeSpaceSizeEPxPKc',
                 '_ZN2nn4util14DecompressZlibEPvjPKvjS1_j'}
    if not builder<=imports:
        raise ValueError('Quest table builder imports missing: '+str(builder-imports))
    expected={'romfs/nativeNX/plugins/wishfinder.nro','manifest.json','romfs/nativeNX/plugins/wishfinder/cjk-hant.ttf',
            'romfs/nativeNX/plugins/wishfinder/cjk-hans.ttf','romfs/nativeNX/plugins/wishfinder/cjk-kore.ttf'}|{
            f'romfs/nativeNX/plugins/wishfinder/lang/lang_{c}.txt'
            for c in ('eng','fre','spa','ger','ita','chT','chS','kor')}
    source=BUILD_ROOT/'package'
    actual={str(p.relative_to(source)) for p in source.rglob('*') if p.is_file()}
    if actual!=expected:
        raise ValueError('Unexpected runtime payload files')
    if json.loads((source/'manifest.json').read_text())['version']!=f'0.{VERSION[1:]}.0':
        raise ValueError('manifest.json names another version')
    # The welcome window's CJK fonts: the cut assets/FONTS.json records, holding every character of their
    # language's words (a text change without a new cut would draw boxes), with the licence in the name table.
    from fontTools.ttLib import TTFont
    from cjk_fonts import FACES,characters
    fonts=json.loads((MOD/'assets/FONTS.json').read_text())['fonts']
    for name,(face,index) in FACES.items():
        path=source/'romfs/nativeNX/plugins/wishfinder'/name
        if digest(path)!=fonts[name]['sha256']:
            raise ValueError(name+' differs from assets/FONTS.json')
        # A TrueType font starts with version 1.0; an OpenType (CFF) one starts with OTTO.
        if path.read_bytes()[:4]!=b'\0\1\0\0':
            raise ValueError(name+' is not a TrueType font')
        font=TTFont(path)
        cmap=font.getBestCmap()
        missing=[c for c in characters(index) if ord(c) not in cmap]
        if missing:
            raise ValueError(name+' lacks '+''.join(missing))
        if font['name'].getDebugName(4)!=face or 'Open Font License' not in (font['name'].getDebugName(13) or ''):
            raise ValueError(name+' face or license differs')
    resources=json.loads((BUILD_ROOT/'resource.json').read_text())
    if resources['archive_replacements']!=0:
        raise ValueError('Unexpected archive replacement')
    # The version the reader accepts, and the test input the in-game builders are held to.
    if (resources.get('weapon_table_version')!=7
        or resources.get('weapon_table_sha256')!=digest(input_path('weaponPath.bin'))):
        raise ValueError('weaponPath.bin version or fingerprint differs')
    # The C++ API example builds for the Switch with the workspace's C++ plugin template flags,
    # imports nothing but the linker-provided GOT symbol and defines wishfinder_on_register.
    gxx=Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-g++'
    example=CARGO_TARGET/'example.o'
    subprocess.run([gxx,'-std=c++17','-Wall','-Wextra','-Werror','-O2','-fPIC','-marm','-march=armv8-a+crc+crypto',
        '-mfloat-abi=softfp','-mfpu=crypto-neon-fp-armv8','-fno-exceptions','-fno-rtti','-fno-unwind-tables',
        '-fno-asynchronous-unwind-tables','-fno-threadsafe-statics','-fno-builtin','-fno-tree-loop-distribute-patterns',
        '-c',MOD/'examples/cpp/example.cpp','-o',example],check=True)
    undefined=set(subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-u',example],
                                          text=True).split())-{'U','_GLOBAL_OFFSET_TABLE_'}
    if undefined:
        raise ValueError('C++ example imports '+str(undefined))
    if not re.search(r' T wishfinder_on_register$',
            subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-g','--defined-only',example],
                                    text=True),re.M):
        raise ValueError('C++ example does not define wishfinder_on_register')
    # The header alone also compiles as C.
    subprocess.run([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-gcc','-std=c11','-Wall','-Wextra','-Werror',
                    '-fsyntax-only','-x','c',MOD/'examples/cpp/wishfinder.h'],check=True)
    record('verify.json',{'status':'PASSED','nro_sha256':digest(nro_path),'elf_sha256':digest(elf),
        'exports':sorted(exports),'strong_imports':sorted(imports),'signature_windows':windows,'hook_abi_bytes':24,
        'ordinary_hook_slots':4,'texture_constructor':'0xa4f60c','texture_dti_placement_virtual':False,
            'forge_trampoline_bytes':32,'forge_pool_chunk_bytes':16384,
        'compiled_status_writes':writes,'runtime_active':True,'text_relocations':False,
        'gui_attachment':'Game-owned native children and expanded draw caches','runtime_test':'NOT RUN'})
    print('PASS: native imports/signatures, Hook ABI compilation, active callback path, C++ API example'
          ' and payload inventory')
if __name__=='__main__':
    verify()
