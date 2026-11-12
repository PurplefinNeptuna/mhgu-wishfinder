#!/usr/bin/env python3
"""Build quests.bin from a dumped RomFS. Reads the dump, writes only the output file.

For each quest, in `core/src/quests.rs` order: guaranteed reward, possible reward,
large monster carves, captures and part breaks, small monster carves, the same three for
intruding large monsters, gathering, fishing. Rank comes from the
quest's own mHagiLv, mPickLv and mFishingLv. The layouts and the reward rules are in
DEVELOPMENT.md.
"""
import argparse, re, struct, zlib
from pathlib import Path

TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_ESL=0x1bbfd18e,0x00e0bb1c,0x5b3c302d,0x32ca92f8
TYPE_HAGI,TYPE_IPL,TYPE_FISH=0x33a84e14,0x25fd693f,0x3e0e02fc
# rBui: capture and part break rewards, one record per monster variant.
TYPE_BUI,BUI_RECORD=0x0ab54515,462
# rStageAreaInfo: per area, points of a kind; kinds 10 and 11 are fishing spots (24 of the fish table's 25
# map-area pairs have one, no other area does).
TYPE_SIS,FISHING_SPOTS=0x065375d5,(10,11)
# MHGU Definitive Edition 2.0.0's stand-in quests, from core/src/definitive_edition.rs (the plugin's copy).
DEFINITIVE={int(q):([(int(a,16),int(b,16)) for a,b in re.findall(r'\(0x([0-9a-f]+), 0x([0-9a-f]+)\)',swaps)],
                    (int(stage),int(folder)) if stage else None)
            for q,swaps,stage,folder in re.findall(r'^    \((\d+), &\[(.*?)\], (?:None|Some\(\((\d+), (\d+)\)\))\),',
                (Path(__file__).resolve().parents[1]/'core/src/definitive_edition.rs').read_text(),re.M)}
# questLink slots, 20 bytes each after an 8-byte header.
LINK=['b1','b2','b3','b4','b5','z1','z2','z3','rem1','rem2','add1','add2','sub','supp','plus']
GATHER_FILE={0:'easy',1:'low',2:'high',3:'tuto',4:'clct1',5:'clct2',6:'clct3',9:'g'}
FISH_ITEM_BASE=362

def entries(path,wanted):
    """Read only the ARC table and the wanted entries, so large archives stay cheap."""
    with open(path,'rb') as f:
        magic,version,count=struct.unpack('<4sHH',f.read(8))
        if magic!=b'ARC\0' or version!=17: raise ValueError('Unsupported ARC: '+str(path))
        f.seek(12);table=f.read(count*80)
        for i in range(count):
            name,kind,size,flags,offset=struct.unpack_from('<64sIIII',table,i*80)
            if kind in wanted:
                f.seek(offset);raw=f.read(size)
                try:raw=zlib.decompress(raw)
                except zlib.error:pass
                yield name.split(b'\0')[0].decode(),kind,raw

def mib(d):
    p=8;_,quest=struct.unpack_from('<II',d,p);p+=8+15+15
    hagi,pick,fish=struct.unpack_from('<3B',d,p);p+=3+4*9+3+12
    monsters=[]
    map_no=d[8+8+4]
    for _ in range(5):
        monsters.append(struct.unpack_from('<H',d,p)[0]);p+=13
    # Zako tables 3, two EmSet records 10, BossRush 1, five Appear records 25; then
    # mStrayRand, mStrayStartTime, mStrayStartRand, mStrayLimit_3..5, mStrayRand_3..5.
    stray=d[p+39:p+48]
    return dict(quest=quest,map=map_no,hagi=hagi,pick=pick,fish=fish,monsters=monsters,
                intruder=[False,False]+[intruder(stray,k) for k in range(3)])

def intruder(stray,k):
    """Slots 3..5 form a pool that main+0x3ab588 weights by mStrayRand_3..5; main+0x3aca9c
    lets an intruder come when rand%100 < mStrayRand. A slot outside the pool is placed
    like slots 1 and 2. A pool of one at 100 and 100 always comes, so only a chance counts."""
    rand,chance=stray[0],stray[6+k]
    return rand>0 and chance>0 and not (rand==100 and chance==100)

