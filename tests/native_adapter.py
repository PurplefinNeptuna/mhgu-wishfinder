#!/usr/bin/env python3
"""Execute the shipped ARM callbacks, native draw walker and native ownership cleanup.

Forge/kernel/MT factories and GPU commands are doubles; game archive bytes are
unchanged. Native prepaint dispatch, texture draw and quad generation execute;
world transforms, bounding-box calculation and actual pixels are not simulated.
"""
import bisect,inspect,json,struct,subprocess,sys,re,tempfile,zlib
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
from paths import MOD,BUILD_ROOT,CONFIG,VERSION,input_path
from verify import symbols
from mhgu_binary import Nro,main_image
from build import record,digest
from gui_layout import Gui
from mhgu_assets import read_arc
from generate_quests import pack,build as generate_quests,TYPE_MIB,TYPE_LINK,TYPE_REM,TYPE_HAGI,TYPE_IPL,TYPE_FISH,TYPE_BUI,BUI_RECORD
from generate_weapon_path import build as generate_weapon_path
import unicorn
from unicorn import arm_const as arm
MODULE,ENGINE,RETURN,STACK,GAME,DATA=0x31000000,0x32000000,0x32000100,0x41010000,0x33000000,0x34000000
elf,names=symbols();data=(BUILD_ROOT/'package/romfs/nativeNX/plugins/wishfinder.nro').read_bytes();nro=Nro(data)
native_image,_=main_image(input_path('main').read_bytes())
_,arc=read_arc(input_path('common_eng.arc'))
gui=Gui(next(v['data'] for k,v in arc.items() if k[0].endswith('count\\counter')))
row_objects=gui.table(48,172,36)[30:42]
base_symbol=None
for line in subprocess.check_output([Path(CONFIG['devkitarm'])/'bin/arm-none-eabi-nm','-C','-n',elf],text=True).splitlines():
    fields=line.split(maxsplit=2)
    if len(fields)==3 and fields[2]=='wishfinder::memory::BASE':base_symbol=int(fields[0],16)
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
MENU,POUCH_OBJECT,DESC_WINDOW,DESC_VTABLE,SIDE_LIST,SIDE_ENABLED=DATA+0x300000,DATA+0x302000,DATA+0x302200,DATA+0x302300,DATA+0x302400,DATA+0x302500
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
SMITHY,PAD,POUCH,BOX,EQUIP,EQUIP_OBJECT,ITEMS,ITEM_TEXT,ITEM_RECORD,NAME,ITEM_NAME,ITEM_TABLE=(DATA+0x184000+x for x in [0,0x8000,0xf000,0xf100,0xf200,0xf300,0xf400,0xf500,0xf600,0xf700,0xf800,0xfc00])
# The shop message manager, the UI object factory and the Req. Materials window it makes.
# The game's image and data as mapped here: 34 MiB, past sResource's cell at main+0x2126a64.
GAME_BYTES=0x2200000
MESSAGES,FACTORY,WINDOW,RESOURCES,LAYOUT=DATA+0xc23000,DATA+0xc23100,DATA+0xc23200,DATA+0xc23300,DATA+0xc23400
VIEWPORT=DATA+0x7f0000
MENU,MENU_SLOTS,MENU_HOLDER,MENU_INSTANCES,MENU_ROWS=DATA+0x194000,DATA+0x194100,DATA+0x194200,DATA+0x195000,DATA+0x198000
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
    'ReferencePosition','ReferenceRotation','ReferenceScaleX','ReferenceScaleY','ReferenceScaleZ','Reverse','SamplerState'])))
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

