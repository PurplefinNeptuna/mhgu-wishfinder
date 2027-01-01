#!/usr/bin/env python3
"""Check quests.bin against facts read off the game's own tables and screens.

It proves the generated table, not what a quest hands out in play.
"""
import json
import re
import struct
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import input_path
from build import record
from quest_table import *
data=input_path('quests.bin').read_bytes()
table=Table(data)
facts=table.quests
count=len(facts)
assert count==1849,count
quests={q:f['lists'] for q,f in facts.items()}
G,R,L,S,C,A,F,X=range(8)
secret_area=table.secret
def areas_of(places):
    """(map, level) -> {item: area mask}."""
    out={}
    for key,lists in places.items():
        out[key]={}
        for mask,rows in lists:
            for item in rows:
                out[key][item]=out[key].get(item,0)|mask
    return out
gathering,fishing=areas_of(table.gathering),areas_of(table.fishing)
def origins(monster,rank,level=0):
    """item -> the ways a monster gives it."""
    out={}
    for how,rows in table.monsters[monster,rank,level]:
        for item,percent in rows.items():
            out.setdefault(item,{})[how]=percent
    return out
# The icons and the pages agree: a quest's monster items are its monsters' lists, on every quest.
for q in facts.values():
    assert table.given(q)==[q['lists'][L],q['lists'][S],q['lists'][C]],q
    assert {i for frame in q['frames'] for i in frame}==q['lists'][R]
# A list's percents add up to 100. A Deviant's level picks one list of each kind, but for Redhelm Arzuros (0x43c) and
# Nightcloak Malfestio (0x44f), whose drops have several. Arena ranks 1 and 3 have only a short carve list.
for (monster,rank,_),lists in table.monsters.items():
    assert all(sum(rows.values())==100 for _,rows in lists),(monster,lists)
    hows=[how for how,_ in lists]
    assert len(set(hows))==len(hows),(monster,hows)
    if monster>>8==4 and rank in (2,4) and monster not in (0x43c,0x44f):
        assert sum(DROP<=how<SHED for how in hows)==1,(monster,hows)
off=[(key,sum(rows.values())) for places in (table.gathering,table.fishing) for key,lists in places.items()
     for _,rows in lists if not 99<=sum(rows.values())<=101]