def frames(d):
    """Yield (flag, [(item,amount,weight)]). A frame ends at weight 255, past its count."""
    flags=[(d[8+j*2],d[9+j*2]) for j in range(8)];position=0
    for flag,count in flags:
        if flag==0: continue
        rows=[]
        for e in range(count):
            item,amount,weight=struct.unpack_from('<HBB',d,24+(position+e)*4)
            if weight==255: break
            rows.append((item,amount,weight))
        yield flag,rows
        position+=count+1

def rewards(names,files):
    guaranteed,possible=set(),set()
    for slot in ('rem1','rem2','add1','add2','sub'):
        d=files.get(names[slot])
        if not d: continue
        for flag,rows in frames(d):
            live=[r for r in rows if r[2]>0]
            possible|={r[0] for r in live if r[0]}
            # getMainRewards forces the first entry of a flag-1 frame into slot 0,
            # and flag 3 always rolls once. Item 0 with weight can roll nothing.
            if slot in ('rem1','rem2') and flag==1 and live and live[0][0]:
                guaranteed.add(live[0][0])
            kinds={r[0] for r in live}
            if slot in ('add1','add2') and flag==3 and len(kinds)==1 and 0 not in kinds:
                guaranteed|=kinds
    return guaranteed,possible

def bui_record(r):
    """Items of one rBui record (462 bytes): u16 mEmType, 18 pairs {u8 code, u8 count}, 106 {rate, num, u16 item}.
    Code 10..12 is capture, 20..62 a part break. A section starts after every earlier pair's count + 1 and
    rolls until rate 255, as the section lookup main+0x354484 and the roll in main+0x3828e8 read it."""
    items=set();position=0;seen=set()
    for j in range(18):
        code,count=r[2+j*2],r[3+j*2]
        if code and code not in seen and position<106:
            seen.add(code)
            for k in range(position,106):
                rate,_,item=struct.unpack_from('<BBH',r,38+k*4)
                if rate==255: break
                if rate and item: items.add(item)
        position+=count+1
        if position>=106: break
    return items

def bui_tables(path):
    """loc/arc/result.arc quest\\bui\\bui_s<N>: by N, mEmType -> items of the first record with it (main+0x3a3874)."""
    tables={}
    if not path.exists(): return tables
    for entry,_,d in entries(path,{TYPE_BUI}):
        n=entry.rsplit('bui_s',1)
        if len(n)!=2: continue
        records={};count=struct.unpack_from('<I',d,4)[0]
        for i in range(count):
            r=d[8+i*BUI_RECORD:8+(i+1)*BUI_RECORD]
            if len(r)<BUI_RECORD: break
            records.setdefault(struct.unpack_from('<H',r)[0],bui_record(r))
        tables[int(n[1][0])]=records
    return tables

class Sources:
    def __init__(self,root):
        self.root=root;self.carves={};self.gather={}
        fish=next(raw for _,_,raw in entries(root/'loc/arc/quest.arc',{TYPE_FISH}))
        _,count=struct.unpack_from('<fI',fish)
        if len(fish)!=8+count*24: raise ValueError('Unexpected fish table size')
        self.fish=[(fish[8+i*24],fish[9+i*24],fish[11+i*24],fish[12+i*24:32+i*24]) for i in range(count)]
        self.spots={};self.bui=bui_tables(root/'loc/arc/result.arc')
    def breaks(self,monster,level):
        """Capture and part break items of a quest monster: the bui_s<mHagiLv> record of its mEmType."""
        return self.bui.get(level,{}).get(monster,set())
    def fishing_spots(self,folder):
        """Areas of map_com m<folder> whose area info holds a fishing spot."""
        if folder not in self.spots:
            areas=set();path=self.root/f'loc/arc/stage/map_com/m{folder:02d}.arc'
            if path.exists():
                for entry,_,d in entries(path,{TYPE_SIS}):
                    a=re.search(r'a(\d\d)',entry.split('\\')[-1]);count=struct.unpack_from('<I',d,0x18)[0]
                    if a and any(struct.unpack_from('<H',d,0x1c+i*28+16)[0] in FISHING_SPOTS for i in range(count)):areas.add(int(a.group(1)))
            self.spots[folder]=areas
        return self.spots[folder]
    def carve(self,name,level):
        if name not in self.carves:
            tables={};path=self.root/'arc/enemy'/(name+'.arc')
            if path.exists():
                for entry,_,d in entries(path,{TYPE_HAGI}):
                    n=entry.rsplit('hagi_s',1)
                    if len(n)!=2: continue
                    tables[int(n[1][0])]={struct.unpack_from('<H',d,26+i*4+2)[0] for i in range(80)
                        if d[26+i*4] not in (0,255) and struct.unpack_from('<H',d,26+i*4+2)[0]}
            self.carves[name]=tables
        return self.carves[name].get(level,set())
    def gathering(self,map_no,pick):
        if map_no not in self.gather:
            tables={};path=self.root/f'loc/arc/stage/map_com/m{map_no:02d}.arc'
            if path.exists():
                for entry,_,d in entries(path,{TYPE_IPL}):
                    items=set();c1,s1=struct.unpack_from('<II',d,0x10);c2,_=struct.unpack_from('<II',d,0x1c)
                    for base,count in ((0x24,c1),(0x24+s1,c2)):
                        for i in range(count):
                            o,c=struct.unpack_from('<II',d,base+i*8)
                            for e in range(c):
                                rate,_,item=struct.unpack_from('<BBH',d,base+o+e*4)
                                if rate==255: break
                                if item: items.add(item)
                    tables[entry.rsplit('_',1)[-1]]=items
            self.gather[map_no]=tables
        return self.gather[map_no].get(GATHER_FILE.get(pick,''),set())
    def fishing(self,map_no,level,areas=None):
        return {FISH_ITEM_BASE+i for m,area,lv,rates in self.fish if m==map_no and lv==level and (areas is None or area in areas)
                for i,v in enumerate(rates) if v}

