# A small umhguex: its plugin in memory with the tables it exports, its quest create and its weapon row lookups.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
if expansion:
    u.mem_map(EXPANSION,0x10000)
    # An NRO: the header names MOD0, which names the dynamic table; then the ELF hash, symbol and string tables.
    EXPORTS={'g_quest_defs':0x1000,'g_quest_count':0x1100,
             'g_rewards_event_rows':0x2000,'g_roster_monster_count':0x1104}
    strings,symbols_at=b'\0',[bytes(16)]
    for name,value in EXPORTS.items():
        symbols_at.append(struct.pack('<4I',len(strings),value,4,0x10011))
        strings+=name.encode()+b'\0'
    u.mem_write(EXPANSION+4,struct.pack('<I',0x100))
    u.mem_write(EXPANSION+0x10,b'NRO0')
    u.mem_write(EXPANSION+0x40,bytes(range(32)))
    u.mem_write(EXPANSION+0x100,b'MOD0'+struct.pack('<I',0x100))
    u.mem_write(EXPANSION+0x200,struct.pack('<12I',4,0x300,5,0x400,6,0x500,10,len(strings),11,16,0,0))
    # One bucket, whose chain runs through every symbol.
    u.mem_write(EXPANSION+0x300,struct.pack('<8I',1,5,1,0,2,3,4,0))
    u.mem_write(EXPANSION+0x400,strings)
    u.mem_write(EXPANSION+0x500,b''.join(symbols_at))
    # Two quests, 1600001 and the game's own 207 done over, and a capture of item 375 from its monster 0x1a8.
    ADDED_QUESTS={1600001:quest_arc(1600001,0x1a8,1303),207:quest_arc(207,0,537)}
    for i,quest in enumerate(ADDED_QUESTS):
        word(EXPANSION+0x1000+4*i,EXPANSION+0x1200+4*i)
        word(EXPANSION+0x1200+4*i,quest)
    word(EXPANSION+0x1100,len(ADDED_QUESTS))
    word(EXPANSION+0x1104,1)
    u.mem_write(EXPANSION+0x2004,struct.pack('<HB',0x1a8,10))
    u.mem_write(EXPANSION+0x2018,b'\x01')
    u.mem_write(EXPANSION+0x202a,struct.pack('<BBHBBH',100,1,375,255,0,0))
    hagi=bytearray(HAGI)
    hagi[28:30]=struct.pack('<H',1300)
    files['plugins/extend/enemies/em168_01.arc']=arc_file([('em168\\hagi_s0',TYPE_HAGI,bytes(hagi))])
    # Its create: a quest's archive goes through the manager's create from a stream with the caller's own path, as
    # create(manager, class, path, mode) -> 0xbca65c(manager, stream, class, path, 2); any other path answers 0.
    stub=bytes.fromhex('70402de908d04de20040a0e10150a0e10260a0e10200a0e12cc09fe53cff2fe1001050e20600000a'
                       '02c0a0e300c08de50400a0e10520a0e10630a0e10cc09fe53cff2fe108d08de27080bde8')
    u.mem_write(QUEST_CREATE,stub+struct.pack('<2I',ENGINE+0xf00,GAME+0xbca65c))
    asked=[]
    def quest_stream(r):
        path=text(u,r[0])
        asked.append(path)
        quest=int(re.fullmatch(r'loc\\arc\\quest\\q(\d{7})',path)[1])
        if quest==missing_quest:
            return 0
        archive=ADDED_QUESTS[quest]
        u.mem_write(EXPANSION+0x4000,struct.pack('<4I',0,EXPANSION+0x5000,0,len(archive)))
        u.mem_write(EXPANSION+0x5000,archive)
        return EXPANSION+0x4000
    doubles[ENGINE+0xf00]=quest_stream
    word(GAME+0x2126a64,RESOURCES)
    word(RESOURCES,EXPANSION+0x1400)
    word(EXPANSION+0x1400+0x30,QUEST_CREATE)
    u.mem_write(EXPANSION+0x1500,b'rArchive\0')
    word(GAME+0x2124df0+4,EXPANSION+0x1500)
    # Type 25 and the highest a box record holds, 31: number 16 forged, number 18 derived from it at its level 3, and
    # nothing at 17. Type 31's parent is number 300 instead, past one byte.
    ADDED_ROWS={0x6f9658:{0:create(1,16,[(1300,2)])},
                0x70153c:{0:process(16,1,[]),1:process(18,1,[(1303,4)])},
                0x13c208:{16:base([(3,18)])}}
    FAR_ROWS={0x6f9658:{0:create(1,300,[(1300,2)])},
              0x70153c:{0:process(18,1,[(1303,4)]),1:process(300,1,[])},
              0x13c208:{300:base([(3,18)])}}
    def added_row(site):
        def look(r):
            row=(ADDED_ROWS if r[1]==25 else FAR_ROWS)[site].get(r[2]) if r[1] in (25,31) else None
            if row is None:
                return EQUIP_OBJECT if site==0x13c208 and 0<r[1]<25 else 0
            u.mem_write(EXPANSION+0x6000,row)
            return EXPANSION+0x6000
        return look
    for site in ADDED_ROWS:
        word(GAME+site,0xe51ff004)
        doubles[GAME+site]=added_row(site)
