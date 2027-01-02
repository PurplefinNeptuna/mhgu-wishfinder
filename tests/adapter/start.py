# Block tracing, the call helpers, the plugin start and its hooks, the save loaded.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The trace answers Forge's import stubs and the hook continuations (both in ENGINE) and the plugin's three syscall
# stubs instruction by instruction, and game code only at the addresses it names: every `GAME+0x...` in its
# source and its four handlers', the STYLE calls and the fake Purple-lib table. Each of those starts a basic block
# (a function entry or a call's return), so the game's code is watched a block at a time, which is what keeps the
# cases fast; a named address inside a block would be skipped, so `game_block` refuses one.
handlers=(trace,fakes_system,fakes_gui,fakes_game,fakes_screens)
named=''.join(inspect.getsource(handler) for handler in handlers)
traced={GAME+int(h,16) for h in re.findall(r'GAME\+0x([0-9a-f]+)',named)}
traced|=set(doubles)|{GAME+o for o in STYLE}|set(range(PURPLE_LIB,PURPLE_LIB+0x40,4))
starts=sorted(traced)
def game_block(cpu,address,size,_):
    if address in traced:
        return trace(cpu,address,size,_)
    i=bisect.bisect_right(starts,address)
    assert i==len(starts) or starts[i]>=address+size,('a traced address inside a block',hex(starts[i]-GAME))
u.hook_add(unicorn.UC_HOOK_BLOCK,game_block,None,GAME,GAME+GAME_BYTES-1)
for begin,end in [(ENGINE,ENGINE+4096-1)]+[(MODULE+names[n],MODULE+names[n]+3) for n in ('mwc_svc_get_info',
        'mwc_svc_flush','mwc_svc_query')]:
    u.hook_add(unicorn.UC_HOOK_CODE,trace,None,begin,end)
def call(address,a=0,b=0,c=0,d=0):
    u.reg_write(arm.UC_ARM_REG_SP,STACK)
    u.reg_write(arm.UC_ARM_REG_LR,RETURN)
    u.reg_write(arm.UC_ARM_REG_R0,a)
    u.reg_write(arm.UC_ARM_REG_R1,b)
    u.reg_write(arm.UC_ARM_REG_R2,c)
    u.reg_write(arm.UC_ARM_REG_R3,d)
    # The welcome window's pictures (three texture entries streamed, 9 MiB here, and nine text tables, once per launch)
    # are the longest single update.
    try:
        u.emu_start(address,RETURN+4,count=400000000)
    except unicorn.UcError as error:
        raise AssertionError((str(error),hex(u.reg_read(arm.UC_ARM_REG_PC)),hex(u.reg_read(arm.UC_ARM_REG_LR)),
                              [hex(u.reg_read(r))for r in REGS[:8]])) from error
    assert u.reg_read(arm.UC_ARM_REG_SP)==STACK,(hex(u.reg_read(arm.UC_ARM_REG_PC)),hex(u.reg_read(arm.UC_ARM_REG_SP)))
def payload(handle):
    if isinstance(handle,tuple):
        return files[handle[1]] if handle[0]=='romfs' else {'old':old_disk,'welcome':welcome_disk}.get(handle[0],
                cache_disk)
    return disk
disk,old_disk=(None,saved) if old_root else (saved,saved if stale_root else None)
picker_value=None
toggle_off=None
remove_clicked=False
panel_text=[]
sounds=[]
lookups=[]
pouch={}
box={}
word(GAME+0x188c670,PAD)
word(GAME+0x18584b8,POUCH)
word(GAME+0x1858438,BOX)
word(GAME+0x1856b18,EQUIP)
word(GAME+0x1856fe8,EQUIP_BOX)
word(GAME+0x1856b64,KINSECT_TEXT)
word(GAME+0x1838bb4,SESSION)
word(GAME+0x1838d80,STATUS)
word(SESSION,MEMBER)
word(MEMBER+0x30,0)
word(PLAYER+0x1c,PLAYER_BASE)
if gear:
    # The gear member points at the pack, which holds the kind byte, the seven indices and slot
    # 0's copy of the weapon in hand.
    word(PARAM,PACK)
    u.mem_write(PACK+0x4d4,bytes([gear_kind-7]))
    for slot in range(7):
        half(PACK+0x8+slot*2,0x100+slot)
    half(PACK+0x18+4,gear_kind|(gear_level<<5))
    half(PACK+0x18+6,gear_number)
