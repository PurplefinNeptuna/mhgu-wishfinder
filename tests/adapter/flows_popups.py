# The cases that end early, second half: welcome, popups, the Korean patch, the pickup jingle, save slots,
# reload and the quest table.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
if flow=='welcome':
    # The first arrival after start-up opens the welcome window, once per launch; the ready lines wait for it.
    # LLVM may give a static it rewrote a suffix (`13WELCOME_ASKED.0`, `12WELCOME_OPEN.llvm.N`).
    native=lambda n:MODULE+next(v for k,v in names.items()
                                if re.sub(r'(\.\d+)?(\.llvm\.\d+)?$','',k).endswith(n) and '6native' in k)
    flag=lambda n:u.mem_read(native(n),1)[0]
    word(TOWN_VT+0x360,GAME+0x28806c)
    word(QUEST_VT+0x360,GAME+0x3015e0)
    box.update({341:1,396:2,318:5,413:3,414:3})
    tick()
    # Without a rendered frame during the stay nothing opens: only the render pass can close the window.
    word(PLAYER_BASE,TOWN_VT)
    tick(90)
    assert not flag('12WELCOME_OPEN') and len(popups)==3,popups
    # A file from before the window gains its line on the next save tick, so the player can see the setting.
    assert b'[Welcome]\nshow = on\n' in disk and b'| Defender' in disk,disk
    word(PLAYER_BASE,QUEST_VT)
    tick()
    popups.clear()
    groups.clear()
    word(PLAYER_BASE,TOWN_VT)
    tick(10)
    call(MODULE+names['forge_onImGuiFreeRender'])
    tick(79)
    assert not flag('12WELCOME_OPEN')
    tick()
    assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1 and popups==[],popups
    tick(30)
    assert popups==[],'the popup waits for the window'
    # The game's legend icons, read once when the window opened: the four cells, untiled, in order.
    # The pictures' pieces and names, read once when the window opened: published with the atlas's pixels, every
    # texture streamed and every text table found (no log line). The cut itself is checked in core::texture.
    assets=read(native('9IMITATION'))
    assert assets and read(assets),'the packed atlas'
    assert 'loc/arc/quest/gq.arc' in app_reads and not [m for m in startup_logs if 'pictures go' in m
                                                        or 'plain shapes' in m],startup_logs[-3:]
    if welcome_saved is None:
        # Saved once, in a commit of its own, for the next opening.
        assert welcome_disk[:4]==b'WFWI' and welcome_commits==1,(welcome_disk and welcome_disk[:4],welcome_commits)
        WELCOME_FILE=welcome_disk
    else:
        # Read back: nothing streamed or saved again.
        assert ('WishFinder welcome pictures read from the save' in startup_logs and welcome_commits==0
                and welcome_disk==welcome_saved),startup_logs[-3:]
    # While blocked, the hook after sPad::move empties the nine pad records' input (66 bytes from +400 of
    # each 2896-byte record from +0x40) and leaves the rest of the object alone.
    pad=DATA+0xc00000
    u.mem_write(pad,b'\xab'*0x6000)
    gadget=DATA+0xc10000
    word(gadget,0xe12fff1e)
    saved_original=read(MODULE+names['wl_pad_original'])
    word(MODULE+names['wl_pad_original'],gadget)
    call(MODULE+names['wl_pad'],pad)
    for i in range(9):
        record=pad+0x40+i*2896
        assert bytes(u.mem_read(record+400,66))==bytes(66),i
        assert u.mem_read(record+399,1)==b'\xab' and u.mem_read(record+466,1)==b'\xab',i
    # Unblocked, the hook writes nothing.
    u.mem_write(pad,b'\xab'*0x6000)
    u.mem_write(native('13INPUT_BLOCKED'),b'\0')
    call(MODULE+names['wl_pad'],pad)
    assert bytes(u.mem_read(pad,0x6000))==b'\xab'*0x6000
    # A render pass that stops would leave the game without input: 60 pad updates with no frame drawn
    # close the window and end the block.
    u.mem_write(native('13INPUT_BLOCKED'),b'\1')
    for _ in range(59):
        call(MODULE+names['wl_pad'],pad)
    assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1
    call(MODULE+names['wl_pad'],pad)
    assert flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==0
    word(MODULE+names['wl_pad_original'],saved_original)
    # Closed: the ready lines go out on the next update.
    tick()
    assert len(popups)==3 and groups==[(0,3)],(popups,groups)
    # "Never show again" saves show = off with the list.
    u.mem_write(native('13WELCOME_NEVER'),b'\1')
    tick(3)
    assert b'[Welcome]\nshow = off\n' in disk and b'| Defender' in disk,disk
    # Back from a quest: the popup alone, no second window.
    word(PLAYER_BASE,QUEST_VT)
    tick()
    word(PLAYER_BASE,TOWN_VT)
    popups.clear()
    tick(90)
    assert not flag('12WELCOME_OPEN') and len(popups)==3,popups
    # Purple-lib (API version 4) takes one Village/Hub topic whose `open` asks for the window, which opens with
    # show = off once the arrival is over, on its first page, with its pictures read again.
    table=DATA+0xc20000
    u.mem_write(table,struct.pack('<I7I',4,PURPLE_LIB+4,PURPLE_LIB,*[PURPLE_LIB+0x10+4*i for i in range(1,6)]))
    call(MODULE+names['purplelib_on_register'],table)
    call(MODULE+names['purplelib_on_register'],table)
    assert len(help_records)==1,'one topic, however often Purple-lib calls'
    size,_,category,pages,title,page,open_=struct.unpack('<7I',help_records[0])
    assert (size,category,pages)==(28,18,1) and open_,help_records
    call(title,0,0)
    assert text(u,u.reg_read(arm.UC_ARM_REG_R0))=='WishFinder'
    call(page,0,0,0)
    assert text(u,u.reg_read(arm.UC_ARM_REG_R0))=='WishFinder'
    # LLVM may suffix a static's name (`4PAGE.0.llvm.N`).
    window=lambda n:MODULE+next(v for k,v in names.items() if '7welcome'+n+'.' in k or k.endswith('7welcome'+n))
    old_assets=read(native('9IMITATION'))
    u.mem_write(window('4PAGE'),struct.pack('<I',3))
    call(open_,0)
    assert not flag('12WELCOME_OPEN'),'open only asks; the update opens it'
    for _ in range(4):
        call(MODULE+names['forge_onImGuiFreeRender'])
    reads=sum('welcome pictures read from the save' in m for m in startup_logs)
    tick()
    assert (flag('12WELCOME_OPEN')==flag('13INPUT_BLOCKED')==1
            and not flag('13WELCOME_ASKED')),'the topic opens the window'
    assert read(window('4PAGE'))==0 and u.mem_read(window('12WAIT_RELEASE'),
                                                   1)[0]==1,'a new window starts on its first page'
    tick()
    assets=read(native('9IMITATION'))
    assert assets and assets!=old_assets and read(assets),'pictures read again'
    assert log_level>1 or sum('welcome pictures read from the save' in m for m in startup_logs)==reads+1
    assert b'[Welcome]\nshow = off\n' in disk,'opening from Help leaves the setting alone'
    # The Mod Options page: eleven Off/On rows named from the text file (the pin rows by the legend, fishing after
    # secret area gathering there), then the R Stick/L Stick row, get and set on the published settings, the file
    # saved when the page closes.
    assert len(option_records)==1,'one page'
    size,_,_,count,row,get,set_,closed,value_text,action=struct.unpack('<10I',option_records[0])
    assert (size,count,value_text,action)==(40,12,0,0) and row and get and set_ and closed,option_records
    out=DATA+0xc21000
    rows=[]
    helps=[]
    for i in range(12):
        u.mem_write(out,bytes(40))
        call(row,0,0,i,out)
        assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==1,i
        name,help_,labels,label_count=struct.unpack('<4I',u.mem_read(out,16))
        values=['R Stick','L Stick'] if i==11 else ['Off','On']
        assert label_count==2 and help_ and [text(u,read(labels)),text(u,read(labels+4))]==values,i
        rows.append(text(u,name))
        helps.append(text(u,help_))
    assert rows[2]=='Large monster' and rows[4]=='Intruder monster','the legend without its bracket'
    assert helps[9]=='Opens the welcome window the first time you\r\narrive after loading a save.',helps[9]
    assert rows[0]=='Guaranteed quest reward' and rows[6:]==['Fishing','Secret area gathering','Ready-to-craft popup',
            'Welcome window','Wishlist pickup sound','Wishlist button'],rows
    call(row,0,0,12,out)
    assert u.reg_read(arm.UC_ARM_REG_R0)&0xff==0,'twelve rows only'
    value=lambda i:(call(get,0,i),u.reg_read(arm.UC_ARM_REG_R0))[1]
    assert (value(2),value(8),value(9),value(10),value(11))==(1,1,0,
            1,0),'large monster, the popup and the jingle on, the welcome window off, the right stick'
    saves=commits
    call(set_,0,2,0)
    assert value(2)==0 and not read(native('7ENABLED'))>>2&1,'applied at once'
    tick(2)
    assert commits==saves,'saved only when the page closes'
    call(set_,0,10,0)
    assert value(10)==0 and not read(native('6JINGLE'))&0xff,'the jingle off at once'
    call(set_,0,11,1)
    assert value(11)==1 and read(native('10LEFT_STICK'))&0xff,'the left stick at once'
    call(closed,0)
    tick()
    assert (b'large_monster = off' in disk and b'[Welcome]\nshow = off\n' in disk
            and b'[Pickup]\njingle = off\n' in disk and b'[Smithy]\nstick = left\n' in disk),disk
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'welcome':True})
if flow=='notices off':
    # The popup is on by default; a list saved with `notify = off` never queues a line.
    word(TOWN_VT+0x360,GAME+0x28806c)
    box.update({341:1,396:2,318:5,413:3,414:3})
    tick()
    word(PLAYER_BASE,TOWN_VT)
    tick(200)
    assert popups==[] and groups==[],popups
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'arrival_lines':0})
if flow=='notices many':
    # Eight ready lines go out as one popup of six, then one of two on the next update.
    word(TOWN_VT+0x360,GAME+0x28806c)
    box.update({341:1,396:2,318:5,413:3,414:3})
    tick()
    word(PLAYER_BASE,TOWN_VT)
    tick(90)
    assert groups==[(0,6)],groups
    tick()
    assert groups==[(0,6),(6,2)] and len(popups)==8,(groups,popups)
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'arrival_lines':8})
if flow=='korean':
    # A Korean patch's English text (MHGU-Korean 1.0.5's own CommonMsg table) reads as Korean, though the session
    # byte says English: the plugin checks once, reads lang_kor.txt and words the popup with it.
    word(TOWN_VT+0x360,GAME+0x28806c)
    box.update({341:1,396:2,318:5,413:3,414:3})
    tick(40)
    assert 'plugins/wishfinder/lang/lang_kor.txt' in app_reads,app_reads
    assert sum("the game's English text is Korean" in m for m in startup_logs)==1,startup_logs[-3:]
    word(PLAYER_BASE,TOWN_VT)
    tick(90)
    assert popups[1][2]=="Defender lv1</COL> 제작 준비 완료<COL FF0000FF>",popups
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'korean':True})
if flow=='notices':
    # Arrival: nothing until the hunter has stood in the village for 90 updates, then one popup line per own entry
    # that can be made now, chain steps left out, the name and level red and the rest in the popup's colour.
    word(TOWN_VT+0x360,GAME+0x28806c)
    word(QUEST_VT+0x360,GAME+0x3015e0)
    box.update({341:1,396:2,318:5,413:3,414:3})
    tick()
    word(PLAYER_BASE,TOWN_VT)
    tick(89)
    assert popups==[],popups
    tick()
    want=[(0,99,"Crisis Jwl 1</COL> is ready to craft.<COL FF0000FF>",0),(0,99,
            "Defender lv1</COL> is ready to craft.<COL FF0000FF>",0),
                (0,99,"Step lv2</COL> is ready to craft.<COL FF0000FF>",0)]
    assert popups==want and groups==[(0,3)],(popups,groups)
    assert not [m for m in startup_logs if 'WishFinder arrival' in m],startup_logs[-3:]
    tick(200)
    assert len(popups)==3,'once per arrival'
    # A move between areas (the hunter gone while the next area loads) shows nothing again.
    word(PLAYER+0x1c,0)
    tick(5)
    word(PLAYER+0x1c,PLAYER_BASE)
    popups.clear()
    tick(120)
    assert popups==[],'not after an area change'
    # Back from a quest, while the game still refuses requests: the lines wait and go out once it takes them.
    word(PLAYER_BASE,QUEST_VT)
    tick()
    word(PLAYER_BASE,TOWN_VT)
    popups.clear()
    popup_refuse[0]=2
    tick(90)
    assert popups==[]
    tick()
    assert popups==[],'the second refusal'
    tick()
    assert popups==want,popups
    # Another language follows its own word order: French puts the name last.
    word(PLAYER_BASE,QUEST_VT)
    tick()
    u.mem_write(MEMBER+0xa5,b'\x02')
    word(PLAYER_BASE,TOWN_VT)
    popups.clear()
    tick(90)
    assert popups[1][2]=="</COL>Vous pouvez fabriquer : <COL FF0000FF>Defender lv1",popups
    u.mem_write(MEMBER+0xa5,b'\x00')
    tick(40)
    # Leaving before the game takes the lines drops them.
    word(PLAYER_BASE,QUEST_VT)
    tick()
    word(PLAYER_BASE,TOWN_VT)
    popups.clear()
    popup_refuse[0]=1000
    tick(90)
    word(PLAYER_BASE,QUEST_VT)
    popup_refuse[0]=0
    tick(3)
    assert popups==[],'no lines carried into a quest'
    # In a quest, a wishlisted pickup that completes an entry shows that entry at once, never its chain's step;
    # one that completes nothing shows nothing.
    box[318]=4
    box[413]=2
    tick(60)
    popups.clear()
    groups.clear()
    pick=lambda item:call(MODULE+names['wl_pouch_add'],POUCH,item,1,7)
    # The hook reads the count before the add, so each pick comes before the box changes.
    pick(413)
    box[413]=3
    tick()
    assert popups==[want[2]],'the step completes its target, which shows alone'
    pick(341)
    box[341]=2
    tick()
    assert popups==[want[2]],'Crisis Jwl 1 was ready already'
    pick(318)
    tick()
    assert popups==[want[2]],'a full pouch adds nothing'
    pick(318)
    box[318]=5
    tick()
    assert popups==[want[2],want[1]] and groups==[(0,1),(1,1)],(popups,groups)
    tick(60)
    assert len(popups)==2,'once per pickup'
    # Outside a quest a pickup shows nothing until the next arrival.
    word(PLAYER_BASE,TOWN_VT)
    box[318]=4
    tick(60)
    pick(318)
    box[318]=5
    popups.clear()
    tick(5)
    assert popups==[],popups
    word(PLAYER_BASE,0)
    press(0)
    # A save that fails is told once, in a quest or in town, and told again only after a save worked.
    word(PLAYER_BASE,TOWN_VT)
    tick(120)
    failed=[(0,99,"Couldn't save your wishlist.",0),(0,99,'The save data may be full.',0)]
    def change():
        assert call(MODULE+names['wishfinder_remove'],0xffffffff) is None
        u.mem_write(DATA+0x1a0000,struct.pack('<I4H4B48s',0x42000000+len(startup_logs),1,0,0,0,1,0,0,0,b'Filler'))
        call(MODULE+names['wishfinder_add'],DATA+0x1a0000)
    for _ in range(2):
        popups.clear()
        fs_fail='write'
        change()
        tick(120)
        assert popups==failed,popups
        fs_fail=''
        tick(60)
        assert popups==failed,popups
    CASES+=1
    raise Finished({'case':label,'arrival_lines':len(want)})
