#!/usr/bin/env python3
"""Build quests.bin from a dumped RomFS. Reads the dump, writes only the output file.

For each quest, in `core/src/quests.rs` order: guaranteed reward, possible reward,
large monster carves, captures and part breaks, small monster carves, the same three for
intruding large monsters, gathering, fishing, secret area gathering; then the quest's facts
and each reward frame's percents.
After the quests: every gathering point's areas and percents per map and level, the fishing
table's, and each quest monster's lists. Rank comes from the quest's own mHagiLv, mPickLv and mFishingLv. The layouts
and the rules are in DEVELOPMENT.md.
"""
import argparse
import re
import struct
import zlib
from pathlib import Path

TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_ESL=0x1bbfd18e,0x00e0bb1c,0x5b3c302d,0x32ca92f8
TYPE_HAGI,TYPE_IPL,TYPE_FISH=0x33a84e14,0x25fd693f,0x3e0e02fc
# rBui: capture and part break rewards, one record per monster variant.
TYPE_BUI,BUI_RECORD=0x0ab54515,462
# rItemPopSet: which areas place each point of a map's pop lists.
TYPE_SET=0x52776ab1
# How a monster gives a list (core/src/ways.rs): a break of part n is BREAK+n, the nth drop or shed list DROP+n, SHED+n.
BODY,TAIL,SEVERED,CAPTURE,FRENZY,DROP,SHED,BREAK=1,2,3,4,5,0x10,0x20,0x30
# The map's secret area: the start table main+0x1753b60's column-1 entry, for maps in main's mask 0x14079fa.
SECRET_AREA={1:8,3:9,4:3,5:11,6:7,7:10,8:11,11:10,12:9,13:5,14:1,22:11,24:7}
RANDOM_START=1
# MHGU Definitive Edition's monster packages (MH4P), read as its lookup subsdk1+0x72bc reads them.
DE_DIR='mhgu_de'
# rStageAreaInfo: per area, points of a kind; kinds 10 and 11 are fishing spots (24 of the fish table's 25
# map-area pairs have one, no other area does).
TYPE_SIS,FISHING_SPOTS=0x065375d5,(10,11)
# MHGU Definitive Edition 3.1.0's stand-in quests, from core/src/definitive_edition.rs (the plugin's copy).
DEFINITIVE={int(q):([(int(a,16),int(b,16)) for a,b in re.findall(r'\(0x([0-9a-f]+), 0x([0-9a-f]+)\)',swaps)],
                    (int(stage),int(folder)) if stage else None)
            for q,swaps,stage,folder in re.findall(r'^    \((\d+), &\[(.*?)\], (?:None|Some\(\((\d+), (\d+)\)\))\),',
                (Path(__file__).resolve().parents[1]/'core/src/definitive_edition.rs').read_text(),re.M)}
# questLink slots, 20 bytes each after an 8-byte header.
LINK=['b1','b2','b3','b4','b5','z1','z2','z3','rem1','rem2','add1','add2','sub','supp','plus']
GATHER_FILE={0:'easy',1:'low',2:'high',3:'tuto',4:'clct1',5:'clct2',6:'clct3',9:'g'}
GATHER_LEVEL={v:k for k,v in GATHER_FILE.items()}
# Item for each fishing table rate index: main+0x162a7b0 (core/src/quest_build.rs FISH_ITEMS).
FISH_ITEMS=[362,363,364,365,366,375,367,368,369,370,371,372,373,374,2064,2065,2066,2067,2068,382]

def entries(path,wanted):
    """Read only the ARC table and the wanted entries, so large archives stay cheap."""
    with open(path,'rb') as f:
        magic,version,count=struct.unpack('<4sHH',f.read(8))
        if magic!=b'ARC\0' or version!=17:
            raise ValueError('Unsupported ARC: '+str(path))
        f.seek(12)
        table=f.read(count*80)
        for i in range(count):
            name,kind,size,flags,offset=struct.unpack_from('<64sIIII',table,i*80)
            if kind in wanted:
                f.seek(offset)
                raw=f.read(size)
                try:
                    raw=zlib.decompress(raw)
                except zlib.error:
                    pass
                yield name.split(b'\0')[0].decode(),kind,raw

