# The emulator, the game image and plugin, the fixtures in memory and the helpers every part uses.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
u=unicorn.Uc(unicorn.UC_ARCH_ARM,unicorn.UC_MODE_ARM)
u.ctl_set_cpu_model(arm.UC_CPU_ARM_MAX)
u.mem_map(MODULE,((len(data)+4095)//4096+64)*4096)
u.mem_write(MODULE,data)
u.mem_map(ENGINE,4096)
u.mem_map(0x41000000,0x20000)
u.mem_map(GAME,GAME_BYTES)
# Real game code rebuilds/traverses the draw cache and destroys the owned tree.
for first,last in [(0xa494a0,0xa4964c),(0xa48668,0xa486fc),(0xa475e0,0xa47648),
                   (0xa38828,0xa38944),(0xa38bc0,0xa38e50),(0xa49b28,0xa49bac),(0xa4844c,0xa48470),(0x540c08,0x540c64),
                   (0xa4d0d8,0xa4d32c),(0xa4f60c,0xa4f840),
                   (0x54af8c,0x54b0d4),(0x3b9870,0x3b98a4),(0xa42374,0xa423cc),(0xa449c0,0xa44e0c),(0xa38b58,
                           0xa38bc0),(0xa38ffc,0xa39020),(0x5456e4,0x545930),
                   (0x54edec,
                    0x54ee64), # the game's cursor setters, which the Hunter's Notes hooks and the quest pages call
                   (0x613d8c,
                    0x613df0), # the quest detail panel's closing instance setter, which the quest page runs again
                   (0x65e8cc,0x65e938),(0x644c34,0x644d08)]: # the guide's add-entry wrapper and its slot fill
    u.mem_write(GAME+first,native_image[first:last])
# Exercise the actual texture setters too, including their dirty propagation.
u.mem_write(GAME+0xa47000,native_image[0xa47000:0xa57000])
# The wrapper's own path to the guide: its GOT word names the cell, which holds the UI manager.
u.mem_write(GAME+0x1838bd8,struct.pack('<I',GAME+0x1899458))
u.mem_write(GAME+0x1899458,struct.pack('<I',GUIDE_MANAGER))
# Four free extra entries but the first, which holds the game's own Help on the select button.
u.mem_write(GUIDE,bytes(0x2a0))
u.mem_write(GUIDE+0x228,struct.pack('<8I',15,GAME_HELP,*[0xffffffff,0]*3))
u.mem_write(GAME_HELP,b'Help\0')
# The Item Pouch screen's eight row instance ids.
u.mem_write(GAME+0x1770bb0,native_image[0x1770bb0:0x1770bd0])
# Copy every checked window, including non-hook constructor signatures first.
for raw in re.findall(r'\(\s*0x([0-9a-f]+)',(MOD/'src/signatures.rs').read_text()):
    offset=int(raw,16)
    u.mem_write(GAME+offset,native_image[offset:offset+32])
# The smithy row builder's own way to the equipment type icons.
u.mem_write(GAME+0x6f89f0,native_image[0x6f89f0:0x6f89f4])
# The boot's sEquipBox size, movw / movt, which gives the box's record count; Definitive Edition 4.0.2's
# `equip_box_patches` (module/build.py), run over the same main, writes the second pair for its 4000-record box.
u.mem_write(GAME+0x3d9270,native_image[0x3d9270:0x3d927c])
if de_box:
    u.mem_write(GAME+0x3d9270,struct.pack('<I',0xe3030828))
    u.mem_write(GAME+0x3d9278,struct.pack('<I',0xe3400007))
# The box constructor's record count and the smithy lists' offset, which umhguex beta 0.0.4 rewrites: 12800 records, and
# entries at +0x3400. Its box is mapped apart, since the usual one has no room for it.
SMITHY_LIST=SMITHY+(0x3400 if umhguex else 0xcc)
for site,patched in ((0x1413c0,0xe3a04c32),(0x6f9454,0xe2840b0d)):
    u.mem_write(GAME+site,struct.pack('<I',patched) if umhguex else native_image[site:site+4])
if umhguex:
    EQUIP_BOX=0x52000000
    u.mem_map(EQUIP_BOX,0x8a000)
# MHGU Definitive Edition 4.0.0's IPS words inside the checked windows; the atlas call is still served below.
if definitive:
    for site,at,word in [(0xb80fd0,0,0xe28ff771),(0x19443c,0,0xe28ff799),(0x6fcea8,0x14,0xe3005c1b)]:
        u.mem_write(GAME+site+at,struct.pack('<I',word))
# The MHGU SDK's Forge hooks on code WishFinder only calls: 0x56e810 sits 8 bytes into the 0x56e808 window.
if sdk:
    for site in (0x56e810,0x54f260):
        u.mem_write(GAME+site,struct.pack('<II',0xe51ff004,ENGINE+0xa40))
imports={}
next_import=ENGINE+0x300
for name,e,*_ in nro.symbols:
    if name and not e[5]:
        imports[name.decode()]=next_import
        next_import+=4
import_by_address={address:name for name,address in imports.items()}
ranges=[]
if 17 in nro.tags:
    ranges.append((nro.tags[17],nro.tags[18]))
if 23 in nro.tags:
    ranges.append((nro.tags[23],nro.tags[2]))
for start,length in ranges:
    for at in range(start,start+length,8):
        dest,info=struct.unpack_from('<II',data,at)
        kind=info&255
        sym=info>>8
        value=struct.unpack('<I',u.mem_read(MODULE+dest,4))[0]
        if kind==23:
            value+=MODULE
        elif kind in [2,21,22]:
            name,e,*_=nro.symbols[sym]
            address=MODULE+e[1] if e[5] else imports.get(name.decode(),0)
            value=(value if kind==2 else 0)+address
        else:raise AssertionError(('relocation',kind))
        u.mem_write(MODULE+dest,struct.pack('<I',value&0xffffffff))
def word(p,v):
    u.mem_write(p,struct.pack('<I',v))
def read(p):
    return struct.unpack('<I',u.mem_read(p,4))[0]
def half(p,v):
    u.mem_write(p,struct.pack('<H',v))
word(CONTROLLER+0x54,UI)
word(UI+0x24,HOLDER)
word(HOLDER,VFT+0x100)
word(VFT+0x1ac,GAME+0x1010)
word(HOLDER+0x298,primary_count)
word(HOLDER+0xf8,INSTANCE_ARRAY)
word(HOLDER+0x294,INSTANCE_ARRAY+0x400)
# The real DTI exposes three virtual slots. +0x0c is deliberately null:
# earlier fixtures invented a placement-constructor slot that MHGU lacks.
for offset in range(0,20,4):
    target=struct.unpack_from('<I',native_image,0x178ff90+offset)[0]
    word(VFT+0x200+offset,GAME+target if target else 0)
assert read(VFT+0x20c)==0
word(ROOT_DTI+4,1)
word(DTI+4,2)
word(MESSAGE_DTI+4,4)
word(MESSAGE_DTI+24,352//4)
word(MESSAGE_DTI+28,TITLE_CRC)
word(MESSAGE_DTI,VFT+0xa00)
word(VFT+0xa08,GAME+0x1064)
# Keep both real class identities available. Selecting the Text subclass for
# this Message resource must fail; it must never make the fixture pass.
word(UNUSED_TEXT_DTI+24,384//4)
word(UNUSED_TEXT_DTI+28,0x313f6cc4)
word(GAME+0x183f0b0,MESSAGE_DTI) # Real Message getDTI's GOT input.
word(VFT+0x914,GAME+0xa56ab8)
word(VFT+0x904,GAME+0x1040)
word(VFT+0x950,GAME+0x1060)
word(VFT+0x970,GAME+0xa554d0)
for offset,target in [(0x38,0x1050),(0x3c,0x1054),(0x40,0x1058)]:
    word(VFT+0x900+offset,GAME+target)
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
word(DATA+0xf0100,0xffffffff)
word(DATA+0xf0200,DATA+0xf0300)
# Cleanup recognizes animation instances and visits map entries up to the
# live tree count. Match its class/constant GOT inputs without replacing code.
word(ANIM_DTI+28,0x1daa79db)
word(NULL_DTI+4,3)
word(NULL_DTI+28,3)
for got,target in [(0x183ef78,ANIM_DTI),(0x183ef50,ANIM_DTI),
                   (0x183f088,DATA+0xf0400),(0x183ef80,ROOT_DTI),
                   (0x183f08c,ROOT_DTI),(0x183ef9c,DTI),(0x183f090,ROOT_DTI),
                   (0x18422b4,MAP_DTI)]:word(GAME+got,target)
word(DATA+0xf0400,1)
word(MAP_ALLOCATOR,VFT+0x700)
word(VFT+0x71c,GAME+0x1070)
word(VFT+0x734,GAME+0x1074)
word(VFT+0x814,GAME+0x1080)
word(VFT+0x404+4,GAME+0xa48668)
word(VFT+0x50,GAME+0xa4fc68)
word(VFT+0x208,GAME+0x1064)
word(VFT+0x31c,GAME+0x1038)
word(VFT+0x404+0x54,GAME+0x1060)
word(GUI_RESOURCE+0x64,GUI_HEADER)
word(GUI_HEADER+0xac,OBJECT_TABLE)
for j,record_bytes in enumerate(row_objects):
    u.mem_write(OBJECT_TABLE+(30+j)*36,record_bytes)
    word(OBJECT_TABLE+(30+j)*36+0x14,MESSAGE_DTI if j==4 else DTI)
    word(OBJECT_TABLE+(30+j)*36+0x20,0)
word(DTI,VFT+0x200)
word(DTI+24,304//4)
word(DTI+28,0x1b6313a3)
word(ROOT_DTI+24,176//4)
word(ALLOCATOR,VFT+0x300)
word(VFT+0x320,GAME+0x1030)
word(VFT+0x334,GAME+0x1034)
word(VFT+0x514,GAME+0x1084)
word(VFT+0x14,GAME+0x1000)
word(VFT+0x404+0x14,GAME+0x1014)
word(VFT+0x404+0x58,GAME+0x540c08)
word(VFT+0x404+0x5c,GAME+0x540c38)
word(VFT+4,GAME+0x1040)
word(VFT+0x504,GAME+0xa475e0)
for offset,target in [(0x38,0x1050),(0x3c,0x1054),(0x40,0x1058)]:
    word(VFT+offset,GAME+target)
roots=[]
parents=[]
arrays=[]
original_caches=[]
for i in range(8):
    instance=DATA+0x28000+i*0x200
    objects=DATA+0x2a000+i*0x100
    root=DATA+0x2c000+i*0x200
    parent=DATA+0x2e000+i*0x200
    desc=DATA+0x60000+i*0x40
    cache=DATA+0x40000+i*0x400
    index=16+i
    entry=INSTANCE_ARRAY+index*4 if index<primary_count else INSTANCE_ARRAY+0x400+(index-primary_count)*4
    word(entry,instance)
    word(instance,VFT+0x800)
    word(instance+0x6c,GUI_OWNER)
    word(instance+0x70,GUI_RESOURCE)
    word(instance+0xd0,0xffffffff)
    word(instance+0xd4,0xffffffff)
    word(objects,root)
    word(objects+4,parent)
    word(root,VFT+0x404)
    word(root+0x50,1)
    word(parent,VFT+0x500)
    word(parent+0x50,14)
    word(parent+0x54,1)
    word(desc,20)
    half(desc+4,12)
    half(desc+6,15)
    word(desc+8,9)
    word(desc+12,30)
    word(root+0x9c,desc)
    word(root+0xa0,objects)
    word(root+0xa4,cache)
    word(root+0x80,cache)
    leaves=[DATA+0x70000+i*0x2000+j*0x200 for j in range(10)]
    for j,leaf in enumerate(leaves):
        word(objects+(j+2)*4,leaf)
        word(leaf,VFT)
        # Nine original drawable leaves and one non-drawing ticket container.
        word(leaf+0x54,1 if j==7 else 0x2000001)
        word(leaf+0x6c,0)
        if j==2:
            word(leaf,VFT+0x900)
            u.mem_write(leaf+0x80,struct.pack("<2f",62.,9.))
            u.mem_write(leaf+0xc8,struct.pack("<2f",355.,38.))
    roots.append(root)
    parents.append(parent)
    arrays.append(bytes(u.mem_read(objects,48)))
    original_caches.append(cache)
word(ATLAS,21)
word(ATLAS+12,ATLAS_SIZE[21])
word(ATLAS+0x28,DATA+0x64000)
u.reg_write(arm.UC_ARM_REG_C1_C0_2,0xf00000)
u.reg_write(arm.UC_ARM_REG_FPEXC,0x40000000)
clock=[5*FREQUENCY]
advance=[FREQUENCY]
tls_value=0
# Game functions one flow answers by hand: address -> its answer from r0..r3.
doubles={}
states={}
colors={}
calls=[]
parent_return=0
parent_sp=0
heap=DATA+0xa0000
constructing=None
factory_index=0
continuations={}
screen=[]
upgrade_to=[]
box_indexes=[]
menu_rows=[6]
pouch_texts={}
pouch_colours={}
described=[]
help_lines=[]
# What the smithy's top panel body drew: its rows' {flags, text} from the table the panel pointed at.
top_panels=[]
guides=[]
relaid=[]
swapped=[0]
popups=[]
groups=[]
popup_refuse=[0]
placed=[]
icons={}
quest_names=[False]
rarities={}
side=[]
side_texts={}
panel_pages=[]
list_panes=[]
arrows=[]
prices=[]
crafting=[]
unseen=set()
box_room=[1]
worn=set()
UPGRADE_RECORD_OF=[0]
deco_status=[0]
kinsect_copy=[0]
# Box slots whose glaive levels up into another kinsect ID than its own.
kinsect_into={}
kinsect_window=[]
page_fills=[]
page_texts={}
board_posted=[0]
board_quest=[0]
board_data=[0]
info_quest=[0]
info_page=[0]
# The plugin's bump heap gets the free 4 MiB below the Smithy resources (DATA+0x7f0000), clear of the
# draw context at DATA+0x150000 that a heap from DATA+0x120000 reached once the start listed one more folder.
plugin_heap=DATA+0x400000
plugin_sizes={}
plugin_free={}
hook_count=0
startup_logs=[]
log_levels=[]
picker_values=None
save_clicked=False
reset_clicked=False
panel_open=True
tree_balance=0
disk=None
handles={}
next_handle=1
mounted=0
contexts=0
fs_ready=False
fs_fail=''
commits=0
# The save data's folders, and wishfinder.ini at the root where r72 and earlier kept it.
dirs=set()
old_disk=None
help_records=[]
option_records=[]
layouts=[]
titles_set={}
# welcome.bin, and r72's quest table at the root beside the folder (stale_root).
welcome_disk=welcome_saved
old_cache=stale_root
welcome_commits=0
# The quest table: built from `files` (under app:/nativeNX/) or read back from the save.
files=dict(ROMFS_BUILD if quest_build else ROMFS_CACHED)
# The shipped text files, which the plugin reads once the session shows the game's language.
files.update({f'plugins/wishfinder/lang/{p.name}':p.read_bytes() for p in (MOD/'lang').glob('lang_*.txt')})
if korean:
    files['eng/arc/resident_eng.arc']=ICON_ARC_KOREAN
if overlay:
    files.update({f'loc/arc/quest/q0000{900+k}.arc':quest_arc(900+k,0,0) for k in range(20)})
    # One package of a Definitive Edition older than its quest list: a header with no chunk, for monster 0x59.
    files['mhgu_de/old.bin']=b'MH4P'+bytes(24)+struct.pack('<I',0x59)
    if overlay=='damaged':
        files['mhgu_de/quest_spawns.bin']=b'MH4P'+bytes(28)
drawn_windows=[]
if table_ok is False:
    files['loc/arc/quest.arc']=arc_file([])
if weapon=='missing':
    files.pop('arc/facility/blacksmith.arc')
if weapon=='incomplete':
    files['loc/arc/resident.arc']=arc_file([('table\\'+n,0,d) for n,(_,
            d) in SMITHY_TABLE_FILES.items() if 'BaseData' in n and n!='weapon13BaseData'])
cache_disk=None
if not quest_build and table_ok is not None:
    quest_table=BOARD_TABLE if flow=='board' else TABLE
    cache_disk=saved_quests(files,quest_table) if table_ok else b'WLQC'+bytes(16)
directories={}
cache_commits=0
last_write=None
app_reads=[]
streams={}
locks=0
game_saving=[False]
# The Smithy tables the game has loaded: none until a case loads them, as before a town area.
smithy_loaded=[False]
held=[0]
released=[0]
allocations={}
freed=[]
created=[]
drawn=[]
object_attempts=0
mapping_allocations=[]
styles={}
quads=[]
fitting=False
fit_factors=[]
# Isolate native colour/mask dispatch and geometry from GPU command encoding.
# Model an active vertex-buffer frame and an already-bound texture shader.
pool=DATA+0xf0300
context=DATA+0x150000
commands=DATA+0x151000
vertices=DATA+0x160000
buffer=DATA+0x152000
draw_object=0
vertex_offset=0
word(pool+0x90,1)
word(pool+0x94,0)
word(pool+0x98,1)
word(pool+0xa4,buffer)
word(pool+0xb0,vertices)
word(context+4,commands)
word(context+8,0x1000)
word(commands+0x124,buffer)
u.mem_write(commands+0x134,b'\x18')
def types_load():
    # Entering a village: sItem's type table and the type names.
    word(ITEMS+0x1c,ITEM_TABLE)
    word(ITEM_TABLE+0x64,TYPE_ITEM_COUNT)
    word(ITEM_TABLE+0x6c,TYPE_ITEMS)
    u.mem_write(TYPE_ITEMS,TYPE_ITEM_RECORDS)
    word(ITEMS+0x28,TYPE_DATA)
    word(TYPE_DATA+0x64,6)
    word(TYPE_DATA+0x6c,TYPE_DATA+0x100)
    u.mem_write(TYPE_DATA+0x100,TYPE_RECORDS)
    word(ITEMS+0x3c,TYPE_TEXT)
    u.mem_write(TYPE_TEXT+0x100,b'Ore\0')
def types_unload():
    # Leaving it: both freed, the freed memory reused.
    word(ITEMS+0x28,0)
    word(ITEMS+0x3c,0)
    u.mem_write(TYPE_DATA,b'\xdd'*0x1200)
def allocate(size):
    global heap
    p=heap
    heap=(p+size+31)&~15
    allocations[p]=size
    u.mem_write(p+size,b'\xa5'*16)
    return p
def plugin_allocate(size):
    global plugin_heap
    size=(size+15)&~15
    if plugin_free.get(size):
        pointer=plugin_free[size].pop()
    else:
        pointer=plugin_heap
        plugin_heap=pointer+size
        assert plugin_heap<=DATA+0x7f0000,'the heap ran into the Smithy resources'
    plugin_sizes[pointer]=size
    return pointer
def plugin_release(pointer):
    # A large block goes back for the next request of its size. A small one does not: cases compare their addresses.
    if pointer and plugin_sizes[pointer]>=4096:
        plugin_free.setdefault(plugin_sizes.pop(pointer),[]).append(pointer)
def release(p):
    assert p not in freed,('double free',hex(p))
    freed.append(p)
    if p in allocations:
        assert bytes(u.mem_read(p+allocations[p],16))==b'\xa5'*16,('allocation overflow',hex(p))
def ret(cpu,value=0):
    cpu.reg_write(arm.UC_ARM_REG_R0,value)
    cpu.reg_write(arm.UC_ARM_REG_PC,cpu.reg_read(arm.UC_ARM_REG_LR))
def text(cpu,p):
    out=b''
    while len(out)<512:
        c=bytes(cpu.mem_read(p+len(out),1))
        if c==b'\0':
            return out.decode()
        out+=c
    raise AssertionError('unterminated string')