def quest_record(path,sources):
    wanted={TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_ESL}
    found=list(entries(path,wanted))
    data=[d for _,k,d in found if k==TYPE_MIB]
    links=[d for _,k,d in found if k==TYPE_LINK]
    if not data or not links: return None
    m=mib(data[0]);link=links[0]
    gather_map,fish_areas=m['map'],None
    swaps,alias=DEFINITIVE.get(m['quest'],([],None))
    if swaps and all(stand in m['monsters'] for stand,_ in swaps):
        # The mod swaps each stand-in boss for its monster at spawn, and on the alias stage loads its own area.
        m['monsters']=[dict(swaps).get(x,x) for x in m['monsters']]
        if alias and alias[0]==m['map'] and (sources.root/f'loc/arc/stage/map_com/m{alias[1]:02d}.arc').exists():
            gather_map,fish_areas=alias[1],sources.fishing_spots(alias[1])
    names=dict(zip(LINK,[link[8+i*20+4:8+i*20+20].split(b'\0')[0].decode() for i in range(15)]))
    rems={n.split('\\')[-1]:d for n,k,d in found if k==TYPE_REM}
    guaranteed,possible=rewards(names,rems)
    large,chance=set(),set()
    for monster,intruder in zip(m['monsters'],m['intruder']):
        if monster:
            items=sources.carve(f'em{monster&0xff:03d}_{monster>>8:02d}',m['hagi'])|sources.breaks(monster,m['hagi'])
            if intruder:chance|=items
            else:large|=items
    small=set()
    for _,kind,d in found:
        if kind!=TYPE_ESL: continue
        for offset in struct.unpack_from('<14I',d,8):
            if not offset or d[offset:offset+4]!=b'ESD\0': continue
            for i in range(struct.unpack_from('<H',d,offset+8)[0]):
                member=struct.unpack_from('<H',d,offset+10+i*36)[0]
                if member>>8==0x10: small|=sources.carve(f'ems{member&0xff:03d}_00',m['hagi'])
    return m['quest'],[guaranteed,possible,large,small,chance,sources.gathering(gather_map,m['pick']),sources.fishing(m['map'],m['fish'],fish_areas)]

def pack(records):
    records=sorted(records);head=bytearray(b'WLQT');head+=struct.pack('<II',2,len(records))
    offset=12+len(records)*8;body=bytearray()
    for quest,lists in records:
        head+=struct.pack('<II',quest,offset)
        for items in lists:
            ordered=sorted(items)
            body+=struct.pack('<H',len(ordered))+b''.join(struct.pack('<H',i) for i in ordered)
            offset+=2+len(ordered)*2
    return bytes(head+body)

def build(romfs):
    root=Path(romfs)/'nativeNX';sources=Sources(root);records={}
    for path in sorted((root/'loc/arc/quest').glob('q*.arc')):
        record=quest_record(path,sources)
        if record: records[record[0]]=record
    return pack(records.values())

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('romfs',type=Path);parser.add_argument('output',type=Path)
    args=parser.parse_args();table=build(args.romfs);args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_bytes(table);print('Wrote',args.output,len(table),'bytes')
