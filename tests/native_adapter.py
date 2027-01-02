#!/usr/bin/env python3
"""Execute the shipped ARM callbacks, native draw walker and native ownership cleanup.

Forge/kernel/MT factories and GPU commands are doubles; game archive bytes are
unchanged. Native prepaint dispatch, texture draw and quad generation execute;
world transforms, bounding-box calculation and actual pixels are not simulated.
"""
import bisect
import inspect
import json
import multiprocessing
import struct
import subprocess
import sys
import re
import tempfile
import zlib
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import MOD,BUILD_ROOT,CONFIG,VERSION,input_path
from verify import symbols
from mhgu_binary import Nro,main_image
from build import record,digest
from gui_layout import Gui
from mhgu_assets import read_arc
from generate_quests import (NO_FACTS,pack,build as generate_quests,TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_HAGI,TYPE_IPL,
                             TYPE_FISH,TYPE_BUI,BUI_RECORD)
from generate_weapon_path import build as generate_weapon_path
import unicorn
from unicorn import arm_const as arm
MODULE,ENGINE,RETURN,STACK,GAME,DATA=0x31000000,0x32000000,0x32000100,0x41010000,0x33000000,0x34000000
# umhguex's plugin and its quest create, for the cases that load it.
EXPANSION,QUEST_CREATE=0x53000000,0x53001800
elf,names=symbols()
data=(BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro').read_bytes()
nro=Nro(data)
native_image,_=main_image(input_path('main').read_bytes())
_,arc=read_arc(input_path('common_eng.arc'))
gui=Gui(next(v['data'] for k,v in arc.items() if k[0].endswith('count\\counter')))
row_objects=gui.table(48,172,36)[30:42]
base_symbol=None
SYMBOLS=subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-C','-n',elf],
                                text=True).splitlines()
for line in SYMBOLS:
    fields=line.split(maxsplit=2)
    if len(fields)==3 and fields[2]=='wishfinder::memory::BASE':
        base_symbol=int(fields[0],16)
assert base_symbol is not None
UI,HOLDER,CONTROLLER,INFO,PROFILE,QUEST,RESOURCE,RECORDS,PROGRESS,ROWS,DTI,VFT=(DATA+x for x in
    [0x1000,0x2000,0x3000,0x4000,0x10000,0x20000,0x21000,0x22000,0x23000,0x24000,0x25000,0x26000])
ROOT_DTI,ALLOCATOR,ATLAS,GUI_RESOURCE=DATA+0x25100,DATA+0x25200,DATA+0x61000,DATA+0x62000
GUI_OWNER,GUI_HEADER,OBJECT_TABLE=DATA+0x65000,DATA+0x66000,DATA+0x67000
MESSAGE_DTI=DATA+0x25700
MAP_DTI,MAP_ALLOCATOR,ANIM_DTI,NULL_DTI=(DATA+x for x in [0x25300,0x25400,0x25500,0x25600])
FOREIGN=DATA+0x82000
INSTANCE_ARRAY=DATA+0x27000
A_BUTTON=0x2000
MENU,POUCH_OBJECT,DESC_WINDOW,DESC_VTABLE,SIDE_LIST,SIDE_ENABLED=(
    DATA+0x300000,DATA+0x302000,DATA+0x302200,DATA+0x302300,DATA+0x302400,DATA+0x302500)
SMITHY_PANELS,GEAR=DATA+0x2fb000,DATA+0x2fa000
# A kinsect's cInsectData, its name table (cell 0x1856b64) and the name it holds.
KINSECT_DATA,KINSECT_TEXT,KINSECT_NAME=DATA+0x2f9000,DATA+0x2f9100,DATA+0x2f9200
# A weapon create record (type 7 number 59, level byte 1) and its vtable, for the page's game-built row.
CRAFT_RECORD,CRAFT_VFT=DATA+0x2f8000,DATA+0x2f8100
# The button guide: UI manager behind cell 0x1899458, its object 5, and a label of the game's own extra entry.
GUIDE_MANAGER,GUIDE,GAME_HELP=DATA+0x303000,DATA+0x303100,DATA+0x303400
# Hunter vtables with only slot 0x360, the add-item that tells the village hunter from the quest one.
TOWN_VT,QUEST_VT=DATA+0x304000,DATA+0x304400
# The pouch screen's GUI holder, with node 0 and node 39 positions at +0x100 and +0x110.
POUCH_GUI=DATA+0x305000
EQUIP_BOX,UPGRADE_RECORD=DATA+0x184000+0x6000,DATA+0x184000+0x6100
SMITHY,PAD,POUCH,BOX,EQUIP,EQUIP_OBJECT,ITEMS,ITEM_TEXT,ITEM_RECORD,NAME,ITEM_NAME,ITEM_TABLE=(DATA+0x184000+x
        for x in [0,0x8000,0xf000,0xf100,0xf200,0xf300,0xf400,0xf500,0xf600,0xf700,0xf800,0xfc00])