else:
    word(GAME+0x1838bb4,0)
    word(GAME+0x1838d80,0)
for i,(kind,level,number) in enumerate(owned,owned_at):
    half(EQUIP_BOX+0x1c+i*44+4,kind|(level<<5))
    half(EQUIP_BOX+0x1c+i*44+6,number)
word(GAME+0x2120320,SAVEDATA)
word(SAVEDATA,GAME+0x17897f8)
word(GAME+0x18583a8,ITEMS)
word(GAME+0x18583ac,ITEM_TEXT)
# The loaded rItemData behind sItem +0x1c, its record count at +0x64 (none: 1.4.0's bound applies).
if item_count:
    word(ITEMS+0x1c,ITEM_TABLE)
    word(ITEM_TABLE+0x64,item_count)
word(EQUIP_OBJECT,VFT+0xb00)
word(VFT+0xb00+0xbc,GAME+0x1090)
word(VFT+0xb00+0x20,GAME+0x1098)
word(VFT+0xb00+0x158,GAME+0x109c)
# Rarity and description virtuals, and the equipment text table the game unloads in a quest.
word(VFT+0xb00+0x1c,GAME+0x1f90)
word(VFT+0xb00+0xc0,GAME+0x1f94)
word(GAME+0x1856b1c,0)
u.mem_write(DATA+0x2fd100,b'A giant blade.\0')
u.mem_write(NAME,b"Giant's Tower\0")
u.mem_write(ITEM_NAME,b'Crisis Jwl 1\0')
word(SMITHY,GAME+0x177d988)
for i,id in enumerate(IDS):
    q=DATA+0x30000+i*0x200
    word(ROWS+i*4,q if id else 0)
    word(q+8,id)
def row7():
    u.reg_write(arm.UC_ARM_REG_SP,STACK-16)
    u.mem_write(STACK-16,struct.pack('<3I',0,0,ROWS))
    u.reg_write(arm.UC_ARM_REG_LR,RETURN)
    for reg,value in zip(REGS[:4],[UI,0,2,0]):
        u.reg_write(reg,value)
    u.emu_start(MODULE+names['wl_row'],RETURN+4,count=4000000)
    assert u.reg_read(arm.UC_ARM_REG_SP)==STACK-16
# Forge's argument is a frame count; 2.0 is one 30 fps frame and must not drive timing.
def update():
    call(MODULE+names['forge_onUpdate'],0x40000000)
def tick(n=1):
    # Float argument unused by the callback's flow beyond its own clamp.
    u.reg_write(arm.UC_ARM_REG_S0,struct.unpack('<I',struct.pack('<f',2.0))[0])
    for _ in range(n):
        update()
def smithy_row(state,index=0,number=59,level=1,category=7,materials=((1300,5),(1303,2),(537,5),(375,1)),selected=None):
    word(SMITHY+4,state)
    u.mem_write(SMITHY+0x1f71,bytes([index]))
    u.mem_write(SMITHY+0x44,bytes([index if selected is None else selected]))
    half(SMITHY+0x5c,category)
    row=SMITHY+0x28d4+index*0x30
    half(row+2,number)
    u.mem_write(row+9,bytes([level]))
    for i in range(4):
        item,count=materials[i] if i<len(materials) else (0,0)
        half(row+0x14+i*4,item)
        u.mem_write(row+0x16+i*4,bytes([count]))
# What the smithy's own update does with A on the top menu: nothing, 'runs' or 'early' (`fakes_game`).
top_menu_runs=['']
def press(bits=4):
    word(PAD+0x6bfc,bits)
def extras():
    words=struct.unpack('<8I',u.mem_read(GUIDE+0x228,32))
    return [None if words[i]==0xffffffff else (words[i],text(u,words[i+1])) for i in range(0,8,2)]
call(MODULE+names['forge_onInit'])
if fail_hook:
    assert hook_count==fail_hook and not read(MODULE+names['wl_active'])&255
    assert any('restored originals' in message for message in startup_logs),startup_logs
    for offset in [0x616cb0,0x6f1ae8,0x6fbcfc,0x6fdf14,0x7918d8,0x6793d0,0x792490,0x6786d0,0x790414,0x677ee0,0x5bb5ac,
                   0x66fd7c,0x79119c,0x6783bc,0x782af8,0xbaade4,0x70301c,0x58b908]:
        assert bytes(u.mem_read(GAME+offset,8))==native_image[offset:offset+8]
    CASES+=1
    raise Finished({'case':label,'startup_rollback':True})