assert not off,off
SCALE,SCALE_PLUS,SHARD=1172,1173,1174
KELBI_HORN,WANCHOVY,FIRESTONE=None,375,326
# Stages 101 to 104 gather and fish as stages 1 to 4: village 7-star "Harvest Tour: Misty Peaks" (727, stage 104)
# has Misty Peaks' high-rank gathering, Yukumo Hardwood (315) included, as 627 on stage 4 does.
assert facts[727]['gather_map']==4 and 315 in quests[727][A] and quests[727][A]==quests[627][A],quests[727][A]
assert all(quests[q][A] for q in (107,310,723,725,726)),'every stage 101 to 104 quest gathers'
# A guaranteed reward is always a possible reward too.
assert all(q[G]<=q[R] for q in quests.values())
# "Wrath of the Rathian", quest 409: first main reward, and her carves at low rank.
assert SCALE in quests[409][G] and SCALE in quests[409][L],quests[409]
# Captures and part breaks: Rath Wingtalon is in no Rathian carve or quest 409 reward, only in
# her low rank bui_s1 record (capture and the third break section).
RATH_WINGTALON=1232
assert RATH_WINGTALON in quests[409][L] and RATH_WINGTALON not in quests[409][R],quests[409]
# Its ways in Rathian's low rank: only the wing break (part 2), 40% for one and 35% for two.
assert origins(1,1)[RATH_WINGTALON]=={BREAK+2:75},origins(1,1).get(RATH_WINGTALON)
assert TAIL in origins(2,2)[1211],'Rathalos Tail (1211) is a tail carve'
# Deviants: each level gives its own lists. Dreadqueen Rathian (0x401) at G rank, and every level some quest has.
dread=[origins(0x401,4,level) for level in range(3)]
assert len({tuple(sorted(x)) for x in dread})==3,dread
levels={(m>>8==4 and q['levels'][i]) for q in facts.values() for i,m in enumerate(q['monsters']) if m}
assert levels=={False,0,1,2}
assert facts[409]['monsters'][0]==1 and facts[409]['hagi']==1 and facts[409]['start']==0,facts[409]
# Secret areas (main+0x3ad988): only a random start (mStartType 1) begins there. Every real low rank
# quest starts at camp, so none lists secret area gathering; the Dunes (map 5) secret area is 11.
NOVACRYSTAL=332
assert secret_area[5]==11 and secret_area[0]==255
assert not any(quests[q][X] for q in quests if facts[q]['pick']==1 and q<1000000)
assert all(facts[q]['gather_areas']==0xffff&~(1<<11) for q in quests if facts[q]['map']==5)
assert not any(NOVACRYSTAL in quests[q][A] for q in quests if facts[q]['map']==5 and facts[q]['pick']==1)
assert gathering[(5,1)][NOVACRYSTAL]==1<<11,'low rank Dunes places Novacrystal in area 11 only'
dunes_high=[q for q in quests if facts[q]['map']==5 and facts[q]['pick']==2]
assert all((NOVACRYSTAL in quests[q][X])==(facts[q]['start']==1) for q in dunes_high)
assert not any(NOVACRYSTAL in quests[q][A] for q in dunes_high)
# 434 before stages 101 to 104 read stages 1 to 4, which adds 36 random-start quests on stages 101 and 104.
assert sum(bool(q[X]) for q in quests.values())==470
# Fishing areas come from the fish table rows. No spot gives Wanchovy only with bait: 13 tables without one have it.
assert [sum(level>>4==bait for _,level in fishing) for bait in range(5)]==[61,44,51,52,0]
assert sum(375 in t for t in fishing.values())==13
# Primal Forest (13) at low rank gives only Whetfish (362) without bait. Goldenfish (2064) takes Goldenfish Bait (1),
# Scatterfish (368) Burst Bait (2) and Sushifish (363) Sushifish Bait (3).
assert [set(fishing[13,1|b<<4]) for b in range(4)]==[{362},{2064},{368,369,370},{363}]
# Ancient Fish (373): Kiranico's eight spots, high and G rank: Hills BC and 11, Peaks 6 and 7, Island 10,
# Marshlands 3, Steppe 10, Seaway 2.
assert {k:v[373] for k,v in fishing.items() if 373 in v}=={(m,lv):a for m,a in ((2,1|1<<11),(4,3<<6),(6,1<<10),(7,1<<3),
        (11,1<<10),(14,1<<2)) for lv in (2,4)}
