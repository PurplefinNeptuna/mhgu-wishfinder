# The quest counter's rank, star and Deviant pages (src/native/counter_pages.rs): what each row's mark stands for.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The labels are lists made by the game's own text context 0xa416d0 and parser 0xa418c4, as the setter 0xa55228 runs
# them; the node allocator, the line layout, the font's resource lookup and its atlas call are doubles.
# The quest lists and unlocks are doubles too.
if flow=='board':
    BD=DATA+0xd20000
    COUNTER,SELECTOR,CLEAR,TEXTS,FONT,GLYPHS,CTX,GROUPS,APEX,LISTS,OBJS,CLEAN=(BD+x for x in (0,0x2000,0x2800,
            0x3000,0x5000,0x5100,0x6000,0x7000,0x7800,0x8000,0xa000,0xe000))
    PAGE=COUNTER+0x3c
    for first,last in [(0xa4146c,0xa41798),(0xa418c4,0xa42244),(0xa42430,0xa425d8),(0xa42d44,0xa42fb0),
                       (0xb35764,0xb35a00),(0xb82684,0xb82708),
                       (0x3bc9c8,0x3bc9cc),(0x3bc9e0,0x3bc9f8),(0x1650a2f,0x1650a3d),(0x162cdc5,0x162cde0),
                       (0x1650aa0,0x1650ab4),(0x1635288,0x16352b8)]:
        u.mem_write(GAME+first,native_image[first:last])
    byte=lambda at,v:u.mem_write(at,bytes([v]))
    # The game's own labels, by message, and two a mod adds.
    WORDS={104:'Low Rank Quests',103:'High Rank Quests',105:'G Rank Quests',45:'Special Permit',44:'Training',
           112:'Hunt of the Day'}
    LOW,HIGH,G,PERMIT,_,HUNT=WORDS.values()
    ADDED,OTHER='Apex Déviants','Arena Plus'
    for i,(message,name) in enumerate(WORDS.items()):
        u.mem_write(TEXTS+i*0x40,name.encode()+b'\0')
    message_text=lambda r:TEXTS+list(WORDS).index(r[2])*0x40
    # The font: records of 20 bytes by character, ascending.
    chars=sorted({ord(c) for name in [*WORDS.values(),ADDED,OTHER] for c in name})
    for i,c in enumerate(chars):
        word(GLYPHS+i*20,c)
    word(FONT,FONT+0x20)
    word(FONT+0x20+0x40,GAME+0x10ec)
    word(FONT+0x9c,len(chars))
    word(FONT+0xac,GLYPHS)
    nodes=[BD+0x10000]
    def new_node(r):
        nodes[0]+=0x40
        # The game's pool hands out nodes with their old contents.
        u.mem_write(nodes[0],bytes(4)+b'\x55'*0x3c)
        return nodes[0]
    def clear(r):
        u.mem_write(r[0],bytes(r[1]))
        return r[0]
    # What the counter would list: per list, per Deviant group, and the quests the player has unlocked.
    boards={}
    unlocked=set()
    def board(r):
        at=LISTS+r[1]*0x100
        for i,quest in enumerate(boards.get(r[1],())):
            word(at+i*4,quest)
        return at
    def stars(r):
        slots={1:[0,1],3:[6],4:[10]}[r[1]]
        u.mem_write(r[2],bytes(slots))
        return len(slots)
    def quest_data(r):
        # As the game's own: records of 0x110 bytes from [file + 0x6c], their count at +0x64.
        return read(r[0]+0x6c)+r[1]*0x110 if read(r[0]+0x64)>r[1] else 0
    doubles.update({GAME+0x55bc4c:message_text,GAME+0x55bc7c:message_text,GAME+0x10ec:lambda r:1,
                    GAME+0xba1f08:new_node,GAME+0xa537e0:lambda r:FONT,GAME+0x13efd7c:clear,
                    GAME+0xa42244:lambda r:0,GAME+0x3bc96c:board,
                    GAME+0x3bc9f8:lambda r:len(boards.get(r[1],())),GAME+0x54af8c:lambda r:int(r[0] in unlocked),
                    GAME+0x78484c:stars,GAME+0x508924:lambda r:1,GAME+0x65cb3c:lambda r:UI,
                    GAME+0x39b848:quest_data})
    # The counter's own draw, which the case has already done when it calls the hook.
    doubles[next(a for a,site in continuations.items() if site==0x782af8)]=lambda r:0
    traced|=set(doubles)
    starts[:]=sorted(traced)
    word(GAME+0x188ae38,SELECTOR)
    word(GAME+0x1897f78,CLEAR)
    word(GAME+0x1899220,BD+0xf000)
    # The text context asks whether the object is the Text subclass.
    word(GAME+0xa4174c+struct.unpack_from('<I',native_image,0xa41794)[0],UNUSED_TEXT_DTI)
    def group_lists(at):
        word(SELECTOR+0x1b4,at)
        for deviant in range(18):
            found=[i for i in range(16) if read(at+deviant*64+i*4)]
            half(SELECTOR+440+deviant*2,len(found))
    def write_label(object,name):
        encoded=name.encode()
        u.mem_write(CTX,bytes(0x100))
        u.mem_write(CTX+0x200,encoded+b'\0')
        call(GAME+0xa416d0,CTX,object,0xffffffff)
        call(GAME+0xa418c4,CTX,CTX+0x200,len(encoded))
        word(object+0xa4,u.reg_read(arm.UC_ARM_REG_R0))
    # A row's element: texts 3 and 4, of which a draw shows one. The hidden one keeps an old text.
    texts=[]
    for row_index,instance_index in enumerate([8,9,10,11,12,13,14,24]):
        at=OBJS+row_index*0x800
        word(INSTANCE_ARRAY+instance_index*4,at)
        word(at+0xd8,at+0x100)
        texts.append((at+0x200,at+0x400))
        for k,object in enumerate(texts[-1]):
            word(at+0x100+(3+k)*4,object)
            word(object,VFT+0x900)
            write_label(object,OTHER)
    symbol=lambda name:next(int(line.split()[0],16) for line in SYMBOLS if line.endswith('::counter_pages::'+name))
    marks=lambda:[read(MODULE+symbol('PAGE_SOURCES')+i*4) for i in range(8)]
    on=lambda:[int(m!=0) for m in marks()]
    def rank_page(names_shown,kinds,cursor=0,enabled=(1,1,1,1,1)):
        global gui_identity
        gui_identity=4
        byte(PAGE,1)
        for i in range(5):
            byte(PAGE+0x1171+i,kinds[i] if i<len(kinds) else 6)
            byte(PAGE+0x116c+i,enabled[i])
        byte(COUNTER+0x135a,len(names_shown))
        byte(COUNTER+0x1359,cursor)
        for i,name in enumerate(names_shown):
            shown=texts[i][i&1]
            word(shown+0x54,1)
            word(texts[i][1-(i&1)]+0x54,0)
            write_label(shown,name)
        call(MODULE+names['wl_list'],COUNTER)
        tick()
        return on()[:len(names_shown)]
    def reopen():
        tick(4)
    GAME_ROWS,KINDS=[LOW,HIGH,G,PERMIT,HUNT],[0,1,2,3,5]
    # Wanted: 101, 1101, 901, 555, both 40102 and its Apex quest. Not wanted: 601, 40101, 556.
    boards.update({1:[101],7:[601],11:[1101],0x17:[901]})
    for deviant,quests in {0:(40101,40102),3:(40401,40402)}.items():
        for i,quest in enumerate(quests):
            word(GROUPS+deviant*64+i*4,quest)
    word(APEX,2040102)
    group_lists(GROUPS)
    # No Deviant cleared: the first quest is locked, so a wanted later one marks nothing. G Rank's quest is locked too.
    unlocked.update({101,601,901,40102})
    assert rank_page(GAME_ROWS,KINDS)==[1,0,0,0,1],marks()
    # The first quest listed, the second follows.
    unlocked.add(40101)
    reopen()
    assert rank_page(GAME_ROWS,KINDS)==[1,0,0,1,1],marks()
    # A locked row never shows a mark.
    reopen()
    assert rank_page(GAME_ROWS,KINDS,enabled=(1,1,1,0,1))==[1,0,0,0,1],marks()
    # A mod's row before Special Permit: the game's rows keep their marks and the Apex row follows its own unlocks.
    apex_rows=[LOW,HIGH,G,ADDED,PERMIT,HUNT]
    reopen()
    assert rank_page(apex_rows,KINDS)==[1,0,0,0,1,1],marks()
    unlocked.add(2040102)
    reopen()
    assert rank_page(apex_rows,KINDS)==[1,0,0,1,1,1],marks()
    # Rows in another order.
    reopen()
    assert rank_page([HUNT,PERMIT,ADDED,G,HIGH,LOW],KINDS)==[1,1,1,0,0,1],marks()
    # Two added rows: neither can be told, so each waits until it is opened.
    two=[OTHER,LOW,HIGH,G,ADDED,PERMIT,HUNT]
    reopen()
    assert rank_page(two,KINDS)==[0,1,0,0,0,1,1],marks()
    def quest_page(*quests,listing=40):
        global gui_identity
        gui_identity=5
        byte(PAGE,5)
        byte(PAGE+7,listing)
        for i in range(8):
            file,data=CLEAN+i*0x80,CLEAN+0x800+i*0x110
            word(PAGE+0x38+i*4,file if i<len(quests) else 0)
            word(file+8,101)
            word(file+0x64,1)
            word(file+0x6c,data)
            word(data+8,quests[i] if i<len(quests) else 0)
        call(MODULE+names['wl_list'],COUNTER)
        tick()
    rank_page(two,KINDS,cursor=0)
    quest_page(556)
    quest_page(555)
    assert rank_page(two,KINDS)==[1,1,0,0,0,1,1],('the second page of its list counts',marks())
    quest_page(556)
    assert rank_page(two,KINDS)==[0,1,0,0,0,1,1],('opened again, only what it lists now counts',marks())
    # A game row opened adds nothing to a mod's row.
    rank_page(two,KINDS,cursor=1)
    quest_page(555)
    assert rank_page(two,KINDS)==[0,1,0,0,0,1,1],marks()
    # The Apex row opened: its Deviant page reads the lists the mod put behind the game's pointer.
    def deviant_page(*deviants):
        global gui_identity
        gui_identity=5
        byte(PAGE,10)
        byte(COUNTER+0x13a2,8)
        for i in range(18):
            u.mem_write(PAGE+0x117a+i*6,struct.pack('<HHBB',10 if i<len(deviants) else 0xffff,0,
                    deviants[i] if i<len(deviants) else 0,0))
        call(MODULE+names['wl_list'],COUNTER)
        tick()
        return on()
    rank_page(two,KINDS,cursor=4)
    group_lists(APEX)
    assert deviant_page(3,0)==[0,1,0,0,0,0,0,0],marks()
    group_lists(GROUPS)
    assert rank_page(two,KINDS)==[0,1,0,0,1,1,1],marks()
    # The game's Deviant page: a mark on each name with a wanted quest in its list, and the pin is on that row.
    assert deviant_page(3,0)==[0,1,0,0,0,0,0,0],marks()
    pins=lambda i:[p for p in (read(read(DATA+0x28000+i*0x200+0xd8)+j*4) for j in range(12,14))
                   if read(DATA+0x28000+i*0x200+0xd8)!=DATA+0x2a000+i*0x100 and read(p+0x50)==PIN_ID]
    assert not pins(0) and len(pins(1))==1 and states[pins(1)[0]]==1,'the pin is on the Deviant with a wanted quest'
    unlocked.discard(40101)
    reopen()
    assert deviant_page(0,3)==[0]*8,marks()
    assert states[pins(1)[0]]==0,'the reused row drops its pin'
    # A Deviant's own quests, which the game draws without the row builder: the rows still carry the names' pins.
    unlocked.add(40101)
    reopen()
    deviant_page(3,0)
    quest_page(40102,40101,listing=17)
    assert states[pins(0)[0]]==1 and states[pins(1)[0]]==0,'each row follows its own quest'
    # Pages 8 and 9 list no quests on the same rows.
    byte(PAGE,8)
    call(MODULE+names['wl_list'],COUNTER)
    assert states[pins(0)[0]]==0,'a page with no quests drops the pins'
    # The second page starts at its own records.
    unlocked.add(40101)
    half(COUNTER+0x13a4,1)
    reopen()
    assert deviant_page(1,2,4,5,6,7,8,9,0,3)==[1,0,0,0,0,0,0,0],marks()
    # The star page: list rows by their slot byte.
    gui_identity=4
    byte(PAGE,2)
    byte(PAGE+0x59,1)
    u.mem_write(PAGE+0x61,bytes([6,0,19,10]+[0xff]*4))
    call(MODULE+names['wl_list'],COUNTER)
    assert on()==[0,1,1,0,0,0,0,0],marks()
    CASES+=1
    raise Finished({'case':label,'counter_rows':len(two)})
