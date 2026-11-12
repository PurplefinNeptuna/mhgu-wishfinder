#!/usr/bin/env python3
"""Check quests.bin against facts read off the game's own tables and screens.

It proves the generated table, not what a quest hands out in play.
"""
import json,re,struct,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import input_path,CONFIG
from build import record
data=input_path('quests.bin').read_bytes()
assert data[:4]==b'WLQT' and struct.unpack_from('<I',data,4)[0]==2
count=struct.unpack_from('<I',data,8)[0]
assert count==1849,count
quests={}
for i in range(count):
    quest,at=struct.unpack_from('<II',data,12+i*8);lists=[]
    for _ in range(7):
        n=struct.unpack_from('<H',data,at)[0];lists.append(set(struct.unpack_from('<%dH'%n,data,at+2)));at+=2+n*2
    quests[quest]=lists
assert list(quests)==sorted(quests)
G,R,L,S,C,A,F=range(7)
SCALE,SCALE_PLUS,SHARD=1172,1173,1174
KELBI_HORN,WANCHOVY,FIRESTONE=None,375,326
# A guaranteed reward is always a possible reward too.
assert all(q[G]<=q[R] for q in quests.values())
# "Wrath of the Rathian", quest 409: first main reward, and her carves at low rank.
assert SCALE in quests[409][G] and SCALE in quests[409][L],quests[409]
# Captures and part breaks: Rath Wingtalon is in no Rathian carve or quest 409 reward, only in
# her low rank bui_s1 record (capture and the third break section).
RATH_WINGTALON=1232
assert RATH_WINGTALON in quests[409][L] and RATH_WINGTALON not in quests[409][R],quests[409]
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
assert not intruder(bytes(9),0),'no stray roll'
assert not intruder(bytes([100,0,100,0,0,0,100,0,0]),0),'sure and alone'
assert intruder(bytes([100,5,50,0,0,0,20,30,50]),2) and not intruder(bytes([100,5,50,0,0,0,20,30,0]),2)
assert intruder(bytes([30,5,50,0,0,0,100,0,0]),0),'a 30% roll'
# Small monsters: q0010101's set list holds ems047 Larinoth, from the sample dump.
assert any(quests[q][S] for q in quests)
assert sum(bool(q[S]) for q in quests.values())==1201
assert sum(bool(q[F]) for q in quests.values())==1085
assert sum(bool(q[A]) for q in quests.values())>1600
# Fish come from the 362..381 item block only.
assert all(item in range(362,382) for q in quests.values() for item in q[F])
assert sum(WANCHOVY in q[F] for q in quests.values())==953
# Reward rules on hand-built tables: forced first entry on a flag-1 frame, flag 3 only
# when one item can come out, repel (flag 4) and sub rewards only possible.
from generate_quests import rewards
def rem(*frames):
    flags=b''.join(bytes([flag,len(rows)]) for flag,rows in frames).ljust(16,b'\0')
    body=b''.join(b''.join(struct.pack('<HBB',*row) for row in rows)+struct.pack('<HBB',0,0,255) for _,rows in frames)
    return b'\0'*8+flags+body.ljust(160,b'\0')
names=dict(rem1='a',rem2='b',add1='c',add2='d',sub='e')
def rule(**tables):
    return rewards(names,{names[k]:v for k,v in tables.items()})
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
pairs=sum(len(x) for q in quests.values() for x in q)
record('table.json',{'status':'PASSED','quests':count,'pairs':pairs,'bytes':len(data)})
print('PASS: quests.bin structure, rank separation and source coverage:',count,'quests,',pairs,'pairs,',len(data),'bytes')