# The shop message manager, the UI object factory and the Req. Materials window it makes.
# The game's image and data as mapped here: 34 MiB, past sResource's cell at main+0x2126a64.
GAME_BYTES=0x2200000
# sSavedata (cell main+0x2120320, object vtable main+0x17897f8): its +0xe80 is the game's save mutex.
SAVEDATA=GAME+0x2160000
MESSAGES,FACTORY,WINDOW,RESOURCES,LAYOUT=DATA+0xc23000,DATA+0xc23100,DATA+0xc23200,DATA+0xc23300,DATA+0xc23400
VIEWPORT=DATA+0x7f0000
MENU,MENU_SLOTS,MENU_HOLDER,MENU_INSTANCES,MENU_ROWS=(
    DATA+0x194000,DATA+0x194100,DATA+0x194200,DATA+0x195000,DATA+0x198000)
# Equipment box and the two gear packs the API reads, plus the caller's node record.
EQUIP_BOX,PLAYER,PLAYER_BASE,SESSION,MEMBER,STATUS,NODE,ENTRY,PACK=(DATA+0x1b0000,DATA+0x1d0000,DATA+0x1d1000,
                        DATA+0x1d5000,DATA+0x1d5100,DATA+0x1d6000,DATA+0x1d7000,DATA+0x1d8000,DATA+0x1da000)
# The player's +0x13c4 member holds the address of the gear pack, not the pack itself.
PARAM=PLAYER_BASE+0x13c4
REGS=[getattr(arm,'UC_ARM_REG_R'+str(i))for i in range(13)]
SHADOW_ID,PIN_ID,FOREIGN_ID=0x574c5331,0x574c5032,0x4b514d33
STYLE=[0xa4dc24,0xa4a9f4,0xa47a94,0xa4dca0,0xa47a04,0xa4aa24,0xa4aa5c,0xa4aa94,0xa4aac8,0xa4aafc,0xa4dc54,0xa4fa5c]
icon_props=gui.props(struct.unpack_from('<I',row_objects[2],24)[0],row_objects[2][4])
SOURCE_STYLE=dict(zip(STYLE,(icon_props[k]for k in ['BlendState','ControlPoint','FixFrame','Mask','Priority',
    'ReferencePosition','ReferenceRotation','ReferenceScaleX','ReferenceScaleY','ReferenceScaleZ','Reverse',
        'SamplerState'])))
TITLE_CRC=struct.unpack_from('<I',row_objects[4],20)[0]
assert TITLE_CRC==0x2fb82eae # Derive the fixture's title class from the real resource.
UNUSED_TEXT_DTI=DATA+0x25800
# Quest pins: item icon cells in cmn_icon (atlas 21) by shape; smithy pins: the paw shield.
ICONS=[(192.,96.,224.,128.),(96.,32.,128.,64.),(32.,64.,64.,96.),(64.,0.,96.,32.)]
SHIELD=(425.,272.,445.,298.)
ATLAS_SIZE={21:0x04000200,9:0x02000200}
CASES=0
# Purple-lib's table entries, inside the traced game range; the first is add_help.
PURPLE_LIB=0x33000000+0x1ff0000
# welcome.bin as the first welcome case saved it, for the case that reads it back.
WELCOME_FILE=None
FREQUENCY=19200000

class Finished(BaseException):
    """A part ends its case early, with the case's result."""
# test_case's body, in order; each part runs in the namespace the parts before it filled.
PARTS=('setup','fakes','fakes_system','fakes_gui','fakes_game','fakes_screens','umhguex_setup','start','umhguex',
       'flows','flows_popups',
        'flows_types',
        'counter_board','pins',
        'quest_page','quest_info','smithy_page','picker','smithy_lists','notes','types',
        'decorations','upgrade','remove','cleanup')
CODE=[compile(p.read_text(),str(p),
              'exec') for p in (Path(__file__).resolve().parent/'adapter'/f'{n}.py' for n in PARTS)]
def run_case(label,*,foreign=False,fail_object=False,fail_cache=False,fail_mapping=False,fail_at=0,fail_hook=0,
              primary_count=63,gui_identity=5,
              table_ok=True,saved=None,log_level=3,flow='full',kat=False,transmog=False,probe=True,
              weapon='ok',singletons=True,gear=True,gear_kind=14,gear_level=9,gear_number=6,owned=(),bridge=False,
                  steps_ok=True,definitive=False,sdk=False,
              quest_build=False,free_space=32<<20,item_count=None,kinsect=False,smithy=False,overlay=False,korean=False,
                  old_root=False,stale_root=False,welcome_saved=None,
              de_box=False,owned_at=0,umhguex=False,expansion=False,missing_quest=0):
    global CASES,WELCOME_FILE
    case={**globals(),**locals()}
    try:
        for code in CODE:
            exec(code,case)
    except Finished as end:
        result=end.args[0]
    CASES,WELCOME_FILE=case['CASES'],case['WELCOME_FILE']
    return result
