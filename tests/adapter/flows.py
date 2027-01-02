# The cases that end early, first half: smithy tables, the smithy mods and the API bridge.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
if smithy:
    for resource,records in SMITHY_TABLES:
        word(resource+0x64,len(records)//SMITHY_SIZES[resource])
        word(resource+0x6c,resource+0x100)
        u.mem_write(resource+0x100,records)
    ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
    entry=lambda:struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
    tick(6)  # 48 table entries, 8 an update
    assert ret_of('wishfinder_weapon_step',14,6,2,ENTRY),"the table from the game's files answers before a town load"
    assert not ret_of('wishfinder_weapon_step',14,50,1,ENTRY),'a step only the loaded tables hold'
    smithy_loaded[0]=True
    tick()
    assert held[0]==released[0]==len(SMITHY_RESOURCES) and not ret_of('wishfinder_weapon_step',14,50,1,
            ENTRY),'one read builds nothing'
    tick()
    assert held[0]==released[0]==2*len(SMITHY_RESOURCES)
    assert ret_of('wishfinder_weapon_step',14,50,1,ENTRY) and entry()[0]==(14<<16)|50 and entry()[1:9]==(413,1403,0,0,3,
            6,0,0),entry()
    assert ret_of('wishfinder_weapon_parent',14,51,1,
                  ENTRY) and read(ENTRY)==(14<<16)|(50<<8)|1,('the derive pair names the parent',hex(read(ENTRY)))
    assert ret_of('wishfinder_armor_piece',2,7,ENTRY) and entry()[1:9]==(407,519,0,0,1,1,0,0),entry()
    assert not ret_of('wishfinder_weapon_step',14,6,2,ENTRY),'the loaded tables replace the shipped one'
    built=[m for m in startup_logs if m.startswith('WishFinder weapon table built')]
    table_line=lambda source,count:f'WishFinder weapon table built from {source}: {count} rows, 1 with a material type'
    want=[table_line("the game's files",STEPS_ROWS),table_line('the loaded smithy tables',22)]
    assert built==(want if log_level<=1 else []),startup_logs[-3:]
    tick(3)
    assert held[0]==released[0]==2*len(SMITHY_RESOURCES),'built once, no reference kept'
    CASES+=1
    raise Finished({'case':label,'smithy_tables':len(SMITHY_RESOURCES)})
pin_children=lambda:[p for p in allocations if allocations[p]==304 and p in created]
if transmog:
    # Free Transmog hooks the smithy update in its forge_onInit only over the game's own bytes, so WishFinder
    # waits and chains onto it at the first update: their hook runs first.
    assert hook_count==24+umhguex and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,
            MODULE+names['wl_smithy'])
    assert bytes(u.mem_read(ENGINE+0x800+(23+umhguex)*16,8))==struct.pack('<II',0xe51ff004,
            foreign_smithy),'their hook must run first'
    CASES+=1
    raise Finished({'case':label,'transmog':True})