def mib(d):
    p=8
    _,quest=struct.unpack_from('<II',d,p)
    p+=8+15+15
    hagi,pick,fish=struct.unpack_from('<3B',d,p)
    p+=3+4*9+3+12
    monsters,levels=[],[]
    map_no=d[8+8+4]
    for _ in range(5):
        monsters.append(struct.unpack_from('<H',d,p)[0])
        # mEmSubType picks a Deviant's lists modulo 3 (main+0x5c970).
        levels.append(d[p+2]%3)
        p+=13
    # Zako tables 3, two EmSet records 10, BossRush 1, five Appear records 25; then
    # mStrayRand, mStrayStartTime, mStrayStartRand, mStrayLimit_3..5, mStrayRand_3..5.
    stray=d[p+39:p+48]
    # mStartType, runtime +17 (main+0x3ad988 reads it): 1 is a random start.
    return dict(quest=quest,map=map_no,hagi=hagi,pick=pick,fish=fish,monsters=monsters,start=d[8+8+5],levels=levels,
                roll=stray[0],weights=[0,0,*stray[6:9]],limits=[0,0,*stray[3:6]])

def intruder(roll,weights,slot):
    """Whether a slot's monster comes by chance: main+0x3aca9c lets one come when rand%100 < mStrayRand, and
    main+0x3ab588 picks its slot by mStrayRand_3..5. One that always comes is an ordinary monster."""
    total=sum(weights)
    return bool(roll and weights[slot]) and (roll*weights[slot]*2+total)//(total*2)<100

def frames(d):
    """Yield (flag, [(item,amount,weight)]). A frame ends at weight 255, past its count."""
    flags=[(d[8+j*2],d[9+j*2]) for j in range(8)]
    position=0
    for flag,count in flags:
        if flag==0:
            continue
        rows=[]
        for e in range(count):
            item,amount,weight=struct.unpack_from('<HBB',d,24+(position+e)*4)
            if weight==255:
                break
            rows.append((item,amount,weight))
        yield flag,rows
        position+=count+1