def test_case(label,*,foreign=False,fail_object=False,fail_cache=False,fail_mapping=False,fail_at=0,fail_hook=0,primary_count=63,gui_identity=5,
              table_ok=True,saved=None,log_level=3,flow='full',mwt=False,kat=False,probe=True,
              weapon='ok',singletons=True,gear=True,gear_kind=14,gear_level=9,gear_number=6,owned=(),bridge=False,steps_ok=True,definitive=False,
              quest_build=False,free_space=32<<20,item_count=None,kinsect=False,smithy=False,overlay=False,korean=False,old_root=False,stale_root=False,welcome_saved=None):
    global CASES,WELCOME_FILE
    u=unicorn.Uc(unicorn.UC_ARCH_ARM,unicorn.UC_MODE_ARM);u.ctl_set_cpu_model(arm.UC_CPU_ARM_MAX)
    u.mem_map(MODULE,((len(data)+4095)//4096+64)*4096);u.mem_write(MODULE,data)
    u.mem_map(ENGINE,4096);u.mem_map(0x41000000,0x20000);u.mem_map(GAME,GAME_BYTES)
    # Real game code rebuilds/traverses the draw cache and destroys the owned tree.
    for first,last in [(0xa494a0,0xa4964c),(0xa48668,0xa486fc),(0xa475e0,0xa47648),
                       (0xa38828,0xa38944),(0xa38bc0,0xa38e50),(0xa49b28,0xa49bac),(0xa4844c,0xa48470),(0x540c08,0x540c64),
                       (0xa4d0d8,0xa4d32c),(0xa4f60c,0xa4f840),
                       (0x54af8c,0x54b0d4),(0x3b9870,0x3b98a4),(0xa42374,0xa423cc),(0xa449c0,0xa44e0c),(0xa38b58,0xa38bc0),(0xa38ffc,0xa39020),(0x5456e4,0x545930),
                       (0x54edec,0x54ee64), # the game's cursor setters, which the Hunter's Notes hooks call
                       (0x65e8cc,0x65e938),(0x644c34,0x644d08)]: # the guide's add-entry wrapper and its slot fill
        u.mem_write(GAME+first,native_image[first:last])
    # Exercise the actual texture setters too, including their dirty propagation.
    u.mem_write(GAME+0xa47000,native_image[0xa47000:0xa57000])
    # The wrapper's own path to the guide: its GOT word names the cell, which holds the UI manager.
    u.mem_write(GAME+0x1838bd8,struct.pack('<I',GAME+0x1899458));u.mem_write(GAME+0x1899458,struct.pack('<I',GUIDE_MANAGER))
    # Four free extra entries but the first, which holds the game's own Help on the select button.
    u.mem_write(GUIDE,bytes(0x2a0));u.mem_write(GUIDE+0x228,struct.pack('<8I',15,GAME_HELP,*[0xffffffff,0]*3));u.mem_write(GAME_HELP,b'Help\0')
    # The Item Pouch screen's eight row instance ids.
    u.mem_write(GAME+0x1770bb0,native_image[0x1770bb0:0x1770bd0])
    # Copy every checked window, including non-hook constructor signatures first.
    for raw in re.findall(r'\(\s*0x([0-9a-f]+)',(MOD/'src/signatures.rs').read_text()):
        offset=int(raw,16);u.mem_write(GAME+offset,native_image[offset:offset+32])
    # MHGU Definitive Edition's IPS jump over the atlas lookup's first word; the call is still served below.
    if definitive:u.mem_write(GAME+0xb80fd0,struct.pack('<I',0xe28ff771))
    imports={};next_import=ENGINE+0x300
    for name,e,*_ in nro.symbols:
        if name and not e[5]:imports[name.decode()]=next_import;next_import+=4
    import_by_address={address:name for name,address in imports.items()}
    ranges=[]
    if 17 in nro.tags:ranges.append((nro.tags[17],nro.tags[18]))
    if 23 in nro.tags:ranges.append((nro.tags[23],nro.tags[2]))
    for start,length in ranges:
        for at in range(start,start+length,8):
            dest,info=struct.unpack_from('<II',data,at);kind=info&255;sym=info>>8
            value=struct.unpack('<I',u.mem_read(MODULE+dest,4))[0]
            if kind==23:value+=MODULE
            elif kind in [2,21,22]:
                name,e,*_=nro.symbols[sym];address=MODULE+e[1] if e[5] else imports.get(name.decode(),0)
                value=(value if kind==2 else 0)+address
            else:raise AssertionError(('relocation',kind))
            u.mem_write(MODULE+dest,struct.pack('<I',value&0xffffffff))
    def word(p,v):u.mem_write(p,struct.pack('<I',v))
    def read(p):return struct.unpack('<I',u.mem_read(p,4))[0]
    def half(p,v):u.mem_write(p,struct.pack('<H',v))
    word(CONTROLLER+0x54,UI);word(UI+0x24,HOLDER);word(HOLDER,VFT+0x100);word(VFT+0x1ac,GAME+0x1010)
    word(HOLDER+0x298,primary_count);word(HOLDER+0xf8,INSTANCE_ARRAY);word(HOLDER+0x294,INSTANCE_ARRAY+0x400)
    # The real DTI exposes three virtual slots. +0x0c is deliberately null:
    # earlier fixtures invented a placement-constructor slot that MHGU lacks.
    for offset in range(0,20,4):
        target=struct.unpack_from('<I',native_image,0x178ff90+offset)[0]
        word(VFT+0x200+offset,GAME+target if target else 0)
    assert read(VFT+0x20c)==0
    word(ROOT_DTI+4,1);word(DTI+4,2);word(MESSAGE_DTI+4,4);word(MESSAGE_DTI+24,352//4);word(MESSAGE_DTI+28,TITLE_CRC)
    word(MESSAGE_DTI,VFT+0xa00);word(VFT+0xa08,GAME+0x1064)
    # Keep both real class identities available. Selecting the Text subclass for
    # this Message resource must fail; it must never make the fixture pass.
    word(UNUSED_TEXT_DTI+24,384//4);word(UNUSED_TEXT_DTI+28,0x313f6cc4)
    word(GAME+0x183f0b0,MESSAGE_DTI) # Real Message getDTI's GOT input.
    word(VFT+0x914,GAME+0xa56ab8);word(VFT+0x904,GAME+0x1040);word(VFT+0x950,GAME+0x1060);word(VFT+0x970,GAME+0xa554d0)
    for offset,target in [(0x38,0x1050),(0x3c,0x1054),(0x40,0x1058)]:word(VFT+0x900+offset,GAME+target)
    # Relocate the real Object/Polygon/Texture vtables and constructor globals.
    # Matrix/color/sGUI contents are fixture inputs; constructor instructions run.
    for table in [0x178f948,0x178fc40,0x178fcc0]:
        for offset in range(0,128,4):
            target=struct.unpack_from('<I',native_image,table+offset)[0]
            word(GAME+table+offset,GAME+target if target else 0)
    for got,target in [(0x1843638,GAME+0x178f948),(0x1843748,GAME+0x178fc40),
                       (0x18437bc,GAME+0x178fcc0),(0x1843664,ROOT_DTI),
                       (0x1839bd0,DATA+0xf0000),(0x1839514,DATA+0xf0100),
                       (0x1838eb8,DATA+0xf0200)]:word(GAME+got,target)
    u.mem_write(DATA+0xf0000,struct.pack('<16f',*[float(i%5==0)for i in range(16)]))
    word(DATA+0xf0100,0xffffffff);word(DATA+0xf0200,DATA+0xf0300)
    # Cleanup recognizes animation instances and visits map entries up to the
    # live tree count. Match its class/constant GOT inputs without replacing code.
    word(ANIM_DTI+28,0x1daa79db);word(NULL_DTI+4,3);word(NULL_DTI+28,3)
    for got,target in [(0x183ef78,ANIM_DTI),(0x183ef50,ANIM_DTI),
                       (0x183f088,DATA+0xf0400),(0x183ef80,ROOT_DTI),
                       (0x183f08c,ROOT_DTI),(0x183ef9c,DTI),(0x183f090,ROOT_DTI),
                       (0x18422b4,MAP_DTI)]:word(GAME+got,target)
    word(DATA+0xf0400,1)
    word(MAP_ALLOCATOR,VFT+0x700);word(VFT+0x71c,GAME+0x1070);word(VFT+0x734,GAME+0x1074)
    word(VFT+0x814,GAME+0x1080);word(VFT+0x404+4,GAME+0xa48668)
    word(VFT+0x50,GAME+0xa4fc68)
    word(VFT+0x208,GAME+0x1064);word(VFT+0x31c,GAME+0x1038)
    word(VFT+0x404+0x54,GAME+0x1060)
    word(GUI_RESOURCE+0x64,GUI_HEADER);word(GUI_HEADER+0xac,OBJECT_TABLE)
    for j,record_bytes in enumerate(row_objects):
        u.mem_write(OBJECT_TABLE+(30+j)*36,record_bytes)
        word(OBJECT_TABLE+(30+j)*36+0x14,MESSAGE_DTI if j==4 else DTI);word(OBJECT_TABLE+(30+j)*36+0x20,0)
    word(DTI,VFT+0x200);word(DTI+24,304//4);word(DTI+28,0x1b6313a3)
    word(ROOT_DTI+24,176//4)
    word(ALLOCATOR,VFT+0x300);word(VFT+0x320,GAME+0x1030);word(VFT+0x334,GAME+0x1034)
    word(VFT+0x514,GAME+0x1084);word(VFT+0x14,GAME+0x1000);word(VFT+0x404+0x14,GAME+0x1014)
    word(VFT+0x404+0x58,GAME+0x540c08);word(VFT+0x404+0x5c,GAME+0x540c38)
    word(VFT+4,GAME+0x1040);word(VFT+0x504,GAME+0xa475e0)
    for offset,target in [(0x38,0x1050),(0x3c,0x1054),(0x40,0x1058)]:word(VFT+offset,GAME+target)
    roots=[];parents=[];arrays=[];original_caches=[]
    for i in range(8):
        instance=DATA+0x28000+i*0x200;objects=DATA+0x2a000+i*0x100
        root=DATA+0x2c000+i*0x200;parent=DATA+0x2e000+i*0x200;desc=DATA+0x60000+i*0x40;cache=DATA+0x40000+i*0x400
        index=16+i;entry=INSTANCE_ARRAY+index*4 if index<primary_count else INSTANCE_ARRAY+0x400+(index-primary_count)*4
        word(entry,instance);word(instance,VFT+0x800);word(instance+0x6c,GUI_OWNER);word(instance+0x70,GUI_RESOURCE)
        word(instance+0xd0,0xffffffff);word(instance+0xd4,0xffffffff)
        word(objects,root);word(objects+4,parent);word(root,VFT+0x404);word(root+0x50,1)
        word(parent,VFT+0x500);word(parent+0x50,14);word(parent+0x54,1)
        word(desc,20);half(desc+4,12);half(desc+6,15);word(desc+8,9);word(desc+12,30)
        word(root+0x9c,desc);word(root+0xa0,objects);word(root+0xa4,cache);word(root+0x80,cache)
        leaves=[DATA+0x70000+i*0x2000+j*0x200 for j in range(10)]
        for j,leaf in enumerate(leaves):
            word(objects+(j+2)*4,leaf);word(leaf,VFT)
            # Nine original drawable leaves and one non-drawing ticket container.
            word(leaf+0x54,1 if j==7 else 0x2000001)
            word(leaf+0x6c,0)
            if j==2:
                word(leaf,VFT+0x900)
                u.mem_write(leaf+0x80,struct.pack("<2f",62.,9.))
                u.mem_write(leaf+0xc8,struct.pack("<2f",355.,38.))
        roots.append(root);parents.append(parent);arrays.append(bytes(u.mem_read(objects,48)));original_caches.append(cache)
    word(ATLAS,21);word(ATLAS+12,ATLAS_SIZE[21]);word(ATLAS+0x28,DATA+0x64000)
    u.reg_write(arm.UC_ARM_REG_C1_C0_2,0xf00000);u.reg_write(arm.UC_ARM_REG_FPEXC,0x40000000)
    clock=[5*FREQUENCY];advance=[FREQUENCY];tls_value=0;states={};colors={};calls=[];parent_return=0;parent_sp=0;heap=DATA+0xa0000
    constructing=None;factory_index=0
    continuations={};screen=[];upgrade_to=[];box_indexes=[];menu_rows=[6];pouch_texts={};pouch_colours={};described=[];help_lines=[];guides=[];relaid=[];swapped=[0];popups=[];groups=[];popup_refuse=[0];placed=[];icons={};quest_names=[False];rarities={};side=[];side_texts={};panel_pages=[];list_panes=[];arrows=[];prices=[];crafting=[];unseen=set();deco_status=[0]
    # The plugin's bump heap gets the free 4 MiB below the Smithy resources (DATA+0x7f0000), clear of the
    # draw context at DATA+0x150000 that a heap from DATA+0x120000 reached once the start listed one more folder.
    plugin_heap=DATA+0x400000;hook_count=0;startup_logs=[];log_levels=[]
    picker_values=None; save_clicked=False;reset_clicked=False; panel_open=True;tree_balance=0
    disk=None;handles={};next_handle=1;mounted=0;contexts=0;fs_ready=False;fs_fail='';commits=0
    # The save data's folders, and wishfinder.ini at the root where r72 and earlier kept it.
    dirs=set();old_disk=None;help_records=[];option_records=[];layouts=[];titles_set={}
    # welcome.bin, and r72's quest table at the root beside the folder (stale_root).
    welcome_disk=welcome_saved;old_cache=stale_root;welcome_commits=0
    # The quest table: built from `files` (under app:/nativeNX/) or read back from the save.
    files=dict(ROMFS_BUILD if quest_build else ROMFS_CACHED)
    # The shipped text files, which the plugin reads once the session shows the game's language.
    files.update({f'plugins/wishfinder/lang/{p.name}':p.read_bytes() for p in (MOD/'lang').glob('lang_*.txt')})
    if korean:files['eng/arc/resident_eng.arc']=ICON_ARC_KOREAN
    if overlay:files.update({f'loc/arc/quest/q0000{900+k}.arc':quest_arc(900+k,0,0) for k in range(20)})
    drawn_windows=[]
    if table_ok is False:files['loc/arc/quest.arc']=arc_file([])
    if weapon=='missing':files.pop('arc/facility/blacksmith.arc')
    if weapon=='incomplete':
        files['loc/arc/resident.arc']=arc_file([('table\\'+n,0,d) for n,(_,d) in SMITHY_TABLE_FILES.items() if 'BaseData' in n and n!='weapon13BaseData'])
    cache_disk=None if quest_build or table_ok is None else (saved_quests(files,TABLE) if table_ok else b'WLQC'+bytes(16))
    directories={};cache_commits=0;last_write=None;app_reads=[];streams={}
    # The Smithy tables the game has loaded: none until a case loads them, as before a town area.
    smithy_loaded=[False];held=[0];released=[0]
    allocations={};freed=[];created=[];drawn=[];object_attempts=0;mapping_allocations=[];styles={};quads=[];fitting=False;fit_factors=[]
    # Isolate native colour/mask dispatch and geometry from GPU command encoding.
    # Model an active vertex-buffer frame and an already-bound texture shader.
    pool=DATA+0xf0300;context=DATA+0x150000;commands=DATA+0x151000
    vertices=DATA+0x160000;buffer=DATA+0x152000;draw_object=0;vertex_offset=0
    word(pool+0x90,1);word(pool+0x94,0);word(pool+0x98,1);word(pool+0xa4,buffer);word(pool+0xb0,vertices)
    word(context+4,commands);word(context+8,0x1000);word(commands+0x124,buffer);u.mem_write(commands+0x134,b'\x18')
    def allocate(size):
        nonlocal heap
        p=heap;heap=(p+size+31)&~15;allocations[p]=size;u.mem_write(p+size,b'\xa5'*16);return p
    def plugin_allocate(size):
        nonlocal plugin_heap
        pointer=plugin_heap;plugin_heap=(pointer+size+15)&~15;return pointer
    def release(p):
        assert p not in freed,('double free',hex(p));freed.append(p)
        if p in allocations:assert bytes(u.mem_read(p+allocations[p],16))==b'\xa5'*16,('allocation overflow',hex(p))
    def ret(cpu,value=0):cpu.reg_write(arm.UC_ARM_REG_R0,value);cpu.reg_write(arm.UC_ARM_REG_PC,cpu.reg_read(arm.UC_ARM_REG_LR))
    def text(cpu,p):
        out=b''
        while len(out)<512:
            c=bytes(cpu.mem_read(p+len(out),1))
            if c==b'\0':return out.decode()
            out+=c
        raise AssertionError('unterminated string')
    def trace(cpu,address,size,_):
        nonlocal object_attempts,factory_index,hook_count,draw_object,vertex_offset
        nonlocal disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk,welcome_disk,old_cache,welcome_commits
        r=[cpu.reg_read(x)for x in REGS[:4]]
        # Purple-lib's table (`purplelib_on_register`): add_help and add_options copy the record; nothing else may be called.
        if address==PURPLE_LIB:help_records.append(bytes(cpu.mem_read(r[0],28)));ret(cpu,1);return
        if address==PURPLE_LIB+4:option_records.append(bytes(cpu.mem_read(r[0],40)));ret(cpu,1);return
        assert not PURPLE_LIB<address<PURPLE_LIB+0x40,('unexpected Purple-lib call',hex(address))
        if address==RETURN or (fitting and address==GAME+0xa423cc):cpu.emu_stop();return
        if fitting and address==GAME+0xa45b58:
            # Glyph measurement and final glyph scaling are supplied; execute
            # the real AutoScale flag dispatch and native clamped scale decision.
            fit_factors.append(struct.unpack('<f',struct.pack('<I',cpu.reg_read(arm.UC_ARM_REG_S0)))[0])
            ret(cpu);return
        if address==MODULE+names['mwc_svc_get_info']:
            assert r[1]==18;cpu.mem_write(r[0],struct.pack('<Q',0x0100770008dd8000));ret(cpu);return
        if address==MODULE+names['mwc_svc_flush']:ret(cpu);return
        # Run actual compiled settings/persistence code against narrow SDK and
        # ImGui doubles. AAPCS i64 offsets occupy r2/r3; buffer/count use stack.
        imported=import_by_address.get(address)
        if imported in ['nnosInitializeMutex','nnosLockMutex','nnosUnlockMutex','forge_nnosSignalLightEvent']:
            ret(cpu);return
        if imported=='forge_fs_mountSaveData':
            if fs_ready and fs_fail!='mount':mounted+=1
            ret(cpu,int(fs_ready and fs_fail!='mount'));return
        if imported=='forge_fs_unmountSaveData':assert mounted>0;mounted-=1;ret(cpu);return
        if imported=='forge_singleton_getInstanceByName':
            name=text(cpu,r[0]);assert name in ['sEquipBox','sPlayer'],name
            ret(cpu,0 if not singletons else (EQUIP_BOX if name=='sEquipBox' else PLAYER));return
        if imported=='_ZN2nn2fs23ScopedAutoAbortDisablerC1Ev':word(r[0],0x123);contexts+=1;ret(cpu);return
        if imported=='_ZN2nn2fs25SetCurrentThreadFsContextEPKNS0_9FsContextE':assert r[0]==0x123;contexts-=1;ret(cpu);return
        if imported=='_ZN2nn2fs8OpenFileEPNS0_10FileHandleEPKci':
            path=text(cpu,r[1])
            if path=='savedata:/WishFinder/wishfinder_quests.bin':
                assert mounted>0
                if cache_disk is None:ret(cpu,0x202);return
                handle=next_handle;next_handle+=1;handles[handle]=('cache',r[2]);word(r[0],handle);ret(cpu);return
            if path=='savedata:/WishFinder/welcome.bin':
                assert mounted>0
                if welcome_disk is None:ret(cpu,0x202);return
                handle=next_handle;next_handle+=1;handles[handle]=('welcome',r[2]);word(r[0],handle);ret(cpu);return
            assert path!='app:/nativeNX/plugins/wishfinder/weaponPath.bin','nothing ships beside the NRO'
            if path.startswith('app:/nativeNX/'):
                rel=path[len('app:/nativeNX/'):]
                if rel not in files:ret(cpu,0x202);return
                assert r[2]==1;app_reads.append(rel);handle=next_handle;next_handle+=1;handles[handle]=('romfs',rel);word(r[0],handle);ret(cpu);return
            if path=='savedata:/wishfinder.ini':
                assert mounted>0 and r[2]==1
                if old_disk is None:ret(cpu,0x202);return
                handle=next_handle;next_handle+=1;handles[handle]=('old',1);word(r[0],handle);ret(cpu);return
            assert path=='savedata:/WishFinder/wishfinder.ini' and mounted>0
            if disk is None or fs_fail=='open':ret(cpu,0x202);return
            handle=next_handle;next_handle+=1;handles[handle]=r[2];word(r[0],handle);ret(cpu);return
        if imported=='_ZN2nn2fs9CloseFileENS0_10FileHandleE':assert r[0] in handles;del handles[r[0]];ret(cpu);return
        if imported=='_ZN2nn2fs11GetFileSizeEPxNS0_10FileHandleE':
            assert r[1] in handles
            if fs_fail=='size':ret(cpu,1);return
            cpu.mem_write(r[0],struct.pack('<q',len(payload(handles[r[1]]))));ret(cpu);return
        if imported=='_ZN2nn2fs15CreateDirectoryEPKc':
            assert text(cpu,r[0])=='savedata:/WishFinder' and mounted>0
            # 0x402 is the SDK's PathAlreadyExists.
            if 'WishFinder' in dirs:ret(cpu,0x402);return
            dirs.add('WishFinder');ret(cpu);return
        if imported=='_ZN2nn2fs10DeleteFileEPKc':
            path=text(cpu,r[0]);assert mounted>0 and not handles and path in ['savedata:/wishfinder.ini','savedata:/wishfinder_quests.bin'],path
            if path.endswith('.ini') and old_disk is not None:old_disk=None;ret(cpu);return
            if path.endswith('.bin') and old_cache:old_cache=False;ret(cpu);return
            ret(cpu,0x202);return
        if imported=='_ZN2nn2fs10CreateFileEPKcx':
            # A file in the folder needs the folder first.
            if 'WishFinder' not in dirs:ret(cpu,0x202);return
            if text(cpu,r[0])=='savedata:/WishFinder/wishfinder_quests.bin':
                assert mounted>0
                if cache_disk is not None:ret(cpu,1);return
                cache_disk=b'';ret(cpu);return
            if text(cpu,r[0])=='savedata:/WishFinder/welcome.bin':
                assert mounted>0
                if welcome_disk is not None:ret(cpu,1);return
                welcome_disk=b'';ret(cpu);return
            if disk is not None or fs_fail=='create':ret(cpu,1);return
            disk=b'';ret(cpu);return
        if imported=='_ZN2nn2fs11SetFileSizeENS0_10FileHandleEx':
            assert r[0] in handles and r[3]==0
            if isinstance(handles[r[0]],tuple):
                if handles[r[0]]==('welcome',2):welcome_disk=(welcome_disk+bytes(r[2]))[:r[2]];ret(cpu);return
                assert handles[r[0]]==('cache',2);cache_disk=(cache_disk+bytes(r[2]))[:r[2]];ret(cpu);return
            if fs_fail=='resize':ret(cpu,1);return
            disk=(disk+bytes(r[2]))[:r[2]];ret(cpu);return
        if imported in ['_ZN2nn2fs8ReadFileENS0_10FileHandleExPvj','_ZN2nn2fs9WriteFileENS0_10FileHandleExPKvjRKNS0_11WriteOptionE']:
            # The i64 offset is r2/r3 (AAPCS); the buffer and length are on the stack.
            assert r[0] in handles;offset=r[2]|r[3]<<32;sp=cpu.reg_read(arm.UC_ARM_REG_SP)
            buffer,length=struct.unpack('<2I',cpu.mem_read(sp,8))
            if 'ReadFile' in imported:
                if fs_fail=='read' and not isinstance(handles[r[0]],tuple):ret(cpu,1);return
                whole=payload(handles[r[0]]);assert offset+length<=len(whole),('read past the end',handles[r[0]],offset,length)
                content=whole[offset:offset+length]
                if fs_fail=='verify' and not isinstance(handles[r[0]],tuple):content=b'!'+content[1:]
                cpu.mem_write(buffer,content);ret(cpu);return
            assert offset==0 and read(read(sp+8))==1
            if isinstance(handles[r[0]],tuple):
                if handles[r[0]]==('welcome',2):welcome_disk=bytes(cpu.mem_read(buffer,length));last_write='welcome';ret(cpu);return
                assert handles[r[0]]==('cache',2);cache_disk=bytes(cpu.mem_read(buffer,length));last_write='cache';ret(cpu);return
            if fs_fail=='write':ret(cpu,1);return
            disk=bytes(cpu.mem_read(buffer,length));last_write='ini';ret(cpu);return
        if imported=='_ZN2nn2fs9FlushFileENS0_10FileHandleE':ret(cpu,int(fs_fail=='flush' and not isinstance(handles.get(r[0]),tuple)));return
        if imported=='_ZN2nn2fs14CommitSaveDataEPKc':
            assert not handles and text(cpu,r[0])=='savedata'
            if last_write=='cache':cache_commits+=1;last_write=None;ret(cpu);return
            if last_write=='welcome':welcome_commits+=1;last_write=None;ret(cpu);return
            commits+=1;last_write=None;ret(cpu,int(fs_fail=='commit'));return
        if imported=='_ZN2nn2fs13OpenDirectoryEPNS0_15DirectoryHandleEPKci':
            path=text(cpu,r[1]);assert path.startswith('app:/nativeNX/') and r[2]==2,(path,r[2])
            rel=path[len('app:/nativeNX/'):]
            if table_ok is None:ret(cpu,0x202);return
            # Reversed, so only a sorted fingerprint matches the saved one.
            listing=sorted(((k.rsplit('/',1)[1],len(v)) for k,v in files.items() if k.rsplit('/',1)[0]==rel),reverse=True)
            handle=next_handle;next_handle+=1;directories[handle]=listing;word(r[0],handle);ret(cpu);return
        if imported=='_ZN2nn2fs13ReadDirectoryEPxPNS0_14DirectoryEntryENS0_15DirectoryHandleEx':
            # (s64* count, entries, handle in r2, s64 max on the stack: r3 is skipped for the pair).
            assert r[2] in directories;sp=cpu.reg_read(arm.UC_ARM_REG_SP);most=struct.unpack('<q',cpu.mem_read(sp,8))[0]
            assert r[1]%8==0,'entries must be 8-aligned'
            batch,directories[r[2]]=directories[r[2]][:most],directories[r[2]][most:]
            for i,(name,size) in enumerate(batch):
                entry=bytearray(0x310);entry[:len(name)]=name.encode();entry[0x304]=1;entry[0x308:0x310]=struct.pack('<q',size)
                cpu.mem_write(r[1]+i*0x310,bytes(entry))
            cpu.mem_write(r[0],struct.pack('<q',len(batch)));ret(cpu);return
        if imported=='_ZN2nn2fs14CloseDirectoryENS0_15DirectoryHandleE':assert r[0] in directories;del directories[r[0]];ret(cpu);return
        if imported=='_ZN2nn2fs16GetFreeSpaceSizeEPxPKc':
            assert text(cpu,r[1])=='savedata:/' and mounted>0;cpu.mem_write(r[0],struct.pack('<q',free_space));ret(cpu);return
        # The SDK's zlib stream calls, over Python's zlib: z_stream is next_in, avail_in, total_in, next_out,
        # avail_out, total_out, then eight words the plugin sets and zlib owns.
        if imported=='nnutilZlib_inflateInit_':
            assert text(cpu,r[1])=='1.2.8' and r[2]==56;streams[r[0]]=zlib.decompressobj();ret(cpu,0);return
        if imported=='nnutilZlib_inflate':
            d=streams[r[0]];nin,ain,tin,nout,aout,tout=struct.unpack('<6I',cpu.mem_read(r[0],24))
            try:out=d.decompress(bytes(cpu.mem_read(nin,ain)) if ain else b'',aout)
            except zlib.error:ret(cpu,0xfffffffd);return
            used=ain-len(d.unconsumed_tail) if not d.eof else ain-len(d.unused_data)
            cpu.mem_write(nout,out);cpu.mem_write(r[0],struct.pack('<6I',nin+used,ain-used,tin+used,nout+len(out),aout-len(out),tout+len(out)))
            ret(cpu,1 if d.eof else 0);return
        if imported=='nnutilZlib_inflateEnd':streams.pop(r[0]);ret(cpu,0);return
        if imported=='_ZN2nn4util14DecompressZlibEPvjPKvjS1_j':
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);work,work_len=struct.unpack('<2I',cpu.mem_read(sp,8))
            assert work and work_len==0x10000,(hex(work),work_len)
            try:out=zlib.decompress(bytes(cpu.mem_read(r[2],r[3])))
            except zlib.error:ret(cpu,0);return
            if len(out)!=r[1]:ret(cpu,0);return
            cpu.mem_write(r[0],out);ret(cpu,1);return
        if imported in ['igSetCurrentContext','igSetAllocatorFunctions']:ret(cpu);return
        if imported=='forge_fs_fileExists':
            path=text(cpu,r[0])
            assert path in ['app:/nativeNX/plugins/my_weapon_tree.nro','app:/nativeNX/plugins/katsmithy.nro']
            ret(cpu,int(mwt if 'my_weapon_tree' in path else kat));return
        if imported=='igTreeNode_Str':
            assert text(cpu,r[0])=='WishFinder###wishfinder'
            tree_balance+=int(panel_open);ret(cpu,int(panel_open));return
        if imported=='igTreePop':assert tree_balance==1;tree_balance-=1;ret(cpu);return
        if imported=='igColorEdit3':
            if picker_value is not None and text(cpu,r[0])=='##wl-color0':
                rgb=picker_value;cpu.mem_write(r[1],struct.pack('<3f',*((rgb>>shift&255)/255 for shift in (16,8,0))));ret(cpu,1);return
            ret(cpu);return
        if imported=='igCheckbox':
            if toggle_off is not None and text(cpu,r[0]).endswith('##wl-on%d'%toggle_off):u.mem_write(r[1],b'\0');ret(cpu,1);return
            ret(cpu);return
        # The build overlay (soft-float ABI, as Forge is built: ImVec2 and float in core registers).
        if imported=='igGetMainViewport':
            u.mem_write(VIEWPORT,struct.pack('<II10f',0,0,0,0,1280,720,1,1,0,0,1280,720));ret(cpu,VIEWPORT);return
        if imported=='igSetNextWindowPos':
            f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0];sp=cpu.reg_read(arm.UC_ARM_REG_SP)
            drawn_windows.append(('pos',f(r[0]),f(r[1]),r[2],f(r[3]),struct.unpack('<f',cpu.mem_read(sp,4))[0]));ret(cpu);return
        if imported=='igSetNextWindowBgAlpha':ret(cpu);return
        if imported=='igBegin':drawn_windows.append(('begin',text(cpu,r[0]),r[2]));ret(cpu,1);return
        if imported=='igEnd':drawn_windows.append(('end',));ret(cpu);return
        if imported=='igProgressBar':
            f=lambda v:struct.unpack('<f',struct.pack('<I',v))[0]
            drawn_windows.append(('bar',f(r[0]),f(r[1]),f(r[2])));ret(cpu);return
        if imported=='igButton':
            label=text(cpu,r[0])
            hit=(label.startswith('Save & apply') and save_clicked) or (label.startswith('Reset') and reset_clicked) or (label.startswith('Remove') and remove_clicked)
            ret(cpu,int(hit));return
        if imported=='igTextUnformatted':panel_text.append(bytes(cpu.mem_read(r[0],r[1]-r[0])).decode());ret(cpu);return
        if imported in ['igPushID_Int','igPopID','igSameLine','igSeparator']:ret(cpu);return
        if address==imports.get('nnosAllocateTlsSlot'):word(r[0],1);ret(cpu);return
        # A wall clock that moves one second per update; Forge's frame delta is ignored.
        if imported=='nnosGetSystemTickFrequency':cpu.reg_write(arm.UC_ARM_REG_R1,0);ret(cpu,FREQUENCY);return
        if imported=='nnosGetSystemTick':
            clock[0]+=advance[0];cpu.reg_write(arm.UC_ARM_REG_R1,clock[0]>>32);ret(cpu,clock[0]&0xffffffff);return
        if address==imports.get('forge_log_getLevel'):ret(cpu,log_level);return # Exercise both normal INFO and ERROR-only filters.
        if address==imports.get('forge_log'):startup_logs.append(text(cpu,r[2]));log_levels.append(r[0]);ret(cpu);return
        if address==imports.get('malloc'):ret(cpu,plugin_allocate(r[0]));return
        if address==imports.get('free'):ret(cpu);return
        if address==imports.get('realloc'):
            new=plugin_allocate(r[1])
            if r[0]:cpu.mem_write(new,bytes(cpu.mem_read(r[0],r[1])))
            ret(cpu,new);return
        if address==imports.get('forge_patch_create'):
            # AAPCS returns this 20-byte struct through hidden r0; arguments shift.
            out,target,source,length=r;assert length==8
            patch,original=plugin_allocate(8),plugin_allocate(8)
            cpu.mem_write(patch,bytes(cpu.mem_read(source,8)));cpu.mem_write(original,bytes(cpu.mem_read(target,8)))
            cpu.mem_write(out,struct.pack('<5I',target,8,patch,original,0));ret(cpu,out);return
        if address in [imports.get('forge_patch_enable'),imports.get('forge_patch_disable'),imports.get('forge_patch_destroy')]:
            target,length,patch,original,enabled=struct.unpack('<5I',cpu.mem_read(r[0],20))
            if address==imports.get('forge_patch_enable'):
                cpu.mem_write(target,bytes(cpu.mem_read(patch,length)));word(r[0]+16,1)
            elif enabled:
                cpu.mem_write(target,bytes(cpu.mem_read(original,length)));word(r[0]+16,0)
            ret(cpu);return
        if address==imports.get('forge_hook_create'):
            # Matching 24-byte Hook uses hidden r0 too. Forge owns the continuation.
            out,target,detour,original_out=r;hook_count+=1
            continuation=ENGINE+0x800+(hook_count-1)*16
            code=bytes(cpu.mem_read(target,8))+struct.pack('<II',0xe51ff004,target+8)
            if hook_count==fail_hook:code=b'\0'*4+code[4:]
            cpu.mem_write(continuation,code);word(original_out,continuation);continuations[continuation]=target-GAME
            cpu.mem_write(target,struct.pack('<II',0xe51ff004,detour))
            cpu.mem_write(out,struct.pack('<6I',target,detour,continuation,0,0,0));ret(cpu,out);return
        site=continuations.get(address)
        if site in (0x7918d8,0x6793d0):
            # The fill copies one default over all seven entries, then writes its rows.
            rows=read(r[0]+0xb0)
            for i in range(7):word(rows+i*8,0);word(rows+i*8+4,DATA+0x2fe000)
            if read(r[0]+0x4c)==5:
                for i in range(menu_rows[0]):word(rows+i*8,1);word(rows+i*8+4,DATA+0x2fe100+i*16)
            calls.append('notes-fill');ret(cpu);return
        if site in (0x792490,0x6786d0):
            # 0x670098(menu, rows, 1) stores the cursor's row count at +0xfc+0x14.
            if r[1]==5:half(r[0]+0xfc+0x14,menu_rows[0])
            calls.append('notes-count');ret(cpu,int(r[1]==5));return
        if site in (0x790414,0x677ee0):calls.append('notes-game-page');ret(cpu,0);return
        if site==0x5bb5ac:calls.append('pouch-drawn');ret(cpu);return
        if site==0x66fd7c:calls.append('notes-game-help');ret(cpu);return
        if site in (0x79119c,0x6783bc):calls.append('notes-game-close');ret(cpu);return
        # The Item Pouch screen's game side, as the page drives it.
        if address==GAME+0x1869ec:assert r[0]==MENU+0x220;calls.append('pouch-open');ret(cpu);return
        if address==GAME+0x188bec:assert r[0]==MENU+0x220;calls.append('pouch-close');ret(cpu);return
        if address==GAME+0x65cb3c and r[0]==SMITHY and r[1] in (5,6):ret(cpu,SMITHY_PANELS+0x100*(r[1]-5));return
        if address==GAME+0x57e65c:arrows.append(((r[0]-SMITHY_PANELS)//0x100+5,r[1]));ret(cpu);return
        if address==GAME+0xdae68:ret(cpu,0 if r[0]==7 else 255);return
        if address==GAME+0x57edac:
            # The page count for the gear entry the list reads: slot 0 of the player's gear (0x277454, 0xdf814).
            assert (r[0],r[1],r[2])==(GEAR+124+4+20,0,0x8048),(hex(r[0]),r[1],hex(r[2]));ret(cpu,2);return
        if address==GAME+0x65cb3c:ret(cpu,POUCH_OBJECT if (r[0],r[1])==(MENU,4) else GUIDE if (r[0],r[1])==(GUIDE_MANAGER,5) else 0);return
        if address==GAME+0x55d2b4:assert (r[0],r[1])==(GUIDE_MANAGER,0);ret(cpu,GUIDE_MANAGER);return
        if address==GAME+0x6439ec:assert r[0]==GUIDE and r[3]==1;relaid.append((r[1],r[2]));ret(cpu);return
        if address==GAME+0x65f858:ret(cpu,swapped[0]);return
        if address in(GAME+0x65dce4,GAME+0x65dd24):
            # The popup group: begin opens one, end closes it as (first line, line count).
            if address==GAME+0x65dce4:assert not groups or type(groups[-1])is tuple,'groups nest';groups.append(len(popups))
            else:groups[-1]=(groups[-1],len(popups)-groups[-1])
            ret(cpu,0);return
        if address==GAME+0x65ddc4:
            # The popup's type-2 request: refused (-1) while popup_refuse counts down, as while the game loads.
            if popup_refuse[0]:popup_refuse[0]-=1;ret(cpu,0xffffffff);return
            popups.append((r[0],r[1],text(cpu,r[2]),r[3]));ret(cpu,len(popups));return
        if address==GAME+0x545a04:
            # The pouch screen's GUI node positions: node 0 and node 39, four floats each.
            assert r[0]==POUCH_GUI and r[1] in (0,39);ret(cpu,POUCH_GUI+0x100+(16 if r[1] else 0));return
        if address==GAME+0x5ba2b8:assert r[0]==DESC_WINDOW;placed.append(struct.unpack('<4f',cpu.mem_read(r[1],16)));ret(cpu);return
        if address==GAME+0x56e808:pouch_texts[(r[0],r[1],r[2])]=text(cpu,r[3]);ret(cpu);return
        if address==GAME+0x56e6fc:pouch_colours[(r[0],r[1],r[2])]=r[3];ret(cpu);return
        if address==GAME+0x560e90:ret(cpu,0x7000+r[1]);return
        if address==GAME+0x5bc490:assert r[0]==POUCH_OBJECT;calls.append('pouch-no-confirm');ret(cpu);return
        if address==GAME+0x5bc304:assert (r[0],r[1])==(POUCH_OBJECT,0);calls.append('pouch-no-delivery');ret(cpu);return
        if address==GAME+0x65e794:guides.append((r[0],r[1]));ret(cpu);return
        if address==GAME+0x56ea08 and r[1] in (5,16):list_panes.append((r[0],r[1],r[2],text(cpu,r[3])));ret(cpu);return
        if address==GAME+0x56e528:list_panes.append((r[0],r[1],r[2]));ret(cpu);return
        if address==GAME+0x54ecc0 and r[0]==SMITHY+0x1f88:screen.append(('cursor-reset',r[0]-SMITHY,r[1]));ret(cpu);return
        if address==GAME+0x56e530:icons[(r[0],r[1],r[2],'shown')]=r[3];ret(cpu);return
        if address==GAME+0x56ea38:
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert struct.unpack('<2I',cpu.mem_read(sp,8))==(0,1) and r[2] in (1,2)
            icons[(r[0],r[1])]=struct.unpack('<HH',cpu.mem_read(r[3]+4,4));ret(cpu);return
        if address==GAME+0x65e5bc and r[0]==0x14:
            # The list's Yes/No in the help window: (0x14, 1, 14, message, choice, priced, price).
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);choice,priced,price=struct.unpack('<3I',cpu.mem_read(sp,12))
            assert (r[1],r[2])==(1,0xe);crafting.append(('dialog',r[3],choice,priced,price));ret(cpu);return
        if address==GAME+0x65e5bc:
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);e,va,line=struct.unpack('<3I',cpu.mem_read(sp,12))
            assert (r[0],r[1],r[2],r[3],e,va)==(4,0,1,14,0,1);help_lines.append(text(cpu,line));ret(cpu);return
        # The Forge list's record walk, scoring and row fill, for the page's game-built row: one record.
        if address==GAME+0x6f9658:assert r[0]==SMITHY;ret(cpu,CRAFT_RECORD if (r[1],r[2])==(7,0) else 0);return
        if address==GAME+0x10b0:assert r[0]==CRAFT_RECORD;ret(cpu,59 if r[1]==0 else 0);return
        if address==GAME+0x6f9798:
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);flag,level=struct.unpack('<2I',cpu.mem_read(sp,8))
            assert (r[0],r[1],r[2],r[3],flag,level)==(SMITHY,CRAFT_RECORD,0,0,0,1),(r[:4],flag,level);ret(cpu,0);return
        if address==GAME+0x6f53e4:
            assert (r[0],r[1],r[2])==(SMITHY,0,0) and struct.unpack('<HBBH',cpu.mem_read(SMITHY+0xcc,6))==(0,0,0,1)
            cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
            row=struct.pack('<HHHHB7xI',0,59,0,0,1,1400)+b''.join(struct.pack('<HBB',i,c,0) for i,c in ((1300,5),(1303,2),(537,5),(375,1)))
            cpu.mem_write(SMITHY+0x28d4,row);crafting.append('fill');ret(cpu);return
        if address==GAME+0x6fcabc:assert (r[0],r[1],r[2])==(SMITHY,7,59);ret(cpu,1);return
        # The decoration list's recipe walk, unlock check, scoring and row fill, over the recipes the two-recipe case
        # lays out (recipe virtual +0x1c count, +0x20 item, +0x24 count of material k).
        if address==GAME+0x4c0e60:
            table=r[0];ret(cpu,read(table+0x6c)+r[1]*20 if r[1]<read(table+0x64) else 0);return
        if address==GAME+0x10c0:ret(cpu,2);return
        if address==GAME+0x10c4:ret(cpu,(341,396)[r[1]]);return
        if address==GAME+0x10c8:ret(cpu,(1,2)[r[1]]);return
        if address==GAME+0x19443c:assert r[0]==ITEMS;ret(cpu,0 if r[1] in unseen else 1);return
        if address==GAME+0x6fad14:
            assert struct.unpack('<HBB',cpu.mem_read(SMITHY+0xcc,4))[1:]==(0,255) and read(SMITHY+0x62)&0xffff==1 and read(SMITHY+0x3c)&255==1
            cpu.mem_write(SMITHY+0xcf,bytes([deco_status[0]]));ret(cpu,1);return
        if address==GAME+0x6fdb84:
            assert (r[0],r[1],r[2])==(SMITHY,0,0);recipe=struct.unpack('<H',cpu.mem_read(SMITHY+0xcc,2))[0]
            cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
            row=struct.pack('<HHH10xI',read(SMITHY+0xcf)&255,2825,recipe,400)+struct.pack('<HBBHBB',341,1,0,396,2,0)
            cpu.mem_write(SMITHY+0x28d4,row);crafting.append(('decoration-fill',recipe));ret(cpu);return
        if address==GAME+0x6f8a08:assert r[0]==SMITHY;screen.append('decoration-records');ret(cpu);return
        # The list's Yes/No input: A answers Yes, B back.
        if address==GAME+0x54fd94:assert r[0]==SMITHY+0x43;ret(cpu,1 if r[1]&0x2000 else 2 if r[1]&0x4000 else 0);return
        if address==GAME+0x6fd690:assert r[0]==SMITHY;ret(cpu,1);return
        if address==GAME+0x6fb224:assert r[0]==SMITHY;crafting.append(('craft',read(SMITHY+0x44)&255,read(SMITHY+0x84)));ret(cpu);return
        if address==GAME+0x5ba1b4:assert r[0]==DESC_WINDOW and r[2]==2;described.append(r[1]);cpu.mem_write(r[0]+0x50,struct.pack('<H',r[1]));cpu.mem_write(r[0]+0x52,b'\1');ret(cpu);return
        if address==GAME+0x1f80:u.mem_write(DESC_WINDOW+0x18,b'\1');described.append('show');ret(cpu);return
        if address==GAME+0x1f84:u.mem_write(DESC_WINDOW+0x18,b'\0');described.append('hide');ret(cpu);return
        if address==GAME+0x65f8c4:ret(cpu,0x100);return
        if address==GAME+0x65f914:ret(cpu,0x200);return
        if address==GAME+0x54ee98:
            # The game's cursor, rows mode 1 and pages mode 3: up/down wrap on the page, left/right turn it.
            c,bits=r[0],r[1];row=read(c+0xd)&255;per=read(c+0xe)&255;page,pages=struct.unpack('<2H',u.mem_read(c+0x10,4))
            if bits&0x40:row=(row+1)%per
            if bits&0x10:row=(row-1)%per
            if bits&0x20:page=(page+1)%pages
            if bits&0x80:page=(page-1)%pages
            if c==SMITHY+0x1f88:
                # The detail panel's page cursor: 0x400 stands for L or R here; it answers what it turned.
                if bits&0x400:panel_pages.append(1)
                ret(cpu,bits&0x400);return
            u.mem_write(c+0xd,bytes([row]));u.mem_write(c+0x10,struct.pack('<H',page));ret(cpu,bits&0xf0);return
        if address==MODULE+names['mwc_svc_query']:
            # The process as the plugin sees it: Forge's stubs (ENGINE) and the game's image and data (GAME) mapped
            # RWX, everything else unmapped, each gap reported up to the next mapping as the kernel does, so a walk
            # over the address space (`memory::code_mappings`) moves on.
            # The u64 address is r2/r3 (AAPCS).
            query=r[2]|r[3]<<32
            mapped=[(ENGINE,4096),(GAME,GAME_BYTES)]
            hit=next(((b,n) for b,n in mapped if b<=query<b+n),None)
            if hit:region,size,perm=hit[0],hit[1],7
            else:
                region=max([b+n for b,n in mapped if b+n<=query],default=0)
                size=min([b for b,_ in mapped if b>query],default=1<<32)-region;perm=0
            cpu.mem_write(r[0],struct.pack('<QQ6I',region,size,0,0,perm,0,0,0));word(r[1],0);ret(cpu);return
        if address==imports.get('forge_mem_getMainTextAddr'):ret(cpu,GAME);return
        if site==0x616cb0:
            sp=cpu.reg_read(arm.UC_ARM_REG_SP);assert r+list(struct.unpack('<3I',cpu.mem_read(sp,12)))==[UI,0,2,0,0,0,ROWS]
            calls.append('row-original');ret(cpu);return
        if site==0x6f1ae8:assert r[0]==SMITHY;calls.append('smithy-original');ret(cpu);return
        if site==0x6fbcfc:assert r[0]==SMITHY;calls.append('equipment-original');ret(cpu);return
        if site==0x6fdf14:assert r[0]==SMITHY;calls.append('decoration-original');ret(cpu);return
        if site==0x58b908:calls.append('list-original');ret(cpu);return
        if site==0x70301c:
            # The game's upgrade writes the new record, then calls the pay step (0x7035d0) on the smithy.
            assert r[0]==SMITHY;calls.append('upgrade-original')
            if upgrade_to:cpu.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',*upgrade_to.pop()))
            cpu.reg_write(arm.UC_ARM_REG_PC,MODULE+names['wl_equipment_done']);return
        if address==GAME+0x143894:
            assert r[0]==EQUIP_BOX and r[1]==0;box_indexes.append(r[2]);ret(cpu,UPGRADE_RECORD);return
        if address==GAME+0x54f260 and r[0]==1:crafting.append(('sound',r[1]));ret(cpu);return
        if address==GAME+0x54f260:assert r[0]==0;sounds.append(r[1]);ret(cpu);return
        if address==GAME+0x19c21c:assert r[0]==POUCH;ret(cpu,pouch.get(r[1],0));return
        if address==GAME+0x199048:assert r[0]==BOX;ret(cpu,box.get(r[1],0));return
        if address==GAME+0x13c208:
            assert r[0]==EQUIP;lookups.append((r[1],r[2]));ret(cpu,EQUIP_OBJECT if r[1] and not quest_names[0] else 0);return
        # The getter takes the row's level; the double answers with one name for any level.
        if address==GAME+0x10a0:assert r[1]==0;ret(cpu,read(r[0]+4));return
        if address==GAME+0x1f90:assert r[0]==EQUIP_OBJECT;ret(cpu,5);return
        if address==GAME+0x1f94:assert r[0]==EQUIP_OBJECT and 0<=r[1]<15;ret(cpu,DATA+0x2fd100);return
        if address==GAME+0x5bc188:assert r[0]==POUCH_OBJECT;side.append(('shown' if r[1] else 'hidden',r[2]));ret(cpu);return
        if address==GAME+0x5c5500:assert r[0]==SIDE_LIST;side.append(('count',r[1]));ret(cpu);return
        if address==GAME+0x5c55b0:assert r[0]==SIDE_LIST;side_texts[r[1]]=text(cpu,r[2]);ret(cpu);return
        if address==GAME+0x56e704:rarities[(r[0],r[1],r[2])]=r[3];ret(cpu);return
        if address==GAME+0x1090:assert r[0]==EQUIP_OBJECT and 0<=r[1]<15,(hex(r[0]),r[1],lookups[-3:]);ret(cpu,NAME);return
        # The table object's +0x20 value, which a craft's price is made from.
        if address==GAME+0x1098:assert r[0]==EQUIP_OBJECT;ret(cpu,300);return
        # +0x158(level, flag, extra): a weapon's price at a level.
        if address==GAME+0x109c:assert r[0]==EQUIP_OBJECT and (r[2],r[3])==(0,0),r[:4];prices.append(r[1]);ret(cpu,700);return
        if address==GAME+0x152960:
            # The game's find by file ID: a loaded resource with one reference taken, or 0.
            if smithy_loaded[0] and r[1] in SMITHY_RESOURCES:held[0]+=1;ret(cpu,SMITHY_RESOURCES[r[1]]);return
            ret(cpu,0);return
        if address==GAME+0x887660:assert r[0] in SMITHY_RESOURCES.values();released[0]+=1;ret(cpu);return
        if address==GAME+0x194228:assert r[0]==ITEMS;word(ITEM_RECORD+8,r[1]);ret(cpu,ITEM_RECORD);return
        # The smithy's Req. Materials window (cUIOShopCmnWindow): its title texts, the factory that makes it with
        # the real vtable, show and hide, the item colour table and its deleting destructor (vtable slot 4).
        if address==GAME+0x55bc7c:assert (r[0],r[1])==(MESSAGES,14) and r[2] in (0x1d,0x99);ret(cpu,ITEM_NAME);return
        # The page loads the window's layout by path first (sResource::create, blocking) and drops its reference.
        if address==GAME+0xbcad18:
            assert (r[0],r[1],r[3])==(RESOURCES,GAME+0x212619c,1) and text(cpu,r[2])[3:]=='\\GUI\\04_lobby\\shop\\shop_cmn_win',text(cpu,r[2])
            layouts.append(text(cpu,r[2])[:3]);calls.append('materials-layout');ret(cpu,LAYOUT);return
        if address==GAME+0xbc8414:assert (r[0],r[1])==(RESOURCES,LAYOUT);calls.append('materials-layout-released');ret(cpu);return
        if address==GAME+0x65c1e0:
            assert calls[-1]=='materials-layout','the layout is loaded before the factory looks for it'
            assert (r[0],r[1],r[2],r[3])==(FACTORY,GAME+0x189a7d8,0,0),[hex(x) for x in r]
            u.mem_write(WINDOW,bytes(84));word(WINDOW,GAME+0x176e640);u.mem_write(WINDOW+0x18,b'\1');calls.append('materials-made');ret(cpu,WINDOW);return
        if address==GAME+0x56de60:assert r[0]==WINDOW;u.mem_write(WINDOW+0x18,b'\1');ret(cpu);return
        if address==GAME+0x56dfac:assert r[0]==WINDOW;u.mem_write(WINDOW+0x18,b'\0');ret(cpu);return
        if address==GAME+0x560d3c:assert r[2]==1;ret(cpu,0xff000000|r[1]);return
        # The smithy screen's UI objects and the selected row's followers, recorded in call order.
        if address in (GAME+0x65cba0,GAME+0x65cbc4):assert r[0]==SMITHY;screen.append(('show' if address==GAME+0x65cba0 else 'hide',r[1]));ret(cpu);return
        if address==GAME+0x6f8648:assert r[0]==SMITHY;screen.append('records');ret(cpu);return
        if address==GAME+0x6fa3d8:assert r[0]==SMITHY;screen.append('materials');ret(cpu);return
        # The preview re-sizes the panel's page cursor with mode 7 while the smithy's +0x3a is set (0x552988).
        if address==GAME+0x6f9b18:assert r[0]==SMITHY;screen.append(('preview',r[1]));word(SMITHY+0x1f88+0x18,7);ret(cpu);return
        if address==GAME+0x6f4dc4:assert r[0]==SMITHY;screen.append('menu-screen');ret(cpu);return
        if address==GAME+0x560ef0:assert r[2]==1;ret(cpu,0xff000000|r[1]);return
        if address==GAME+0x58a880:assert r[0]==WINDOW;calls.append('materials-destroyed');ret(cpu);return
        # Its draw (vtable slot 0x4c) consumes the dirty bit; the title setter takes instance 1, parts 1 and 2.
        if address==GAME+0x58a900:assert r[0]==WINDOW;word(WINDOW+0x50,read(WINDOW+0x50)&~1);calls.append('materials-drawn');ret(cpu);return
        if address==GAME+0x56ea08:assert (r[0],r[1])==(WINDOW,1) and r[2] in (1,2);titles_set[r[2]]=text(cpu,r[3]);ret(cpu);return
        if address==GAME+0xb84114 and r[0]==KINSECT_TEXT:assert r[1]==7,r[1];ret(cpu,KINSECT_NAME);return
        if address==GAME+0xb84114:assert r[0]==ITEM_TEXT;ret(cpu,ITEM_NAME);return
        # The kinsect table: Bullshroud (20), message index 7.
        if address==GAME+0x13f518:assert r[0]==EQUIP and r[1]==20,r[:2];ret(cpu,KINSECT_DATA);return
        if address==GAME+0x546f28:assert r[0]==HOLDER;ret(cpu,gui_identity);return
        if address==GAME+0x7aef68:ret(cpu,MAP_DTI if r[0]==0x57fd7fb5 else DTI if r[0]==0x1b6313a3 else MESSAGE_DTI if r[0]==TITLE_CRC else UNUSED_TEXT_DTI if r[0]==0x313f6cc4 else ROOT_DTI);return
        if address==GAME+0x1000:ret(cpu,DTI);return
        if address==GAME+0x1014:ret(cpu,ROOT_DTI);return
        if address==GAME+0x1080:ret(cpu,ANIM_DTI);return
        if address==GAME+0x1084:ret(cpu,NULL_DTI);return
        if address==GAME+0xb80f94:
            assert r[:2]==[GUI_RESOURCE,20];ret(cpu,DATA+0x60000+constructing*0x40);return
        if address==GAME+0x1038:
            assert r[0]==ALLOCATOR and r[2]==16
            if r[1]==48:ret(cpu,DATA+0x2a000+constructing*0x100)
            elif r[1]==152:ret(cpu,original_caches[constructing])
            else:
                assert r[1]==(200 if foreign else 184) or r[1]==6*16+8;ret(cpu,0 if fail_cache else allocate(r[1]))
            return
        if address==GAME+0x1064:
            objects=DATA+0x2a000+constructing*0x100
            pointer=read(objects+factory_index*4);factory_index+=1;ret(cpu,pointer);return
        if address in [GAME+0xa484c4,GAME+0xa49bac,GAME+0xa49bb8,GAME+0x1060]:ret(cpu);return
        if address==GAME+0xb80fd0:
            assert r[0]==GUI_RESOURCE and r[1] in ATLAS_SIZE;word(ATLAS,r[1]);word(ATLAS+12,ATLAS_SIZE[r[1]]);ret(cpu,ATLAS);return
        if address==GAME+0x7aa47c:ret(cpu,MAP_ALLOCATOR if r[0]==MAP_DTI else ALLOCATOR);return
        if address==GAME+0x1070:
            assert r[0]==MAP_ALLOCATOR and r[2]==16
            if r[1]==48:ret(cpu,DATA+0x2a000+constructing*0x100)
            else:
                assert r[1]==(60 if foreign else 56) or r[1]==7*4
                pointer=0 if fail_mapping else allocate(r[1])
                if pointer:mapping_allocations.append(pointer)
                ret(cpu,pointer)
            return
        if address==GAME+0x1074:
            assert r[0]==MAP_ALLOCATOR;release(r[1]);ret(cpu);return
        if address==GAME+0x1030:
            assert r==[ALLOCATOR,304,16,0x1b6313a3];object_attempts+=1
            ret(cpu,0 if fail_object or object_attempts==fail_at else allocate(304));return
        if address==GAME+0x1034:release(r[1]);ret(cpu);return
        if address==GAME+0xa4f60c:
            assert r[0]in allocations;created.append(r[0]) # Execute the real constructor below.
        if address in [GAME+0xa56a7c,GAME+0xa56a8c]:ret(cpu,DTI);return
        if address in [GAME+0xba2544,GAME+0xba28c4]:ret(cpu);return
        if address==GAME+0x1040:release(r[0]);ret(cpu);return
        # Style calls execute the original game instructions.
        if address==GAME+0xa4faf0:assert r[1] in ATLAS_SIZE
        if address==GAME+0xa4fb58:assert tuple(struct.unpack('<4f',cpu.mem_read(r[1],16))) in ICONS+[SHIELD]
        if address-GAME in STYLE:styles.setdefault(r[0],{})[address-GAME]=r[1]
        if address==GAME+0xba2280:
            assert r[:3]==[pool,draw_object+0xbc,96]
            word(r[1],vertex_offset);word(r[1]+4,0x01800060);vertex_offset+=96
            word(commands+0x138,read(r[1]));ret(cpu,1);return
        if address in [GAME+0xa4eb9c,GAME+0xa3e3b0,GAME+0x541624,GAME+0x541844,GAME+0x542aa0,
                       GAME+0x8826fc,GAME+0x882760]:ret(cpu);return
        if address==GAME+0x93eff4:
            quads.append((draw_object,bytes(cpu.mem_read(vertices+read(draw_object+0xbc),96))))
            ret(cpu);return
        if address in [GAME+0xb375c4,GAME+0xb37dcc,GAME+0xb38004,GAME+0xb3880c]:
            raise AssertionError(('badge entered native mask pass instead of colour rendering',hex(address)))
        if address==GAME+0xa47950:
            states[r[0]]=r[1]
        if address==GAME+0xa4e0b8:
            assert r[2]<4;colors[r[0]]=read(r[1])
        if address in [GAME+0x1050,GAME+0x1054,GAME+0x1058,GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc]:
            if address in [GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc] and read(r[0]+0x50) in (SHADOW_ID,PIN_ID):
                if address==GAME+0xa4e628:
                    # Bounding-box calculation precedes this dispatch in the game;
                    # suppress that separate stage, without changing material mode.
                    word(r[0]+0xd0,read(r[0]+0xd0)&~1)
                if address==GAME+0xa4fc9c:drawn.append(r[0]);draw_object=r[0]
            else:ret(cpu);return
        if ENGINE+0x300<=address<ENGINE+4096:raise AssertionError(('unexpected import',import_by_address.get(address),hex(address)))
    # The trace answers Forge's import stubs and the hook continuations (both in ENGINE) and the plugin's three syscall
    # stubs instruction by instruction, and game code only at the addresses it names: every `GAME+0x...` in its
    # source, the STYLE calls and the fake Purple-lib table. Each of those starts a basic block (a function entry or a
    # call's return), so the game's code is watched a block at a time, which is what keeps the cases fast; a named
    # address inside a block would be skipped, so `game_block` refuses one.
    traced={GAME+int(h,16) for h in re.findall(r'GAME\+0x([0-9a-f]+)',inspect.getsource(trace))}
    traced|={GAME+o for o in STYLE}|set(range(PURPLE_LIB,PURPLE_LIB+0x40,4))
    starts=sorted(traced)
    def game_block(cpu,address,size,_):
        if address in traced:return trace(cpu,address,size,_)
        i=bisect.bisect_right(starts,address)
        assert i==len(starts) or starts[i]>=address+size,('a traced address inside a block',hex(starts[i]-GAME))
    u.hook_add(unicorn.UC_HOOK_BLOCK,game_block,None,GAME,GAME+GAME_BYTES-1)
    for begin,end in [(ENGINE,ENGINE+4096-1)]+[(MODULE+names[n],MODULE+names[n]+3) for n in ('mwc_svc_get_info','mwc_svc_flush','mwc_svc_query')]:
        u.hook_add(unicorn.UC_HOOK_CODE,trace,None,begin,end)
    def call(address,a=0,b=0,c=0,d=0):
        u.reg_write(arm.UC_ARM_REG_SP,STACK);u.reg_write(arm.UC_ARM_REG_LR,RETURN);u.reg_write(arm.UC_ARM_REG_R0,a);u.reg_write(arm.UC_ARM_REG_R1,b);u.reg_write(arm.UC_ARM_REG_R2,c);u.reg_write(arm.UC_ARM_REG_R3,d)
        # The welcome window's pictures (three texture entries streamed, 9 MiB here, and nine text tables, once per launch)
        # are the longest single update.
        try:u.emu_start(address,RETURN+4,count=400000000)
        except unicorn.UcError as error:
            raise AssertionError((str(error),hex(u.reg_read(arm.UC_ARM_REG_PC)),hex(u.reg_read(arm.UC_ARM_REG_LR)),[hex(u.reg_read(r))for r in REGS[:8]])) from error
        assert u.reg_read(arm.UC_ARM_REG_SP)==STACK,(hex(u.reg_read(arm.UC_ARM_REG_PC)),hex(u.reg_read(arm.UC_ARM_REG_SP)))
    def payload(handle):
        if isinstance(handle,tuple):return files[handle[1]] if handle[0]=='romfs' else {'old':old_disk,'welcome':welcome_disk}.get(handle[0],cache_disk)
        return disk
    disk,old_disk=(None,saved) if old_root else (saved,saved if stale_root else None)
    picker_value=None;toggle_off=None;remove_clicked=False;panel_text=[];sounds=[];lookups=[]
    pouch={};box={}
    word(GAME+0x188c670,PAD);word(GAME+0x18584b8,POUCH);word(GAME+0x1858438,BOX);word(GAME+0x1856b18,EQUIP);word(GAME+0x1856fe8,EQUIP_BOX);word(GAME+0x1856b64,KINSECT_TEXT)
    word(GAME+0x1838bb4,SESSION);word(GAME+0x1838d80,STATUS)
    word(SESSION,MEMBER);word(MEMBER+0x30,0);word(PLAYER+0x1c,PLAYER_BASE)
    if gear:
        # The gear member points at the pack, which holds the kind byte, the seven indices and slot
        # 0's copy of the weapon in hand.
        word(PARAM,PACK)
        u.mem_write(PACK+0x4d4,bytes([gear_kind-7]))
        for slot in range(7):half(PACK+0x8+slot*2,0x100+slot)
        half(PACK+0x18+4,gear_kind|(gear_level<<5));half(PACK+0x18+6,gear_number)
    else:word(GAME+0x1838bb4,0);word(GAME+0x1838d80,0)
    for i,(kind,level,number) in enumerate(owned):
        half(EQUIP_BOX+0x1c+i*44+4,kind|(level<<5));half(EQUIP_BOX+0x1c+i*44+6,number)
    word(GAME+0x18583a8,ITEMS);word(GAME+0x18583ac,ITEM_TEXT)
    # The loaded rItemData behind sItem +0x1c, its record count at +0x64 (none: 1.4.0's bound applies).
    if item_count:word(ITEMS+0x1c,ITEM_TABLE);word(ITEM_TABLE+0x64,item_count)
    word(EQUIP_OBJECT,VFT+0xb00);word(VFT+0xb00+0xbc,GAME+0x1090);word(VFT+0xb00+0x20,GAME+0x1098);word(VFT+0xb00+0x158,GAME+0x109c)
    # Rarity and description virtuals, and the equipment text table the game unloads in a quest.
    word(VFT+0xb00+0x1c,GAME+0x1f90);word(VFT+0xb00+0xc0,GAME+0x1f94);word(GAME+0x1856b1c,0)
    u.mem_write(DATA+0x2fd100,b'A giant blade.\0')
    u.mem_write(NAME,b"Giant's Tower\0");u.mem_write(ITEM_NAME,b'Crisis Jwl 1\0')
    word(SMITHY,GAME+0x177d988)
    for i,id in enumerate(IDS):
        q=DATA+0x30000+i*0x200;word(ROWS+i*4,q if id else 0);word(q+8,id)
    def row7():
        u.reg_write(arm.UC_ARM_REG_SP,STACK-16);u.mem_write(STACK-16,struct.pack('<3I',0,0,ROWS));u.reg_write(arm.UC_ARM_REG_LR,RETURN)
        for reg,value in zip(REGS[:4],[UI,0,2,0]):u.reg_write(reg,value)
        u.emu_start(MODULE+names['wl_row'],RETURN+4,count=4000000)
        assert u.reg_read(arm.UC_ARM_REG_SP)==STACK-16
    # Forge's argument is a frame count; 2.0 is one 30 fps frame and must not drive timing.
    def update():call(MODULE+names['forge_onUpdate'],0x40000000)
    def tick(n=1):
        # Float argument unused by the callback's flow beyond its own clamp.
        u.reg_write(arm.UC_ARM_REG_S0,struct.unpack('<I',struct.pack('<f',2.0))[0])
        for _ in range(n):update()
    def smithy_row(state,index=0,number=59,level=1,category=7,materials=((1300,5),(1303,2),(537,5),(375,1)),selected=None):
        word(SMITHY+4,state);u.mem_write(SMITHY+0x1f71,bytes([index]));u.mem_write(SMITHY+0x44,bytes([index if selected is None else selected]))
        half(SMITHY+0x5c,category);row=SMITHY+0x28d4+index*0x30
        half(row+2,number);u.mem_write(row+9,bytes([level]))
        for i in range(4):
            item,count=materials[i] if i<len(materials) else (0,0)
            half(row+0x14+i*4,item);u.mem_write(row+0x16+i*4,bytes([count]))
    def press(bits=4):word(PAD+0x6bfc,bits)
    def extras():
        words=struct.unpack('<8I',u.mem_read(GUIDE+0x228,32))
        return [None if words[i]==0xffffffff else (words[i],text(u,words[i+1])) for i in range(0,8,2)]
    call(MODULE+names['forge_onInit'])
    if fail_hook:
        assert hook_count==fail_hook and not read(MODULE+names['wl_active'])&255
        assert any('restored originals' in message for message in startup_logs),startup_logs
        for offset in [0x616cb0,0x6f1ae8,0x6fbcfc,0x6fdf14,0x7918d8,0x6793d0,0x792490,0x6786d0,0x790414,0x677ee0,0x5bb5ac,0x66fd7c,0x79119c,0x6783bc,0x782af8,0xbaade4,0x70301c,0x58b908]:assert bytes(u.mem_read(GAME+offset,8))==native_image[offset:offset+8]
        CASES+=1;return {'case':label,'startup_rollback':True}
    assert hook_count==(17 if mwt or kat else 18) and bytes(u.mem_read(MODULE+names['wl_active'],1))==b'\x01',startup_logs
    found=[]
    if mwt:found.append('WishFinder: My Weapon Tree found; R3 and smithy pins stay on decorations and armor upgrades')
    if kat:found.append('WishFinder: KatSmithy found; R3 and smithy pins stay on decorations and upgrades')
    assert startup_logs==((['WishFinder '+VERSION+' loaded']+found) if log_level<=1 else []),startup_logs
    foreign_smithy=ENGINE+0xa00
    if (mwt or kat) and probe:
        # The smithy's own mod takes that entry: My Weapon Tree at start-up, KatSmithy when it
        # reads its ini in its first forge_onUpdate, which in Forge's order runs after ours.
        word(GAME+0x6f1ae8,0xe51ff004);word(GAME+0x6f1ae8+4,foreign_smithy)
    for offset,address in [(0x616cb0,'wl_row'),(0x6f1ae8,'wl_smithy'),(0x6fbcfc,'wl_equipment_done'),(0x6fdf14,'wl_decoration_done'),(0x7918d8,'wl_notes_fill_lobby'),(0x6793d0,'wl_notes_fill_quest'),(0x792490,'wl_notes_count_lobby'),(0x6786d0,'wl_notes_count_quest'),(0x790414,'wl_notes_page_lobby'),(0x677ee0,'wl_notes_page_quest'),(0x5bb5ac,'wl_notes_pouch'),(0x66fd7c,'wl_notes_help'),(0x79119c,'wl_notes_close_lobby'),(0x6783bc,'wl_notes_close_quest'),(0x782af8,'wl_list'),(0xbaade4,'wl_pad'),(0x70301c,'wl_upgrade'),(0x58b908,'wl_shop_list')]:
        if (mwt or kat) and address=='wl_smithy':
            # Their hook, or the game's own bytes where that mod's probe is switched off.
            expected=struct.pack('<II',0xe51ff004,foreign_smithy) if probe else native_image[offset:offset+8]
            assert bytes(u.mem_read(GAME+offset,8))==expected;continue
        assert bytes(u.mem_read(GAME+offset,8))==struct.pack('<II',0xe51ff004,MODULE+names[address])
    # Run both real ARM constructor functions. a38828 supplies the GUI owner;
    # a38bc0 writes each object's owner/resource and links the original ARC tree.
    for i in range(8):
        constructing=i;factory_index=0
        instance=DATA+0x28000+i*0x200
        call(GAME+0xa38828,instance,20)
        assert factory_index==12 and read(instance+0xdc)==roots[i]
        word(roots[i]+0x8c,3)
        if foreign:
            # Another plugin's drawable child, added first: its map slot 12 and a
            # ten-drawable cache are already published when our callback runs.
            other=FOREIGN+i*0x200;tail=read(read(parents[i]+0x68)+0x6c)
            while read(tail+0x6c):tail=read(tail+0x6c)
            word(other,VFT);word(other+0x50,FOREIGN_ID);word(other+0x54,0x2000001);word(other+0x70,parents[i])
            word(other+0x74,GUI_OWNER);word(other+0x78,GUI_RESOURCE);word(tail+0x6c,other)
            word(DATA+0x2a000+i*0x100+48,other)
    constructing=None
    # The smithy's list: instances 7..14 in a second holder, hand-built with
    # shop_menu.gui animation 25's five nodes directly under the root.
    menu_roots=[]
    word(SMITHY+0x34,MENU_SLOTS);word(MENU_SLOTS+8,MENU);word(MENU+0x24,MENU_HOLDER);word(MENU_HOLDER,VFT+0x100)
    word(MENU_HOLDER+0x298,63);word(MENU_HOLDER+0xf8,MENU_INSTANCES)
    for i in range(8):
        base=MENU_ROWS+i*0x1000;instance,objects,root,desc,cache=base,base+0x100,base+0x200,base+0x300,base+0x400
        leaves=[base+0x600+j*0x200 for j in range(4)]
        word(MENU_INSTANCES+(7+i)*4,instance);word(instance,VFT+0x800);word(instance+0x6c,GUI_OWNER);word(instance+0x70,GUI_RESOURCE)
        word(instance+0xd8,objects);word(instance+0xdc,root);word(objects,root)
        word(root,VFT+0x404);word(root+0x50,1);word(root+0x54,0x20001);word(root+0x9c,desc);word(root+0xa0,objects);word(root+0xa4,cache);word(root+0x80,cache)
        word(root+0x74,GUI_OWNER);word(root+0x78,GUI_RESOURCE);word(root+0x68,leaves[0]);word(root+0x8c,3)
        word(desc,25);half(desc+4,5);half(desc+6,4);word(desc+8,4)
        for j,(leaf,id) in enumerate(zip(leaves,[2,3,5,8])):
            word(objects+(j+1)*4,leaf);word(leaf,GAME+0x178fcc8 if False else VFT);word(leaf+0x50,id);word(leaf+0x54,0x2000001)
            word(leaf+0x70,root);word(leaf+0x74,GUI_OWNER);word(leaf+0x78,GUI_RESOURCE);word(leaf+0x6c,leaves[j+1] if j<3 else 0)
        menu_roots.append(root)
    # Storage not ready: nothing is lost, and the list loads once it is.
    tick();assert mounted==contexts==0 and disk==(None if old_root else saved)
    fs_ready=True;tick(2);assert mounted==contexts==0 and not handles
    # An r72 file at the root: copied into the folder and deleted in one commit; the second commit is the rewrite
    # that adds the settings SAVED lacks, made in the folder.
    if old_root:assert old_disk is None and saved.split(b'\n')[1] in disk and commits==2 and dirs=={'WishFinder'},(commits,dirs,old_disk,disk)
    # Root files a host copied back beside the folder: the folder's file is read, and the load deletes both root
    # files in a commit of its own; the second commit is the rewrite.
    if stale_root:assert old_disk is None and not old_cache and commits==2,(commits,old_disk,old_cache)
    if overlay:
        # One bar for both builds: the weapon table started an update before the list (no save needed),
        # so 3 x 8 of its 47 entries and 2 x 8 of the 22 quest files are read: 40 of 69.
        panel_text.clear();call(MODULE+names['forge_onImGuiFreeRender'])
        pos=drawn_windows[0];assert pos[0]=='pos' and pos[1:]==(16.0,704.0,1,0.0,1.0),drawn_windows
        assert drawn_windows[1][:2]==('begin','##wishfinder-quest-table') and drawn_windows[-1]==('end',),drawn_windows
        assert panel_text==["WishFinder is reading the game's files (40 of 69)"],panel_text
        assert abs(drawn_windows[2][1]-40/69)<1e-6,drawn_windows
        # -FLT_MIN wide: the bar fills the content width, so its right margin matches the left one.
        assert drawn_windows[2][2]==-1.1754943508222875e-38 and drawn_windows[2][3]==0.0,drawn_windows[2]
        tick();drawn_windows.clear();call(MODULE+names['forge_onImGuiFreeRender'])
        assert not drawn_windows,'nothing is drawn once the table is built'
        assert [m for m in startup_logs if m.startswith('WishFinder quest table built')]==['WishFinder quest table built: 22 quest files, 0 skipped, 3 updates'],startup_logs[-3:]
        CASES+=1;return {'case':label,'overlay':True}
    if smithy:
        for resource,records in SMITHY_TABLES:
            word(resource+0x64,len(records)//SMITHY_SIZES[resource]);word(resource+0x6c,resource+0x100);u.mem_write(resource+0x100,records)
        ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
        entry=lambda:struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
        tick(6)  # 47 table entries, 8 an update
        assert ret_of('wishfinder_weapon_step',14,6,2,ENTRY),"the table from the game's files answers before a town load"
        assert not ret_of('wishfinder_weapon_step',14,50,1,ENTRY),'a step only the loaded tables hold'
        smithy_loaded[0]=True;tick()
        assert held[0]==released[0]==len(SMITHY_RESOURCES) and not ret_of('wishfinder_weapon_step',14,50,1,ENTRY),'one read builds nothing'
        tick();assert held[0]==released[0]==2*len(SMITHY_RESOURCES)
        assert ret_of('wishfinder_weapon_step',14,50,1,ENTRY) and entry()[0]==(14<<16)|50 and entry()[1:9]==(413,1403,0,0,3,6,0,0),entry()
        assert ret_of('wishfinder_weapon_parent',14,51,1,ENTRY) and read(ENTRY)==(14<<16)|(50<<8)|1,('the derive pair names the parent',hex(read(ENTRY)))
        assert ret_of('wishfinder_armor_piece',2,7,ENTRY) and entry()[1:9]==(407,519,0,0,1,1,0,0),entry()
        assert not ret_of('wishfinder_weapon_step',14,6,2,ENTRY),'the loaded tables replace the shipped one'
        built=[m for m in startup_logs if m.startswith('WishFinder weapon table built')]
        assert built==([f"WishFinder weapon table built from the game's files: {STEPS_ROWS} rows",'WishFinder weapon table built from the loaded smithy tables: 22 rows'] if log_level<=1 else []),startup_logs[-3:]
        tick(3);assert held[0]==released[0]==2*len(SMITHY_RESOURCES),'built once, no reference kept'
        CASES+=1;return {'case':label,'smithy_tables':len(SMITHY_RESOURCES)}
    pin_children=lambda:[p for p in allocations if allocations[p]==304 and p in created]
    if mwt or kat:
        if probe:
            # WishFinder installs last, and its trampoline runs their hook before ours.
            assert hook_count==18 and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,MODULE+names['wl_smithy'])
            assert bytes(u.mem_read(ENGINE+0x800+17*16,8))==struct.pack('<II',0xe51ff004,foreign_smithy),'their hook must run first'
        else:
            # With that mod's probe off the site stays the game's, so WishFinder takes it once
            # the wait ends: three updates in it is still untouched, and the 91st installs.
            assert hook_count==17 and bytes(u.mem_read(GAME+0x6f1ae8,8))==native_image[0x6f1ae8:0x6f1ae8+8]
            tick(87);assert hook_count==17,'the site is not ours before the wait ends'
            tick(1);assert hook_count==18 and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,MODULE+names['wl_smithy'])
        # The smithy's top menu gets the fifth row under KatSmithy, none under My Weapon Tree (its own wish list).
        cursor=SMITHY+0x1f64;word(SMITHY+4,1);u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]));word(SMITHY+0x6c,0)
        call(GAME+0x54edec,cursor,4,1,0);call(MODULE+names['wl_smithy'],SMITHY)
        assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==(4 if mwt else 5),'fifth row only without My Weapon Tree'
        word(SMITHY+4,3)
        # R3 stays off the screens that mod takes. My Weapon Tree replaces weapon upgrades;
        # KatSmithy leaves the upgrade screen to the game, weapon upgrades included.
        press();sounds.clear()
        smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);assert not sounds,'weapon and armor crafting belong to that mod'
        assert (131,'Toggle Wishlist') not in extras(),'no right-stick label on that mod\'s screen'
        smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),));call(MODULE+names['wl_smithy'],SMITHY)
        smithy_row(0x001907,index=2,number=6,level=4,category=3,materials=((862,2),));call(MODULE+names['wl_smithy'],SMITHY)
        smithy_row(0x05,index=1,number=2825,level=0,category=0,materials=((341,1),));call(MODULE+names['wl_smithy'],SMITHY)
        # Decorations stay the game's screen under either mod, and R3 there is WishFinder's: the label shows.
        assert (131,'Toggle Wishlist') in extras(),'decorations stay WishFinder\'s'
        assert sounds==([1,1] if mwt else [1,1,1]),'My Weapon Tree keeps weapon upgrades, KatSmithy does not'
        press(0);tick();assert disk.count(b'entry =')==(2 if mwt else 3),disk
    if bridge:
        # The version 2 calls a smithy bridge makes. KatSmithy owns the weapon list here, so the
        # node only exists because the chained hook publishes it.
        ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
        def node_read():
            ok=ret_of('wishfinder_smithy_node',NODE)
            return bool(ok),struct.unpack('<IHHBBH4s',bytes(u.mem_read(NODE,16)))
        assert ret_of('wishfinder_api_version')==8,'the v4 node, step, parent, ownership and sound reads, v5 chain targets, v6 armor'
        # The smithy reads log nothing: their diagnostics went with the accepted build.
        assert not [m for m in startup_logs if m.startswith('WishFinder gear')],startup_logs[-4:]
        ok,fields=node_read()
        assert ok and fields[:3]==(3,7,59) and fields[3:5]==(0,0) and fields[6]==b'\0'*4,fields
        frame=fields[5]
        # The weapon-list row the bridge samples, read twice as the hook leaves it.
        smithy_row(0x03,index=1,number=6,level=2,category=14)
        call(MODULE+names['wl_smithy'],SMITHY)
        ok,fields=node_read();assert ok and fields[:6]==(3,14,6,0,0,frame+1),'the node carries no level: the game has none'
        call(MODULE+names['wl_smithy'],SMITHY)
        assert node_read()[1][5]==frame+2,'every fill counts a frame'
        tick(2);assert node_read()[0],'two updates still hand the node out'
        tick(1);assert not node_read()[0],'the third update without a fill closes the session'
        assert not [m for m in startup_logs if 'fills in that session' in m],startup_logs[-4:]
        # A weapon-list row of an unwritten number still stores the state and says the row is empty.
        smithy_row(0x03,index=2,number=0,level=0,category=14)
        call(MODULE+names['wl_smithy'],SMITHY)
        assert node_read()[1][:3]==(3,14,0),'an empty row is not a weapon'
        # Another screen, another mod's object and an unused category leave the node alone: it is
        # still the empty row from the update above, at the same frame.
        kept=node_read()[1]
        for state,vtable,category in [(0x05,0x177d988,14),(0x001907,0x177d988,14),(0x03,0x177d988,12),(0x03,0x178fcc8,14)]:
            word(SMITHY,GAME+vtable);smithy_row(state,index=1,number=6,level=2,category=category)
            call(MODULE+names['wl_smithy'],SMITHY)
            ok,fields=node_read();assert ok and fields==kept,f'state {state:08X} vtable {vtable:X} category {category}'
        word(SMITHY,GAME+0x177d988)
        # The level owned: the equipment box and the weapon in hand, never the WishFinder list.
        # The fixtures store the game's bits, which count from 0, so the player's level is one more.
        want=max([level+1 for kind,level,number in owned if kind==14 and number==6]
                 +([gear_level+1] if gear and singletons and gear_kind==14 and gear_number==6 else [0]))
        assert ret_of('wishfinder_weapon_owned',14,6)==want and ret_of('wishfinder_weapon_owned',14,7)==0
        assert ret_of('wishfinder_weapon_owned',12,6)==0 and ret_of('wishfinder_weapon_owned',22,6)==0
        # One step of the chain per entry, with the game's own materials for that level.
        def step(category,number,level):
            ok=ret_of('wishfinder_weapon_step',category,number,level,ENTRY)
            return bool(ok),struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
        if steps_ok:
            ok,entry=step(14,6,2)
            # Level 2 of the tables is row byte 1, the key the Upgrade Equipment screen reports.
            assert ok and entry[0]==(1<<30)|(1<<24)|(14<<16)|6,'a process step, keyed as an upgrade'
            assert entry[1:9]==(414,1409,0,0,3,4,0,0),entry
            assert entry[9].startswith(b"Giant's Tower"),entry[9]
            ok,entry=step(14,6,1)
            assert ok and entry[0]==(1<<30)|(14<<16)|6 and entry[1:9]==(413,1403,1409,1412,3,6,4,2),(entry,'a derive the create file does not price')
            ok,entry=step(20,12,3)
            assert ok and entry[0]==(1<<30)|(2<<24)|(20<<16)|12 and entry[1:9]==(602,710,0,0,1,3,0,0),entry
            # A step made on the upgrade screen reports kind 1 and still leaves the list.
            ok,entry=step(14,6,2);assert ok
            assert ret_of('wishfinder_add',ENTRY);tick()
            assert ret_of('wishfinder_search',0,(1<<30)|(1<<24)|(14<<16)|6),'the step is listed'
            # The kind 0 twin of the same row level, as a list saved by an older WishFinder holds it.
            u.mem_write(ENTRY,struct.pack('<I4H4B48s',(1<<24)|(14<<16)|6,*(entry[1:9]),entry[9]))
            assert ret_of('wishfinder_add',ENTRY);tick()
            assert ret_of('wishfinder_search',0,(1<<24)|(14<<16)|6),'the twin is listed'
            smithy_row(0x07,index=1,number=6,level=1,category=14,selected=1)
            call(MODULE+names['wl_equipment_done'],SMITHY);tick()
            assert not ret_of('wishfinder_search',0,(1<<30)|(1<<24)|(14<<16)|6),'an upgrade clears the kind 1 step'
            assert not ret_of('wishfinder_search',0,(1<<24)|(14<<16)|6),'and its kind 0 twin'
            assert not [m for m in startup_logs if 'finish key' in m],startup_logs[-3:]
        else:
            # No table: one line says what went wrong, and no step reads until a town load.
            tick(30)
            assert sum("the game's smithy tables are not in its files" in m for m in startup_logs)==1,startup_logs[-3:]
        # The weapon a level-1 step derives from, and its absence for a craft the list prices.
        def parent(category,number,level):
            ok=ret_of('wishfinder_weapon_parent',category,number,level,ENTRY)
            return bool(ok),(struct.unpack('<I',bytes(u.mem_read(ENTRY,4)))[0] if ok else None)
        if steps_ok:
            assert parent(14,6,1)==(True,(14<<16)|(1<<8)|3),'the weapon its level-1 step derives from'
            assert parent(14,6,2)==(False,None),'an upgrade continues from the level below'
            assert parent(14,7,1)==(False,None),'a step the list crafts on its own'
            assert parent(14,8,1)==(False,None),'a number the fixture gives no row for'
            # A chain target: 14/6 level 2 needs its own level 1, and the parent 14/1 up to level 3.
            target,own_step,parent_step=(1<<30)|(1<<24)|(14<<16)|6,(1<<30)|(14<<16)|6,(2<<24)|(14<<16)|1
            pack=lambda key:struct.pack('<I4H4B48s',key,413,0,0,0,3,0,0,0,b'Step')
            for key in (own_step,parent_step):
                u.mem_write(ENTRY,pack(key));assert ret_of('wishfinder_add',ENTRY)
            u.mem_write(ENTRY,pack(target));assert ret_of('wishfinder_target',ENTRY);tick()
            assert ret_of('wishfinder_protected',own_step) and ret_of('wishfinder_protected',parent_step)
            assert not ret_of('wishfinder_protected',target) and not ret_of('wishfinder_protected',0x12345678)
            assert f'target = {target:08X}'.encode() in disk,disk
            panel_text.clear();call(MODULE+names['forge_onImGuiRender']);joined='\n'.join(panel_text)
            assert 'Upgrade: Step lv2 (chain)' in joined and 'Upgrade: Step lv1 (needed for Step lv2)' in joined,joined
            assert ret_of('wishfinder_remove',own_step);tick()
            assert ret_of('wishfinder_search',0,own_step),'a step its target needs stays'
            # R3 on the Upgrade Equipment screen is refused the same way, with the deny tone.
            press();sounds.clear()
            smithy_row(0x001907,index=1,number=6,level=0,category=14,materials=((413,3),))
            call(MODULE+names['wl_smithy'],SMITHY);press(0);tick()
            assert sounds==[3] and ret_of('wishfinder_search',0,own_step),sounds
            # Removing the target takes its whole chain.
            assert ret_of('wishfinder_remove',target);tick()
            assert not any(ret_of('wishfinder_search',0,k) for k in (target,own_step,parent_step))
            assert b'target =' not in disk,disk
        for bad in (12,6,1),(14,6,0),(14,0,1):
            assert not ret_of('wishfinder_weapon_parent',*bad,ENTRY),'not a weapon table, no level, no number'
        for category,number,level,why in [(14,6,3,'no row for that level'),(20,6,2,'no row of that number'),
                                          (12,6,1,'not a weapon table'),(22,6,1,'not a weapon table'),
                                          (14,0,1,'a step needs a number'),(14,6,0,'a step needs a level')]:
            assert not step(category,number,level)[0],why
        assert not ret_of('wishfinder_weapon_step',14,6,2,ENTRY+1) and not ret_of('wishfinder_smithy_node',NODE+1)
        sounds.clear()
        # KatSmithy's armor page: the game's cursor sits on the piece's own row, so the node carries
        # the armor type and the entry is that row's craft, keyed as the forge's finish reports it.
        def smithy_entry():
            ok=ret_of('wishfinder_smithy_entry',ENTRY)
            return bool(ok),struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
        smithy_row(0x03,index=2,number=1172,level=0,category=1,materials=((1300,2),(1303,3),(4000,1)))
        half(SMITHY+0x5e,1172);call(MODULE+names['wl_smithy'],SMITHY)
        ok,node=node_read();assert ok and node[1:3]==(1,1172),node
        ok,armor=smithy_entry();assert ok and armor[0]==(1<<16)|1172,(ok,armor)
        assert armor[1:9]==(1300,1303,0,0,2,3,0,0),'the row\'s own materials; an item past the table is dropped'
        half(SMITHY+0x5e,1173);call(MODULE+names['wl_smithy'],SMITHY)
        assert not smithy_entry()[0],'a row that does not name the window\'s number is not the piece'
        smithy_row(0x03,index=2,number=6,level=0,category=14);half(SMITHY+0x5e,6);call(MODULE+names['wl_smithy'],SMITHY)
        assert not smithy_entry()[0],'a weapon row is a display slot, never an entry'
        assert not ret_of('wishfinder_smithy_entry',ENTRY+1)
        # Any piece of a set, from the shipped table: the chest of set 1172, keyed as its forge row is.
        if steps_ok:
            ok=ret_of('wishfinder_armor_piece',2,1172,ENTRY);piece=struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
            assert ok and piece[:9]==((2<<16)|1172,1300,1303,0,0,2,3,0,0),piece
            for bad in (1,1172),(2,1173),(6,1172),(2,0):
                assert not ret_of('wishfinder_armor_piece',*bad,ENTRY),bad
        assert not ret_of('wishfinder_armor_piece',2,1172,ENTRY+1)
        for kind in (0,1,2):assert ret_of('wishfinder_smithy_sound',kind)
        assert sounds==[1,2,3] and not ret_of('wishfinder_smithy_sound',3),sounds
        CASES+=1;return {'case':label,'bridge_api':True,'node_frames':frame+2,'owned':want,
                         'steps':3 if steps_ok else 0,'table':weapon,'gear':gear,'singletons':singletons}
    if mwt and kinsect:
        # My Weapon Tree leaves armor upgrades to WishFinder (an armor row captures) and keeps kinsect screens off.
        press();sounds.clear();smithy_row(0x001907,index=2,number=6,level=4,category=3,materials=((862,2),));call(MODULE+names['wl_smithy'],SMITHY)
        assert sounds in ([1],[2]),sounds;sounds.clear()
        word(KINSECT_DATA+0x34,7);u.mem_write(KINSECT_NAME,b'Bullshroud\0')
        smithy_row(0x001907,index=0,number=20,level=6,category=0x14);u.mem_write(SMITHY+0x4a,b'\1')
        call(MODULE+names['wl_smithy'],SMITHY);assert not sounds,sounds
        CASES+=1;return {'case':label,'mwt':True,'kinsect':'off'}
    if mwt:
        # The API: a plugin syncs its own entries, which show tagged, are searchable and never saved.
        ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
        assert ret_of('wishfinder_api_version')==8,'the version 1 calls and entry are unchanged; the node, step, parent and sound reads need 4'
        owner=struct.unpack('<I',b'MWT\0')[0];buf=DATA+0x1a0000
        def api(key,items,name):
            items=list(items)+[(0,0)]*(4-len(items))
            return struct.pack('<I4H4B48s',key,*[i for i,_ in items],*[c for _,c in items],name.encode())
        u.mem_write(buf,api(0x41000008,[(318,5),(321,5)],'Defender')+api(0x41000108,[(323,3)],'Defender'))
        assert not ret_of('wishfinder_sync',0,buf,2) and not ret_of('wishfinder_sync',owner,buf+2,2) and not ret_of('wishfinder_sync',owner,buf,65)
        assert ret_of('wishfinder_sync',owner,buf,2);tick()
        assert ret_of('wishfinder_search',owner,0x41000108) and not ret_of('wishfinder_search',0,0x41000108)
        assert disk.count(b'entry =')==2 and b'Defender' not in disk,disk
        panel_text.clear();call(MODULE+names['forge_onImGuiRender']);joined='\n'.join(panel_text)
        assert '[MWT] Upgrade: Defender' in joined and 'WishFinder (2/64)' in joined and 'Bealite' not in joined,joined
        assert ret_of('wishfinder_sync',owner,buf,0);tick();assert not ret_of('wishfinder_search',owner,0x41000108)
        # Add and remove act for the player: saved, and found under owner 0.
        assert not ret_of('wishfinder_add',buf+2)
        assert ret_of('wishfinder_add',buf);tick()
        assert ret_of('wishfinder_search',0,0x41000008) and b'entry = 41000008 318:5 321:5 0:0 0:0 | Defender' in disk,disk
        assert ret_of('wishfinder_add',buf);tick();assert disk.count(b'41000008')==1,'adding a listed key changes nothing'
        assert ret_of('wishfinder_remove',0x41000008);tick()
        assert not ret_of('wishfinder_search',0,0x41000008) and b'41000008' not in disk
        # One update carries a whole list each way, and the 65th add is refused rather than lost.
        saved=disk.count(b'entry =');room=64-saved
        for i in range(room):
            u.mem_write(buf,api(0x42000000+i,[(318,1)],'Filler'));assert ret_of('wishfinder_add',buf),i
        u.mem_write(buf,api(0x420000ff,[(318,1)],'Filler'));assert not ret_of('wishfinder_add',buf),'no room left'
        tick();assert disk.count(b'entry =')==64,disk.count(b'entry =')
        assert not ret_of('wishfinder_add',buf),'a full list refuses at once'
        assert all(ret_of('wishfinder_remove',0x42000000+i) for i in range(room));tick()
        assert disk.count(b'entry =')==saved,disk.count(b'entry =')
        CASES+=1;return {'case':label,'mwt':True,'api':True}
    if kat:
        # KatSmithy's own screens stay its own; nothing here is saved beyond the two rows.
        CASES+=1;return {'case':label,'kat':True}
    if flow=='welcome':
        # The first arrival after start-up opens the welcome window, once per launch; the ready lines wait for it.
        native=lambda n:MODULE+next(v for k,v in names.items() if k.endswith(n) and '6native' in k)
        flag=lambda n:u.mem_read(native(n),1)[0]
        word(TOWN_VT+0x360,GAME+0x28806c);word(QUEST_VT+0x360,GAME+0x3015e0)
        box.update({341:1,396:2,318:5,413:3,414:3});tick()
        # Without a rendered frame during the stay nothing opens: only the render pass can close the window.
        word(PLAYER_BASE,TOWN_VT);tick(90);assert not flag('12WELCOME_OPEN') and len(popups)==3,popups
        # A file from before the window gains its line on the next save tick, so the player can see the setting.
        assert b'[Welcome]\nshow = on\n' in disk and b'| Defender' in disk,disk
        word(PLAYER_BASE,QUEST_VT);tick();popups.clear();groups.clear();word(PLAYER_BASE,TOWN_VT);tick(10);call(MODULE+names['forge_onImGuiFreeRender'])
        tick(79);assert not flag('12WELCOME_OPEN')
        tick();assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1 and popups==[],popups
        tick(30);assert popups==[],'the popup waits for the window'
        # The game's legend icons, read once when the window opened: the four cells, untiled, in order.
        # The pictures' pieces and names, read once when the window opened: published with the atlas's pixels, every
        # texture streamed and every text table found (no log line). The cut itself is checked in core::texture.
        assets=read(native('9IMITATION'));assert assets and read(assets),'the packed atlas'
        assert 'loc/arc/quest/gq.arc' in app_reads and not [m for m in startup_logs if 'pictures go' in m or 'plain shapes' in m],startup_logs[-3:]
        if welcome_saved is None:
            # Saved once, in a commit of its own, for the next opening.
            assert welcome_disk[:4]==b'WFWI' and welcome_commits==1,(welcome_disk and welcome_disk[:4],welcome_commits)
            WELCOME_FILE=welcome_disk
        else:
            # Read back: nothing streamed or saved again.
            assert 'WishFinder welcome pictures read from the save' in startup_logs and welcome_commits==0 and welcome_disk==welcome_saved,startup_logs[-3:]
        # While blocked, the hook after sPad::move empties the nine pad records' input (66 bytes from +400 of
        # each 2896-byte record from +0x40) and leaves the rest of the object alone.
        pad=DATA+0xc00000;u.mem_write(pad,b'\xab'*0x6000)
        gadget=DATA+0xc10000;word(gadget,0xe12fff1e);saved_original=read(MODULE+names['wl_pad_original'])
        word(MODULE+names['wl_pad_original'],gadget);call(MODULE+names['wl_pad'],pad)
        for i in range(9):
            record=pad+0x40+i*2896
            assert bytes(u.mem_read(record+400,66))==bytes(66),i
            assert u.mem_read(record+399,1)==b'\xab' and u.mem_read(record+466,1)==b'\xab',i
        # Unblocked, the hook writes nothing.
        u.mem_write(pad,b'\xab'*0x6000);u.mem_write(native('13INPUT_BLOCKED'),b'\0');call(MODULE+names['wl_pad'],pad)
        assert bytes(u.mem_read(pad,0x6000))==b'\xab'*0x6000
        # A render pass that stops would leave the game without input: 60 pad updates with no frame drawn
        # close the window and end the block.
        u.mem_write(native('13INPUT_BLOCKED'),b'\1')
        for _ in range(59):call(MODULE+names['wl_pad'],pad)
        assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1
        call(MODULE+names['wl_pad'],pad);assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==0
        word(MODULE+names['wl_pad_original'],saved_original)
        # Closed: the ready lines go out on the next update.
        tick();assert len(popups)==3 and groups==[(0,3)],(popups,groups)
        # "Never show again" saves show = off with the list.
        u.mem_write(native('13WELCOME_NEVER'),b'\1');tick(3);assert b'[Welcome]\nshow = off\n' in disk and b'| Defender' in disk,disk
        # Back from a quest: the popup alone, no second window.
        word(PLAYER_BASE,QUEST_VT);tick();word(PLAYER_BASE,TOWN_VT);popups.clear();tick(90)
        assert not flag('12WELCOME_OPEN') and len(popups)==3,popups
        # Purple-lib (API version 4) takes one Village/Hub topic whose `open` asks for the window, which opens with
        # show = off once the arrival is over, on its first page, with its pictures read again.
        table=DATA+0xc20000;u.mem_write(table,struct.pack('<I7I',4,PURPLE_LIB+4,PURPLE_LIB,*[PURPLE_LIB+0x10+4*i for i in range(1,6)]))
        call(MODULE+names['purplelib_on_register'],table);call(MODULE+names['purplelib_on_register'],table)
        assert len(help_records)==1,'one topic, however often Purple-lib calls'
        size,_,category,pages,title,page,open_=struct.unpack('<7I',help_records[0])
        assert (size,category,pages)==(28,18,1) and open_,help_records
        call(title,0,0);assert text(u,u.reg_read(arm.UC_ARM_REG_R0))=='WishFinder'
        call(page,0,0,0);assert text(u,u.reg_read(arm.UC_ARM_REG_R0))=='WishFinder'
        # LLVM may suffix a static's name (`4PAGE.0.llvm.N`).
        window=lambda n:MODULE+next(v for k,v in names.items() if '7welcome'+n+'.' in k or k.endswith('7welcome'+n))
        old_assets=read(native('9IMITATION'));u.mem_write(window('4PAGE'),struct.pack('<I',3))
        call(open_,0);assert not flag('12WELCOME_OPEN'),'open only asks; the update opens it'
        for _ in range(4):call(MODULE+names['forge_onImGuiFreeRender'])
        reads=sum('welcome pictures read from the save' in m for m in startup_logs)
        tick();assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1 and not flag('13WELCOME_ASKED'),'the topic opens the window'
        assert read(window('4PAGE'))==0 and u.mem_read(window('12WAIT_RELEASE'),1)[0]==1,'a new window starts on its first page'
        tick();assets=read(native('9IMITATION'));assert assets and assets!=old_assets and read(assets),'pictures read again'
        assert log_level>1 or sum('welcome pictures read from the save' in m for m in startup_logs)==reads+1
        assert b'[Welcome]\nshow = off\n' in disk,'opening from Help leaves the setting alone'
        # The Mod Options page: ten Off/On rows named from the text file (the pin rows by the legend, fishing after
        # secret area gathering there), get and set on the published settings, the file saved when the page closes.
        assert len(option_records)==1,'one page'
        size,_,_,count,row,get,set_,closed,value_text,action=struct.unpack('<10I',option_records[0])
        assert (size,count,value_text,action)==(40,10,0,0) and row and get and set_ and closed,option_records
        out=DATA+0xc21000;rows=[];helps=[]
        for i in range(10):
            u.mem_write(out,bytes(40));call(row,0,0,i,out);assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==1,i
            name,help_,labels,label_count=struct.unpack('<4I',u.mem_read(out,16))
            assert label_count==2 and help_ and [text(u,read(labels)),text(u,read(labels+4))]==['Off','On'],i
            rows.append(text(u,name));helps.append(text(u,help_))
        assert rows[2]=='Large monster' and rows[4]=='Intruder monster','the legend without its bracket'
        assert helps[9]=='Opens the welcome window the first time you\r\narrive after loading a save.',helps[9]
        assert rows[0]=='Guaranteed quest reward' and rows[6:]==['Fishing','Secret area gathering','Ready-to-craft popup','Welcome window'],rows
        call(row,0,0,10,out);assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==0,'ten rows only'
        value=lambda i:(call(get,0,i),u.reg_read(arm.UC_ARM_REG_R0))[1]
        assert (value(2),value(8),value(9))==(1,1,0),'large monster and the popup on, the welcome window off'
        saves=commits;call(set_,0,2,0);assert value(2)==0 and not read(native('7ENABLED'))>>2&1,'applied at once'
        tick(2);assert commits==saves,'saved only when the page closes'
        call(closed,0);tick();assert b'large_monster = off' in disk and b'[Welcome]\nshow = off\n' in disk,disk
        word(PLAYER_BASE,0);press(0);CASES+=1;return {'case':label,'welcome':True}
    if flow=='notices off':
        # The popup is on by default; a list saved with `notify = off` never queues a line.
        word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick()
        word(PLAYER_BASE,TOWN_VT);tick(200);assert popups==[] and groups==[],popups
        word(PLAYER_BASE,0);press(0);CASES+=1;return {'case':label,'arrival_lines':0}
    if flow=='notices many':
        # Eight ready lines go out as one popup of six, then one of two on the next update.
        word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick()
        word(PLAYER_BASE,TOWN_VT);tick(90);assert groups==[(0,6)],groups
        tick();assert groups==[(0,6),(6,2)] and len(popups)==8,(groups,popups)
        word(PLAYER_BASE,0);press(0);CASES+=1;return {'case':label,'arrival_lines':8}
    if flow=='korean':
        # A Korean patch's English text (MHGU-Korean 1.0.5's own CommonMsg table) reads as Korean, though the session
        # byte says English: the plugin checks once, reads lang_kor.txt and words the popup with it.
        word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick(40)
        assert 'plugins/wishfinder/lang/lang_kor.txt' in app_reads,app_reads
        assert sum("the game's English text is Korean" in m for m in startup_logs)==1,startup_logs[-3:]
        word(PLAYER_BASE,TOWN_VT);tick(90)
        assert popups[1][2]=="Defender lv1</COL> 제작 준비 완료<COL FF0000FF>",popups
        word(PLAYER_BASE,0);press(0);CASES+=1;return {'case':label,'korean':True}
    if flow=='notices':
        # Arrival: nothing until the hunter has stood in the village for 90 updates, then one popup line per own entry
        # that can be made now, chain steps left out, the name and level red and the rest in the popup's colour.
        word(TOWN_VT+0x360,GAME+0x28806c);word(QUEST_VT+0x360,GAME+0x3015e0)
        box.update({341:1,396:2,318:5,413:3,414:3});tick()
        word(PLAYER_BASE,TOWN_VT);tick(89);assert popups==[],popups
        tick();want=[(0,99,"Crisis Jwl 1</COL> is ready to craft.<COL FF0000FF>",0),(0,99,"Defender lv1</COL> is ready to craft.<COL FF0000FF>",0),
                    (0,99,"Step lv2</COL> is ready to craft.<COL FF0000FF>",0)]
        assert popups==want and groups==[(0,3)],(popups,groups)
        assert not [m for m in startup_logs if 'WishFinder arrival' in m],startup_logs[-3:]
        tick(200);assert len(popups)==3,'once per arrival'
        # A move between areas (the hunter gone while the next area loads) shows nothing again.
        word(PLAYER+0x1c,0);tick(5);word(PLAYER+0x1c,PLAYER_BASE);popups.clear();tick(120);assert popups==[],'not after an area change'
        # Back from a quest, while the game still refuses requests: the lines wait and go out once it takes them.
        word(PLAYER_BASE,QUEST_VT);tick();word(PLAYER_BASE,TOWN_VT);popups.clear();popup_refuse[0]=2;tick(90);assert popups==[]
        tick();assert popups==[],'the second refusal';tick();assert popups==want,popups
        # Another language follows its own word order: French puts the name last.
        word(PLAYER_BASE,QUEST_VT);tick();u.mem_write(MEMBER+0xa5,b'\x02');word(PLAYER_BASE,TOWN_VT);popups.clear();tick(90)
        assert popups[1][2]=="</COL>Vous pouvez fabriquer : <COL FF0000FF>Defender lv1",popups
        u.mem_write(MEMBER+0xa5,b'\x00');tick(40)
        # Leaving before the game takes the lines drops them.
        word(PLAYER_BASE,QUEST_VT);tick();word(PLAYER_BASE,TOWN_VT);popups.clear();popup_refuse[0]=1000;tick(90);word(PLAYER_BASE,QUEST_VT);popup_refuse[0]=0;tick(3)
        assert popups==[],'no lines carried into a quest'
        word(PLAYER_BASE,0);press(0);CASES+=1;return {'case':label,'arrival_lines':len(want)}
    if flow=='reload':
        # A saved list comes back: pins show without any capture this session.
        row7();assert len(created)==2*7,len(created)
        press(0);CASES+=1;return {'case':label,'reloaded':True}
    if quest_build:
        # First start: the table is built from the game's files and saved beside the save.
        assert not directories and not handles and mounted==contexts==0
        saved_table=saved_quests(files,QUEST_EXPECTED)
        if free_space>=len(saved_table)+(1<<20):
            assert cache_disk==saved_table and cache_commits==1,(cache_disk and cache_disk[:24],cache_commits)
        else:
            assert cache_disk is None and cache_commits==0
            assert sum('Not enough save data space' in m for m in startup_logs)==1,startup_logs[-3:]
        built=[m for m in startup_logs if m.startswith('WishFinder quest table built')]
        assert built==(['WishFinder quest table built: 2 quest files, 0 skipped, 1 updates'] if log_level<=1 else []),startup_logs[-4:]
        assert {'loc/arc/quest.arc','loc/arc/result.arc','loc/arc/quest/q0000207.arc','arc/enemy/em007_00.arc','loc/arc/stage/map_com/m01.arc'}<=set(app_reads)
        assert 'loc/arc/quest/vq.arc' not in app_reads,'only q*.arc are quest files'
        row7();assert created,'a quest the built table lists gets its pin'
        quest_reads=lambda:[r for r in app_reads if r.startswith(('loc/arc/quest','arc/enemy/','loc/arc/stage/'))]
        reads=len(quest_reads());tick(3);assert len(quest_reads())==reads,'the quest table is built once'
        CASES+=1;return {'case':label,'quest_table_built':QUEST_EXPECTED.hex()[:16]}
    if not quest_build and table_ok:
        assert 'loc/arc/quest/q0000101.arc' not in app_reads,'a matching saved table is used as is'
    if table_ok is not True:
        press();smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);tick(2);row7()
        assert not created and not [p for p in states if read(p+0x50) in (SHADOW_ID,PIN_ID)]
        assert sum('quest pins are off' in m or 'fishing table' in m for m in startup_logs)<=1,startup_logs[-3:]
        CASES+=1;return {'case':label,'pins_off':True}
    # Capture refuses everything but a pressed R3 on a list row of the smithy.
    press(0);smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);assert not sounds
    # The guide shows the right stick's label beside the game's own Help while R3 lists the row, added once.
    # The game's wrapper lays the guide out after the add; an unchanged frame adds and lays out nothing.
    assert extras()==[(15,'Help'),(131,'Toggle Wishlist'),None,None] and len(relaid)==1,(extras(),relaid)
    call(MODULE+names['wl_smithy'],SMITHY);assert extras()==[(15,'Help'),(131,'Toggle Wishlist'),None,None] and len(relaid)==1
    press(8);call(MODULE+names['wl_smithy'],SMITHY);assert not sounds
    press();
    for state in [0x01,0x0103,0x0105,0x07,0x011907,0x1907&0xff00]:
        word(SMITHY+4,state);call(MODULE+names['wl_smithy'],SMITHY);assert not sounds,hex(state)
    # An Insect Glaive's kinsect screens (state 7, type 0x14, +0x4a 1) list nothing off the level-up list (jelly feeding).
    smithy_row(0x011907,index=0,number=20,level=6,category=0x14);u.mem_write(SMITHY+0x4a,b'\1')
    call(MODULE+names['wl_smithy'],SMITHY);assert not sounds,sounds
    u.mem_write(SMITHY+0x4a,b'\0');word(SMITHY+4,0x07)
    # Off the list (a dialog, the menu) the label goes, the game's Help stays, and the guide is laid out again once.
    assert extras()==[(15,'Help'),None,None,None] and len(relaid)==2,(extras(),relaid)
    word(SMITHY,VFT);smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);assert not sounds;word(SMITHY,GAME+0x177d988)
    smithy_row(0x03,number=0);call(MODULE+names['wl_smithy'],SMITHY);assert sounds==[3];sounds.clear()
    smithy_row(0x03,materials=());call(MODULE+names['wl_smithy'],SMITHY);assert sounds==[3];sounds.clear()
    assert calls.count('smithy-original')==13 and read(MODULE+names['wl_smithy_original'])==ENGINE+0x810
    tick();assert disk==saved,'refused captures changed the file'
    if item_count is not None:
        # A material past 1.4.0's last item (2990) is kept only while the loaded table holds it.
        smithy_row(0x03,materials=((1300,5),(3000,2),(537,5),(375,1)));call(MODULE+names['wl_smithy'],SMITHY);tick()
        kept=b" 1300:5 3000:2 537:5 375:1 | " if item_count>3000 else b" 1300:5 0:0 537:5 375:1 | "
        assert disk is not None and kept in disk,disk
        CASES+=1;return {'case':label,'item_max':(item_count or 2991)-1}
    if kinsect:
        # On the kinsect level-up list (sub-states 0x19, 0) R3 lists the kinsect: kind 3, type 0x14, its ID and
        # target level, under the kinsect's own name.
        word(KINSECT_DATA+0x34,7);u.mem_write(KINSECT_NAME,b'Bullshroud\0')
        smithy_row(0x001907,index=0,number=20,level=6,category=0x14);u.mem_write(SMITHY+0x4a,b'\1')
        call(MODULE+names['wl_smithy'],SMITHY);assert sounds==[1],sounds;tick()
        assert disk is not None and b'entry = C6140014 1300:5 1303:2 537:5 375:1 | Bullshroud\n' in disk,disk
        CASES+=1;return {'case':label,'kinsect_key':'C6140014'}
    # A real capture: sound, then saved on the next update, from the row's own fields.
    smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY)
    assert sounds==[1] and lookups==[(7,59)];sounds.clear();assert disk==saved
    tick()
    listing=b"entry = C0000000"
    assert disk is not None and b" 1300:5 1303:2 537:5 375:1 | Giant's Tower\n" in disk,disk
    assert b'[Sources]\nguaranteed = on FFC800\n' in disk
    assert b'entry = 0107003B ' in disk,disk
    written=commits;assert written==1 and mounted==contexts==0 and not handles
    tick(3);assert commits==written,'an unchanged list was written again'
    # Pins: one colour per best source on the quest, nothing on the two empty rows.
    press(0);row7()
    if fail_at:
        # One texture fails: its row stays as it was with nothing leaked, the other
        # rows carry on, and the next row update repairs it with no duplicates.
        assert read(roots[0]+0xa4)==original_caches[0]
        assert bytes(u.mem_read(DATA+0x2a000,48))==arrays[0]
        assert read(DATA+0x28000+0xd8)==DATA+0x2a000
        first=[p for p in created[:1]]
        assert all(p in freed for p in first),'the unpublished shadow leaked'
        assert read(roots[1]+0xa4)!=original_caches[1]
        row7();assert read(roots[0]+0xa4)!=original_caches[0]
        tick();assert sum('allocation or initialization failed' in m for m in startup_logs)<=1
        CASES+=1;return {'case':label,'row_repaired_next_update':True}
    if fail_object or fail_cache or fail_mapping:
        assert all(read(root+0xa4)==old for root,old in zip(roots,original_caches))
        assert all(p in freed for p in allocations),'failed preparation leaked'
        for i in range(8):
            assert bytes(u.mem_read(DATA+0x2a000+i*0x100,48))==arrays[i]
        tick();assert sum('allocation or initialization failed' in m for m in startup_logs)<=1
        pouch.clear();fail_was=(fail_object,fail_cache,fail_mapping,fail_at)
        CASES+=1;return {'case':label,'row_left_untouched':True}
    assert calls.count('row-original')==1
    # Colour and shape per row; row 5 holds an intruder and a gathering source, so it
    # shows one of them now and the other after the next second.
    PURPLE,CYAN=0xffff60b0,0xffd8c840
    expect={0:(0xff00c8ff,0),1:(0xff2080ff,0),2:(0xff4040e8,1),3:(0xff60c840,1),4:(CYAN,2),5:None,7:(0xffff8050,3)}
    turn=lambda p:{PURPLE:1,CYAN:2}[colors[p]]
    uv=lambda p:struct.unpack('<4f',u.mem_read(p+268,16))
    children={}
    for i in range(8):
        instance=DATA+0x28000+i*0x200;table=read(instance+0xd8);root=roots[i]
        nodes=(14 if i in expect else 12)+int(foreign)
        mapped=[read(table+j*4) for j in range(nodes)]
        assert mapped[:12]==[struct.unpack_from('<I',arrays[i],j*4)[0] for j in range(12)]
        kids=[p for p in mapped[12:] if read(p+0x50) in (SHADOW_ID,PIN_ID)]
        assert len(kids)==(2 if i in expect else 0),(i,len(kids))
        if i in expect:
            shadow,pin=kids;assert read(shadow+0x50)==SHADOW_ID and read(pin+0x50)==PIN_ID
            assert read(shadow+0x6c)==pin and read(pin+0x6c)==0 and read(pin+0x70)==parents[i]==read(shadow+0x70)
            color,shape=expect[i] if i!=5 else (colors[pin],turn(pin))
            assert states[shadow]==states[pin]==1 and colors[shadow]==0xff000000 and colors[pin]==color,(i,hex(colors[pin]))
            assert uv(pin)==uv(shadow)==ICONS[shape],(i,uv(pin))
            assert styles[shadow][0xa47a04]==3 and styles[pin][0xa47a04]==4
            x,y=struct.unpack('<2f',u.mem_read(pin+0x80,8));sx,sy=struct.unpack('<2f',u.mem_read(shadow+0x80,8))
            assert (x,y)==(4.,0.),'the accepted quest pin position moved'
            assert (sx-x,sy-y)==(2.,2.) and struct.unpack('<2f',u.mem_read(pin+0xb4,8))==(24.,24.)
            children[i]=(shadow,pin)
        if foreign:assert FOREIGN+i*0x200 in mapped and read(FOREIGN+i*0x200+0x50)==FOREIGN_ID
    # Repeat: no second set of children.
    count=len(created);row7();assert len(created)==count
    # One second later row 5 shows its other shape on the same children; the rest stay.
    first=turn(children[5][1]);tick();row7();assert len(created)==count
    assert turn(children[5][1])==3-first and uv(children[5][0])==uv(children[5][1])==ICONS[3-first]
    assert all(colors[children[i][1]]==expect[i][0] for i in expect if i!=5)
    tick();row7();assert turn(children[5][1])==first
    # Frames at 60 fps: the shape holds for a second's worth of updates, then moves on.
    advance[0]=FREQUENCY//60;tick(59);row7();assert turn(children[5][1])==first,'pin changed shape within a second'
    tick(2);row7();assert turn(children[5][1])==3-first;advance[0]=FREQUENCY
    # Native draw walker: shadow paints first, and both quads are the pin's shape.
    for root in roots:call(GAME+0xa494a0,root,context)
    assert len(drawn)==2*len(children),('walker',len(drawn))
    for i,(shadow,pin) in children.items():assert drawn.index(shadow)<drawn.index(pin)
    assert len(quads)==len(drawn)
    for p,quad in quads:
        f=struct.unpack('<24f',quad);words=struct.unpack('<24I',quad)
        assert [words[j]for j in [3,9,15,21]]==[colors[p]]*4
        assert [f[j]for j in [0,6,12,18]]==[0.,24.,0.,24.] and [f[j]for j in [1,7,13,19]]==[0.,0.,24.,24.]
        rect=uv(p);assert [f[j]for j in [4,10,16,22]]==[rect[0]+.5,rect[2]-.5,rect[0]+.5,rect[2]-.5]
    for p,size in allocations.items():assert bytes(u.mem_read(p+size,16))==b'\xa5'*16,('overflow',hex(p))
    # The smithy list pins exactly the row on the list, and moves with the page.
    press(0);smithy_row(0x03,index=0,number=60,level=1)
    for i in (1,2,3,4,5,6,7):smithy_row(0x03,index=i,number=100+i,level=1,materials=())
    smithy_row(0x03,index=2,number=59,level=1);u.mem_write(SMITHY+0x1f71,b'\0')
    drawn.clear();quads.clear();call(MODULE+names['wl_smithy'],SMITHY)
    menu_map=read(MENU_ROWS+2*0x1000+0xd8);shadow,pin=read(menu_map+5*4),read(menu_map+6*4)
    assert read(shadow+0x50)==SHADOW_ID and read(pin+0x50)==PIN_ID and read(shadow+0x70)==menu_roots[2]==read(pin+0x70)
    assert states[pin]==states[shadow]==1 and colors[pin]==0xff00c8ff and colors[shadow]==0xff000000
    assert struct.unpack('<2f',u.mem_read(pin+0xb4,8))==(16.,21.) and struct.unpack('<2f',u.mem_read(pin+0x80,8))==(-8.,-4.)
    assert struct.unpack('<2f',u.mem_read(shadow+0x80,8))==(-6.5,-2.5)
    assert all(read(MENU_ROWS+i*0x1000+0xd8)==MENU_ROWS+i*0x1000+0x100 for i in range(8) if i!=2),'unlisted rows changed'
    made=len(created);call(MODULE+names['wl_smithy'],SMITHY);assert len(created)==made,'duplicate smithy pin'
    call(GAME+0xa494a0,menu_roots[2],context);assert drawn==[shadow,pin],drawn
    smithy_row(0x03,index=2,number=61,level=1);smithy_row(0x03,index=0,number=59,level=1);u.mem_write(SMITHY+0x1f71,b'\0')
    call(MODULE+names['wl_smithy'],SMITHY);assert states[pin]==0==states[shadow]
    row0=read(MENU_ROWS+0xd8);assert states[read(row0+6*4)]==1
    word(SMITHY+4,0x01);[call(MODULE+names['wl_smithy'],SMITHY) for _ in range(2)];assert states[read(row0+6*4)]==0,'pin on a non-list screen'
    smithy_row(0x03,index=0,number=60,level=1);press(0)
    drawn.clear();quads.clear();pouch.clear()
    # Enough material hides the pin on the next refresh, and reuses the children.
    pouch.update({1300:2});box.update({1300:3})
    count=len(created)
    tick();row7()
    assert states[children[0][1]]==0 and states[children[0][0]]==0 and states[children[1][1]]==0,'owned materials left a pin'
    assert states[children[2][1]]==1 and len(created)==count
    # Toggling a source off moves the quest to its next source, or hides it.
    toggle_off=2;call(MODULE+names['forge_onImGuiRender']);toggle_off=None
    assert read(MODULE+names['wl_row_original'])==ENGINE+0x800
    save_clicked=True;call(MODULE+names['forge_onImGuiRender']);save_clicked=False
    tick();assert b'large_monster = off E84040\n' in disk,disk
    row7();assert states[children[2][1]]==0,'a disabled source still shows'
    assert tree_balance==0
    # Panel lists the entry and materials with their counts from the row hook.
    panel_text.clear();call(MODULE+names['forge_onImGuiRender'])
    joined='\n'.join(panel_text)
    assert "Craft: Giant's Tower" in joined and 'WishFinder (1/64)' in joined and 'Crisis Jwl 1: 5 / 5' in joined,joined
    # The smithy's top menu (state 1): the game set four rows with its own cursor setter and four labels; WishFinder
    # adds the fifth after the update, keeps the row, replaces the help line on it once, and answers A there.
    cursor=SMITHY+0x1f64;word(SMITHY+4,1);u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]));word(SMITHY+0x6c,0)
    for i in range(4):word(SMITHY+0x2d18+i*8,1);word(SMITHY+0x2d1c+i*8,DATA+0x2fe000)
    word(SMITHY+0x2d38,0);word(SMITHY+0x2d3c,0)
    call(GAME+0x54edec,cursor,4,1,0);u.mem_write(cursor+0xd,b'\2')
    help_lines.clear();sounds.clear();call(MODULE+names['wl_smithy'],SMITHY)
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5 and read(cursor+0xe)&255==5 and read(cursor+0xd)&255==2,'five rows, row kept'
    assert read(SMITHY+0x2d38)==1 and text(u,read(SMITHY+0x2d3c))=='Wishlist' and not help_lines and not sounds
    u.mem_write(cursor+0xd,b'\4');call(MODULE+names['wl_smithy'],SMITHY);call(MODULE+names['wl_smithy'],SMITHY)
    assert help_lines==['Craft the equipment and decorations on your wishlist.'],help_lines
    # A there opens WishFinder's page on the smithy's list screen, in a state of its own (one entry listed here).
    u.mem_write(GAME+0x165000c,native_image[0x165000c:0x165000c+24])
    word(GAME+0x1885b58,GEAR)
    word(CRAFT_RECORD,CRAFT_VFT);word(CRAFT_VFT+0x18,GAME+0x10b0);half(CRAFT_RECORD+4,2)
    # The box holds the entry (type 7 number 59, shown level 2) twice, plus level 1 and another number: the card
    # counts the two (record level bits count from 0).
    box_test=[(7,1,59),(7,1,59),(7,0,59),(7,1,58)]
    for i,(kind,level,number) in enumerate(box_test,1990):half(EQUIP_BOX+0x1c+i*44+4,kind|(level<<5));half(EQUIP_BOX+0x1c+i*44+6,number)
    # A game list left the card off (header flags bit 3, other bits kept).
    u.mem_write(SMITHY+0x2d5c,b'\x0d')
    word(SMITHY+0x6c,0x2000);u.mem_write(SMITHY+0x4c,b'\4');screen.clear();call(MODULE+names['wl_smithy'],SMITHY)
    assert read(SMITHY+4)==0x57 and sounds==[1],(hex(read(SMITHY+4)),sounds)
    assert screen[:9]==[('hide',0),('hide',1),('hide',4),('hide',7),('hide',11),('show',3),('show',2),('show',5),('show',10)],screen
    assert screen[9:]==['records',('hide',20),('show',5),'materials',('cursor-reset',0x1f88,0),('preview',0)] and guides[-1]==(2,0x21),(screen,guides[-1:])
    assert u.mem_read(SMITHY+0x2d5c,1)==b'\x05','the selection turns the card back on'
    assert u.mem_read(SMITHY+0x2d52,1)==b'\x01','every entry on the helm and weapon card'
    assert struct.unpack('<H',u.mem_read(SMITHY+0x2d56,2))[0]==2,u.mem_read(SMITHY+0x2d50,8).hex()
    for i in range(1990,1994):half(EQUIP_BOX+0x1c+i*44+4,0);half(EQUIP_BOX+0x1c+i*44+6,0)
    # A weapon craft above level 0 costs twice +0x158 at its level (700 here), in the row block and the display record.
    assert read(SMITHY+0x28d4+0x10)==1400 and read(SMITHY+0x2d60+8)==1400,(read(SMITHY+0x28d4+0x10),read(SMITHY+0x2d60+8),prices)
    # The detail panels' arrows show L and R (mode 1), and their page cursor reads L and R (mode 5) with the
    # page count of the weapon's gear entry.
    panel=SMITHY+0x1f88
    assert arrows==[(5,1),(6,1)] and struct.unpack('<H',u.mem_read(panel+0x14,2))[0]==2 and read(panel+0x18)==5,(arrows,u.mem_read(panel,0x24).hex())
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==1 and read(cursor+0xe)&255==8 and read(cursor+0xd)&255==0
    # Row 0 is the entry: the craft key's number and level, its type for the header, the preview and the materials,
    # and its display record (weapon icon from the game's table, rarity colour, the page's name). Row 1 is empty.
    assert struct.unpack('<HH',u.mem_read(SMITHY+0x28d4,4))[1]==59 and struct.unpack('<H',u.mem_read(SMITHY+0x5c,2))[0]==7
    assert struct.unpack('<H',u.mem_read(SMITHY+0x28d4+0x30,2))[0]==0x10
    assert struct.unpack('<H',u.mem_read(SMITHY+0x2d64,2))[0]==55 and read(SMITHY+0x2d60)>>24==0xff
    assert text(u,read(SMITHY+0x2d70)).startswith("[C] Giant's Tower") and read(SMITHY+0x2d70)==read(SMITHY+0x2d74)
    assert help_lines[-1].startswith('The equipment and decorations you want to craft.'),help_lines
    # The game's list code does not run on it: the update leaves the state and WishFinder's rows alone.
    word(SMITHY+0x6c,0);screen.clear();call(MODULE+names['wl_smithy'],SMITHY);assert read(SMITHY+4)==0x57 and not screen
    # With the list still, L and R page the detail panel, and the preview follows, as on the game's lists.
    word(SMITHY+0x70,0x400);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x70,0)
    assert panel_pages==[1] and screen==[('preview',0)] and read(SMITHY+0x1f88+0x18)==5,(panel_pages,screen);screen.clear()
    # The row is the Forge list's own (record 0 scored and filled by the game). A asks the list's confirm with its
    # price; Yes checks the scraps and crafts that row with no value picks, and the help line comes back.
    assert 'fill' in crafting;crafting.clear();sounds.clear()
    word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY)
    assert crafting==[('dialog',0x44,0,1,1400)] and sounds==[1] and read(SMITHY+4)&0xff00==0x100,(crafting,sounds,hex(read(SMITHY+4)))
    crafting.clear();help_lines.clear();call(MODULE+names['wl_smithy'],SMITHY)
    assert crafting[:2]==[('craft',0,0),('sound',0x75)] and read(SMITHY+4)&0xff00==0,(crafting,hex(read(SMITHY+4)))
    assert help_lines and all(h.startswith('The equipment and decorations you want to craft.') for h in help_lines),help_lines
    # A row the game scored short (8, a material) is refused with the deny tone and no dialog.
    half(SMITHY+0x28d4,8);sounds.clear();word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY)
    assert sounds==[3] and not any(c[0]=='dialog' for c in crafting if isinstance(c,tuple)) and read(SMITHY+4)&0xff00==0,(sounds,crafting)
    half(SMITHY+0x28d4,0)
    word(SMITHY+0x6c,0);crafting.clear();screen.clear()
    # The shop list's update (every shop's list object; its +0x50 is the header block, smithy +0x2d50): on the page
    # its header reads the wishlist's name.
    shop_list=DATA+0x2fc000;word(shop_list+0x50,SMITHY+0x2d50);calls.clear();list_panes.clear()
    call(MODULE+names['wl_shop_list'],shop_list)
    assert calls==['list-original'] and list_panes==[(shop_list,5,1,'Wishlist')],(calls,list_panes)
    # B goes back to the top menu, cursor on the fifth row, through the game's own screen switch.
    sounds.clear();word(SMITHY+0x6c,0x4000);call(MODULE+names['wl_smithy'],SMITHY)
    assert read(SMITHY+4)==1 and screen==['menu-screen'] and sounds==[2] and guides[-1]==(2,0x21),(read(SMITHY+4),screen,sounds)
    # Off the page the list is the game's own again.
    list_panes.clear();call(MODULE+names['wl_shop_list'],shop_list);call(MODULE+names['wl_shop_list'],shop_list)
    assert list_panes==[],list_panes
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5 and read(cursor+0xd)&255==4 and read(SMITHY+0x4c)&255==4
    assert help_lines[-1]=='Craft the equipment and decorations on your wishlist.',help_lines[-1:]
    # Back from a submenu the game sets four rows again: the fifth comes back. A submenu's labels are left alone.
    call(GAME+0x54edec,cursor,4,1,0);word(SMITHY+0x6c,0);call(MODULE+names['wl_smithy'],SMITHY)
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5
    u.mem_write(SMITHY+0x2d14,bytes([8,0,1,0]));call(GAME+0x54edec,cursor,4,1,0);call(MODULE+names['wl_smithy'],SMITHY)
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==4,'a submenu keeps its rows'
    word(SMITHY+4,3);u.mem_write(SMITHY+0x4c,b'\0');sounds.clear();help_lines.clear()
    # A craft capture of the level 1 row, keyed kind 0 at row byte 0, and an upgrade-screen
    # capture of the next row level, which shows its kind and the level its key names (the row
    # byte, shown one higher).
    press();smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick()
    press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick()
    panel_text.clear();call(MODULE+names['forge_onImGuiRender'])
    assert "Craft: Giant's Tower lv1" in '\n'.join(panel_text),panel_text
    assert "Upgrade: Giant's Tower lv2" in '\n'.join(panel_text) and 'WishFinder (3/64)' in '\n'.join(panel_text),panel_text
    # The upgrade made at that row level clears the capture and the craft twin of the same level;
    # the level 1 craft entry stays.
    smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
    assert b'entry = 4107003B ' not in disk and b'entry = 0107003B ' not in disk and b'entry = 0007003B ' in disk,disk
    # KatSmithy's tree upgrades through the game's upgrade with the Forge list up and the cursor on the
    # listed lv1 craft row. The box record names the upgrade to lv2: that entry goes, the craft stays.
    press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
    assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
    smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1)
    u.mem_write(SMITHY+0x20bc,bytes([3,1,8,2]));half(SMITHY+0x20c0,5);u.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',7,59))
    upgrade_to.append((7|1<<5,59));box_indexes.clear();call(MODULE+names['wl_upgrade'],SMITHY);tick()
    assert box_indexes==[5*8*2+8*1+3] and calls[-2:]==['upgrade-original','equipment-original'],(box_indexes,calls[-2:])
    assert b'entry = 4107003B ' not in disk and b'entry = 0007003B ' in disk,disk
    # An upgrade that leaves the record as it was finishes nothing.
    press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
    smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1);call(MODULE+names['wl_upgrade'],SMITHY);tick()
    assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
    press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
    assert b'entry = 4107003B ' not in disk,disk
    # R3 on a listed row removes it, with the cancel sound.
    press();smithy_row(0x03,index=1,number=59,level=0,selected=1);sounds.clear();call(MODULE+names['wl_smithy'],SMITHY);assert sounds==[2];tick()
    assert b'entry =' not in disk,disk;press(0)
    # Each list screen captures under its own kind, and finishing removes only its own.
    press();smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);tick()
    smithy_row(0x05,index=1,number=2825,level=0,category=0,materials=((341,1),(396,2)));call(MODULE+names['wl_smithy'],SMITHY);tick()
    # Five name lookups, three more from the KatSmithy upgrade case's three R3 presses, and the smithy page's rarity on
    # opening and after its craft (its price is the game's row, not a lookup).
    assert lookups.count((7,59))==10 and sounds[-1]==1,(lookups.count((7,59)),sounds[-3:])
    smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),(856,4),(864,1)));call(MODULE+names['wl_smithy'],SMITHY);tick()
    press(0)
    assert b'entry = 0107003B ' in disk and b'entry = 80000B09 ' in disk and b'entry = 44120006 ' in disk,disk
    assert b'| Crisis Jwl 1\n' in disk
    # Hunter's Notes, in the village menu and the in-quest one: the seventh row, its cursor, and its page on the
    # game's own Item Pouch screen with the list's three entries and their materials.
    ROWS_AT=MENU+0x800;HELP_AT=MENU+0x900;CURSOR=MENU+0x220+0xc
    rows=[read(GAME+0x1770bb0+i*4) for i in range(8)]
    # The equipment text table is loaded (the village): the next update copies the descriptions.
    word(GAME+0x1856b1c,DATA+0x2fd000);tick()
    def menu_call(symbol,*args):call(MODULE+names[symbol],MENU,*args);return u.reg_read(arm.UC_ARM_REG_R0)
    def row_text(i):return pouch_texts.get((POUCH_OBJECT,rows[i],2))
    def row_item(i):return struct.unpack('<Hh',u.mem_read(POUCH_OBJECT+0x62+i*6,4))
    for vtable,where in [(0x177e424,'lobby'),(0x177aeb8,'quest')]:
        u.mem_write(MENU,bytes(0x1000));word(MENU,GAME+vtable);word(MENU+0x4c,5);u.mem_write(POUCH_OBJECT,bytes(0x100))
        # The description window, shown as the pouch page's open leaves it, with show/hide at slots 0x18/0x1c.
        word(POUCH_OBJECT+0x9c,DESC_WINDOW);word(DESC_WINDOW,DESC_VTABLE);u.mem_write(DESC_WINDOW+0x18,b'\1')
        word(POUCH_OBJECT+0x24,POUCH_GUI);u.mem_write(POUCH_GUI+0x100,struct.pack('<8f',100,200,0,1,25,-50,0,0))
        word(DESC_VTABLE+0x18,GAME+0x1f80);word(DESC_VTABLE+0x1c,GAME+0x1f84)
        # The side menu list and its entries' enabled bytes, as the pouch open links them.
        word(POUCH_OBJECT+0xa4,SIDE_LIST);word(MENU+0x588,SIDE_ENABLED);u.mem_write(SIDE_ENABLED,bytes(8))
        word(MENU+0xb0,ROWS_AT);word(MENU+0xb4,7);word(MENU+0xc8,HELP_AT);word(MENU+0xcc,7);menu_rows[0]=6
        menu_call('wl_notes_fill_'+where)
        assert read(ROWS_AT+48)&255==1 and text(u,read(ROWS_AT+52))=='Wishlist' and read(HELP_AT+76)&255==0xff,where
        # The count hook resizes through the game's own cursor setter: rows and rows per page.
        assert menu_call('wl_notes_count_'+where,5)==1
        assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==7 and read(MENU+0xfc+0xe)&255==7,where
        # The submenu help line (level 1): the game's reader skips row 6's 0xff entry, WishFinder writes its own.
        # Index = row +0x109 + page +0x10a x per page +0x10c; row 5 on the same page is the game's.
        word(MENU+0x48,1);half(MENU+0x10c,7);u.mem_write(MENU+0x109,b'\5\0');help_lines.clear();menu_call('wl_notes_help')
        assert help_lines==[] and calls[-1]=='notes-game-help'
        u.mem_write(MENU+0x109,b'\6');menu_call('wl_notes_help');assert help_lines==['View your wishlist and the materials it needs.'],help_lines
        word(MENU+0x48,0);help_lines.clear();menu_call('wl_notes_help');assert help_lines==[];word(MENU+0x48,1)
        # Opening row 6 opens the pouch screen with the entries: equipment rows have no item, the decoration does.
        word(MENU+0x50,6);word(MENU+0x58,0);press(0);pouch_texts.clear();described.clear();box[341]=1;box[396]=2
        # The smithy's window can be made in the lobby (its class, texts and factory are there), not in a quest.
        name=DATA+0xc22000;u.mem_write(name,b'cUIOShopCmnWindow\0');word(GAME+0x189a7d8+4,name)
        word(GAME+0x176e640+4,GAME+0x58a880);word(GAME+0x176e640+0x4c,GAME+0x58a900);u.mem_write(ITEM_RECORD+0x18,b'\x07\x05')
        word(GAME+0x1899220,MESSAGES if where=='lobby' else 0);word(GAME+0x18a1cd8,FACTORY)
        u.mem_write(name+0x20,b'rGUI\0');word(GAME+0x212619c+4,name+0x20);word(GAME+0x2126a64,RESOURCES)
        # Item 0 at +0x50, as the pouch's fill leaves it for an empty first slot: the window's draw hides it then.
        u.mem_write(DESC_WINDOW+0x50,bytes(4))
        assert menu_call('wl_notes_page_'+where)==0 and read(MENU+0x58)==1 and calls.count('pouch-open')==1
        # The open lands on an equipment row: the window gets an item, or its draw hides it.
        assert struct.unpack('<H',u.mem_read(DESC_WINDOW+0x50,2))[0]!=0 and u.mem_read(DESC_WINDOW+0x52,1)==b'\0','an equipment row keeps the window drawn'
        assert text(u,read(POUCH_OBJECT+0xb8))=='Wishlist' and 'notes-game-page' not in calls
        assert struct.unpack('<HH',u.mem_read(CURSOR+0x12,4))==(1,3) and read(CURSOR+0xe)&255==8,'one page of three'
        assert calls.count('pouch-no-confirm')==1 and calls.count('pouch-no-delivery')==1 and guides[-1]==(2,1)
        # The selected entry's own four materials, as the smithy's records: colour, icon and present, needed and
        # owned, name; shown and dirty, every UI mode allowed.
        window_shown=lambda:u.mem_read(WINDOW+0x18,1)[0]
        if where=='lobby':
            # Drawn at once (the dirty bit set, then consumed by the window's own draw); the game has its titles.
            assert calls.count('materials-made')==1 and read(WINDOW+0x20)==0xffffffff and window_shown()==1
            assert 'materials-drawn' in calls and not read(WINDOW+0x50)&1 and titles_set=={},titles_set
            assert calls.count('materials-layout')==calls.count('materials-layout-released')==1,'one reference taken and given back'
            assert layouts==['eng'],'the layout of the game\'s language folder'
            block=read(WINDOW+0x4c);records=[struct.unpack('<IHBxHHII',u.mem_read(block+4+i*20,20)) for i in range(4)]
            assert [(r[1],r[2],r[3],r[5],r[6]) for r in records]==[(7,1,n,0,ITEM_NAME) for n in (5,2,5,1)],records
            assert all(r[0]==0xff000005 for r in records) and [r[4] for r in records]==[pouch.get(i,0)+box.get(i,0) for i in (1300,1303,537,375)],records
        else:
            # A quest has no shop texts: the window is made all the same, and gets the titles copied in the lobby.
            assert calls.count('materials-made')==1 and window_shown()==1 and 'materials-drawn' in calls
            assert titles_set=={1:text(u,ITEM_NAME),2:text(u,ITEM_NAME)},titles_set
        assert help_lines[-1]=="The equipment and decorations you want to craft.\r\nGrey means you can't craft it yet."
        # The guide names the other list's button only: R for the materials here; the swapped L/R setting shows ZR.
        assert extras()==[(15,'Help'),(5,'Material'),None,None],extras()
        swapped[0]=1;menu_call('wl_notes_page_'+where);assert extras()==[(15,'Help'),(129,'Material'),None,None],extras()
        swapped[0]=0;menu_call('wl_notes_page_'+where);assert extras()==[(15,'Help'),(5,'Material'),None,None],extras()
        # White when the entry can be crafted now on its own (the decoration's 341 and 396 are in the box), grey otherwise.
        assert [read(POUCH_OBJECT+0x62+i*6+4)&255 for i in range(4)]==[0,1,0,0],[read(POUCH_OBJECT+0x62+i*6+4)&255 for i in range(4)]
        # A chain step counts the steps before it: the upgrade alone is covered (white) until it needs the craft first.
        before=MODULE+next(v for k,v in names.items() if 'KEY_BEFORE' in k)
        flag=lambda i:read(POUCH_OBJECT+0x62+i*6+4)&255
        def refill_entries():press(0x200);menu_call('wl_notes_page_'+where);press(0x100);menu_call('wl_notes_page_'+where);press(0)
        box.update({862:2,856:4,864:1});refill_entries();assert flag(2)==1,'the upgrade alone is craftable'
        word(before+2*8,1);refill_entries();assert flag(2)==0,'its earlier step is not'
        word(before+2*8,0);[box.pop(k) for k in (862,856,864)];refill_entries()
        # After the screen's draw, equipment rows show the equipment's own icon from a record: type | level << 5, number.
        icons.clear();call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
        assert icons[(POUCH_OBJECT,rows[0])]==(7|1<<5,59) and icons[(POUCH_OBJECT,rows[2])]==(18|4<<5,6),icons
        assert icons[(POUCH_OBJECT,rows[0],1,'shown')]==1 and (POUCH_OBJECT,rows[1]) not in icons and (POUCH_OBJECT,rows[3]) not in icons
        assert icons[(POUCH_OBJECT,rows[0],2,'shown')]==1 and icons[(POUCH_OBJECT,rows[2],2,'shown')]==1,'equipment names stay visible'
        assert icons[(POUCH_OBJECT,rows[1],3,'shown')]==0 and (POUCH_OBJECT,rows[0],3,'shown') not in icons,'a decoration entry shows no count'
        logged=len(startup_logs);tick()
        assert not [m for m in startup_logs if "Hunter's Notes:" in m],startup_logs[logged:]
        # In a quest the game has no equipment names (their message table is unloaded): the stored names stay.
        quest_names[0]=True;word(GAME+0x1856b1c,0);press(0x200);menu_call('wl_notes_page_'+where);press(0x100);menu_call('wl_notes_page_'+where);press(0)
        assert text(u,read(POUCH_OBJECT+0xb8))=='Wishlist' and row_text(0)=="[C] Giant's Tower lv2" and row_text(2)=="[U] Giant's Tower lv5",[row_text(i) for i in range(4)]
        pouch_texts.pop((DESC_WINDOW,0,5),None);tick();press(0x40);menu_call('wl_notes_page_'+where);press(0x10);menu_call('wl_notes_page_'+where);press(0)
        assert pouch_texts[(DESC_WINDOW,0,5)]=='A giant blade.','the copy outlives the unloaded text'
        quest_names[0]=False;word(GAME+0x1856b1c,DATA+0x2fd000)
        assert [row_item(i)[0] for i in range(4)]==[0,2825,0,0] and [row_text(i) for i in range(4)]==['[C] Giant\'s Tower lv2','[C] Crisis Jwl 1','[U] Giant\'s Tower lv5',''],[row_text(i) for i in range(4)]
        # An equipment row's description: its icon, stored rarity and the description copied while the text was loaded.
        assert pouch_texts[(DESC_WINDOW,0,5)]=='A giant blade.' and rarities[(DESC_WINDOW,0,6)]==5,(pouch_texts,rarities)
        assert icons[(DESC_WINDOW,0)][1]==59 and icons[(DESC_WINDOW,0,3,'shown')]==0 and icons[(DESC_WINDOW,0,4,'shown')]==0
        # Down to the decoration: the window comes back with its description.
        placed.clear();press(0x40);menu_call('wl_notes_page_'+where);assert read(CURSOR+0xd)&255==1 and described[-1]==2825 and read(DESC_WINDOW+0x18)&255==1,described
        # The window goes where the pouch's own fill puts it: GUI node 0 plus node 39, as 0x5bb938 does.
        assert placed==[(125.0,150.0,0.0,1.0)],placed
        # R switches to the materials, with what is owned and the colour rule: short is red, enough is normal.
        pouch[341]=0;box[341]=0;box[396]=5;press(0x200);sounds.clear();menu_call('wl_notes_page_'+where)
        assert text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials' and sounds==[1] and read(CURSOR+0xd)&255==0
        assert help_lines[-1].startswith('The materials your wishlist needs and how many you own.\r\n')
        assert all(read(POUCH_OBJECT+0x62+i*6+4)&255==1 for i in range(8) if row_item(i)[0]),'material rows are usable'
        items=[row_item(i) for i in range(8)];names_shown=[row_text(i) for i in range(8)]
        assert items[0][0]!=0 and all(t=='Crisis Jwl 1' for t,(item,_) in zip(names_shown,items) if item),(items,names_shown)
        assert described[-1]==items[0][0]
        press(0);pouch_colours.clear();icons.clear();drawn_before=calls.count('pouch-drawn');call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
        assert not any(len(k)==4 and k[2]==3 for k in icons),'material counts stay shown'
        assert calls.count('pouch-drawn')==drawn_before+1
        coloured={i:pouch_colours[(POUCH_OBJECT,rows[i],3)] for i in range(8) if (POUCH_OBJECT,rows[i],3) in pouch_colours}
        assert coloured and set(coloured.values())<={0x7000,0x7000+3},coloured
        for i,c in coloured.items():
            owned=pouch.get(items[i][0],0)+box.get(items[i][0],0);assert items[i][1]==owned
        # Short of 341 (need 1, own 0) is red; 396 (need 2, own 5 in the box) is normal. Turn pages to find both.
        seen={};counts_shown={}
        for _ in range(read(CURSOR+0x12)&0xffff):
            pouch_colours.clear();call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
            for i in range(8):
                if (POUCH_OBJECT,rows[i],3) in pouch_colours:
                    seen[row_item(i)[0]]=pouch_colours[(POUCH_OBJECT,rows[i],3)];counts_shown[row_item(i)[0]]=pouch_texts.get((POUCH_OBJECT,rows[i],3))
            press(0x20);menu_call('wl_notes_page_'+where);press(0)
        assert seen.get(341)==0x7000+3 and seen.get(396)==0x7000,seen
        # The count reads owned/needed: 341 own 0 of 1, 396 own 5 of 2.
        assert counts_shown.get(341)=='0/1' and counts_shown.get(396)=='5/2',counts_shown
        # R on the materials stays there, silently; L opens the entries, R the materials again.
        sounds.clear();press(0x200);menu_call('wl_notes_page_'+where);assert sounds==[] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials'
        assert window_shown()==0,'the materials list has no entry to show'
        assert extras()==[(15,'Help'),(4,'Wishlist'),None,None],'on the materials the guide offers L back to the entries'
        press(0x100);menu_call('wl_notes_page_'+where);assert sounds==[1] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist'
        assert window_shown()==1,'back on the entries the window returns'
        press(0x200);menu_call('wl_notes_page_'+where);assert sounds==[1,1] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials';press(0)
        # B gives the screen back: the game's title and blank rows, and the cancel tone.
        sounds.clear();press(0x4000);assert menu_call('wl_notes_page_'+where)==2 and sounds==[2] and calls.count('pouch-close')==1;press(0)
        assert read(POUCH_OBJECT+0xb8)==0 and all(row_item(i)==(0,0) and row_text(i)=='' for i in range(8))
        assert extras()==[(15,'Help'),None,None,None],'the L and R labels leave with the page'
        assert calls.count('materials-destroyed')==calls.count('materials-made')==1,'the window goes with the page'
        # The menu's close-all ((+), slot 0x78 at level 3) closes WishFinder's page first, then runs the game's close;
        # with the page already closed, or on another level, it only runs the game's.
        word(MENU+0x58,0);menu_call('wl_notes_page_'+where);assert read(POUCH_OBJECT+0xb8)!=0
        word(MENU+0x48,1);menu_call('wl_notes_close_'+where);assert calls.count('pouch-close')==1 and calls[-1]=='notes-game-close'
        word(MENU+0x48,3);menu_call('wl_notes_close_'+where)
        assert calls.count('pouch-close')==2 and calls[-1]=='notes-game-close' and read(POUCH_OBJECT+0xb8)==0
        assert calls.count('materials-destroyed')==calls.count('materials-made')==2,'and with the menu close'
        menu_call('wl_notes_close_'+where);assert calls.count('pouch-close')==2;word(MENU+0x48,1)
        # The real Item Pouch drawing later is left alone; a screen still titled WishFinder's (the menu closed under the
        # page) is given back on its next draw.
        pouch_colours.clear();call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT);assert pouch_colours=={}
        # Every other row is the game's page.
        word(MENU+0x50,2);assert menu_call('wl_notes_page_'+where)==0 and calls.count('notes-game-page')==1
        # The quest tutorial's two rows, and a help array too short for a seventh row, leave the menu as the game made it.
        menu_rows[0]=2;menu_call('wl_notes_fill_'+where);assert read(ROWS_AT+52)==DATA+0x2fe000
        menu_call('wl_notes_count_'+where,5);assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==2
        menu_rows[0]=6;word(MENU+0xcc,6);menu_call('wl_notes_fill_'+where);assert read(ROWS_AT+52)==DATA+0x2fe000
        word(MENU+0xfc+0x14,6);menu_call('wl_notes_count_'+where,5);assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==6
        # Another top menu is never touched.
        word(MENU+0xcc,7);word(MENU+0x4c,4);menu_call('wl_notes_fill_'+where);assert read(ROWS_AT+52)==DATA+0x2fe000
        if where=='lobby':
            # The game's language (the session's byte +0xa5, 4 German): the row, title, help and Remove follow it.
            # The text file is read on the settings tick after the language shows, about a second later.
            u.mem_write(MEMBER+0xa5,b'\x04');tick(40);assert 'plugins/wishfinder/lang/lang_ger.txt' in app_reads
            word(MENU+0x4c,5);word(MENU+0xcc,7);menu_rows[0]=6;menu_call('wl_notes_fill_'+where)
            assert text(u,read(ROWS_AT+52))=='Wunschliste'
            help_lines.clear();menu_call('wl_notes_help');assert help_lines==['Zeigt deine Wunschliste und die benötigten Materialien.'],help_lines
            word(MENU+0x50,6);word(MENU+0x58,0);press(0);side_texts.clear();menu_call('wl_notes_page_'+where)
            assert text(u,read(POUCH_OBJECT+0xb8))=='Wunschliste' and help_lines[-1].startswith('Ausrüstung und Dekorationen')
            press(A_BUTTON);menu_call('wl_notes_page_'+where);press(0x4000);menu_call('wl_notes_page_'+where)
            press(0x4000);menu_call('wl_notes_page_'+where);press(0)
            assert side_texts=={0:'Entfernen'} and read(POUCH_OBJECT+0xb8)==0,side_texts
            u.mem_write(MEMBER+0xa5,b'\x00');tick(40)
        if where=='quest':
            # A on an entry opens the side menu with one entry, Remove; A there removes it, and the page refills
            # once the list is published, the next entry moving up.
            word(MENU+0x4c,5);word(MENU+0xcc,7);menu_rows[0]=6;menu_call('wl_notes_fill_'+where)
            word(MENU+0x50,6);word(MENU+0x58,0);press(0);side.clear();side_texts.clear()
            menu_call('wl_notes_page_'+where);assert row_text(0)=="[C] Giant's Tower lv2" and row_text(1)=='[C] Crisis Jwl 1'
            sounds.clear();press(A_BUTTON);menu_call('wl_notes_page_'+where);press(0)
            assert side==[('shown',0),('count',1)] and side_texts=={0:'Remove'} and sounds==[1] and read(SIDE_ENABLED+5)&255==1,(side,side_texts)
            assert read(MENU+0x220+0x30+4)==0,'the menu cursor is active'
            assert extras()==[(15,'Help'),None,None,None],'L and R do nothing in the side menu, so their labels go'
            sounds.clear();press(A_BUTTON);menu_call('wl_notes_page_'+where);press(0)
            assert sounds==[1] and side[-1]==('hidden',0) and read(MENU+0x220+0x30+4)==2
            assert extras()==[(15,'Help'),(5,'Material'),None,None],'back with the side menu closed'
            tick();menu_call('wl_notes_page_'+where)
            assert b'entry = 0107003B ' not in disk and disk.count(b'entry =')==2 and row_text(0)=='[C] Crisis Jwl 1',(disk,row_text(0))
            # B closes the side menu without removing anything, and the page stays.
            press(A_BUTTON);menu_call('wl_notes_page_'+where);press(0x4000);sounds.clear();assert menu_call('wl_notes_page_'+where)==0
            press(0);assert sounds==[2] and side[-1]==('hidden',0) and disk.count(b'entry =')==2
            press(0x4000);menu_call('wl_notes_page_'+where);press(0)
            # Put the entry back for the tests that follow.
            press();smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
            assert b'entry = 0107003B ' in disk and disk.count(b'entry =')==3,disk
        calls[:]=[c for c in calls if c not in ('pouch-open','pouch-close','pouch-drawn','notes-game-page','pouch-no-confirm','pouch-no-delivery') and not c.startswith(('notes-','materials-'))]
    pouch.clear();box.clear();sounds.clear();press(0)
    # A craft of something unlisted, or under the wrong screen, changes nothing.
    smithy_row(0x03,index=3,number=60,selected=3);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
    assert disk.count(b'entry =')==3
    smithy_row(0x09,index=0,number=59);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
    assert disk.count(b'entry =')==3
    # Three here and earlier, and two pay steps inside the KatSmithy case's upgrades.
    assert calls.count('equipment-original')==5
    smithy_row(0x03,index=0,number=59,selected=0);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
    assert b'entry = 0107003B ' not in disk and disk.count(b'entry =')==2,disk
    smithy_row(0x07,index=2,number=6,level=4,category=18,selected=2);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
    assert disk.count(b'entry =')==1,disk
    smithy_row(0x05,index=1,number=2825,level=0,category=0,selected=1);call(MODULE+names['wl_decoration_done'],SMITHY);tick()
    assert b'entry =' not in disk and calls.count('decoration-original')==1,disk
    # Two recipes of one decoration: the recipe index at row+4 marks the second with level 1, and only
    # that row's pin, R3 and finish match it.
    recipes=DATA+0x184000+0xfa00
    word(SMITHY+0x1f18,recipes);word(recipes+0x64,3);word(recipes+0x6c,recipes+0x100);word(VFT+0xc00+0x18,GAME+0x10a0)
    for i,item in enumerate([2824,2825,2825]):word(recipes+0x100+i*20,VFT+0xc00);word(recipes+0x104+i*20,item)
    def recipe_row(index,recipe):
        smithy_row(0x05,index=index,number=2825,level=0,category=6,materials=((341,1),(396,2)),selected=index)
        half(SMITHY+0x28d4+index*0x30+4,recipe)
    press();recipe_row(2,2);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
    assert b'entry = 81060B09 ' in disk and disk.count(b'entry =')==1,disk
    recipe_row(1,1);call(MODULE+names['wl_decoration_done'],SMITHY);tick()
    assert b'entry = 81060B09 ' in disk,disk
    recipe_row(2,2);call(MODULE+names['wl_decoration_done'],SMITHY);tick()
    assert b'entry =' not in disk,disk
    # The second recipe crafted from the smithy's Wishlist page. Its row is the decoration list's: the recipe walk
    # finds recipe 2 (the item's second), scored and filled by the game. A recipe with a material never obtained gets
    # no game row, and A refuses it.
    press();recipe_row(2,2);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
    for slot,fake in ((0x1c,0x10c0),(0x20,0x10c4),(0x24,0x10c8)):word(VFT+0xc00+slot,GAME+fake)
    def open_page():
        word(SMITHY+4,1);u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]));call(GAME+0x54edec,cursor,4,1,0)
        word(SMITHY+0x6c,0);call(MODULE+names['wl_smithy'],SMITHY);u.mem_write(cursor+0xd,b'\4');u.mem_write(SMITHY+0x4c,b'\4')
        word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x6c,0)
        assert read(SMITHY+4)==0x57,hex(read(SMITHY+4))
    unseen.add(396);crafting.clear();screen.clear();open_page()
    assert not crafting and 'decoration-records' in screen,(crafting,screen)
    sounds.clear();word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x6c,0)
    assert sounds==[3] and read(SMITHY+4)&0xff00==0,(sounds,hex(read(SMITHY+4)))
    word(SMITHY+0x6c,0x4000);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x6c,0);assert read(SMITHY+4)==1
    unseen.clear();open_page()
    assert crafting==[('decoration-fill',2)] and struct.unpack('<HHH',u.mem_read(SMITHY+0x28d4,6))==(0,2825,2),(crafting,u.mem_read(SMITHY+0x28d4,8).hex())
    # A asks the list's confirm with the decoration's price; Yes runs the decoration craft at once (no scraps check,
    # no equip warnings) through WishFinder's own hook on it, which finishes the entry.
    crafting.clear();calls.clear();word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY)
    assert crafting==[('dialog',0x44,0,1,400)],crafting
    crafting.clear();call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x6c,0);tick()
    assert calls.count('decoration-original')==1 and not any(isinstance(c,tuple) and c[0]=='craft' for c in crafting),(calls,crafting)
    assert b'entry =' not in disk and read(SMITHY+4)&0xff00==0,disk
    word(SMITHY+0x6c,0x4000);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x6c,0);word(SMITHY+4,5)
    word(SMITHY+0x1f18,0)
    # Failed saves keep the session, report once, and write when storage returns.
    press();smithy_row(0x03);fs_fail='write';call(MODULE+names['wl_smithy'],SMITHY);press(0);tick(2)
    assert sum('Could not write' in m for m in startup_logs)==1,startup_logs # Disk contents after a failed write are not guaranteed.
    fs_fail='';tick();assert b'entry = 0107003B ' in disk and not handles and mounted==contexts==0
    # Empty list: every pin goes away, with the children kept for later.
    remove_clicked=True;call(MODULE+names['forge_onImGuiRender']);remove_clicked=False;tick()
    assert b'entry =' not in disk
    for _ in range(2):row7()
    assert all(states[pin]==0==states[shadow] for shadow,pin in children.values())
    # Real cleanup and destructors over the grown tree.
    for i in range(8):call(GAME+0x5456e4,0,DATA+0x28000+i*0x200)
    for i,root in enumerate(roots):
        instance=DATA+0x28000+i*0x200;table=read(instance+0xd8)
        assert table==read(root+0xa0) and bytes(u.mem_read(table,48))==arrays[i]
        call(GAME+0xa38b58,instance);assert read(instance+0xd8)==read(instance+0xdc)==0
    for i in range(8):
        instance=MENU_ROWS+i*0x1000
        if read(instance+0xd8):call(GAME+0x5456e4,0,instance);call(GAME+0xa38b58,instance)
    assert all(p in freed for p in allocations),('native cleanup leaked',[hex(p) for p in allocations if p not in freed])
    assert not handles and mounted==contexts==tree_balance==0
    CASES+=1;return {'case':label,'pins':len(expect),'native_draws':len(drawn),'ownership_cleanup':True}