if kat:
    if probe:
        # WishFinder installs last, and its trampoline runs their hook before ours.
        assert hook_count==24+umhguex and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,
                MODULE+names['wl_smithy'])
        assert bytes(u.mem_read(ENGINE+0x800+(23+umhguex)*16,8))==struct.pack('<II',0xe51ff004,
                foreign_smithy),'their hook must run first'
    else:
        # With that mod's probe off the site stays the game's, so WishFinder takes it once
        # the wait ends: three updates in it is still untouched, and the 91st installs.
        assert hook_count==23+umhguex and bytes(u.mem_read(GAME+0x6f1ae8,8))==native_image[0x6f1ae8:0x6f1ae8+8]
        tick(87)
        assert hook_count==23+umhguex,'the site is not ours before the wait ends'
        tick(1)
        assert hook_count==24+umhguex and bytes(u.mem_read(GAME+0x6f1ae8,8))==struct.pack('<II',0xe51ff004,
                MODULE+names['wl_smithy'])
    # The smithy's top menu gets the fifth row under KatSmithy.
    cursor=SMITHY+0x1f64
    word(SMITHY+4,1)
    u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]))
    word(SMITHY+0x6c,0)
    call(GAME+0x54edec,cursor,4,1,0)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5
    word(SMITHY+4,3)
    # R3 stays off the crafting screens KatSmithy takes. It leaves the upgrade screen to the game.
    press()
    sounds.clear()
    smithy_row(0x03)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert not sounds,'weapon and armor crafting belong to that mod'
    assert (131,'Toggle Wishlist') not in extras(),'no right-stick label on that mod\'s screen'
    smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),))
    call(MODULE+names['wl_smithy'],SMITHY)
    smithy_row(0x001907,index=2,number=6,level=4,category=3,materials=((862,2),))
    call(MODULE+names['wl_smithy'],SMITHY)
    smithy_row(0x05,index=1,number=2825,level=0,category=0,materials=((341,1),))
    call(MODULE+names['wl_smithy'],SMITHY)
    # Decorations stay the game's screen under KatSmithy, and R3 there is WishFinder's: the label shows.
    assert (131,'Toggle Wishlist') in extras(),'decorations stay WishFinder\'s'
    assert sounds==[1,1,1],sounds
    press(0)
    tick()
    assert disk.count(b'entry =')==3,disk