# Rank: the same monster's G-rank material is carved only on mHagiLv 4 quests. Shard
# appears on 15 quests across Hub G rank, and on no low-rank Village quest.
assert not any(SHARD in quests[q][L] for q in quests if q<1000),'Shard carved below G'
# Intruders: slots 3..5 that only come by chance, on 189 quests, each adding carves the
# quest's own large monsters lack. A pool of one at 100% stays with the large monsters.
assert sum(bool(q[C]) for q in quests.values())==189
assert all(q[C]-q[L] for q in quests.values() if q[C])
# "Fight or Uragaan!", quest 517: Firestone from a reward chance, Uragaan and gathering,
# so its pin takes turns over three shapes.
assert FIRESTONE in quests[517][R] and FIRESTONE in quests[517][L] and FIRESTONE in quests[517][A],quests[517]
# "You're under a Rath", quest 903: Firestone from an intruder and gathering.
assert FIRESTONE in quests[903][C] and FIRESTONE in quests[903][A] and FIRESTONE not in quests[903][L]
from generate_quests import intruder
assert not intruder(0,[0,0,100,0,0],2),'no stray roll'
assert not intruder(100,[0,0,100,0,0],2),'sure and alone'
assert [intruder(100,[0,0,50,0,50],k) for k in range(5)]==[False,False,True,False,True]
assert intruder(30,[0,0,100,0,0],2),'a 30% roll'
# Hunter rank limits (indexes 4, 5, 10 and 14: ranks 5, 6, 11 and 35) in 113 quests, and only where intruders come.
limited=[q for q in facts.values() if any(q['limits'][k] for k in range(5) if q['weights'][k])]
assert len(limited)==113 and {l for q in limited for l in q['limits']}=={0,4,5,10,14}
assert all(q['limited'].keys()<=q['lists'][C] for q in facts.values())
assert not any(q['limited'] for q in facts.values() if q not in limited)
# Small monsters: q0010101's set list holds ems047 Larinoth, from the sample dump.
assert any(quests[q][S] for q in quests)
assert sum(bool(q[S]) for q in quests.values())==1201
# Stages 101 to 104 add 184 quests to the fishing (1085 before) and gathering lists, 105 of them with Wanchovy.
assert sum(bool(q[F]) for q in quests.values())==1269
assert sum(bool(q[A]) for q in quests.values())>1600
# Fish are the 20 items of the game's fishing index table (main+0x162a7b0).
assert all(item in {*range(362,376),*range(2064,2069),382} for q in quests.values() for item in q[F])
assert sum(WANCHOVY in q[F] for q in quests.values())==505
# Kiranico cross-checks (mhgu.kiranico.com), one per source: the table must name the same items there.
# Rathian high and G rank: item -> ways (body 1, tail 2, drop 8, capture 32, head 64, wings 128, back 256 breaks) from
# her monster page.
BITS={BODY:1,TAIL:2,DROP:8,CAPTURE:32,BREAK+1:64,BREAK+2:128,BREAK+3:256}
bits=lambda ways:{item:sum(BITS[how] for how in hows) for item,hows in ways.items()}
assert bits(origins(1,2))=={1173:235,1176:353,461:33,1178:129,1180:1,1181:267,1183:34,1235:34,1172:2,1184:362,1234:32,
    2128:8,2129:8,1175:64,1232:128,433:128}
assert bits(origins(1,4))=={1174:235,1177:353,1179:129,462:33,1181:1,1182:267,1184:34,1235:34,1173:2,1185:362,2129:8,
    1176:64,1233:128}
# Firecell Stone (335) mining: Volcano (8) low 11, high 2..6 and 8..11, G 1..11; V. Hollow (12) 3, 4, 8, 9.
def areas(*a):
    return sum(1<<x for x in a)
assert gathering[(8,1)][335]==areas(11) and gathering[(8,2)][335]==areas(2,3,4,5,6,8,9,10,11)
assert gathering[(8,9)][335]==areas(*range(1,12)) and all(gathering[(12,lv)][335]==areas(3,4,8,9) for lv in (1,2,9))
# Rewards, every item of every frame: Hub G2 and Village 8* "Fishing's Lure", Hub 5* "Wrath of the Rathian".
assert quests[11228][R]=={220,225,227,259,260,276,322,332,333,343,349,350,354,355,364,367,372,373,375,426,659,661,663,
    664,667}
assert quests[835][R]=={219,222,225,259,260,271,278,292,296,314,315,329,347,348,362,364,368,370,373,414,440,801,802,813,
    815,817,819,821}