IDS=[207,105,303,206,213,202,0,402]
def lists(g=(),r=(),l=(),s=(),c=(),a=(),f=(),x=()):return [set(g),set(r),set(l),set(s),set(c),set(a),set(f),set(x)]
TABLE=pack([(207,lists(g=[1300],r=[1300,1])),(105,lists(r=[1300])),(303,lists(l=[1303])),(206,lists(s=[537])),(213,lists(a=[1303])),
            (202,lists(r=[2],c=[537],a=[375])),(402,lists(f=[375]))])
# The quest table builder's inputs, under app:/nativeNX/, in the ARC 17 layout with zlib entries.
QUEST_DIRS=['loc/arc/quest','arc/enemy','loc/arc/stage/map_com']
def arc_file(entries):
    head=b'ARC\0'+struct.pack('<HH',17,len(entries))+bytes(4);offset=12+80*len(entries);table=body=b''
    for name,kind,content in entries:
        packed=zlib.compress(content)
        table+=name.encode().ljust(64,b'\0')+struct.pack('<4I',kind,len(packed),len(content)|0x40000000,offset)
        offset+=len(packed);body+=packed
    return head+table+body
# core::quest_build::CACHE_VERSION.
CACHE_VERSION=5
def fingerprint(files):
    # core::quest_build::Fingerprint, written again so the cached cases start from a saved table;
    # the build case checks the plugin writes these very bytes.
    h=0xcbf29ce484222325
    def feed(b):
        nonlocal h
        for x in b:h=((h^x)*0x100000001b3)&0xffffffffffffffff
    feed(b'WLQT'+struct.pack('<II',3,CACHE_VERSION))
    for d in QUEST_DIRS:
        listing=sorted((k.rsplit('/',1)[1],len(v)) for k,v in files.items() if k.rsplit('/',1)[0]==d)
        feed(d.encode()+struct.pack('<Q',len(listing)))
        for name,size in listing:feed(name.encode()+b'\0'+struct.pack('<Q',size))
    for list_file in ('loc/arc/quest.arc','loc/arc/result.arc'):
        feed(list_file.encode()+b'\0'+struct.pack('<Q',len(files[list_file])))
    # mhgu_de, absent here: an empty listing.
    feed(b'mhgu_de'+struct.pack('<Q',0))
    return h