assert hook_count==(23 if kat or transmog else 24)+umhguex and bytes(u.mem_read(MODULE+names['wl_active'],
        1))==b'\x01',startup_logs
found=[]
if kat:
    found.append('WishFinder: KatSmithy found; R3 and smithy pins stay on decorations and upgrades')
if transmog:
    found.append('WishFinder: Free Transmog found; WishFinder hooks the smithy after it')
assert startup_logs==((['WishFinder '+VERSION+' loaded']+found) if log_level<=1 else []),startup_logs
foreign_smithy=ENGINE+0xa00
if (kat or transmog) and probe:
    # The smithy's own mod takes that entry: KatSmithy when it
    # reads its ini in its first forge_onUpdate, which in Forge's order runs after ours.
    word(GAME+0x6f1ae8,0xe51ff004)
    word(GAME+0x6f1ae8+4,foreign_smithy)
for offset,address in [(0x616cb0,'wl_row'),(0x6f1ae8,'wl_smithy'),(0x6fbcfc,'wl_equipment_done'),(0x6fdf14,
        'wl_decoration_done'),(0x7918d8,'wl_notes_fill_lobby'),(0x6793d0,'wl_notes_fill_quest'),(0x792490,
                'wl_notes_count_lobby'),(0x6786d0,'wl_notes_count_quest'),(0x790414,'wl_notes_page_lobby'),(0x677ee0,
                        'wl_notes_page_quest'),(0x5bb5ac,'wl_notes_pouch'),(0x66fd7c,'wl_notes_help'),(0x79119c,
                                'wl_notes_close_lobby'),(0x6783bc,'wl_notes_close_quest'),(0x782af8,
                                        'wl_list'),(0xbaade4,'wl_pad'),(0x70301c,'wl_upgrade'),(0x58b908,
                                                'wl_shop_list'),(0x19b7fc,'wl_pouch_add'),(0x4ef090,
                                                        'wl_call_realtime_jingle')]:
    if (kat or transmog) and address=='wl_smithy':
        # Their hook, or the game's own bytes where that mod's probe is switched off.
        expected=struct.pack('<II',0xe51ff004,foreign_smithy) if probe else native_image[offset:offset+8]
        assert bytes(u.mem_read(GAME+offset,8))==expected
        continue
    assert bytes(u.mem_read(GAME+offset,8))==struct.pack('<II',0xe51ff004,MODULE+names[address])
# Run both real ARM constructor functions. a38828 supplies the GUI owner;
# a38bc0 writes each object's owner/resource and links the original ARC tree.
for i in range(8):
    constructing=i
    factory_index=0
    instance=DATA+0x28000+i*0x200
    call(GAME+0xa38828,instance,20)
    assert factory_index==12 and read(instance+0xdc)==roots[i]
    word(roots[i]+0x8c,3)
    if foreign:
        # Another plugin's drawable child, added first: its map slot 12 and a
        # ten-drawable cache are already published when our callback runs.
        other=FOREIGN+i*0x200
        tail=read(read(parents[i]+0x68)+0x6c)
        while read(tail+0x6c):
            tail=read(tail+0x6c)
        word(other,VFT)
        word(other+0x50,FOREIGN_ID)
        word(other+0x54,0x2000001)
        word(other+0x70,parents[i])
        word(other+0x74,GUI_OWNER)
        word(other+0x78,GUI_RESOURCE)
        word(tail+0x6c,other)
        word(DATA+0x2a000+i*0x100+48,other)
