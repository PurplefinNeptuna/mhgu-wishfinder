# The cases that end early: smithy tables, the smithy mods, the API bridge, popups, welcome, reload, quest table.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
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
    CASES+=1;raise Finished({'case':label,'smithy_tables':len(SMITHY_RESOURCES)})
pin_children=lambda:[p for p in allocations if allocations[p]==304 and p in created]
if mwt or kat:
    if probe:
        # WishFinder installs last, and its trampoline runs their hook before ours.
        assert hook_count==34 and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,MODULE+names['wl_smithy'])
        assert bytes(u.mem_read(ENGINE+0x800+33*16,8))==struct.pack('<II',0xe51ff004,foreign_smithy),'their hook must run first'
    else:
        # With that mod's probe off the site stays the game's, so WishFinder takes it once
        # the wait ends: three updates in it is still untouched, and the 91st installs.
        assert hook_count==33 and bytes(u.mem_read(GAME+0x6f1ae8,8))==native_image[0x6f1ae8:0x6f1ae8+8]
        tick(87);assert hook_count==33,'the site is not ours before the wait ends'
        tick(1);assert hook_count==34 and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,MODULE+names['wl_smithy'])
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
    CASES+=1;raise Finished({'case':label,'bridge_api':True,'node_frames':frame+2,'owned':want,
                     'steps':3 if steps_ok else 0,'table':weapon,'gear':gear,'singletons':singletons})
if mwt and kinsect:
    # My Weapon Tree leaves armor upgrades to WishFinder (an armor row captures) and keeps kinsect screens off.
    press();sounds.clear();smithy_row(0x001907,index=2,number=6,level=4,category=3,materials=((862,2),));call(MODULE+names['wl_smithy'],SMITHY)
    assert sounds in ([1],[2]),sounds;sounds.clear()
    word(KINSECT_DATA+0x34,7);u.mem_write(KINSECT_NAME,b'Bullshroud\0')
    smithy_row(0x001907,index=0,number=20,level=6,category=0x14);u.mem_write(SMITHY+0x4a,b'\1')
    call(MODULE+names['wl_smithy'],SMITHY);assert not sounds,sounds
    CASES+=1;raise Finished({'case':label,'mwt':True,'kinsect':'off'})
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
    CASES+=1;raise Finished({'case':label,'mwt':True,'api':True})
if kat:
    # KatSmithy's own screens stay its own; nothing here is saved beyond the two rows.
    CASES+=1;raise Finished({'case':label,'kat':True})