def saved_quests(files,table):return b'WLQC'+struct.pack('<IQI',CACHE_VERSION,fingerprint(files),len(table))+table
def quest_arc(quest,monster,reward):
    mib=bytearray(213);mib[12:16]=struct.pack('<I',quest);mib[20]=1;mib[47]=1;mib[100:102]=struct.pack('<H',monster)
    link=bytearray(8+15*20);link[8+8*20+4:8+8*20+9]=b'rem_a'
    rem=bytearray(40);rem[8:10]=bytes([1,2]);rem[24:28]=struct.pack('<HBB',reward,1,50);rem[28:32]=bytes([0,0,0,255])
    return arc_file([('quest\\q\\data',TYPE_MIB,bytes(mib)),('quest\\q\\link',TYPE_LINK,bytes(link)),('quest\\rem\\rem_a',TYPE_REM,bytes(rem))])
def fish_list(rows):
    return arc_file([('quest\\fish',TYPE_FISH,struct.pack('<fI',1.0,len(rows))+b''.join(rows))])
HAGI=bytearray(26+80*4);HAGI[26]=10;HAGI[28:30]=struct.pack('<H',1303)
IPL=bytearray(0x24+16);IPL[0x10]=1;IPL[0x14]=8;IPL[0x24:0x2c]=struct.pack('<II',8,2);IPL[0x2c]=30;IPL[0x2e:0x30]=struct.pack('<H',537);IPL[0x30]=255
# bui_s0, one record for em007_00: a capture section of 1304, then the end.
BUI=bytearray(BUI_RECORD);BUI[0]=7;BUI[2:4]=bytes([10,1]);BUI[38:42]=struct.pack('<BBH',100,1,1304);BUI[42]=255
RESULT=arc_file([('quest\\bui\\bui_s0',TYPE_BUI,struct.pack('<fI',2.0,1)+bytes(BUI))])
FISH_ROW=bytes([1,0,0,0])+bytes(5)+b'\x05'+bytes(14)
# Loaded Smithy tables in the game's layout (DTI offsets): one resource per file ID, its count at
# +0x64 and records at [+0x6c]. Every class gets one create and one process row for number 1; table 07
# (category 14) adds number 50 crafted at level 1 and number 51 derived from 50 at its level 1.
def create(level,number,items):
    r=bytearray(44);r[4:8]=struct.pack('<HH',level,number)
    for k,(item,count) in enumerate(items):r[10+k*2:12+k*2]=struct.pack('<H',item);r[18+k]=count
    return bytes(r)
