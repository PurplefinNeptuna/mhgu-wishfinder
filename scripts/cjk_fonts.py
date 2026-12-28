#!/usr/bin/env python3
"""Cut the welcome window's three CJK fonts from Noto Sans CJK Medium, converted to TrueType outlines.

MHGU Recomp's developer is turning off OpenType (CFF) fonts, so the plugin ships TTF files.

Each subset holds printable ASCII and every character its language's text file shows (lang/lang_chT.txt,
lang/lang_chS.txt, lang/lang_kor.txt) and every example name the window reads from the game (core/src/imitation.rs),
so a text change needs a new run (verify.py refuses a font missing one). Korean's names come from the MHGU-Korean
1.0.5 patch's English archives (inputs korean-1.0.5/nativeNX), which the plugin reads under that patch.
The name table is kept whole, which carries the SIL Open Font License and its URL (name IDs 13 and 14) inside each file.
Run: python3 scripts/cjk_fonts.py /usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc
"""
import hashlib
import json
import re
import subprocess
import sys
sys.path.insert(0,str(__import__('pathlib').Path(__file__).resolve().parent))
from pathlib import Path
from fontTools.ttLib import TTCollection

MOD=Path(__file__).resolve().parents[1]
FACES={'cjk-hant.ttf':('Noto Sans CJK TC Medium',5),'cjk-hans.ttf':('Noto Sans CJK SC Medium',6),
       'cjk-kore.ttf':('Noto Sans CJK KR Medium',7)}

CODES=['eng','fre','spa','ger','ita','chT','chS','kor']
def shown(code):
    """Every value the game shows for `code` (lang/lang_<code>.txt), parsed as core::lang::parse does."""
    out={}
    key=eng=own=None
    def close():
        if key is not None and (own or eng) is not None and key not in out:
            out[key]=(own if own else eng).replace('\\n','\n')
    for line in (MOD/'lang'/f'lang_{code}.txt').read_text(encoding='utf-8').splitlines():
        line=line.rstrip('\r')
        if line.startswith('#') or not line.strip():
            continue
        if line.startswith('[') and line.endswith(']'):
            close()
            key,eng,own=line[1:-1].strip(),None,None
        elif '=' in line:
            name,value=line.split('=',1)
            name=name.strip()
            value=(value[1:] if value.startswith(' ') else value).rstrip()
            if name=='eng':
                eng=value
            if name==code and code!='eng':
                own=value
    close()
    return out

def game_names(code):
    """The welcome window's example names in `code`, from the game's own text tables as core/src/imitation.rs reads
    them (its TABLES and QUESTS give the entries), so a cut font can draw them."""
    import re
    import struct
    from pathlib import Path
    from paths import CONFIG,input_path
    from mhgu_assets import read_arc
    source=(MOD/'core/src/imitation.rs').read_text()
    tables=re.findall(r'\("(\w+)", &\[([\d, ]+)\]\)',source[source.index('const TABLES'):source.index('const QUESTS')])
    quests=re.findall(r'\d+',source[source.index('const QUESTS'):].split('= [',1)[1].split('];',1)[0])
    nativenx=Path(CONFIG['romfs'])/'nativeNX'
    # The Korean patch replaces the English files; the plugin then reads the eng ones.
    if code=='kor':
        nativenx,code=input_path('korean-1.0.5')/'nativeNX','eng'
    def string(data,i):
        count,_,size=struct.unpack_from('<3I',data,0x18)
        assert data[:4]==b'GMD\0' and i<count
        return data[len(data)-size:].split(b'\0')[i].decode('utf-8')
    _,resident=read_arc(nativenx/code/'arc'/f'resident_{code}.arc')
    by_name={name:e['data'] for (name,_),e in resident.items()}
    out=[string(by_name[f'{code}\\table\\{t}_{code}'],int(i)) for t,ix in tables for i in ix.split(',')]
    _,quest_arc=read_arc(nativenx/'loc/arc/quest/gq.arc')
    by_name={name:e['data'] for (name,_),e in quest_arc.items()}
    return out+[string(by_name[f'{code}\\quest\\questData\\questData_{int(q):07}_{code}'],0) for q in quests]

def characters(index):
    text=''.join(shown(CODES[index]).values())+''.join(game_names(CODES[index]))+''.join(chr(c) for c in range(0x20,
            0x7f))
    return ''.join(sorted(set(text)-{'\n'}))

def to_truetype(path):
    """Replace the font's CFF outlines with quadratic ones, at most one font unit (of 1000) off."""
    from fontTools.pens.cu2quPen import Cu2QuPen
    from fontTools.pens.ttGlyphPen import TTGlyphPen
    from fontTools.ttLib import TTFont, newTable
    # Keeping the date keeps the file's hash the same on every run.
    font = TTFont(path, recalcTimestamp=False)
    source, glyphs = font.getGlyphSet(), {}
    for name in font.getGlyphOrder():
        pen = TTGlyphPen(source)
        source[name].draw(Cu2QuPen(pen, 1.0, reverse_direction=True))
        glyphs[name] = pen.glyph()
    font['loca'], font['glyf'] = newTable('loca'), newTable('glyf')
    font['glyf'].glyphOrder, font['glyf'].glyphs = font.getGlyphOrder(), glyphs
    for table in ('CFF ', 'VORG'):
        if table in font:
            del font[table]
    # Version 1.0 is the TrueType form; compiling fills in the glyph limits.
    limits = font['maxp']
    limits.tableVersion, limits.maxZones = 0x00010000, 1
    for field in ('maxTwilightPoints', 'maxStorage', 'maxFunctionDefs', 'maxInstructionDefs', 'maxStackElements',
                  'maxSizeOfInstructions', 'maxComponentElements'):
        setattr(limits, field, 0)
    font['post'].formatType = 3.0
    font.sfntVersion = '\x00\x01\x00\x00'
    font.save(path)

def main(ttc):
    collection=TTCollection(ttc)
    names=[f['name'].getDebugName(4) for f in collection.fonts]
    from paths import input_path
    korean=input_path('korean-1.0.5')/'nativeNX'
    record={'source':Path(ttc).name,'source_sha256':hashlib.sha256(Path(ttc).read_bytes()).hexdigest(),
        'korean_names':{'patch':'MHGU-Korean 1.0.5',
                **{f:hashlib.sha256((korean/f).read_bytes()).hexdigest() for f in ('eng/arc/resident_eng.arc',
                        'loc/arc/quest/gq.arc')}},'fonts':{}}
    for out,(face,index) in FACES.items():
        dest=MOD/'assets'/out
        dest.parent.mkdir(exist_ok=True)
        text=characters(index)
        subprocess.run(['pyftsubset',ttc,f'--font-number={names.index(face)}',f'--text={text}',
            "--name-IDs=*",'--name-languages=*','--layout-features=*','--no-hinting',f'--output-file={dest}'],
                check=True)
        to_truetype(dest)
        record['fonts'][out]={'face':face,'characters':len(text),'sha256':hashlib.sha256(dest.read_bytes()).hexdigest(),
                              'bytes':dest.stat().st_size}
    (MOD/'assets/FONTS.json').write_text(json.dumps(record,indent=2,ensure_ascii=False)+'\n')
    print(json.dumps(record,indent=2))

if __name__=='__main__':
    main(sys.argv[1])