constructing=None
# The smithy's list: instances 7..14 in a second holder, hand-built with
# shop_menu.gui animation 25's five nodes directly under the root.
menu_roots=[]
word(SMITHY+0x34,MENU_SLOTS)
word(MENU_SLOTS+8,MENU)
word(MENU+0x24,MENU_HOLDER)
word(MENU_HOLDER,VFT+0x100)
word(MENU_HOLDER+0x298,63)
word(MENU_HOLDER+0xf8,MENU_INSTANCES)
for i in range(8):
    base=MENU_ROWS+i*0x1000
    instance,objects,root,desc,cache=base,base+0x100,base+0x200,base+0x300,base+0x400
    leaves=[base+0x600+j*0x200 for j in range(4)]
    word(MENU_INSTANCES+(7+i)*4,instance)
    word(instance,VFT+0x800)
    word(instance+0x6c,GUI_OWNER)
    word(instance+0x70,GUI_RESOURCE)
    word(instance+0xd8,objects)
    word(instance+0xdc,root)
    word(objects,root)
    word(root,VFT+0x404)
    word(root+0x50,1)
    word(root+0x54,0x20001)
    word(root+0x9c,desc)
    word(root+0xa0,objects)
    word(root+0xa4,cache)
    word(root+0x80,cache)
    word(root+0x74,GUI_OWNER)
    word(root+0x78,GUI_RESOURCE)
    word(root+0x68,leaves[0])
    word(root+0x8c,3)
    word(desc,25)
    half(desc+4,5)
    half(desc+6,4)
    word(desc+8,4)
    for j,(leaf,id) in enumerate(zip(leaves,[2,3,5,8])):
        word(objects+(j+1)*4,leaf)
        word(leaf,GAME+0x178fcc8 if False else VFT)
        word(leaf+0x50,id)
        word(leaf+0x54,0x2000001)
        word(leaf+0x70,root)
        word(leaf+0x74,GUI_OWNER)
        word(leaf+0x78,GUI_RESOURCE)
        word(leaf+0x6c,leaves[j+1] if j<3 else 0)
    menu_roots.append(root)
# Storage not ready: nothing is lost, and the list loads once it is.
tick()
assert mounted==contexts==0 and disk==(None if old_root else saved)
fs_ready=True
tick(2)
assert mounted==contexts==0 and not handles
# An r72 file at the root: copied into the folder and deleted in one commit; the second commit is the rewrite
# that adds the settings SAVED lacks, made in the folder.
if old_root:
    assert old_disk is None and saved.split(b'\n')[1] in disk and commits==2 and dirs=={'WishFinder'},(commits,dirs,
            old_disk,disk)
# Root files a host copied back beside the folder: the folder's file is read, and the load deletes both root
# files in a commit of its own; the second commit is the rewrite.
if stale_root:
    assert old_disk is None and not old_cache and commits==2,(commits,old_disk,old_cache)
if overlay:
    # One bar for both builds: the weapon table started an update before the list (no save needed),
    # so 3 x 8 of its 48 entries and 2 x 8 of the 22 quest files are read: 40 of 70.
    panel_text.clear()
    call(MODULE+names['forge_onImGuiFreeRender'])
    pos=drawn_windows[0]
    assert pos[0]=='pos' and pos[1:]==(16.0,704.0,1,0.0,1.0),drawn_windows
    assert drawn_windows[1][:2]==('begin','##wishfinder-quest-table') and drawn_windows[-1]==('end',),drawn_windows
    assert panel_text==["WishFinder is reading the game's files (40 of 70)"],panel_text
    assert abs(drawn_windows[2][1]-40/70)<1e-6,drawn_windows
    # -FLT_MIN wide: the bar fills the content width, so its right margin matches the left one.
    assert drawn_windows[2][2]==-1.1754943508222875e-38 and drawn_windows[2][3]==0.0,drawn_windows[2]
    tick()
    drawn_windows.clear()
    call(MODULE+names['forge_onImGuiFreeRender'])
    assert not drawn_windows,'nothing is drawn once the table is built'
    built=[m for m in startup_logs if m.startswith('WishFinder quest table built')]
    assert built==['WishFinder quest table built: 22 quest files, 0 skipped, 3 updates'],startup_logs[-3:]
    said=[m for m in startup_logs if 'MHGU Definitive Edition' in m]
    want='quest list could not be read' if overlay=='damaged' else 'must be 6.1.0 or later'
    assert len(said)==1 and want in said[0],said
    installed=next(int(line.split()[0],16) for line in SYMBOLS if line.endswith('::EXPANSION'))
    assert u.mem_read(MODULE+installed,1)==b'\1','its packages are there, so its part names are read'
    CASES+=1
    raise Finished({'case':label,'overlay':True})