# The picker's two candidates for a value row: an item held three times and one not held.
PICKER_CANDIDATES=[(1500,3),(1501,0)]
# An upgrade's targets as the Upgrade Equipment screen builds them for one source: (number, level from 0, price).
UPGRADE_TARGETS=[(6,4,2000),(7,0,3000)]
IDS=[207,105,303,206,213,202,0,402]
def lists(g=(),r=(),l=(),s=(),c=(),a=(),f=(),x=()):
    return [set(g),set(r),set(l),set(s),set(c),set(a),set(f),set(x)]
TABLE=pack([(207,lists(g=[1300],r=[1300,1])),(105,lists(r=[1300])),(303,lists(l=[1303])),(206,lists(s=[537])),(213,
        lists(a=[1303])),
            # An intruding Barroth, and map 3's gathering.
            (202,lists(r=[2],c=[537],a=[375]),NO_FACTS|dict(monsters=[0x2c,0,0,0,0],roll=35,weights=[100]+[0]*4,hagi=2,
                gather_map=3,pick=1,gather_areas=0xffff)),
            (402,lists(f=[375])),
            # Three intruders with five ways each, and a reward with two materials of one type.
            (404,lists(c=[537]),NO_FACTS|dict(monsters=[1,2,0x59,0,0],roll=60,weights=[1,1,1,0,0],hagi=2)),
            # Two intruders, the Rathian from hunter rank 5.
            (406,lists(c=[537]),NO_FACTS|dict(monsters=[1,2,0,0,0],roll=60,weights=[50,50,0,0,0],limits=[4]+[0]*4,
                hagi=2)),
            (405,lists(r=[1300,1303]),NO_FACTS|dict(frames=[[(1300,30),(1303,20)]]))],
           gathering={(3,1):[(1<<2|1<<5,[(375,35)])]},
           monsters={(0x2c,2,0):[(1,[(537,40)]),(0x31,[(537,68)])],
                     **{(m,2,0):[(how,[(537,how%10+m%7)]) for how in (1,4,0x31,0x32,0x33)] for m in (1,2,0x59)}})
# The quest table builder's inputs, under app:/nativeNX/, in the ARC 17 layout with zlib entries.
QUEST_DIRS=['loc/arc/quest','arc/enemy','loc/arc/stage/map_com']
def arc_file(entries):
    head=b'ARC\0'+struct.pack('<HH',17,len(entries))+bytes(4)
    offset=12+80*len(entries)
    table=body=b''
    for name,kind,content in entries:
        packed=zlib.compress(content)
        table+=name.encode().ljust(64,b'\0')+struct.pack('<4I',kind,len(packed),len(content)|0x40000000,offset)
        offset+=len(packed)
        body+=packed
    return head+table+body
# core::quest_build::CACHE_VERSION.
CACHE_VERSION=16
def fingerprint(files):
    # core::quest_build::Fingerprint, written again so the cached cases start from a saved table;
    # the build case checks the plugin writes these very bytes.
    h=0xcbf29ce484222325
    def feed(b):
        nonlocal h
        for x in b:
            h=((h^x)*0x100000001b3)&0xffffffffffffffff
    feed(b'WLQT'+struct.pack('<II',8,CACHE_VERSION))
    for d in QUEST_DIRS:
        listing=sorted((k.rsplit('/',1)[1],len(v)) for k,v in files.items() if k.rsplit('/',1)[0]==d)
        feed(d.encode()+struct.pack('<Q',len(listing)))
        for name,size in listing:
            feed(name.encode()+b'\0'+struct.pack('<Q',size))
    for list_file in ('loc/arc/quest.arc','loc/arc/result.arc'):
        feed(list_file.encode()+b'\0'+struct.pack('<Q',len(files[list_file])))
    # mhgu_de, absent here: an empty listing.
    feed(b'mhgu_de'+struct.pack('<Q',0))
    return h
def saved_quests(files,table):
    return b'WLQC'+struct.pack('<IQI',CACHE_VERSION,fingerprint(files),len(table))+table
def quest_arc(quest,monster,reward):
    mib=bytearray(213)
    mib[12:16]=struct.pack('<I',quest)
    mib[20]=1
    mib[47]=1
    mib[100:102]=struct.pack('<H',monster)
    link=bytearray(8+15*20)
    link[8+8*20+4:8+8*20+9]=b'rem_a'
    rem=bytearray(40)
    rem[8:10]=bytes([1,2])
    rem[24:28]=struct.pack('<HBB',reward,1,50)
    rem[28:32]=bytes([0,0,0,255])
    return arc_file([('quest\\q\\data',TYPE_MIB,bytes(mib)),('quest\\q\\link',TYPE_LINK,bytes(link)),
                     ('quest\\rem\\rem_a',TYPE_REM,bytes(rem))])
def fish_list(rows):
    return arc_file([('quest\\fish',TYPE_FISH,struct.pack('<fI',1.0,len(rows))+b''.join(rows))])
