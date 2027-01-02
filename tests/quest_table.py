"""Read a quest table (layout in core/src/quests.rs) for the Python checks."""
import struct
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from generate_quests import intruder
SOURCES=8
BODY,TAIL,SEVERED,CAPTURE,FRENZY,DROP,SHED,BREAK=1,2,3,4,5,0x10,0x20,0x30
CRYSTALS=3

class Table:
    """quests: ID -> facts with `lists` (item sets by source) and `frames`; gathering: (map, level) -> [(areas,
    {item: percent})], fishing the same by (map, level | bait << 8); monsters: (monster, rank, level) -> [(how,
    {item: percent})]."""
    def __init__(self,data):
        assert data[:4]==b'WLQT' and struct.unpack_from('<I',data,4)[0]==9
        self.data=data
        count,gather_at,fish_at,monsters_at=struct.unpack_from('<4I',data,8)
        self.quests={}
        for i in range(count):
            quest,at=struct.unpack_from('<II',data,24+i*8)
            self.quests[quest]=self.record(at)
        assert len(self.quests)==count and list(self.quests)==sorted(self.quests)
        self.secret=data[gather_at:gather_at+28]
        self.gathering=self.places(gather_at+28)
        self.fishing=self.places(fish_at)
        self.monsters={}
        n,at=struct.unpack_from('<I',data,monsters_at)[0],monsters_at+4
        for _ in range(n):
            key=struct.unpack_from('<HBB',data,at)
            lists,at=self.number(at+4)
            self.monsters[key],at=self.lists(at,lists)
        assert at==len(data),'the monster lists end the table'
    def number(self,at):
        """The value ways::write_number wrote at `at`, and where the next one starts."""
        value=shift=0
        while True:
            value|=(self.data[at]&0x7f)<<shift
            shift+=7
            at+=1
            if self.data[at-1]<0x80:
                return value,at
    def lists(self,at,n):
        out=[]
        for _ in range(n):
            tag,at=self.number(at)
            rows,at=self.number(at)
            pairs=[struct.unpack_from('<HB',self.data,at+i*3) for i in range(rows)]
            assert pairs==sorted(set(pairs)) and all(0<p<=100 for _,p in pairs),pairs
            out.append((tag,dict(pairs)))
            at+=rows*3
        return out,at
    def places(self,at):
        out={}
        n,at=struct.unpack_from('<I',self.data,at)[0],at+4
        for _ in range(n):
            place=self.data[at]
            level,at=self.number(at+1)
            lists,at=self.number(at)
            out[place,level],at=self.lists(at,lists)
        return out
    def record(self,at):
        data,items=self.data,[]
        for source in range(SOURCES):
            n=struct.unpack_from('<H',data,at)[0]
            items.append(set(struct.unpack_from('<%dH'%n,data,at+2)))
            at+=2+n*2
            if source==4:
                n=struct.unpack_from('<H',data,at)[0]
                limited=dict(struct.unpack_from('<HB',data,at+2+i*3) for i in range(n))
                at+=2+n*3
        keys=('map','gather_map','hagi','pick','fish','start')
        q=dict(zip(keys,data[at:]),lists=items,limited=limited)
        q['monsters'],q['levels']=struct.unpack_from('<5H',data,at+6),tuple(data[at+16:at+21])
        q['roll'],q['weights'],q['limits']=data[at+21],tuple(data[at+22:at+27]),tuple(data[at+27:at+32])
        q['intruders']=tuple(intruder(q['roll'],q['weights'],k) for k in range(5))
        q['frenzy']=data[at+32]
        q['secret_areas'],at=self.number(at+33)
        n,at=self.number(at)
        q['small']={}
        for _ in range(n):
            member=struct.unpack_from('<H',data,at)[0]
            q['small'][member],at=self.number(at+2)
        n,at=self.number(at)
        q['frames']=[rows for _,rows in self.lists(at,n)[0]]
        return q
    def percents(self,quest):
        """Each reward's best percent over the quest's frames."""
        out={}
        for frame in self.quests[quest]['frames']:
            for item,percent in frame.items():
                out[item]=max(percent,out.get(item,0))
        return out
    def given(self,q):
        """The items of the monster lists `q` names: large monsters, small ones, intruders."""
        out=[set(),set(),set()]
        for slot,monster in enumerate(q['monsters']):
            if monster:
                level=q['levels'][slot] if monster>>8==4 else 0
                keys=[(monster,q['hagi'],level)]+[(monster,q['hagi'],CRYSTALS)]*(q['frenzy']>>slot&1)
                for key in keys:
                    out[2 if q['intruders'][slot] else 0].update(*(x for _,x in self.monsters.get(key,[])))
        for monster in q['small']:
            out[1].update(*(x for _,x in self.monsters.get((monster,q['hagi'],0),[])))
        return out