if flow=='pickup jingle':
    # The rare pickup jingle: a plain pickup jingle (2) right after an add the list still needs becomes item_gets02 (3),
    # once; after an unlisted add, or another jingle number, the request goes on unchanged. Nothing else about
    # sounds is logged.
    word(QUEST_VT+0x360,GAME+0x3015e0)
    word(TOWN_VT+0x360,GAME+0x28806c)
    word(PLAYER_BASE,QUEST_VT)
    mark=len(startup_logs)
    tick()
    SOUND_CONTROL=DATA+0x600800
    def add(item=1300):
        calls.clear()
        call(MODULE+names['wl_pouch_add'],POUCH,item,1,7)
        assert calls==[('pouch-original',(POUCH,item,1,7))] and u.reg_read(arm.UC_ARM_REG_R0)==1,calls
    def jingle(n):
        calls.clear()
        call(MODULE+names['wl_call_realtime_jingle'],SOUND_CONTROL,n,0,0)
        assert len(calls)==1 and calls[0][:2]==('sound-original',0x4ef090),calls
        return calls[0][2][1]
    add()
    assert jingle(2)==3 and jingle(2)==2,'swapped once'
    add(999)
    assert jingle(2)==2,'unlisted'
    add()
    assert jingle(4)==4 and jingle(2)==2,'not the shard or carry jingles'
    add()
    assert jingle(1)==3,'a full pouch: the swap prompt still offers it'
    add(999)
    assert jingle(1)==1,'unlisted, full pouch'
    add()
    tick()
    assert jingle(2)==2,'a note no jingle followed in its own update is dropped'
    tick(300)
    swaps=[m for m in startup_logs[mark:] if m.startswith('WishFinder pickup:')]
    jingle='WishFinder pickup: item 1300 is on the wishlist; rare jingle (item_gets02) in place of the game\'s'
    assert swaps==[jingle]*2,swaps
    assert not [m for m in startup_logs[mark:] if m.startswith(('WishFinder sound','WishFinder add:','WishFinder call:',
            'WishFinder slot:'))],startup_logs[-4:]
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'swaps':len(swaps)})
if flow=='save slots':
    # Each save slot keeps its own list, and the shown one follows sFestaSaveData +0x40 (from 0).
    ret_of=lambda f,*a:(call(MODULE+names[f],*a),u.reg_read(arm.UC_ARM_REG_R0))[1]
    listed=lambda key:ret_of('wishfinder_search',0,key)
    tower,jewel=0x0107003B,0x80060B09
    assert listed(tower) and not listed(jewel),'slot 1 until the game has its save object'
    assert b'[Hunter 2]\nentry = 80060B09 ' in disk,'the rewrite that adds the settings keeps slot 2'
    save_data=GAME+0x2161000
    word(GAME+0x188c76c,save_data)
    word(save_data,GAME+0x1754b20)
    word(save_data+0x40,1)
    writes=commits
    tick(2)
    assert listed(jewel) and not listed(tower),'slot 2 shown'
    assert commits==writes,'a switch writes nothing'
    assert 'WishFinder: using the wishlist of save slot 2' in startup_logs,startup_logs[-3:]
    word(save_data+0x40,3)
    tick(2)
    assert listed(jewel),'a value past the slots changes nothing'
    word(save_data,0)
    word(save_data+0x40,0)
    tick(2)
    assert listed(jewel),'another object changes nothing'
    word(save_data,GAME+0x1754b20)
    word(save_data+0x40,2)
    tick(2)
    assert not listed(jewel) and not listed(tower),'slot 3 is empty'
    # A change in slot 2 saves every slot's list, each under its own heading.
    word(save_data+0x40,1)
    tick(2)
    assert ret_of('wishfinder_remove',jewel)
    tick()
    tail=b"[Hunter 1]\nentry = 0107003B 1300:5 0:0 0:0 0:0 | Giant's Tower\n[Hunter 2]\n[Hunter 3]\n"
    assert disk.endswith(tail) and commits==writes+1,(disk,commits-writes)
    CASES+=1
    raise Finished({'case':label,'slots':3})