HAGI=bytearray(26+80*4)
HAGI[26]=10
HAGI[28:30]=struct.pack('<H',1303)
IPL=bytearray(0x24+16)
IPL[0x10]=1
IPL[0x14]=8
IPL[0x24:0x2c]=struct.pack('<II',8,2)
IPL[0x2c]=30
IPL[0x2e:0x30]=struct.pack('<H',537)
IPL[0x30]=255
# bui_s0, one record for em007_00: a capture section of 1304, then the end.
BUI=bytearray(BUI_RECORD)
BUI[0]=7
BUI[2:4]=bytes([10,1])
BUI[38:42]=struct.pack('<BBH',100,1,1304)
BUI[42]=255
RESULT=arc_file([('quest\\bui\\bui_s0',TYPE_BUI,struct.pack('<fI',2.0,1)+bytes(BUI))])
FISH_ROW=bytes([1,0,0,0])+bytes(5)+b'\x05'+bytes(14)
# Loaded Smithy tables in the game's layout (DTI offsets): one resource per file ID, its count at
# +0x64 and records at [+0x6c]. Every class gets one create and one process row for number 1; table 07
# (category 14) adds number 50 crafted at level 1 and number 51 derived from 50 at its level 1.
def create(level,number,items):
    r=bytearray(44)
    r[4:8]=struct.pack('<HH',level,number)
    for k,(item,count) in enumerate(items):
        r[10+k*2:12+k*2]=struct.pack('<H',item)
        r[18+k]=count
    return bytes(r)
def process(number,level,items):
    r=bytearray(36)
    r[4:8]=struct.pack('<HH',number,level)
    for k,(item,count) in enumerate(items):
        r[8+k*2:10+k*2]=struct.pack('<H',item)
        r[16+k]=count
    return bytes(r)
def base(derive,long=False):
    r=bytearray(40)
    at=26 if long else 28
    for k,(level,target) in enumerate(derive):
        r[at+k]=level
        r[at+5+k]=target
    return bytes(r)
def armor_create(numbers,items):
    r=bytearray(48)
    r[4:4+2*len(numbers)]=struct.pack(f'<{len(numbers)}H',*numbers)
    for k,(item,count) in enumerate(items):
        r[14+k*2:16+k*2]=struct.pack('<H',item)
        r[22+k]=count
    return bytes(r)
SMITHY_TABLES=[]
SMITHY_RESOURCES={}
SMITHY_SIZES={}
for i,table in enumerate([0,1,2,3,4,6,7,8,9,10,11,12,13,14]):
    rows=[create(1,1,[(100,1)])]+([create(1,50,[(413,3),(1403,6)])] if table==7 else [])
    steps=[process(1,1,[])]+([process(51,1,[(420,4)])] if table==7 else [])
    bases=[base([]),base([])]+([base([])]*48+[base([(1,51)],long=table in (4,6))] if table==7 else [])
    for file,records,size in ((0xf4a4+i,b''.join(rows),44),(0xf4b8+i,b''.join(steps),36),(0xdde4+i,b''.join(bases),40)):
        resource=DATA+0x800000+len(SMITHY_TABLES)*0x1000
        SMITHY_RESOURCES[file]=resource
        SMITHY_SIZES[resource]=size
        SMITHY_TABLES.append((resource,records))
for p in range(5):
    resource=DATA+0x800000+len(SMITHY_TABLES)*0x1000
    SMITHY_RESOURCES[0xf4b2+p]=resource
    SMITHY_SIZES[resource]=48
    SMITHY_TABLES.append((resource,armor_create([1]+([7] if p==1 else []),[(519,1),(407,1)] if p==1 else [(200,2)])))
resource=DATA+0x800000+len(SMITHY_TABLES)*0x1000
SMITHY_RESOURCES[0xf4c6]=resource
SMITHY_SIZES[resource]=44
_step=bytearray(44)
_step[4:6]=struct.pack('<H',7)
_step[12:14]=struct.pack('<H',2)
_step[26:30]=struct.pack('<HH',5,10)
SMITHY_TABLES.append((resource,bytes(_step)))
# The material types as a village loads them: 4 is Ore and 5 is Ore (High), icon 9, colors 1 and 2. Item 1300 gives
# 1 point of both, 1303 gives 3 points of type 5.
TYPE_DATA,TYPE_TEXT,TYPE_ITEMS=DATA+0x900000,DATA+0x901000,DATA+0x910000
TYPE_ITEM_COUNT=2991
TYPE_RECORDS=b''.join(struct.pack('<IIBBBx',0,n,9,max(n-3,0),1 if n==5 else 0) for n in range(6))
_items=bytearray(56*TYPE_ITEM_COUNT)
for _item,_value,_kinds in ((1300,1,(4,5)),(1303,3,(5,))):
    _items[_item*56+0x24]=_value
    _items[_item*56+0x26:_item*56+0x26+2*len(_kinds)]=struct.pack(f'<{len(_kinds)}H',*_kinds)