if bridge:
    # The version 2 calls a smithy bridge makes. KatSmithy owns the weapon list here, so the
    # node only exists because the chained hook publishes it.
    ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
    def node_read():
        ok=ret_of('wishfinder_smithy_node',NODE)
        return bool(ok),struct.unpack('<IHHBBH4s',bytes(u.mem_read(NODE,16)))
    assert ret_of('wishfinder_api_version')==9,(
        'the v4 node, step, parent, ownership and sound reads, v5 chain targets, v6 armor, v8 table, v9 parent record')
    # The smithy reads log nothing: their diagnostics went with the accepted build.
    assert not [m for m in startup_logs if m.startswith('WishFinder gear')],startup_logs[-4:]
    ok,fields=node_read()
    assert ok and fields[:3]==(3,7,59) and fields[3:5]==(0,0) and fields[6]==b'\0'*4,fields
    frame=fields[5]
    # The weapon-list row the bridge samples, read twice as the hook leaves it.
    smithy_row(0x03,index=1,number=6,level=2,category=14)
    call(MODULE+names['wl_smithy'],SMITHY)
    ok,fields=node_read()
    assert ok and fields[:6]==(3,14,6,0,0,frame+1),'the node carries no level: the game has none'
    call(MODULE+names['wl_smithy'],SMITHY)
    assert node_read()[1][5]==frame+2,'every fill counts a frame'
    tick(2)
    assert node_read()[0],'two updates still hand the node out'
    tick(1)
    assert not node_read()[0],'the third update without a fill closes the session'
    assert not [m for m in startup_logs if 'fills in that session' in m],startup_logs[-4:]
    # A weapon-list row of an unwritten number still stores the state and says the row is empty.
    smithy_row(0x03,index=2,number=0,level=0,category=14)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert node_read()[1][:3]==(3,14,0),'an empty row is not a weapon'
    # Another screen, another mod's object and an unused category leave the node alone: it is
    # still the empty row from the update above, at the same frame.
    kept=node_read()[1]
    for state,vtable,category in [(0x05,0x177d988,14),(0x001907,0x177d988,14),(0x03,0x177d988,12),(0x03,0x178fcc8,14)]:
        word(SMITHY,GAME+vtable)
        smithy_row(state,index=1,number=6,level=2,category=category)
        call(MODULE+names['wl_smithy'],SMITHY)
        ok,fields=node_read()
        assert ok and fields==kept,f'state {state:08X} vtable {vtable:X} category {category}'
    word(SMITHY,GAME+0x177d988)
    # The level owned: the equipment box and the weapon in hand, never the WishFinder list.
    # The fixtures store the game's bits, which count from 0, so the player's level is one more.
    # Records past the first 2000 are read only in a grown box.
    in_box=owned if de_box or umhguex or owned_at+len(owned)<=2000 else []
    want=max([level+1 for kind,level,number in in_box if kind==14 and number==6]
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
        assert ok and entry[0]==(1<<30)|(14<<16)|6 and entry[1:9]==(413,1403,1409,1412,3,6,4,2),(entry,
                'a derive the create file does not price')
        ok,entry=step(20,12,3)
        assert ok and entry[0]==(1<<30)|(2<<24)|(20<<16)|12 and entry[1:9]==(602,710,0,0,1,3,0,0),entry
        # A step made on the upgrade screen reports kind 1 and still leaves the list.
        ok,entry=step(14,6,2)
        assert ok
        assert ret_of('wishfinder_add',ENTRY)
        tick()
        assert ret_of('wishfinder_search',0,(1<<30)|(1<<24)|(14<<16)|6),'the step is listed'
        # The kind 0 twin of the same row level: a level is listed once, by the route listed first.
        twin=struct.pack('<I4H4B48s',(1<<24)|(14<<16)|6,*(entry[1:9]),entry[9])
        u.mem_write(ENTRY,twin)
        assert ret_of('wishfinder_add',ENTRY)
        tick()
        assert not ret_of('wishfinder_search',0,(1<<24)|(14<<16)|6),'the twin of a listed level is not added'
        smithy_row(0x07,index=1,number=6,level=1,category=14,selected=1)
        call(MODULE+names['wl_equipment_done'],SMITHY)
        tick()
        assert not ret_of('wishfinder_search',0,(1<<30)|(1<<24)|(14<<16)|6),'an upgrade clears the kind 1 step'
        # The kind 0 key alone, as a list saved by an older WishFinder holds it: the upgrade clears it too.
        u.mem_write(ENTRY,twin)
        assert ret_of('wishfinder_add',ENTRY)
        tick()
        assert ret_of('wishfinder_search',0,(1<<24)|(14<<16)|6),'the kind 0 key is listed'
        smithy_row(0x07,index=1,number=6,level=1,category=14,selected=1)
        call(MODULE+names['wl_equipment_done'],SMITHY)
        tick()
        assert not ret_of('wishfinder_search',0,(1<<24)|(14<<16)|6),'an upgrade clears its kind 0 twin'
        assert not [m for m in startup_logs if 'finish key' in m],startup_logs[-3:]
    else:
        # No table: one line says what went wrong, and no step reads until a town load.
        tick(30)
        assert sum("the game's smithy tables are not in its files" in m for m in startup_logs)==1,startup_logs[-3:]
    # The weapon a level-1 step derives from, and its absence for a craft the list prices.
    def parent(category,number,level):
        ok=ret_of('wishfinder_weapon_parent',category,number,level,ENTRY)
        packed=read(ENTRY) if ok else None
        # The record call gives the same parent, or refuses with it.
        assert ret_of('wishfinder_weapon_parent_full',category,number,level,ENTRY)==ok
        if ok:
            kind,parent_number,parent_level,tail=struct.unpack('<HHB3s',bytes(u.mem_read(ENTRY,8)))
            assert (kind<<16|parent_number<<8|parent_level,tail)==(packed,bytes(3))
        return bool(ok),packed
    if steps_ok:
        assert parent(14,6,1)==(True,(14<<16)|(1<<8)|3),'the weapon its level-1 step derives from'
        assert parent(14,6,2)==(False,None),'an upgrade continues from the level below'
        assert parent(14,7,1)==(False,None),'a step the list crafts on its own'
        assert parent(14,8,1)==(False,None),'a number the fixture gives no row for'
        # A chain target: 14/6 level 2 needs its own level 1, and the parent 14/1 up to level 3.
        target,own_step,parent_step=(1<<30)|(1<<24)|(14<<16)|6,(1<<30)|(14<<16)|6,(2<<24)|(14<<16)|1
        pack=lambda key:struct.pack('<I4H4B48s',key,413,0,0,0,3,0,0,0,b'Step')
        for key in (own_step,parent_step):
            u.mem_write(ENTRY,pack(key))
            assert ret_of('wishfinder_add',ENTRY)
        u.mem_write(ENTRY,pack(target))
        assert ret_of('wishfinder_target',ENTRY)
        tick()
        assert ret_of('wishfinder_protected',own_step) and ret_of('wishfinder_protected',parent_step)
        assert not ret_of('wishfinder_protected',target) and not ret_of('wishfinder_protected',0x12345678)
        assert f'target = {target:08X}'.encode() in disk,disk
        panel_text.clear()
        call(MODULE+names['forge_onImGuiRender'])
        joined='\n'.join(panel_text)
        assert 'Upgrade: Step lv2 (chain)' in joined and 'Upgrade: Step lv1 (needed for Step lv2)' in joined,joined
        assert ret_of('wishfinder_remove',own_step)
        tick()
        assert ret_of('wishfinder_search',0,own_step),'a step its target needs stays'
        # R3 on the Upgrade Equipment screen is refused the same way, with the deny tone.
        press()
        sounds.clear()
        smithy_row(0x001907,index=1,number=6,level=0,category=14,materials=((413,3),))
        call(MODULE+names['wl_smithy'],SMITHY)
        press(0)
        tick()
        assert sounds==[3] and ret_of('wishfinder_search',0,own_step),sounds
        # Removing the target takes its whole chain.
        assert ret_of('wishfinder_remove',target)
        tick()
        assert not any(ret_of('wishfinder_search',0,k) for k in (target,own_step,parent_step))
        assert b'target =' not in disk,disk
    for bad in (12,6,1),(14,6,0),(14,0,1):
        assert not ret_of('wishfinder_weapon_parent',*bad,ENTRY),'not a weapon table, no level, no number'
        assert not ret_of('wishfinder_weapon_parent_full',*bad,ENTRY),bad
    assert not ret_of('wishfinder_weapon_parent_full',14,6,1,ENTRY+1),'an unaligned record'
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
    half(SMITHY+0x5e,1172)
    call(MODULE+names['wl_smithy'],SMITHY)
    ok,node=node_read()
    assert ok and node[1:3]==(1,1172),node
    ok,armor=smithy_entry()
    assert ok and armor[0]==(1<<16)|1172,(ok,armor)
    assert armor[1:9]==(1300,1303,0,0,2,3,0,0),'the row\'s own materials; an item past the table is dropped'
    half(SMITHY+0x5e,1173)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert not smithy_entry()[0],'a row that does not name the window\'s number is not the piece'
    smithy_row(0x03,index=2,number=6,level=0,category=14)
    half(SMITHY+0x5e,6)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert not smithy_entry()[0],'a weapon row is a display slot, never an entry'
    assert not ret_of('wishfinder_smithy_entry',ENTRY+1)
    # Any piece of a set, from the shipped table: the chest of set 1172, keyed as its forge row is.
    if steps_ok:
        ok=ret_of('wishfinder_armor_piece',2,1172,ENTRY)
        piece=struct.unpack('<I4H4B48s',bytes(u.mem_read(ENTRY,64)))
        assert ok and piece[:9]==((2<<16)|1172,1300,1303,0,0,2,3,0,0),piece
        for bad in (1,1172),(2,1173),(6,1172),(2,0):
            assert not ret_of('wishfinder_armor_piece',*bad,ENTRY),bad
    assert not ret_of('wishfinder_armor_piece',2,1172,ENTRY+1)
    for kind in (0,1,2):
        assert ret_of('wishfinder_smithy_sound',kind)
    assert sounds==[1,2,3] and not ret_of('wishfinder_smithy_sound',3),sounds
    CASES+=1
    raise Finished({'case':label,'bridge_api':True,'node_frames':frame+2,'owned':want,
                     'steps':3 if steps_ok else 0,'table':weapon,'gear':gear,'singletons':singletons})
if flow=='api sync':
    # The API: a plugin syncs its own entries, which show tagged, are searchable and never saved.
    ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
    assert ret_of('wishfinder_api_version')==9,(
        'the version 1 calls and entry are unchanged; the node, step, parent and sound reads need 4')
    owner=struct.unpack('<I',b'TST\0')[0]
    # The old file's list goes to every save slot, so count the first hunter's.
    entries=lambda: disk.split(b'[Hunter 2]')[0].count(b'entry =')
    own=entries()
    buf=DATA+0x1a0000
    def api(key,items,name):
        items=list(items)+[(0,0)]*(4-len(items))
        return struct.pack('<I4H4B48s',key,*[i for i,_ in items],*[c for _,c in items],name.encode())
    u.mem_write(buf,api(0x41000008,[(318,5),(321,5)],'Defender')+api(0x41000108,[(323,3)],'Defender'))
    assert not ret_of('wishfinder_sync',0,buf,2) and not ret_of('wishfinder_sync',owner,buf+2,2)
    assert not ret_of('wishfinder_sync',owner,buf,0x4000001),'a count whose size passes 32 bits'
    assert ret_of('wishfinder_sync',owner,buf,2)
    tick()
    assert ret_of('wishfinder_search',owner,0x41000108) and not ret_of('wishfinder_search',0,0x41000108)
    assert entries()==own and b'Defender' not in disk,disk
    panel_text.clear()
    call(MODULE+names['forge_onImGuiRender'])
    joined='\n'.join(panel_text)
    assert '[TST] Upgrade: Defender' in joined and f'WishFinder ({own})' in joined,joined
    assert ret_of('wishfinder_sync',owner,buf,0)
    tick()
    assert not ret_of('wishfinder_search',owner,0x41000108)
    # Add and remove act for the player: saved, and found under owner 0.
    assert not ret_of('wishfinder_add',buf+2)
    assert ret_of('wishfinder_add',buf)
    tick()
    assert ret_of('wishfinder_search',0,0x41000008) and b'entry = 41000008 318:5 321:5 0:0 0:0 | Defender' in disk,disk
    assert ret_of('wishfinder_add',buf)
    tick()
    assert disk.count(b'41000008')==1,'adding a listed key changes nothing'
    assert ret_of('wishfinder_remove',0x41000008)
    tick()
    assert not ret_of('wishfinder_search',0,0x41000008) and b'41000008' not in disk
    # A synced list of any length, each entry with a material of its own.
    many=lambda count,first:b''.join(api(first+i,[(i+1,1)],'Filler') for i in range(count))
    for count in (65,300):
        u.mem_write(buf,many(count,0x41001000))
        assert ret_of('wishfinder_sync',owner,buf,count)
        tick()
        assert ret_of('wishfinder_search',owner,0x41001000+count-1),count
        assert not ret_of('wishfinder_search',owner,0x41001000+count),count
    panel_text.clear()
    call(MODULE+names['forge_onImGuiRender'])
    materials=panel_text[panel_text.index('Materials (owned / needed)')+1:panel_text.index('Quest pins')]
    assert len(materials)>=300,'every material is listed: %d'%len(materials)
    assert ret_of('wishfinder_sync',owner,buf,0)
    tick()
    # One update carries a list of any length each way, and it is saved whole.
    saved=entries()
    for i in range(300):
        u.mem_write(buf,api(0x42000000+i,[(318,1)],'Filler'))
        assert ret_of('wishfinder_add',buf),i
    tick()
    assert entries()==saved+300,entries()
    assert all(ret_of('wishfinder_search',0,0x42000000+i) for i in (0,63,64,255,256,299))
    assert all(ret_of('wishfinder_remove',0x42000000+i) for i in range(300))
    tick()
    assert entries()==saved,entries()
    # A list past 64 KB needs the save data's room, and a refused save leaves the file alone and is told once.
    free_space=1<<19
    for i in range(1600):
        u.mem_write(buf,api(0x43000000+i,[(318,1)],'Filler'))
        assert ret_of('wishfinder_add',buf),i
    before=disk
    call(MODULE+names['forge_onUpdate'],0x3f800000)
    assert disk==before,'nothing written'
    flag=lambda part:u.mem_read(MODULE+next(v for k,v in names.items() if part in k),1)[0]
    assert flag('11SAVE_FAILED')==1
    CASES+=1
    raise Finished({'case':label,'api':True})
if kat:
    # KatSmithy's own screens stay its own; nothing here is saved beyond the two rows.
    CASES+=1
    raise Finished({'case':label,'kat':True})
