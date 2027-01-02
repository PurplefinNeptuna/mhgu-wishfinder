# Beside umhguex: its quests, rewards and monster files in the quest table, its weapon type in the weapon table.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
if expansion:
    assert bytes(u.mem_read(GAME+0xbca65c,8))==struct.pack('<II',0xe51ff004,MODULE+names['wl_resource_stream'])
    # The tables in the game's files take 6 updates, long before a town loads its own.
    tick(6)
    smithy_loaded[0]=True
    for resource,records in SMITHY_TABLES:
        word(resource+0x64,len(records)//SMITHY_SIZES[resource])
        word(resource+0x6c,resource+0x100)
        u.mem_write(resource+0x100,records)
    tick(2)
    assert asked==[f'loc\\arc\\quest\\q{quest:07}' for quest in ADDED_QUESTS],asked
    assert 'WishFinder found umhguex: 2 quests, 1 reward lists' in startup_logs,startup_logs
    assert any('built: 4 quest files, 0 skipped' in m for m in startup_logs),startup_logs
    installed=next(int(line.split()[0],16) for line in SYMBOLS if line.endswith('::EXPANSION'))
    assert u.mem_read(MODULE+installed,1)==b'\2'
    missed=[m for m in startup_logs if 'could not be read this time' in m]
    assert read(MODULE+names['wl_resource_stream_original'])==ENGINE+0x800+24*16
    if missing_quest:
        assert len(missed)==1 and cache_disk is None,'an incomplete table is not kept for the next start'
    else:
        assert not missed,missed
        got=quest_lists(cache_disk[20:])
        assert got[1600001]==lists(g=[1303],r=[1303],l=[1300,375],a=[537],f=[375]),got[1600001]
        assert got[207][0]=={537},'its quest replaces the game\'s file'
    # Its weapon rows: number 16 forged and number 18 derived from it at level 3, in tables 18 and 24 (the type less 7).
    steps=[m for m in startup_logs if m.startswith('WishFinder weapon table built from the loaded')]
    assert steps and steps[-1].split(': ')[1].startswith('26 rows'),steps
    published=next(int(line.split()[0],16) for line in SYMBOLS if line.endswith('::WEAPON_TABLE'))
    table=struct.unpack('<3I',u.mem_read(read(MODULE+published),12))
    bytes_at=next(at for at in table if at>0x10000 and bytes(u.mem_read(at,4))==b'WLWP')
    found=bytes(u.mem_read(bytes_at,0x1000))
    forge=lambda number:struct.pack('<HHBBHBx2H',number,0x8001,1,0,0,0,1300,2)
    derive=lambda table,parent:struct.pack('<HHBBHBx2H',18,1,1,table,parent,3,1303,4)
    assert forge(16)+derive(18,16) in found and derive(24,300)+forge(300) in found,'the derive is the chain'
    ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
    # The public calls take its types, and the record call a parent number past one byte.
    for kind,number in (25,16),(31,300):
        assert ret_of('wishfinder_weapon_step',kind,18,1,ENTRY) and read(ENTRY)==1<<30|kind<<16|18,hex(read(ENTRY))
        assert ret_of('wishfinder_weapon_step',kind,number,1,ENTRY) and read(ENTRY)==kind<<16|number,hex(read(ENTRY))
        assert ret_of('wishfinder_weapon_parent_full',kind,18,1,ENTRY)
        assert struct.unpack('<HHB3s',bytes(u.mem_read(ENTRY,8)))==(kind,number,3,bytes(3))
    assert ret_of('wishfinder_weapon_parent',25,18,1,ENTRY) and read(ENTRY)==25<<16|16<<8|3
    assert not ret_of('wishfinder_weapon_parent',31,18,1,ENTRY),'300 does not fit the packed answer'
    for kind in (12,22,24,32):
        assert not ret_of('wishfinder_weapon_step',kind,18,1,ENTRY),kind
    # The Smithy row of an added type.
    smithy_row(0x03,index=1,number=18,level=0,category=26)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert ret_of('wishfinder_smithy_node',NODE)
    assert struct.unpack('<IHH',bytes(u.mem_read(NODE,8)))==(3,26,18)
    # Everyone else's streams reach the game.
    passed=[]
    doubles[ENGINE+0x800+24*16]=lambda r:passed.append(tuple(r)) or 0x77
    call(GAME+0xbca65c,1,2,3,EXPANSION+0x1500)
    assert passed==[(1,2,3,EXPANSION+0x1500)] and u.reg_read(arm.UC_ARM_REG_R0)==0x77,passed
    CASES+=1
    raise Finished({'case':label,'umhguex_quests':len(asked)})