TYPE_ITEM_RECORDS=bytes(_items)
# The game's icon atlas: a 512x1024 RGBA8 rTexture whose texels hold their own coordinates, tiled in the
# Tegra block-linear layout (64-byte by 8-row GOBs, 16 to a block), written here independently of core::icons.
# At twice the base size, 1024x2048, as Modern Weapon Controls ships it: the size that failed in r62.
W,H=1024,2048
def gob_offset(x,y):
    bx=x*4
    gob=((y//128)*(W*4//64)+bx//64)*16+(y%128)//8
    gx,gy=bx%64,y%8
    return gob*512+(gx//32)*256+(gy//2)*64+((gx%32)//16)*32+(gy%2)*16+gx%16
ATLAS_TEXELS=bytearray(W*H*4)
for y in range(H):
    for x in range(W):
        at=gob_offset(x,y)
        ATLAS_TEXELS[at:at+4]=bytes((x&255,x>>8,y&255,y>>8))
ATLAS_HEAD=b'TEX\0'+bytes(4)+struct.pack('<I',1|W<<6|H<<19)+bytes([1,7])+bytes(10)
# The rest of what the welcome window's pictures read from the game: the quest counter's and the lobby's BC3 atlases
# (blank blocks), and the English text tables, string i of each reading as its table's letter and i.
def gmd(strings):
    text=b''.join(x.encode()+b'\0' for x in strings)
    head=bytearray(0x28)
    head[:4]=b'GMD\0'
    head[0x18:0x1c]=struct.pack('<I',len(strings))
    head[0x20:0x24]=struct.pack('<I',len(text))
    return bytes(head)+text
def bc3(w,h):
    return b'TEX\0'+bytes(4)+struct.pack('<I',1|w<<6|h<<19)+bytes([1,0x17])+bytes(10)+bytes(w*h)
TEXT_TABLES={'weapon13MsgData':('W',498),'itemData':('I',900),'CommonMsg':('C',198),'StartMenuMsg':('S',568)}
ICON_ARC=arc_file([('eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP',0x241f5deb,ATLAS_HEAD+bytes(ATLAS_TEXELS)),
                   ('eng\\GUI\\99_texture\\HD_questCounter_BM_NOMIP',0x241f5deb,bc3(1024,1024)),
                   ('eng\\GUI\\99_texture\\HD_lobby00_BM_NOMIP',0x241f5deb,bc3(512,512))]+
                  [(f'eng\\table\\{t}_eng',0x242bb29a,gmd([f'{c}{i}' for i in range(n)])) for t,(c,
                          n) in TEXT_TABLES.items()])
# The same archive with MHGU-Korean 1.0.5's English CommonMsg table, Hangul in 142 of its 198 strings.
_,_korean=read_arc(input_path('korean-1.0.5/nativeNX/eng/arc/resident_eng.arc'))
KOREAN_COMMON=next(e['data'] for (name,_),e in _korean.items() if name=='eng\\table\\CommonMsg_eng')
ICON_ARC_KOREAN=arc_file([('eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP',0x241f5deb,ATLAS_HEAD+bytes(ATLAS_TEXELS)),
                   ('eng\\GUI\\99_texture\\HD_questCounter_BM_NOMIP',0x241f5deb,bc3(1024,1024)),
                   ('eng\\GUI\\99_texture\\HD_lobby00_BM_NOMIP',0x241f5deb,bc3(512,512))]+
                  [(f'eng\\table\\{t}_eng',0x242bb29a,
                          KOREAN_COMMON if t=='CommonMsg' else gmd([f'{c}{i}' for i in range(n)])) for t,(c,
                                  n) in TEXT_TABLES.items()])
QUEST_TEXT=arc_file([(f'eng\\quest\\questData\\questData_{q:07}_eng',0x242bb29a,gmd([f'Q{q}','',''])) for q in (10754,
        10756,10759,10760,10762,10763,10764,10765)])
ROMFS_CACHED={'loc/arc/quest.arc':fish_list([]),'loc/arc/result.arc':RESULT,
              'loc/arc/quest/q0000101.arc':b'not read when the save holds the table',
              'eng/arc/resident_eng.arc':ICON_ARC,'loc/arc/quest/gq.arc':QUEST_TEXT}
ROMFS_BUILD={'loc/arc/quest.arc':fish_list([FISH_ROW]),'loc/arc/result.arc':RESULT,
             'loc/arc/quest/q0000207.arc':quest_arc(207,7,1300),
             'loc/arc/quest/q0000105.arc':quest_arc(105,0,0),'loc/arc/quest/vq.arc':arc_file([]),
             'arc/enemy/em007_00.arc':arc_file([('em007\\hagi_s0',TYPE_HAGI,bytes(HAGI))]),
             'loc/arc/stage/map_com/m01.arc':arc_file([('m01\\m01_low',TYPE_IPL,bytes(IPL))])}
with tempfile.TemporaryDirectory() as root:
    for rel,content in ROMFS_BUILD.items():
        path=Path(root)/'nativeNX'/rel
        path.parent.mkdir(parents=True,exist_ok=True)
        path.write_bytes(content)
    QUEST_EXPECTED=generate_quests(root)
def quest_lists(table):
    # The 24-byte head, then {quest, offset} pairs; each record starts with its eight lists.
    count=struct.unpack_from('<I',table,8)[0]
    out={}
    for i in range(count):
        quest,at=struct.unpack_from('<II',table,24+i*8)
        found=[]
        for source in range(8):
            n=struct.unpack_from('<H',table,at)[0]
            found.append(set(struct.unpack_from('<%dH'%n,table,at+2)))
            at+=2+n*2
            # The intruders' limited items.
            if source==4:
                at+=2+struct.unpack_from('<H',table,at)[0]*3
        out[quest]=found
    return out
assert quest_lists(QUEST_EXPECTED)=={105:lists(a=[537],f=[375]),207:lists(g=[1300],r=[1300],l=[1303,1304],a=[537],
        f=[375])},'generate_quests.py reads the fixture as designed'
# Quests of the counter page case (tests/adapter/counter_board.py): what is wanted, and quests that give nothing short.
BOARD_TABLE=pack([(q,lists(g=[1300])) for q in (101,1101,901,555,40102,2040102)]+
                 [(q,lists(g=[1])) for q in (601,556,40101)])
SAVED=b"[Sources]\nentry = 0107003B 1300:5 1303:2 537:5 375:1 | Giant's Tower\n"
# One list per save slot; the settings it lacks are added at the first save tick.
SLOTS_FILE=(b"[Hunter 1]\nentry = 0107003B 1300:5 0:0 0:0 0:0 | Giant's Tower\n"
            b"[Hunter 2]\nentry = 80060B09 341:1 396:2 0:0 0:0 | Crisis Jwl 1\n[Hunter 3]\n")
# The Smithy tables in the game's files, in their file layouts: table 7 (category 14) and table 13
# (category 20) hold the rows the cases stand on, every other class one placeholder row (a class with
# none is refused). Table 7's BaseData record 1 derives into number 6 at its level 3.
def table_file(records):
    return struct.pack('<fI',1.0,len(records))+b''.join(records)
def create_rec(level,number,items):
    r=bytearray(38)
    r[0:4]=struct.pack('<HH',level,number)
    for k,(item,count) in enumerate(items):
        r[6+k*4:9+k*4]=struct.pack('<HB',item,count)
    return bytes(r)
def process_rec(number,level,items):
    r=bytearray(32)
    r[0:4]=struct.pack('<HH',number,level)
    for k,(item,count) in enumerate(items):
        r[4+k*3:7+k*3]=struct.pack('<HB',item,count)
    return bytes(r)
def armor_rec(numbers,items):
    r=bytearray(42)
    r[0:2*len(numbers)]=struct.pack(f'<{len(numbers)}H',*numbers)
    for k,(item,count) in enumerate(items):
        r[10+k*4:13+k*4]=struct.pack('<HB',item,count)
    return bytes(r)
SMITHY_TABLE_FILES={}
for table in (0,1,2,3,4,6,7,8,9,10,11,12,13,14):
    if table==7:
        creates=[create_rec(1,7,[(420,4)])]
        steps=[process_rec(6,1,[(413,3),(1403,6),(1409,4),(1412,2)]),process_rec(6,2,[(414,3),(1409,4)])]
        bases=[bytes(10),bytes([3,6])+bytes(8)]
    elif table==13:
        creates=[]
        steps=[process_rec(12,2,[(599,4),(409,2)]),process_rec(12,3,[(710,3),(602,1)])]
        bases=[bytes(10)]
    else:
        creates=[]
        steps=[process_rec(1,1,[(100,1)])]
        bases=[bytes(10)]
    SMITHY_TABLE_FILES[f'weaponCreateW{table:02d}']=('wcd',table_file(creates))
    SMITHY_TABLE_FILES[f'weaponProcessW{table:02d}']=('wpd',table_file(steps))
    SMITHY_TABLE_FILES[f'weapon{table:02d}BaseData']=(f'w{table:02d}d',table_file(bases))
for p in range(5):
    SMITHY_TABLE_FILES[f'armorCreateA0{p}']=('acrd',table_file([armor_rec([1172],[(1300,2),(1303,
            3)])] if p==1 else [armor_rec([1],[(200,2)])]))
# Piece 1172's step to level 2 asks for 10 points of type 5 alone.
def armor_process_rec(numbers,level,items,mtype=(0,0)):
    r=bytearray(38)
    r[0:2*len(numbers)]=struct.pack(f'<{len(numbers)}H',*numbers)
    r[8:10]=struct.pack('<H',level)
    for k,(item,count) in enumerate(items):
        r[10+k*3:13+k*3]=struct.pack('<HB',item,count)
    r[22:26]=struct.pack('<HH',*mtype)
    return bytes(r)
SMITHY_TABLE_FILES['armorProcessA00']=('apd',table_file([armor_process_rec([1172],2,[],(5,10))]))
SMITHY_ARCS={'arc/facility/blacksmith.arc':arc_file([('table\\'+n,0,d) for n,(_,d) in SMITHY_TABLE_FILES.items()
                                                     if 'BaseData' not in n]),
             'loc/arc/resident.arc':arc_file([('table\\'+n,0,d) for n,(_,
                     d) in SMITHY_TABLE_FILES.items() if 'BaseData' in n])}
with tempfile.TemporaryDirectory() as root:
    (Path(root)/'nativeNX/table').mkdir(parents=True)
    for n,(ext,d) in SMITHY_TABLE_FILES.items():
        (Path(root)/'nativeNX/table'/f'{n}.{ext}').write_bytes(d)
    STEPS=generate_weapon_path(root)
ROMFS_CACHED.update(SMITHY_ARCS)
ROMFS_BUILD.update(SMITHY_ARCS)
STEPS_ROWS=sum(struct.unpack_from('<HHII',STEPS,12+16*i)[2] for i in range(struct.unpack_from('<I',STEPS,8)[0]))
NOTICES=(b"[Sources]\nentry = 80060B09 341:1 396:2 0:0 0:0 | Crisis Jwl 1\n"
         b"entry = 40070008 318:5 0:0 0:0 0:0 | Defender\n"
         b"entry = 0107003B 1300:5 0:0 0:0 0:0 | Giant's Tower\nentry = 000E0006 413:3 0:0 0:0 0:0 | Step\n"
         b"entry = 410E0006 414:3 0:0 0:0 0:0 | Step\ntarget = 410E0006\n")
NOTICES_WELCOME=NOTICES
# The popup cases close the welcome window for good, as a player who ticked "Never show again".
NOTICES+=b"[Welcome]\nshow = off\n"
TYPES_FILE=(b"[Sources]\nentry = 41020494 0:0 0:0 0:0 0:0 | Vest\nentry = 0107003B 1300:5 0:0 0:0 0:0 | Tower\n"
            b"[Welcome]\nshow = off\n")
NOTICES_OFF=NOTICES+b"[Popup]\nnotify = off\n"
NOTICES_ON=NOTICES
NOTICES_MANY=NOTICES_ON+b"".join(b"entry = 80060B%02X 341:1 0:0 0:0 0:0 | Jwl %d\n"%(0x10+k,k) for k in range(5))
def test_case(label,**options):
    return label,options
def run_job(job):
    return [run_case(label,**{**options,'welcome_saved':options.get('welcome_saved') and WELCOME_FILE})
            for label,options in job]
cases=[test_case('capture, pins, draw order, settings, finish and cleanup'),
         test_case('beside umhguex: its top menu and the smithy lists at +0x3400',umhguex=True),
         test_case('beside umhguex: its quests, rewards and weapon type are read',umhguex=True,expansion=True,
                   quest_build=True,log_level=1),
         test_case('beside umhguex: a quest it does not give is asked for again at the next start',umhguex=True,
                   expansion=True,missing_quest=1600001,quest_build=True,log_level=1),
         test_case('arrival popups',saved=NOTICES_ON,flow='notices',log_level=1),
         test_case('the rare pickup jingle, and no other sound log',saved=NOTICES_ON,flow='pickup jingle',log_level=1),
         test_case('material types: found for a listed step, kept in a quest, jingle and popup',saved=TYPES_FILE,
                   flow='types',log_level=1),
         test_case('a Korean patch: lang_kor.txt and its popup wording',saved=NOTICES_ON,flow='korean',log_level=1,
                   korean=True),
         test_case('arrival popups turned off',saved=NOTICES_OFF,flow='notices off'),
         test_case('welcome window at the first arrival: input blocked, popup held, never again',saved=NOTICES_WELCOME,
                   flow='welcome'),
         test_case('welcome window with its pictures saved: read back, not cut again',saved=NOTICES_WELCOME,
                   flow='welcome',log_level=1,welcome_saved=True),
         test_case('arrival popups six to a popup',saved=NOTICES_MANY,flow='notices many'),
         test_case('another plugin child already on every row',foreign=True),
         test_case('a saved list shows pins with no capture',saved=SAVED,flow='reload'),
         test_case('counter rows by label, first locked Deviant quest, added rows and Deviant names',saved=SAVED,
                   flow='board'),
         test_case('beside umhguex: event quests from its save',saved=SAVED,flow='board',umhguex=True),
         test_case('each save slot keeps its own list',saved=SLOTS_FILE,flow='save slots',log_level=1),
         test_case('an r72 wishfinder.ini at the save root moves into the WishFinder folder',saved=SAVED,flow='reload',
                   old_root=True),
         test_case('a root wishfinder.ini beside the folder is deleted by the next save',saved=SAVED,flow='reload',
                   stale_root=True),
         test_case('secondary table',primary_count=16),test_case('both tables',primary_count=20),
         test_case('first texture allocation failure leaves the row untouched',fail_object=True),
         test_case('second texture allocation failure leaves the row untouched',fail_at=2),
         test_case('cache allocation failure',fail_cache=True),test_case('map allocation failure',fail_mapping=True),
         test_case('quest files cannot be listed: capture still works and no pins',table_ok=None),
         test_case('damaged saved table and no fishing table: no pins and one log line',table_ok=False),
         test_case('first start builds the quest table from the game files and saves it',quest_build=True,saved=SAVED,
                   log_level=1),
         test_case('first start with a full save: the table is built but not saved',quest_build=True,saved=SAVED,
                   free_space=1<<20),
         test_case('a mod appends items: a material past 2990 is kept while the item table holds it',item_count=3055),
         test_case('the loaded smithy tables replace the shipped weapon table once two reads agree',smithy=True,
                   log_level=1),
         test_case('a first-start build shows its progress at the bottom left, then nothing',quest_build=True,
                   overlay=True,log_level=1),
         test_case('a damaged Definitive Edition quest list is reported as unreadable',quest_build=True,
                   overlay='damaged',log_level=1),
         test_case('no item table loaded: 1.4.0 bound, a material past 2990 is dropped',item_count=0),
         test_case('a kinsect level-up is listed as the kinsect',kinsect=True),
         test_case('startup log line at INFO',log_level=1),
         test_case('MHGU Definitive Edition words in the checked windows: starts and pins',definitive=True,log_level=1),
         test_case('MHGU SDK hooks inside and at windows WishFinder only calls: starts and pins',sdk=True,log_level=1),
         test_case('a plugin syncs, adds and removes entries through the API',saved=SAVED,flow='api sync',log_level=1),
          test_case('KatSmithy installed: hook chained, crafting left to it, upgrades ours',kat=True,log_level=1),
          test_case('KatSmithy probe off in its ini: the smithy hook arrives after the wait',kat=True,probe=False,
                    log_level=1),
          test_case('Free Transmog installed: its smithy hook first, ours chained after it',transmog=True,log_level=1),
         test_case('Kat bridge API: node, one step per entry, level owned and tones',kat=True,bridge=True,
                   owned=[(14,2,6),(14,12,6)],log_level=1),
         test_case('Kat bridge API: an empty equipment box falls back to the weapon in hand',kat=True,bridge=True,
                   log_level=1),
         test_case("Kat bridge API: Definitive Edition's 4000-record box counts gear past record 2000",kat=True,
                   bridge=True,owned=[(14,2,6),(14,12,6)],owned_at=2500,de_box=True),
         test_case('Kat bridge API: gear past record 2000 in umhguex\'s grown box',kat=True,bridge=True,
                   owned=[(14,2,6),(14,12,6)],owned_at=12798,umhguex=True),
         test_case('Kat bridge API: without it, gear past record 2000 is not read',kat=True,bridge=True,
                   owned=[(14,12,6)],owned_at=2500,gear_level=3),
         test_case('Kat bridge API: both gear packs are unreadable',kat=True,bridge=True,gear=False,owned=[(14,3,6)]),
         test_case('Kat bridge API: no equipment box is registered',kat=True,bridge=True,singletons=False),
         test_case('Kat bridge API: a smithy table missing from the game files is refused',kat=True,bridge=True,
                   weapon='incomplete',steps_ok=False),
         test_case('Kat bridge API: no smithy archive at all',kat=True,bridge=True,weapon='missing',steps_ok=False),
         test_case('first malformed trampoline rolls back',
                   fail_hook=1),test_case('last malformed trampoline rolls back all eleven',fail_hook=11)]
# Any words of a label on the command line run the cases whose labels hold them.
wanted=' '.join(sys.argv[1:])
cases=[case for case in cases if wanted in case[0]]
# Each case has an emulator of its own, so they run side by side; the one that reads the pictures back follows the one
# that saved them, in its process.
jobs=[]
for case in cases:
    if case[1].get('welcome_saved') and jobs:
        at=next(i for i,job in enumerate(jobs) if job[0][1].get('flow')=='welcome')
        jobs[at].append(case)
    else:
        jobs.append([case])
with multiprocessing.get_context('fork').Pool(min(10,len(jobs))) as pool:
    done=pool.map(run_job,jobs,chunksize=1)
results=[result for job in done for result in job]
CASES=len(results)
if wanted:
    print('PASS:',CASES,'cases with',repr(wanted))
    raise SystemExit
record('native-adapter.json',{'status':'PASSED','compiled_nro':True,'cases':CASES,'results':results,
                              'native_draw_walker':True,'native_cleanup':True,'native_destructors':True,
       'gpu_commands':'doubles','runtime_test':'NOT RUN'})
print('PASS: compiled capture, pins, draw walker, cleanup and persistence:',CASES,'cases')