assert quests[10528][R]=={99,341,347,348,354,409,413,414,432,433,461,1173,1176,1178,1180,1181,1184}
# Small monsters: Kelbi and Melynx low rank carves in quest 409; Remobra and Melynx G rank in quest 11228.
assert {45,526,527,2088,1718,1721,1783,2090}<=quests[409][S]
assert {565,566,568,570,85,1718,1721,1784,2090}<=quests[11228][S]
# Small monster areas: Kelbi (0x1001) in quest 409, over all its spawn sets; never the camp, and only areas the map has.
assert not any(mask&1 for q in facts.values() for mask in q['small'].values())
assert all(mask<1<<len(range(13)) for q in facts.values() for mask in q['small'].values())
# Intruders: quest 10528's Yian Garuga, Gypceros and Deviljho (slots 3..5) give Garuga Scale+, Gypceros Head
# and Deviljho Scalp only by chance.
assert facts[10528]['monsters']==(1,0,18,9,43) and {703,728,1517}<=quests[10528][C]-quests[10528][L]
# Reward rules on hand-built tables: forced first entry on a flag-1 frame, flag 3 only
# when one item can come out, repel (flag 4) and sub rewards only possible.
from generate_quests import rewards
def rem(*frames):
    flags=b''.join(bytes([flag,len(rows)]) for flag,rows in frames).ljust(16,b'\0')
    body=b''.join(b''.join(struct.pack('<HBB',*row) for row in rows)+struct.pack('<HBB',0,0,255) for _,rows in frames)
    return b'\0'*8+flags+body.ljust(160,b'\0')
names=dict(rem1='a',rem2='b',add1='c',add2='d',sub='e')
def rule(**tables):
    return rewards(names,{names[k]:v for k,v in tables.items()})[:2]
def chances(**tables):
    out={}
    for frame in rewards(names,{names[k]:v for k,v in tables.items()})[2]:
        for item,percent in frame:
            out[item]=max(percent,out.get(item,0))
    return out
assert rule(rem1=rem((1,[(10,1,5),(11,1,95)])))==({10},{10,11})
assert rule(rem1=rem((1,[(0,0,0),(11,1,95)])))==({11},{11}),'a zero-weight first entry is skipped'
assert rule(rem2=rem((1,[(12,1,5)])))==({12},{12})
assert rule(rem2=rem((2,[(12,1,5),(13,1,5)])))==(set(),{12,13})
assert rule(rem1=rem((4,[(14,1,100)])))==(set(),{14}),'repel stays possible'
assert rule(rem1=rem((1,[(10,1,5)]),(4,[(14,1,100)])))==({10},{10,14})
assert rule(add1=rem((3,[(15,3,10),(15,2,50),(15,1,40)])))==({15},{15})
assert rule(add2=rem((3,[(15,1,50),(16,1,50)])))==(set(),{15,16})
assert rule(add1=rem((3,[(0,0,50),(15,1,50)])))==(set(),{15}),'item 0 can roll nothing'
assert rule(add1=rem((7,[(17,1,100)])))==(set(),{17}),'conditional frames stay possible'
assert rule(sub=rem((1,[(18,1,100)])))==(set(),{18}),'sub never forces'
# Percent per draw: weight over the frame's live weights (item 0 counts), rounded, at least 1, best frame.
assert chances(rem1=rem((2,[(10,1,18),(11,1,72),(0,0,10)])))=={10:18,11:72}
assert chances(rem1=rem((2,[(10,1,1),(11,1,249)])),sub=rem((1,[(10,1,30),(12,1,70)])))=={10:30,11:100,12:70}
assert chances(add1=rem((3,[(15,3,10),(15,2,50),(15,1,40)])))=={15:100},'one item over several rows'
percents={q:table.percents(q) for q in quests}
# The quests of the mockup: "Insanity and Destruction" (1010156, Deviljho and Rajang) and "URGENT: COAL
# MINERS NEEDED" (1011012): regression values of the generator, not read off a game screen.
assert {percents[1010156][i] for i in (1496,1517,1521,1522)}=={20} and percents[1010156][1777]==100
assert percents[1011012][327]==30 and percents[1011012][448]==100 and quests[1011012][F]=={362}
pairs=sum(len(x) for q in quests.values() for x in q)
record('table.json',{'status':'PASSED','quests':count,'pairs':pairs,'bytes':len(data)})
print('PASS: quests.bin structure, rank separation and source coverage:',count,'quests,',pairs,'pairs,',len(data),
      'bytes')