def drops(rows):
    """[(item, percent)] by item of [(item, weight)], as core/src/ways.rs: rounded, at least 1. Item 0 counts toward the
    total; an item named twice gets both weights."""
    total=sum(w for _,w in rows)
    weights={}
    for item,w in rows:
        if item and w:
            weights[item]=weights.get(item,0)+w
    return [(item,min(100,max(1,(w*100+total//2)//total))) for item,w in sorted(weights.items())]

def rewards(names,files):
    guaranteed,possible,lists=set(),set(),[]
    for slot in ('rem1','rem2','add1','add2','sub'):
        d=files.get(names[slot])
        if not d:
            continue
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
            lists.append(drops([(r[0],r[2]) for r in live]))
    return guaranteed,possible,lists

def variant(monster):
    return monster>>8

def bui_ways(r,monster,rank,level):
    """[(how, list)] of one rBui record (462 bytes): u16 mEmType, 18 pairs {u8 code, u8 count}, 106 {rate, num, u16
    item}. Code 10..12 is capture, 20..62 a break of part code/10-1; the last digit is a Deviant's level in quests of
    rank 2 and 4 (main+0x3a6f54). A section starts after every earlier pair's count + 1 and rolls until rate 255, as
    the section lookup main+0x354484 and the roll in main+0x3828e8 read it."""
    digit=level if variant(monster)==4 and rank in (2,4) else 0
    out=[]
    position=0
    seen=set()
    for j in range(18):
        code,count=r[2+j*2],r[3+j*2]
        if code and code not in seen and position<106:
            seen.add(code)
            rows=[]
            for k in range(position,106):
                rate,_,item=struct.unpack_from('<BBH',r,38+k*4)
                if rate==255:
                    break
                rows.append((item,rate))
            if code%10==digit and 1<=code//10<=6:
                out.append((CAPTURE if code<20 else BREAK+code//10-1,drops(rows)))
        position+=count+1
        if position>=106:
            break
    return out

def slot_ways(monster,level):
    """{slot: how} of the carve file slots a quest reaches: carve point types 0..2 at 1, 4 and 7 (main+0xaba9c), dropped
    at 10 + v (main+0xac0ec), shed in the fight at 16 + v (main+0xabe08). A Deviant adds its level; see
    core/src/quest_build/lists.rs slot_way."""
    shift=level if variant(monster)==4 else 0
    out={1+shift:BODY,4+shift:TAIL,7+shift:SEVERED}
    if monster==0x44f:
        out.update({10+2*shift:DROP,11+2*shift:DROP+1})
    elif variant(monster)==4 and monster!=0x43c:
        out[10+shift]=DROP
    else:
        out.update({10+v:DROP+v for v in range(6)})
    out.update({16+shift:SHED} if monster==0x439 else {16+v:SHED+v for v in range(6)})
    return out

def hagi_lists(d):
    """{slot: list} of one hagi_sN: each slot of mIndexTable (+4, 22 bytes) starts a list in the 80 entries at +26 that
    runs to rate 255."""
    out={}
    for slot in range(1,22):
        rows=[]
        for k in range(d[4+slot],80):
            rate,_,item=struct.unpack_from('<BBH',d,26+k*4)
            if rate==255:
                break
            rows.append((item,rate))
        found=drops(rows)
        if found:
            out[slot]=found
    return out

def pop_points(d):
    """A pop list's two point lists, each point's (item, percent) list."""
    c1,s1=struct.unpack_from('<II',d,0x10)
    c2,_=struct.unpack_from('<II',d,0x1c)
    out=[]
    for base,count in ((0x24,c1),(0x24+s1,c2)):
        points=[]
        for i in range(count):
            o,c=struct.unpack_from('<II',d,base+i*8)
            rows=[]
            for e in range(c):
                rate,_,item=struct.unpack_from('<BBH',d,base+o+e*4)
                if rate==255:
                    break
                rows.append((item,rate))
            points.append(drops(rows))
        out.append(points)
    return out

def pop_areas(d):
    """rItemPopSet: per area, the first list's points (section 1, byte 0 of each 36-byte record) and the second
    list's points with weight above 0 (section 3, 6-byte entries {weight, point, ...}), as main+0x31a5a0 and
    main+0x31ad2c read them. Head 0x34 bytes; sections at 0x34 + 0, + word 7, + word 10."""
    area_count=struct.unpack_from('<I',d,8)[0]
    h=struct.unpack_from('<13I',d,0)
    s3=0x34+h[10]
    out=[]
    for a in range(min(area_count,16)):  # u16 masks, as quest_build::pop_areas
        o,c=struct.unpack_from('<II',d,0x34+a*8)
        first={d[0x34+o+i*36] for i in range(c)}
        o3,c3=struct.unpack_from('<II',d,s3+a*8)
        second=set()
        for i in range(c3):
            off,m=struct.unpack_from('<II',d,s3+o3+i*8)
            for k in range(m):
                if d[s3+off+k*6]:
                    second.add(d[s3+off+k*6+1])
        out.append((first,second))
    return out

def bui_tables(path):
    """loc/arc/result.arc quest\\bui\\bui_s<N>: by N, mEmType -> the first record with it (main+0x3a3874)."""
    tables={}
    if not path.exists():
        return tables
    for entry,_,d in entries(path,{TYPE_BUI}):
        n=entry.rsplit('bui_s',1)
        if len(n)!=2:
            continue
        records={}
        count=struct.unpack_from('<I',d,4)[0]
        for i in range(count):
            r=d[8+i*BUI_RECORD:8+(i+1)*BUI_RECORD]
            if len(r)<BUI_RECORD:
                break
            records.setdefault(struct.unpack_from('<H',r)[0],r)
        tables[int(n[1][0])]=records
    return tables

def de_bui_chunk(monster,c):
    """One MH4P `BUI` chunk as the game's 462-byte rBui record, as DE's lookup builds it: u32 sections (at most
    18), u32 records (at most 106), u8 codes[n], u8 counts[n], padding to 4 bytes, then the records; anything
    else is refused."""
    if len(c)<8:
        return None
    sections,records=struct.unpack_from('<II',c,0)
    head=8+((2*sections+3)&~3)
    if sections>18 or records>106 or head+records*4>len(c):
        return None
    r=bytearray(BUI_RECORD)
    struct.pack_into('<H',r,0,monster)
    for j in range(sections):
        r[2+j*2]=c[8+j]
        r[3+j*2]=c[8+sections+j]
    r[38:38+records*4]=c[head:head+records*4]
    return bytes(r)

def de_package(b):
    """(monster, {tag byte: record}) of one MH4P package: magic, u16, u16 chunk count, name, u32 monster at
    0x1c, then {char[4] tag, u32 offset, u32 size} chunks from 0x20. Tags `BUI0`..`BUI9` and `BUI `."""
    if len(b)<0x20 or b[:4]!=b'MH4P':
        return None
    count=struct.unpack_from('<H',b,6)[0]
    monster=struct.unpack_from('<I',b,0x1c)[0]
    if monster>0xffff or 0x20+count*12>len(b):
        return None
    chunks={}
    for i in range(count):
        tag=b[0x20+i*12:0x24+i*12]
        offset,size=struct.unpack_from('<II',b,0x24+i*12)
        if tag[:3]==b'BUI' and offset+size<=len(b):
            record=de_bui_chunk(monster,b[offset:offset+size])
            if record is not None:
                chunks.setdefault(tag[3],record)
    return monster,chunks

def de_packages(root):
    """mhgu_de/*.bin by monster, the first file in name order for each."""
    out={}
    folder=root/DE_DIR
    if folder.is_dir():
        for p in sorted(folder.iterdir()):
            if p.name.endswith('.bin') and p.is_file():
                found=de_package(p.read_bytes())
                if found:
                    out.setdefault(found[0],found[1])
    return out

class Sources:
    def __init__(self,root):
        self.root=root
        self.carves={}
        self.monsters={}
        self.areas={}
        self.gather={}
        fish=next(raw for _,_,raw in entries(root/'loc/arc/quest.arc',{TYPE_FISH}))
        _,count=struct.unpack_from('<fI',fish)
        if len(fish)!=8+count*24:
            raise ValueError('Unexpected fish table size')
        self.fish=[(fish[8+i*24],fish[9+i*24],fish[11+i*24],fish[12+i*24:32+i*24]) for i in range(count)]
        self.spots={}
        self.bui=bui_tables(root/'loc/arc/result.arc')
        self.de=de_packages(root)
    def breaks_table(self,monster,level):
        """The rBui record of a quest monster's captures and breaks at mHagiLv `level`. A Definitive Edition package
        answers first, as its hook on main+0x3a3874 does: the chunk `BUI<level>` (a space past 9), else `BUI `;
        then the game's bui_s<level> record of the monster's mEmType."""
        chunks=self.de.get(monster)
        if chunks:
            record=chunks.get(ord(str(level)) if level<10 else 32) or chunks.get(32)
            if record:
                return record
        return self.bui.get(level,{}).get(monster)
    def monster(self,monster,rank,level):
        """[(how, list)] of everything a monster gives in a quest of that rank at that Deviant level."""
        if (monster,rank,level) not in self.monsters:
            name=f'ems{monster&0xff:03d}_00' if monster>>8==0x10 else f'em{monster&0xff:03d}_{monster>>8:02d}'
            slots=slot_ways(monster,level)
            out=[(slots[slot],found) for slot,found in self.carve(name).get(rank,{}).items() if slot in slots]
            record=self.breaks_table(monster,rank)
            if record:
                out+=bui_ways(record,monster,rank,level)
            self.monsters[monster,rank,level]=out
        return self.monsters[monster,rank,level]
    def monster_items(self,*key):
        return {item for _,found in self.monster(*key) for item,_ in found}
    def fishing_spots(self,folder):
        """Areas of map_com m<folder> whose area info holds a fishing spot."""
        if folder not in self.spots:
            areas=set()
            path=self.root/f'loc/arc/stage/map_com/m{folder:02d}.arc'
            if path.exists():
                for entry,_,d in entries(path,{TYPE_SIS}):
                    a=re.search(r'a(\d\d)',entry.split('\\')[-1])
                    count=struct.unpack_from('<I',d,0x18)[0]
                    if a and any(struct.unpack_from('<H',d,0x1c+i*28+16)[0] in FISHING_SPOTS for i in range(count)):
                        areas.add(int(a.group(1)))
            self.spots[folder]=areas
        return self.spots[folder]
    def carve(self,name):
        if name not in self.carves:
            tables={}
            path=self.root/'arc/enemy'/(name+'.arc')
            if path.exists():
                for entry,_,d in entries(path,{TYPE_HAGI}):
                    n=entry.rsplit('hagi_s',1)
                    if len(n)!=2:
                        continue
                    tables[int(n[1][0])]=hagi_lists(d)
            self.carves[name]=tables
        return self.carves[name]
    def gather_tables(self,map_no):
        """name -> [(area mask, list)] of every pop list's points in map_com m<map_no>. The areas come from the pop
        set main+0x31a404 loads for that level: mNNd_easy for easy, mNNd_tuto for tuto, mNNd for the rest,
        mNNd being the list's own name before its last `_`."""
        if map_no not in self.gather:
            tables={}
            path=self.root/f'loc/arc/stage/map_com/m{map_no:02d}.arc'
            if path.exists():
                found=list(entries(path,{TYPE_IPL,TYPE_SET}))
                sets={n.split('\\')[-1]:d for n,k,d in found if k==TYPE_SET}
                for entry,kind,d in found:
                    if kind!=TYPE_IPL:
                        continue
                    name=entry.rsplit('_',1)[-1]
                    points=pop_points(d)
                    masks=[[0]*len(points[0]),[0]*len(points[1])]
                    # The set beside the list, by the list's own name: an alias map keeps the stage's names
                    # (Definitive Edition's m30 holds stage\\m24d\\m24d).
                    base=entry.split('\\')[-1].rsplit('_',1)[0]
                    placed=sets.get(f'{base}_{name}' if name in ('easy','tuto') else base)
                    spots=pop_areas(placed) if placed else []
                    if placed:
                        self.areas[map_no]=len(spots)
                    for area,(first,second) in enumerate(spots):
                        for which,indices in ((0,first),(1,second)):
                            for i in indices:
                                if i<len(points[which]):
                                    masks[which][i]|=1<<area
                    tables[name]=[(m,p) for w in (0,1) for m,p in zip(masks[w],points[w]) if p]
            self.gather[map_no]=tables
        return self.gather[map_no]
    def gathering(self,map_no,pick):
        """item -> its areas, 0 when no area places it."""
        out={}
        for areas,found in self.gather_tables(map_no).get(GATHER_FILE.get(pick,''),[]):
            for item,_ in found:
                out[item]=out.get(item,0)|areas
        return out
    def fish_lists(self):
        """(map, level) -> [(area bit, list)], one per fishing table row that holds a fish."""
        out={}
        for m,area,lv,rates in self.fish:
            found=drops(list(zip(FISH_ITEMS,rates)))
            # Masks are u16; a row naming area 16 or later (none in 1.4.0, at most 13) is left out.
            if found and area<16:
                out.setdefault((m,lv),[]).append((1<<area,found))
        return out
    def fishing(self,map_no,level,areas=None):
        return {FISH_ITEMS[i] for m,area,lv,rates in self.fish if m==map_no and lv==level and (areas is None
                or area in areas)
                for i,v in enumerate(rates) if v}

def data_stage(map_no):
    """The stage whose gathering and fishing a quest's map uses: 101 to 104 are the four village maps (only m01..m04
    exist), as core::quest_build::data_stage."""
    return map_no-100 if 101<=map_no<=104 else map_no

def quest_record(path,sources):
    wanted={TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_ESL}
    found=list(entries(path,wanted))
    data=[d for _,k,d in found if k==TYPE_MIB]
    links=[d for _,k,d in found if k==TYPE_LINK]
    if not data or not links:
        return None
    m=mib(data[0])
    link=links[0]
    stage=data_stage(m['map'])
    gather_map,fish_areas=stage,None
    swaps,alias=DEFINITIVE.get(m['quest'],([],None))
    if m['quest'] in DEFINITIVE and all(stand in m['monsters'] for stand,_ in swaps):
        # The mod swaps each stand-in boss for its monster at spawn, and on the alias stage loads its own area.
        m['monsters']=[dict(swaps).get(x,x) for x in m['monsters']]
        if alias and alias[0]==m['map'] and (sources.root/f'loc/arc/stage/map_com/m{alias[1]:02d}.arc').exists():
            gather_map,fish_areas=alias[1],sources.fishing_spots(alias[1])
    names=dict(zip(LINK,[link[8+i*20+4:8+i*20+20].split(b'\0')[0].decode() for i in range(15)]))
    rems={n.split('\\')[-1]:d for n,k,d in found if k==TYPE_REM}
    guaranteed,possible,frame_lists=rewards(names,rems)
    large,chance,limited=set(),set(),{}
    for slot,(monster,level) in enumerate(zip(m['monsters'],m['levels'])):
        if monster:
            items=sources.monster_items(monster,m['hagi'],level if variant(monster)==4 else 0)
            if intruder(m['roll'],m['weights'],slot):
                chance|=items
                for item in items:
                    limited[item]=min(limited.get(item,255),m['limits'][slot])
            else:
                large|=items
    limited={item:limit for item,limit in limited.items() if limit}
    gathered=sources.gathering(gather_map,m['pick'])
    # A few arena quests' sets name areas their map does not have, where nothing spawns.
    on_map=(1<<sources.areas.get(gather_map,16))-1
    small={}
    for _,kind,d in found:
        if kind!=TYPE_ESL:
            continue
        for offset in struct.unpack_from('<14I',d,8):
            if not offset or d[offset:offset+4]!=b'ESD\0':
                continue
            for i in range(struct.unpack_from('<H',d,offset+8)[0]):
                member,area=struct.unpack_from('<H3xB',d,offset+10+i*36)
                if member>>8==0x10:
                    small[member]=small.get(member,0)|(1<<area&on_map)
    small_items=set().union(*(sources.monster_items(member,m['hagi'],0) for member in small))
    gathering,secret,reach=set(gathered),set(),0xffff
    area=SECRET_AREA.get(m['map']%100%28) if gather_map==stage else None
    if area is not None:
        # main+0x3ad988: only a random start can begin in the secret area, and nothing else enters it.
        reach&=~(1<<area)
        only={i for i,where in gathered.items() if where==1<<area}
        gathering-=only
        if m['start']==RANDOM_START:
            secret=only
    facts=dict(map=m['map'],gather_map=gather_map,hagi=m['hagi'],pick=m['pick'],fish=m['fish'],start=m['start'],
               monsters=m['monsters'],roll=m['roll'],weights=m['weights'],limits=m['limits'],
               limited=limited,small=small,frames=frame_lists,levels=m['levels'],
               gather_areas=reach,fish_areas=0xffff if fish_areas is None else sum(1<<a for a in fish_areas))
    fishing=sources.fishing(stage,m['fish'],fish_areas)
    return m['quest'],[guaranteed,possible,large,small_items,chance,gathering,fishing,secret],facts

NO_FACTS=dict(map=0,gather_map=0,hagi=0,pick=0,fish=0,start=0,monsters=[0]*5,roll=0,weights=[0]*5,limits=[0]*5,
              limited={},small={},frames=[],levels=[0]*5,gather_areas=0,fish_areas=0)

def pack_list(tag,found):
    return struct.pack('<HB',tag,len(found))+b''.join(struct.pack('<HB',item,percent) for item,percent in found)

def pack_places(tables):
    out=struct.pack('<I',len(tables))
    for (m,lv),lists in sorted(tables.items()):
        out+=struct.pack('<BBH',m,lv,len(lists))+b''.join(pack_list(*x) for x in lists)
    return out

def pack(records,gathering=None,fishing=None,monsters=None):
    """records: (quest, 8 item sets[, facts]). gathering: (map, level) -> [(area mask, list)]; fishing the same;
    monsters: (monster, rank, level) -> [(how, list)]. Layout in core/src/quests.rs."""
    records=sorted(records,key=lambda r:r[0])
    count=len(records)
    body=bytearray()
    index=bytearray()
    offset=24+count*8
    for record in records:
        quest,lists=record[0],record[1]
        f=record[2] if len(record)>2 else NO_FACTS
        index+=struct.pack('<II',quest,offset+len(body))
        for source,items in enumerate(lists):
            ordered=sorted(items)
            body+=struct.pack('<H',len(ordered))+b''.join(struct.pack('<H',i) for i in ordered)
            # The intruders' items that only monsters with a hunter rank limit give.
            if source==4:
                body+=struct.pack('<H',len(f['limited']))
                body+=b''.join(struct.pack('<HB',*x) for x in sorted(f['limited'].items()))
        body+=struct.pack('<6B5H',f['map'],f['gather_map'],f['hagi'],f['pick'],f['fish'],f['start'],*f['monsters'])
        body+=bytes([*f['levels'],f['roll'],*f['weights'],*f['limits']])
        # The frenzy bits: this generator reads no Definitive Edition code.
        body+=struct.pack('<BHHB',0,f['gather_areas'],
                          f['fish_areas'],len(f['small']))
        body+=b''.join(struct.pack('<HH',*x) for x in sorted(f['small'].items()))
        frames=[x for x in f['frames'] if x]
        body+=bytes([len(frames)])+b''.join(pack_list(0,x) for x in frames)
    gather_at=offset+len(body)
    sections=bytearray(SECRET_AREA.get(i,255) for i in range(28))+pack_places(gathering or {})
    fish_at=gather_at+len(sections)
    sections+=pack_places(fishing or {})
    monsters_at=gather_at+len(sections)
    tables=sorted((k,v) for k,v in (monsters or {}).items() if v)
    sections+=struct.pack('<I',len(tables))
    for (mon,rank,level),lists in tables:
        sections+=struct.pack('<HBBB',mon,rank,level,len(lists))+b''.join(pack_list(*x) for x in lists)
    head=b'WLQT'+struct.pack('<IIIII',7,count,gather_at,fish_at,monsters_at)
    return bytes(head+index+body+sections)

def build(romfs):
    root=Path(romfs)/'nativeNX'
    sources=Sources(root)
    records={}
    gather_maps=set()
    for path in sorted((root/'loc/arc/quest').glob('q*.arc')):
        record=quest_record(path,sources)
        if not record:
            continue
        records[record[0]]=record
        f=record[2]
        gather_maps.add(f['gather_map'])
    gathering={(m,GATHER_LEVEL[name]):points for m in sorted(gather_maps)
               for name,points in sources.gather_tables(m).items() if name in GATHER_LEVEL}
    return pack(records.values(),gathering,sources.fish_lists(),sources.monsters)

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('romfs',type=Path)
    parser.add_argument('output',type=Path)
    args=parser.parse_args()
    table=build(args.romfs)
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_bytes(table)
    print('Wrote',args.output,len(table),'bytes')