if flow=='welcome':
    # The first arrival after start-up opens the welcome window, once per launch; the ready lines wait for it.
    # LLVM may give a static it rewrote a `.N` suffix (`13WELCOME_ASKED.0`).
    native=lambda n:MODULE+next(v for k,v in names.items() if re.sub(r'\.\d+$','',k).endswith(n) and '6native' in k)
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
    assert (size,count,value_text,action)==(40,11,0,0) and row and get and set_ and closed,option_records
    out=DATA+0xc21000;rows=[];helps=[]
    for i in range(11):
        u.mem_write(out,bytes(40));call(row,0,0,i,out);assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==1,i
        name,help_,labels,label_count=struct.unpack('<4I',u.mem_read(out,16))
        assert label_count==2 and help_ and [text(u,read(labels)),text(u,read(labels+4))]==['Off','On'],i
        rows.append(text(u,name));helps.append(text(u,help_))
    assert rows[2]=='Large monster' and rows[4]=='Intruder monster','the legend without its bracket'
    assert helps[9]=='Opens the welcome window the first time you\r\narrive after loading a save.',helps[9]
    assert rows[0]=='Guaranteed quest reward' and rows[6:]==['Fishing','Secret area gathering','Ready-to-craft popup','Welcome window','Rare pickup jingle'],rows
    call(row,0,0,11,out);assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==0,'eleven rows only'
    value=lambda i:(call(get,0,i),u.reg_read(arm.UC_ARM_REG_R0))[1]
    assert (value(2),value(8),value(9),value(10))==(1,1,0,1),'large monster, the popup and the jingle on, the welcome window off'
    saves=commits;call(set_,0,2,0);assert value(2)==0 and not read(native('7ENABLED'))>>2&1,'applied at once'
    tick(2);assert commits==saves,'saved only when the page closes'
    call(set_,0,10,0);assert value(10)==0 and not read(native('6JINGLE'))&0xff,'the jingle off at once'
    call(closed,0);tick();assert b'large_monster = off' in disk and b'[Welcome]\nshow = off\n' in disk and b'[Pickup]\njingle = off\n' in disk,disk
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'welcome':True})
if flow=='notices off':
    # The popup is on by default; a list saved with `notify = off` never queues a line.
    word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick()
    word(PLAYER_BASE,TOWN_VT);tick(200);assert popups==[] and groups==[],popups
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'arrival_lines':0})
if flow=='notices many':
    # Eight ready lines go out as one popup of six, then one of two on the next update.
    word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick()
    word(PLAYER_BASE,TOWN_VT);tick(90);assert groups==[(0,6)],groups
    tick();assert groups==[(0,6),(6,2)] and len(popups)==8,(groups,popups)
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'arrival_lines':8})
if flow=='korean':
    # A Korean patch's English text (MHGU-Korean 1.0.5's own CommonMsg table) reads as Korean, though the session
    # byte says English: the plugin checks once, reads lang_kor.txt and words the popup with it.
    word(TOWN_VT+0x360,GAME+0x28806c);box.update({341:1,396:2,318:5,413:3,414:3});tick(40)
    assert 'plugins/wishfinder/lang/lang_kor.txt' in app_reads,app_reads
    assert sum("the game's English text is Korean" in m for m in startup_logs)==1,startup_logs[-3:]
    word(PLAYER_BASE,TOWN_VT);tick(90)
    assert popups[1][2]=="Defender lv1</COL> 제작 준비 완료<COL FF0000FF>",popups
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'korean':True})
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
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'arrival_lines':len(want)})
if flow=='gather sound':
    # The gather-sound log: in a quest, the main hunter's motion sound events and the sound system's request calls
    # within 90 updates of an add to its pouch are logged in one order with the add and its caller; other owners'
    # events are only counted, and every call goes on.
    word(QUEST_VT+0x360,GAME+0x3015e0);word(TOWN_VT+0x360,GAME+0x28806c);word(PLAYER_BASE,QUEST_VT);mark=len(startup_logs);tick()
    assert startup_logs[mark:]==['WishFinder sound: quest hunter %#x (was 0x0)'%PLAYER_BASE],startup_logs[mark:]
    SEQ,OTHER,EV,KEY,RES,FILE=(DATA+0x600000+x for x in (0,0x300,0x400,0x500,0x600,0x700))
    word(SEQ+0x164,PLAYER_BASE);word(SEQ+0x14,2013);word(SEQ+0x34,0);word(SEQ+0x150,RES);word(RES+0x64,FILE);u.mem_write(FILE+0xb,b'\x02')
    word(SEQ+0x134,KEY);half(KEY,22);word(OTHER+0x164,PLAYER_BASE+0x100)
    u.mem_write(EV,bytes([0x66,1,0,0])+struct.pack('<HHhH',0,0x51,2,2)+bytes(8))
    def sound(seq=SEQ):
        calls.clear();call(MODULE+names['wl_sound_event'],1,seq,EV);assert calls==[('mss-original',(1,seq,EV))],calls
    def add(item=1300):
        calls.clear();call(MODULE+names['wl_pouch_add'],POUCH,item,1,7)
        assert calls==[('pouch-original',(POUCH,item,1,7))] and u.reg_read(arm.UC_ARM_REG_R0)==1,calls
    def request(item=3):
        calls.clear();call(MODULE+names['wl_call_sys0'],SOUND_CONTROL,item,5,6)
        assert calls==[('sound-original',0x4eeb78,(SOUND_CONTROL,item,5,6))],calls
    SOUND_CONTROL=DATA+0x600800;caller='caller main+%#x'%((RETURN-GAME)&0xffffffff)
    logged=lambda:[m for m in startup_logs[mark:] if m.startswith(('WishFinder sound: #','WishFinder add:','WishFinder call:','WishFinder slot:'))]
    def sound_update():
        calls.clear();call(MODULE+names['wl_call_update'],SOUND_CONTROL,0,0,0)
        assert calls==[('sound-original',0x4eb540,(SOUND_CONTROL,0,0,0))],calls
    def slot(i,kind,ident,used=1):
        at=SOUND_CONTROL+0xec+i*36;u.mem_write(at,bytes([used,0,kind,0]));word(at+0x10,ident);word(at+0x14,0xfffffffe);word(at+0x20,DATA+0x601000)
    sound();sound(OTHER);tick();assert logged()==[],'nothing away from an add'
    tick(10);sound();add();request();tick()
    want=['frame 22 slot 0 type 2 op 0x66 conditions 0 flags 0 args [00, 00, 51, 00, 02, 00, 02, 00, 00, 00, 00, 00, 00, 00, 00, 00]']
    lines=logged();assert len(lines)==4 and lines[0].startswith('WishFinder sound: #0 ') and lines[1].startswith('WishFinder sound: #1 '),lines
    assert all(l.endswith(want[0]) and 'channel 1 motion 2013 (2:13)' in l for l in lines[:2]),lines
    assert lines[2].startswith('WishFinder add: #2 ') and lines[2].endswith('item 1300 amount 1 owned 0 needed 5 wishlisted true '+caller),lines
    assert lines[3].startswith('WishFinder call: #3 ') and ('function 0x4eeb78 '+caller+' args [%x, 3, 5, 6,'%SOUND_CONTROL) in lines[3],lines
    # The window stays open 90 updates after the add, then events wait in the ring again.
    tick(89);sound();tick();assert len(logged())==5,logged()
    tick(2);sound();request();tick();assert len(logged())==5,logged()
    add(999);tick();assert logged()[-3].startswith('WishFinder sound: #') and logged()[-2].startswith('WishFinder call: #') and 'needed 0 wishlisted false' in logged()[-1],logged()
    tick(300);assert any(m.endswith('1 events of other owners, 0 dropped') for m in startup_logs[mark:]),startup_logs[-3:]
    # The sound update logs each request slot that turned used, with its bank's offset; a jingle (kind 2) even away
    # from an add, an unchanged slot once, and a slot used again after it was free once more.
    word(SOUND_CONTROL+0xc8,DATA+0x601000);slot(3,2,2);sound_update();sound_update();tick()
    jingle=[m for m in logged() if m.startswith('WishFinder slot:')]
    assert len(jingle)==1 and jingle[0].endswith('request 3 kind 2 bank 0xc8 id 0x2 word 0xfffffffe'),jingle
    slot(3,2,2,used=0);sound_update();slot(3,2,2);sound_update();tick();assert len([m for m in logged() if m.startswith('WishFinder slot:')])==2,logged()
    n=len(logged());slot(3,2,2,used=0);slot(5,0,5);sound_update();tick();assert len(logged())==n,'a menu request away from an add waits in the ring'
    add();tick();assert logged()[-2].endswith('request 5 kind 0 bank 0xc8 id 0x5 word 0xfffffffe'),logged()[-3:]
    # The rare pickup jingle: a plain pickup jingle (2) right after an add the list still needs becomes item_gets02 (3),
    # once; after an unlisted add, or another jingle number, the request goes on unchanged.
    def jingle(n):
        calls.clear();call(MODULE+names['wl_call_realtime_jingle'],SOUND_CONTROL,n,0,0)
        assert len(calls)==1 and calls[0][:2]==('sound-original',0x4ef090),calls
        return calls[0][2][1]
    add();assert jingle(2)==3 and jingle(2)==2,'swapped once'
    add(999);assert jingle(2)==2,'unlisted'
    add();assert jingle(4)==4 and jingle(2)==2,'only the plain pickup jingle'
    add();tick();assert jingle(2)==2,'a note no jingle followed in its own update is dropped'
    assert any(m=='WishFinder pickup: item 1300 is on the wishlist; rare jingle (item_gets02) in place of item_gets' for m in startup_logs[mark:]),startup_logs[-4:]
    # Out of a quest nothing is queued, and the calls still go on.
    word(PLAYER_BASE,TOWN_VT);tick();n=len(logged());sound();add();request();slot(7,2,2);sound_update();tick(3);assert len(logged())==n
    word(PLAYER_BASE,0);press(0);CASES+=1;raise Finished({'case':label,'gather_sound_lines':n})
if flow=='reload':
    # A saved list comes back: pins show without any capture this session.
    row7();assert len(created)==2*7,len(created)
    press(0);CASES+=1;raise Finished({'case':label,'reloaded':True})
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
    CASES+=1;raise Finished({'case':label,'quest_table_built':QUEST_EXPECTED.hex()[:16]})
if not quest_build and table_ok:
    assert 'loc/arc/quest/q0000101.arc' not in app_reads,'a matching saved table is used as is'
if table_ok is not True:
    press();smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);tick(2);row7()
    assert not created and not [p for p in states if read(p+0x50) in (SHADOW_ID,PIN_ID)]
    assert sum('quest pins are off' in m or 'fishing table' in m for m in startup_logs)<=1,startup_logs[-3:]
    CASES+=1;raise Finished({'case':label,'pins_off':True})