def process(number,level,items):
    r=bytearray(36);r[4:8]=struct.pack('<HH',number,level)
    for k,(item,count) in enumerate(items):r[8+k*2:10+k*2]=struct.pack('<H',item);r[16+k]=count
    return bytes(r)
def base(derive,long=False):
    r=bytearray(40);at=26 if long else 28
    for k,(level,target) in enumerate(derive):r[at+k]=level;r[at+5+k]=target
    return bytes(r)
def armor_create(numbers,items):
    r=bytearray(48);r[4:4+2*len(numbers)]=struct.pack(f'<{len(numbers)}H',*numbers)
    for k,(item,count) in enumerate(items):r[14+k*2:16+k*2]=struct.pack('<H',item);r[22+k]=count
    return bytes(r)
SMITHY_TABLES=[];SMITHY_RESOURCES={};SMITHY_SIZES={}
for i,table in enumerate([0,1,2,3,4,6,7,8,9,10,11,12,13,14]):
    rows=[create(1,1,[(100,1)])]+([create(1,50,[(413,3),(1403,6)])] if table==7 else [])
    steps=[process(1,1,[])]+([process(51,1,[(420,4)])] if table==7 else [])
    bases=[base([]),base([])]+([base([])]*48+[base([(1,51)],long=table in (4,6))] if table==7 else [])
    for file,records,size in ((0xf4a4+i,b''.join(rows),44),(0xf4b8+i,b''.join(steps),36),(0xdde4+i,b''.join(bases),40)):
        resource=DATA+0x800000+len(SMITHY_TABLES)*0x1000;SMITHY_RESOURCES[file]=resource;SMITHY_SIZES[resource]=size;SMITHY_TABLES.append((resource,records))