if flow=='reload':
    # A saved list comes back: pins show without any capture this session.
    row7()
    assert len(created)==2*7,len(created)
    press(0)
    CASES+=1
    raise Finished({'case':label,'reloaded':True})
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
    assert built==(['WishFinder quest table built: 2 quest files, 0 skipped, 1 updates'] if log_level<=1
                   else []),startup_logs[-4:]
    assert {'loc/arc/quest.arc','loc/arc/result.arc','loc/arc/quest/q0000207.arc','arc/enemy/em007_00.arc',
            'loc/arc/stage/map_com/m01.arc'}<=set(app_reads)
    assert 'loc/arc/quest/vq.arc' not in app_reads,'only q*.arc are quest files'
    row7()
    assert created,'a quest the built table lists gets its pin'
    quest_reads=lambda:[r for r in app_reads if r.startswith(('loc/arc/quest','arc/enemy/','loc/arc/stage/'))]
    reads=len(quest_reads())
    tick(3)
    assert len(quest_reads())==reads,'the quest table is built once'
    CASES+=1
    raise Finished({'case':label,'quest_table_built':QUEST_EXPECTED.hex()[:16]})
if not quest_build and table_ok:
    assert 'loc/arc/quest/q0000101.arc' not in app_reads,'a matching saved table is used as is'
if table_ok is not True:
    press()
    smithy_row(0x03)
    call(MODULE+names['wl_smithy'],SMITHY)
    tick(2)
    row7()
    assert not created and not [p for p in states if read(p+0x50) in (SHADOW_ID,PIN_ID)]
    assert sum('quest pins are off' in m or 'fishing table' in m for m in startup_logs)<=1,startup_logs[-3:]
    CASES+=1
    raise Finished({'case':label,'pins_off':True})
