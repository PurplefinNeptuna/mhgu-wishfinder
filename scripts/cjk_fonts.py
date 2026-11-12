#!/usr/bin/env python3
"""Cut the welcome window's two CJK fonts from Noto Sans CJK Medium.

Each subset holds printable ASCII and every character of its language's entry in src/welcome.rs
(index 5 Traditional, 6 Simplified), so a text change needs a new run. The name table is kept whole,
which carries the SIL Open Font License and its URL (name IDs 13 and 14) inside each file.
Run: python3 scripts/cjk_fonts.py /usr/share/fonts/noto-cjk/NotoSansCJK-Medium.ttc
"""
import hashlib,json,re,subprocess,sys
from pathlib import Path
from fontTools.ttLib import TTCollection

MOD=Path(__file__).resolve().parents[1]
FACES={'cjk-hant.otf':('Noto Sans CJK TC Medium',5),'cjk-hans.otf':('Noto Sans CJK SC Medium',6)}

def entries():
    """The string literals of each `Words { ... }` entry of the welcome window, in order."""
    source=(MOD/'src/welcome.rs').read_text()
    body=source[source.index('const WORDS: [Words; 7] = ['):source.index('\n];\n')]
    return [re.findall(r'"((?:[^"\\]|\\.)*)"',block) for block in body.split('    Words {')[1:]]

def characters(index):
    text=''.join(entries()[index])+''.join(chr(c) for c in range(0x20,0x7f))
    return ''.join(sorted(set(text)))

def main(ttc):
    collection=TTCollection(ttc)
    names=[f['name'].getDebugName(4) for f in collection.fonts]
    record={'source':Path(ttc).name,'source_sha256':hashlib.sha256(Path(ttc).read_bytes()).hexdigest(),'fonts':{}}
    for out,(face,index) in FACES.items():
        dest=MOD/'assets'/out;dest.parent.mkdir(exist_ok=True)
        text=characters(index)
        subprocess.run(['pyftsubset',ttc,f'--font-number={names.index(face)}',f'--text={text}',
            "--name-IDs=*",'--name-languages=*','--layout-features=*','--no-hinting',f'--output-file={dest}'],check=True)
        record['fonts'][out]={'face':face,'characters':len(text),'sha256':hashlib.sha256(dest.read_bytes()).hexdigest(),'bytes':dest.stat().st_size}
    (MOD/'assets/FONTS.json').write_text(json.dumps(record,indent=2,ensure_ascii=False)+'\n')
    print(json.dumps(record,indent=2))

if __name__=='__main__':main(sys.argv[1])