for p in range(5):
    resource=DATA+0x800000+len(SMITHY_TABLES)*0x1000;SMITHY_RESOURCES[0xf4b2+p]=resource;SMITHY_SIZES[resource]=48
    SMITHY_TABLES.append((resource,armor_create([1]+([7] if p==1 else []),[(519,1),(407,1)] if p==1 else [(200,2)])))
# The game's icon atlas: a 512x1024 RGBA8 rTexture whose texels hold their own coordinates, tiled in the
# Tegra block-linear layout (64-byte by 8-row GOBs, 16 to a block), written here independently of core::icons.
# At twice the base size, 1024x2048, as Modern Weapon Controls ships it: the size that failed in r62.
W,H=1024,2048
def gob_offset(x,y):
    bx=x*4;gob=((y//128)*(W*4//64)+bx//64)*16+(y%128)//8;gx,gy=bx%64,y%8
    return gob*512+(gx//32)*256+(gy//2)*64+((gx%32)//16)*32+(gy%2)*16+gx%16
ATLAS_TEXELS=bytearray(W*H*4)
for y in range(H):
    for x in range(W):
        at=gob_offset(x,y);ATLAS_TEXELS[at:at+4]=bytes((x&255,x>>8,y&255,y>>8))
ATLAS_HEAD=b'TEX\0'+bytes(4)+struct.pack('<I',1|W<<6|H<<19)+bytes([1,7])+bytes(10)
# The rest of what the welcome window's pictures read from the game: the quest counter's and the lobby's BC3 atlases
# (blank blocks), and the English text tables, string i of each reading as its table's letter and i.
def gmd(strings):
    text=b''.join(x.encode()+b'\0' for x in strings)
    head=bytearray(0x28);head[:4]=b'GMD\0';head[0x18:0x1c]=struct.pack('<I',len(strings));head[0x20:0x24]=struct.pack('<I',len(text))
    return bytes(head)+text
def bc3(w,h):return b'TEX\0'+bytes(4)+struct.pack('<I',1|w<<6|h<<19)+bytes([1,0x17])+bytes(10)+bytes(w*h)
TEXT_TABLES={'weapon13MsgData':('W',498),'itemData':('I',900),'CommonMsg':('C',198),'StartMenuMsg':('S',568)}
ICON_ARC=arc_file([('eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP',0x241f5deb,ATLAS_HEAD+bytes(ATLAS_TEXELS)),
                   ('eng\\GUI\\99_texture\\HD_questCounter_BM_NOMIP',0x241f5deb,bc3(1024,1024)),
                   ('eng\\GUI\\99_texture\\HD_lobby00_BM_NOMIP',0x241f5deb,bc3(512,512))]+
                  [(f'eng\\table\\{t}_eng',0x242bb29a,gmd([f'{c}{i}' for i in range(n)])) for t,(c,n) in TEXT_TABLES.items()])
# The same archive with MHGU-Korean 1.0.5's English CommonMsg table, Hangul in 142 of its 198 strings.
_,_korean=read_arc(input_path('korean-1.0.5/nativeNX/eng/arc/resident_eng.arc'))
KOREAN_COMMON=next(e['data'] for (name,_),e in _korean.items() if name=='eng\\table\\CommonMsg_eng')
ICON_ARC_KOREAN=arc_file([('eng\\GUI\\99_texture\\HD_cmn_icon_GSM_NOMIP',0x241f5deb,ATLAS_HEAD+bytes(ATLAS_TEXELS)),
                   ('eng\\GUI\\99_texture\\HD_questCounter_BM_NOMIP',0x241f5deb,bc3(1024,1024)),
                   ('eng\\GUI\\99_texture\\HD_lobby00_BM_NOMIP',0x241f5deb,bc3(512,512))]+
                  [(f'eng\\table\\{t}_eng',0x242bb29a,KOREAN_COMMON if t=='CommonMsg' else gmd([f'{c}{i}' for i in range(n)])) for t,(c,n) in TEXT_TABLES.items()])
QUEST_TEXT=arc_file([(f'eng\\quest\\questData\\questData_{q:07}_eng',0x242bb29a,gmd([f'Q{q}','',''])) for q in (10754,10756,10759,10760,10762,10763,10764,10765)])
ROMFS_CACHED={'loc/arc/quest.arc':fish_list([]),'loc/arc/result.arc':RESULT,'loc/arc/quest/q0000101.arc':b'not read when the save holds the table',
              'eng/arc/resident_eng.arc':ICON_ARC,'loc/arc/quest/gq.arc':QUEST_TEXT}
ROMFS_BUILD={'loc/arc/quest.arc':fish_list([FISH_ROW]),'loc/arc/result.arc':RESULT,'loc/arc/quest/q0000207.arc':quest_arc(207,7,1300),
             'loc/arc/quest/q0000105.arc':quest_arc(105,0,0),'loc/arc/quest/vq.arc':arc_file([]),
             'arc/enemy/em007_00.arc':arc_file([('em007\\hagi_s0',TYPE_HAGI,bytes(HAGI))]),
             'loc/arc/stage/map_com/m01.arc':arc_file([('m01\\m01_low',TYPE_IPL,bytes(IPL))])}
with tempfile.TemporaryDirectory() as root:
    for rel,content in ROMFS_BUILD.items():
        path=Path(root)/'nativeNX'/rel;path.parent.mkdir(parents=True,exist_ok=True);path.write_bytes(content)
    QUEST_EXPECTED=generate_quests(root)
def quest_lists(table):
    # Version 3: the 24-byte head, then {quest, offset} pairs; each record starts with its eight lists.
    count=struct.unpack_from('<I',table,8)[0];out={}
    for i in range(count):
        quest,at=struct.unpack_from('<II',table,24+i*8);found=[]
        for _ in range(8):
            n=struct.unpack_from('<H',table,at)[0];found.append(set(struct.unpack_from('<%dH'%n,table,at+2)));at+=2+n*2
        out[quest]=found
    return out
assert quest_lists(QUEST_EXPECTED)=={105:lists(a=[537],f=[375]),207:lists(g=[1300],r=[1300],l=[1303,1304],a=[537],f=[375])},'generate_quests.py reads the fixture as designed'
SAVED=b"[Sources]\nentry = 0107003B 1300:5 1303:2 537:5 375:1 | Giant's Tower\n"
# The Smithy tables in the game's files, in their file layouts: table 7 (category 14) and table 13
# (category 20) hold the rows the cases stand on, every other class one placeholder row (a class with
# none is refused). Table 7's BaseData record 1 derives into number 6 at its level 3.
def table_file(records):return struct.pack('<fI',1.0,len(records))+b''.join(records)
def create_rec(level,number,items):
    r=bytearray(38);r[0:4]=struct.pack('<HH',level,number)
    for k,(item,count) in enumerate(items):r[6+k*4:9+k*4]=struct.pack('<HB',item,count)
    return bytes(r)
def process_rec(number,level,items):
    r=bytearray(32);r[0:4]=struct.pack('<HH',number,level)
    for k,(item,count) in enumerate(items):r[4+k*3:7+k*3]=struct.pack('<HB',item,count)
    return bytes(r)
def armor_rec(numbers,items):
    r=bytearray(42);r[0:2*len(numbers)]=struct.pack(f'<{len(numbers)}H',*numbers)
    for k,(item,count) in enumerate(items):r[10+k*4:13+k*4]=struct.pack('<HB',item,count)
    return bytes(r)
SMITHY_TABLE_FILES={}
for table in (0,1,2,3,4,6,7,8,9,10,11,12,13,14):
    if table==7:
        creates=[create_rec(1,7,[(420,4)])];steps=[process_rec(6,1,[(413,3),(1403,6),(1409,4),(1412,2)]),process_rec(6,2,[(414,3),(1409,4)])]
        bases=[bytes(10),bytes([3,6])+bytes(8)]
    elif table==13:
        creates=[];steps=[process_rec(12,2,[(599,4),(409,2)]),process_rec(12,3,[(710,3),(602,1)])];bases=[bytes(10)]
    else:
        creates=[];steps=[process_rec(1,1,[(100,1)])];bases=[bytes(10)]
    SMITHY_TABLE_FILES[f'weaponCreateW{table:02d}']=('wcd',table_file(creates))
    SMITHY_TABLE_FILES[f'weaponProcessW{table:02d}']=('wpd',table_file(steps))
    SMITHY_TABLE_FILES[f'weapon{table:02d}BaseData']=(f'w{table:02d}d',table_file(bases))
for p in range(5):
    SMITHY_TABLE_FILES[f'armorCreateA0{p}']=('acrd',table_file([armor_rec([1172],[(1300,2),(1303,3)])] if p==1 else [armor_rec([1],[(200,2)])]))
SMITHY_ARCS={'arc/facility/blacksmith.arc':arc_file([('table\\'+n,0,d) for n,(_,d) in SMITHY_TABLE_FILES.items() if 'BaseData' not in n]),
             'loc/arc/resident.arc':arc_file([('table\\'+n,0,d) for n,(_,d) in SMITHY_TABLE_FILES.items() if 'BaseData' in n])}
with tempfile.TemporaryDirectory() as root:
    (Path(root)/'nativeNX/table').mkdir(parents=True)
    for n,(ext,d) in SMITHY_TABLE_FILES.items():(Path(root)/'nativeNX/table'/f'{n}.{ext}').write_bytes(d)
    STEPS=generate_weapon_path(root)
ROMFS_CACHED.update(SMITHY_ARCS);ROMFS_BUILD.update(SMITHY_ARCS)
STEPS_ROWS=sum(struct.unpack_from('<HHII',STEPS,12+16*i)[2] for i in range(struct.unpack_from('<I',STEPS,8)[0]))
NOTICES=(b"[Sources]\nentry = 80060B09 341:1 396:2 0:0 0:0 | Crisis Jwl 1\nentry = 40070008 318:5 0:0 0:0 0:0 | Defender\n"
         b"entry = 0107003B 1300:5 0:0 0:0 0:0 | Giant's Tower\nentry = 000E0006 413:3 0:0 0:0 0:0 | Step\n"
         b"entry = 410E0006 414:3 0:0 0:0 0:0 | Step\ntarget = 410E0006\n")
NOTICES_WELCOME=NOTICES
# The popup cases close the welcome window for good, as a player who ticked "Never show again".
NOTICES+=b"[Welcome]\nshow = off\n"
NOTICES_OFF=NOTICES+b"[Popup]\nnotify = off\n"
NOTICES_ON=NOTICES
NOTICES_MANY=NOTICES_ON+b"".join(b"entry = 80060B%02X 341:1 0:0 0:0 0:0 | Jwl %d\n"%(0x10+k,k) for k in range(5))
results=[test_case('capture, pins, draw order, settings, finish and cleanup'),
         test_case('arrival popups',saved=NOTICES_ON,flow='notices',log_level=1),
         test_case('a Korean patch: lang_kor.txt and its popup wording',saved=NOTICES_ON,flow='korean',log_level=1,korean=True),
         test_case('arrival popups turned off',saved=NOTICES_OFF,flow='notices off'),
         test_case('welcome window at the first arrival: input blocked, popup held, never again',saved=NOTICES_WELCOME,flow='welcome'),
         test_case('welcome window with its pictures saved: read back, not cut again',saved=NOTICES_WELCOME,flow='welcome',log_level=1,welcome_saved=WELCOME_FILE),
         test_case('arrival popups six to a popup',saved=NOTICES_MANY,flow='notices many'),
         test_case('another plugin child already on every row',foreign=True),
         test_case('a saved list shows pins with no capture',saved=SAVED,flow='reload'),
         test_case('an r72 wishfinder.ini at the save root moves into the WishFinder folder',saved=SAVED,flow='reload',old_root=True),
         test_case('a root wishfinder.ini beside the folder is deleted by the next save',saved=SAVED,flow='reload',stale_root=True),
         test_case('secondary table',primary_count=16),test_case('both tables',primary_count=20),
         test_case('first texture allocation failure leaves the row untouched',fail_object=True),
         test_case('second texture allocation failure leaves the row untouched',fail_at=2),
         test_case('cache allocation failure',fail_cache=True),test_case('map allocation failure',fail_mapping=True),
         test_case('quest files cannot be listed: capture still works and no pins',table_ok=None),
         test_case('damaged saved table and no fishing table: no pins and one log line',table_ok=False),
         test_case('first start builds the quest table from the game files and saves it',quest_build=True,saved=SAVED,log_level=1),
         test_case('first start with a full save: the table is built but not saved',quest_build=True,saved=SAVED,free_space=1<<20),
         test_case('a mod appends items: a material past 2990 is kept while the item table holds it',item_count=3055),
         test_case('the loaded smithy tables replace the shipped weapon table once two reads agree',smithy=True,log_level=1),
         test_case('a first-start build shows its progress at the bottom left, then nothing',quest_build=True,overlay=True,log_level=1),
         test_case('no item table loaded: 1.4.0 bound, a material past 2990 is dropped',item_count=0),
         test_case('a kinsect level-up is listed as the kinsect',kinsect=True),
         test_case('My Weapon Tree: kinsect screens are left alone',kinsect=True,mwt=True),
         test_case('startup log line at INFO',log_level=1),
         test_case('MHGU Definitive Edition jump over the atlas lookup: starts and pins',definitive=True,log_level=1),
         test_case('My Weapon Tree installed: late smithy hook, its screens left alone, API sync',mwt=True,log_level=1),
          test_case('KatSmithy installed: hook chained, crafting left to it, upgrades ours',kat=True,log_level=1),
          test_case('KatSmithy probe off in its ini: the smithy hook arrives after the wait',kat=True,probe=False,log_level=1),
         test_case('Kat bridge API: node, one step per entry, level owned and tones',kat=True,bridge=True,
                   owned=[(14,2,6),(14,12,6)],log_level=1),
         test_case('Kat bridge API: an empty equipment box falls back to the weapon in hand',kat=True,bridge=True,log_level=1),
         test_case('Kat bridge API: both gear packs are unreadable',kat=True,bridge=True,gear=False,owned=[(14,3,6)]),
         test_case('Kat bridge API: no equipment box is registered',kat=True,bridge=True,singletons=False),
         test_case('Kat bridge API: a smithy table missing from the game files is refused',kat=True,bridge=True,weapon='incomplete',steps_ok=False),
         test_case('Kat bridge API: no smithy archive at all',kat=True,bridge=True,weapon='missing',steps_ok=False),
         test_case('first malformed trampoline rolls back',fail_hook=1),test_case('last malformed trampoline rolls back all eleven',fail_hook=11)]
record('native-adapter.json',{'status':'PASSED','compiled_nro':True,'cases':CASES,'results':results,'native_draw_walker':True,'native_cleanup':True,'native_destructors':True,
       'gpu_commands':'doubles','runtime_test':'NOT RUN'})
print('PASS: compiled capture, pins, draw walker, cleanup and persistence:',CASES,'cases')
