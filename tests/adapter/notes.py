# Hunter's Notes: the menu row and the page on the Item Pouch screen.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# Hunter's Notes, in the village menu and the in-quest one: the seventh row, its cursor, and its page on the
# game's own Item Pouch screen with the list's three entries and their materials.
ROWS_AT=MENU+0x800
HELP_AT=MENU+0x900
CURSOR=MENU+0x220+0xc
rows=[read(GAME+0x1770bb0+i*4) for i in range(8)]
# The equipment text table is loaded (the village): the next update copies the descriptions.
word(GAME+0x1856b1c,DATA+0x2fd000)
tick()
def menu_call(symbol,*args):
    call(MODULE+names[symbol],MENU,*args)
    return u.reg_read(arm.UC_ARM_REG_R0)
# The side menu's panes as the pouch leaves them: node 6's x, then the x scales of the frame (7), separators (25)
# and cursor (49); WIDE is the twin's scales, 62 further left.
MENU_PANES=(6,7,25,49)
NARROW=(732.0,5.9,1.0,57.0)
WIDE=(670.0,9.0,round(176/114,4),88.0)
def pane_at(node):
    return POUCH_GUI+0x800+MENU_PANES.index(node)*0x100
def menu_geometry():
    f=lambda node,at:round(struct.unpack('<f',u.mem_read(pane_at(node)+at,4))[0],4)
    return (f(6,0x90),f(7,0xa0),f(25,0xa0),f(49,0xa0))
def row_text(i):
    return pouch_texts.get((POUCH_OBJECT,rows[i],2))
def row_item(i):
    return struct.unpack('<Hh',u.mem_read(POUCH_OBJECT+0x62+i*6,4))
for vtable,where in [(0x177e424,'lobby'),(0x177aeb8,'quest')]:
    u.mem_write(MENU,bytes(0x1000))
    word(MENU,GAME+vtable)
    word(MENU+0x4c,5)
    u.mem_write(POUCH_OBJECT,bytes(0x100))
    # The description window, shown as the pouch page's open leaves it, with show/hide at slots 0x18/0x1c.
    word(POUCH_OBJECT+0x9c,DESC_WINDOW)
    word(DESC_WINDOW,DESC_VTABLE)
    u.mem_write(DESC_WINDOW+0x18,b'\1')
    for node,(at,value) in zip(MENU_PANES,[(0x90,732),(0xa0,5.9),(0xa0,1),(0xa0,57)]):
        u.mem_write(pane_at(node),bytes(0x100))
        u.mem_write(pane_at(node)+at,struct.pack('<f',value))
    word(POUCH_OBJECT+0x24,POUCH_GUI)
    u.mem_write(POUCH_GUI+0x100,struct.pack('<8f',100,200,0,1,25,-50,0,0))
    word(DESC_VTABLE+0x18,GAME+0x1f80)
    word(DESC_VTABLE+0x1c,GAME+0x1f84)
    # The side menu list and its entries' enabled bytes, as the pouch open links them.
    word(POUCH_OBJECT+0xa4,SIDE_LIST)
    word(MENU+0x588,SIDE_ENABLED)
    u.mem_write(SIDE_ENABLED,bytes(8))
    word(MENU+0xb0,ROWS_AT)
    word(MENU+0xb4,7)
    word(MENU+0xc8,HELP_AT)
    word(MENU+0xcc,7)
    menu_rows[0]=6
    menu_call('wl_notes_fill_'+where)
    assert read(ROWS_AT+48)&255==1 and text(u,read(ROWS_AT+52))=='Wishlist' and read(HELP_AT+76)&255==0xff,where
    # The count hook resizes through the game's own cursor setter: rows and rows per page.
    assert menu_call('wl_notes_count_'+where,5)==1
    assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==7 and read(MENU+0xfc+0xe)&255==7,where
    # The submenu help line (level 1): the game's reader skips row 6's 0xff entry, WishFinder writes its own.
    # Index = row +0x109 + page +0x10a x per page +0x10c; row 5 on the same page is the game's.
    word(MENU+0x48,1)
    half(MENU+0x10c,7)
    u.mem_write(MENU+0x109,b'\5\0')
    help_lines.clear()
    menu_call('wl_notes_help')
    assert help_lines==[] and calls[-1]=='notes-game-help'
    u.mem_write(MENU+0x109,b'\6')
    menu_call('wl_notes_help')
    assert help_lines==['View your wishlist and the materials it needs.'],help_lines
    word(MENU+0x48,0)
    help_lines.clear()
    menu_call('wl_notes_help')
    assert help_lines==[]
    word(MENU+0x48,1)
    # Opening row 6 opens the pouch screen with the entries: equipment rows have no item, the decoration does.
    word(MENU+0x50,6)
    word(MENU+0x58,0)
    press(0)
    pouch_texts.clear()
    described.clear()
    box[341]=1
    box[396]=2
    # The smithy's window can be made in the lobby (its class, texts and factory are there), not in a quest.
    name=DATA+0xc22000
    u.mem_write(name,b'cUIOShopCmnWindow\0')
    word(GAME+0x189a7d8+4,name)
    word(GAME+0x176e640+4,GAME+0x58a880)
    word(GAME+0x176e640+0x4c,GAME+0x58a900)
    u.mem_write(ITEM_RECORD+0x18,b'\x07\x05')
    word(GAME+0x1899220,MESSAGES if where=='lobby' else 0)
    word(GAME+0x18a1cd8,FACTORY)
    u.mem_write(name+0x20,b'rGUI\0')
    word(GAME+0x212619c+4,name+0x20)
    word(GAME+0x2126a64,RESOURCES)
    # Item 0 at +0x50, as the pouch's fill leaves it for an empty first slot: the window's draw hides it then.
    u.mem_write(DESC_WINDOW+0x50,bytes(4))
    assert menu_call('wl_notes_page_'+where)==0 and read(MENU+0x58)==1 and calls.count('pouch-open')==1
    # The open lands on an equipment row: the window gets an item, or its draw hides it.
    assert struct.unpack('<H',u.mem_read(DESC_WINDOW+0x50,2))[0]!=0 and u.mem_read(DESC_WINDOW+0x52,
            1)==b'\0','an equipment row keeps the window drawn'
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
        assert calls.count('materials-layout')==calls.count('materials-layout-released')==1,(
            'one reference taken and given back')
        assert layouts==['eng'],'the layout of the game\'s language folder'
        block=read(WINDOW+0x4c)
        records=[struct.unpack('<IHBxHHII',u.mem_read(block+4+i*20,20)) for i in range(4)]
        assert [(r[1],r[2],r[3],r[5],r[6]) for r in records]==[(7,1,n,0,ITEM_NAME) for n in (5,2,5,1)],records
        assert all(r[0]==0xff000005 for r in records) and [r[4] for r in records]==[pouch.get(i,0)+box.get(i,
                0) for i in (1300,1303,537,375)],records
    else:
        # A quest has no shop texts: the window is made all the same, and gets the titles copied in the lobby.
        assert calls.count('materials-made')==1 and window_shown()==1 and 'materials-drawn' in calls
        assert titles_set=={1:text(u,ITEM_NAME),2:text(u,ITEM_NAME)},titles_set
    assert help_lines[-1]=="The equipment and decorations you want to craft.\r\nGrey means you can't craft it yet."
    # The guide names the other list's button only: R for the materials here; the swapped L/R setting shows ZR.
    assert extras()==[(15,'Help'),(5,'Material'),None,None],extras()
    swapped[0]=1
    menu_call('wl_notes_page_'+where)
    assert extras()==[(15,'Help'),(129,'Material'),None,None],extras()
    swapped[0]=0
    menu_call('wl_notes_page_'+where)
    assert extras()==[(15,'Help'),(5,'Material'),None,None],extras()
    # White when the entry can be crafted now on its own (the decoration's 341 and 396 are in the box), grey otherwise.
    assert [read(POUCH_OBJECT+0x62+i*6+4)&255 for i in range(4)]==[0,1,0,
            0],[read(POUCH_OBJECT+0x62+i*6+4)&255 for i in range(4)]
    # A chain step counts the steps before it: the upgrade alone is covered (white) until it needs the craft first.
    # The third entry's totals (`lists::Row`: first index and length at +72) run over the first entries' too.
    block=read(MODULE+next(v for k,v in names.items() if '7ENTRIES' in k))
    third=read(block+4)+2*84+72
    alone=read(third),read(third+4)
    flag=lambda i:read(POUCH_OBJECT+0x62+i*6+4)&255
    def refill_entries():
        press(0x200)
        menu_call('wl_notes_page_'+where)
        press(0x100)
        menu_call('wl_notes_page_'+where)
        press(0)
    box.update({862:2,856:4,864:1})
    refill_entries()
    assert flag(2)==1,'the upgrade alone is craftable'
    word(third,0)
    word(third+4,sum(alone))
    refill_entries()
    assert flag(2)==0,'its earlier step is not'
    word(third,alone[0])
    word(third+4,alone[1])
    [box.pop(k) for k in (862,856,864)]
    refill_entries()
    # After the screen's draw, equipment rows show the equipment's own icon from a record: type | level << 5, number.
    icons.clear()
    call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
    assert icons[(POUCH_OBJECT,rows[0])]==(7|1<<5,59) and icons[(POUCH_OBJECT,rows[2])]==(18|4<<5,6),icons
    assert icons[(POUCH_OBJECT,rows[0],1,'shown')]==1 and (POUCH_OBJECT,rows[1]) not in icons and (POUCH_OBJECT,
            rows[3]) not in icons
    assert icons[(POUCH_OBJECT,rows[0],2,'shown')]==1 and icons[(POUCH_OBJECT,rows[2],2,
            'shown')]==1,'equipment names stay visible'
    assert icons[(POUCH_OBJECT,rows[1],3,'shown')]==0 and (POUCH_OBJECT,rows[0],3,
                                                           'shown') not in icons,'a decoration entry shows no count'
    logged=len(startup_logs)
    tick()
    assert not [m for m in startup_logs if "Hunter's Notes:" in m],startup_logs[logged:]
    # In a quest the game has no equipment names (their message table is unloaded): the stored names stay.
    quest_names[0]=True
    word(GAME+0x1856b1c,0)
    press(0x200)
    menu_call('wl_notes_page_'+where)
    press(0x100)
    menu_call('wl_notes_page_'+where)
    press(0)
    assert (text(u,read(POUCH_OBJECT+0xb8))=='Wishlist'
            and row_text(0)=="[C] Giant's Tower lv2" and row_text(2)=="[U] Giant's Tower lv5"),[
        row_text(i) for i in range(4)]
    pouch_texts.pop((DESC_WINDOW,0,5),None)
    tick()
    press(0x40)
    menu_call('wl_notes_page_'+where)
    press(0x10)
    menu_call('wl_notes_page_'+where)
    press(0)
    assert pouch_texts[(DESC_WINDOW,0,5)]=='A giant blade.','the copy outlives the unloaded text'
    quest_names[0]=False
    word(GAME+0x1856b1c,DATA+0x2fd000)
    assert [row_item(i)[0] for i in range(4)]==[0,2825,0,
            0] and [row_text(i) for i in range(4)]==['[C] Giant\'s Tower lv2','[C] Crisis Jwl 1',
                                                     '[U] Giant\'s Tower lv5',''],[row_text(i) for i in range(4)]
    # An equipment row's description: its icon, stored rarity and the description copied while the text was loaded.
    assert pouch_texts[(DESC_WINDOW,0,5)]=='A giant blade.' and rarities[(DESC_WINDOW,0,6)]==5,(pouch_texts,rarities)
    assert icons[(DESC_WINDOW,0)][1]==59 and icons[(DESC_WINDOW,0,3,'shown')]==0 and icons[(DESC_WINDOW,0,4,'shown')]==0
    # Down to the decoration: the window comes back with its description.
    placed.clear()
    press(0x40)
    menu_call('wl_notes_page_'+where)
    assert read(CURSOR+0xd)&255==1 and described[-1]==2825 and read(DESC_WINDOW+0x18)&255==1,described
    # The window goes where the pouch's own fill puts it: GUI node 0 plus node 39, as 0x5bb938 does.
    assert placed==[(125.0,150.0,0.0,1.0)],placed
    # R switches to the materials, with what is owned and the colour rule: short is red, enough is normal.
    pouch[341]=0
    box[341]=0
    box[396]=5
    press(0x200)
    sounds.clear()
    menu_call('wl_notes_page_'+where)
    assert text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials' and sounds==[1] and read(CURSOR+0xd)&255==0
    assert help_lines[-1].startswith('The materials your wishlist needs and how many you own.\r\n')
    assert all(read(POUCH_OBJECT+0x62+i*6+4)&255==1 for i in range(8) if row_item(i)[0]),'material rows are usable'
    items=[row_item(i) for i in range(8)]
    names_shown=[row_text(i) for i in range(8)]
    assert items[0][0]!=0 and all(t=='Crisis Jwl 1' for t,(item,_) in zip(names_shown,items) if item),(items,
            names_shown)
    assert described[-1]==items[0][0]
    press(0)
    pouch_colours.clear()
    icons.clear()
    drawn_before=calls.count('pouch-drawn')
    call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
    assert not any(len(k)==4 and k[2]==3 for k in icons),'material counts stay shown'
    assert calls.count('pouch-drawn')==drawn_before+1
    coloured={i:pouch_colours[(POUCH_OBJECT,rows[i],3)] for i in range(8) if (POUCH_OBJECT,rows[i],3) in pouch_colours}
    assert coloured and set(coloured.values())<={0x7000,0x7000+3},coloured
    for i,c in coloured.items():
        owned=pouch.get(items[i][0],0)+box.get(items[i][0],0)
        assert items[i][1]==owned
    # Short of 341 (need 1, own 0) is red; 396 (need 2, own 5 in the box) is normal. Turn pages to find both.
    seen={}
    counts_shown={}
    for _ in range(read(CURSOR+0x12)&0xffff):
        pouch_colours.clear()
        call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
        for i in range(8):
            if (POUCH_OBJECT,rows[i],3) in pouch_colours:
                seen[row_item(i)[0]]=pouch_colours[(POUCH_OBJECT,rows[i],3)]
                counts_shown[row_item(i)[0]]=pouch_texts.get((POUCH_OBJECT,rows[i],3))
        press(0x20)
        menu_call('wl_notes_page_'+where)
        press(0)
    assert seen.get(341)==0x7000+3 and seen.get(396)==0x7000,seen
    # The count reads owned/needed: 341 own 0 of 1, 396 own 5 of 2.
    assert counts_shown.get(341)=='0/1' and counts_shown.get(396)=='5/2',counts_shown
    # R on the materials stays there, silently; L opens the entries, R the materials again.
    sounds.clear()
    press(0x200)
    menu_call('wl_notes_page_'+where)
    assert sounds==[] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials'
    assert window_shown()==0,'the materials list has no entry to show'
    assert extras()==[(15,'Help'),(4,'Wishlist'),None,None],'on the materials the guide offers L back to the entries'
    press(0x100)
    menu_call('wl_notes_page_'+where)
    assert sounds==[1] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist'
    assert window_shown()==1,'back on the entries the window returns'
    press(0x200)
    menu_call('wl_notes_page_'+where)
    assert sounds==[1,1] and text(u,read(POUCH_OBJECT+0xb8))=='Wishlist Materials'
    press(0)
    # B gives the screen back: the game's title and blank rows, and the cancel tone.
    sounds.clear()
    press(0x4000)
    assert menu_call('wl_notes_page_'+where)==2 and sounds==[2] and calls.count('pouch-close')==1
    press(0)
    assert read(POUCH_OBJECT+0xb8)==0 and all(row_item(i)==(0,0) and row_text(i)=='' for i in range(8))
    assert extras()==[(15,'Help'),None,None,None],'the L and R labels leave with the page'
    assert calls.count('materials-destroyed')==calls.count('materials-made')==1,'the window goes with the page'
    # The menu's close-all ((+), slot 0x78 at level 3) closes WishFinder's page first, then runs the game's close;
    # with the page already closed, or on another level, it only runs the game's.
    word(MENU+0x58,0)
    menu_call('wl_notes_page_'+where)
    assert read(POUCH_OBJECT+0xb8)!=0
    word(MENU+0x48,1)
    menu_call('wl_notes_close_'+where)
    assert calls.count('pouch-close')==1 and calls[-1]=='notes-game-close'
    word(MENU+0x48,3)
    menu_call('wl_notes_close_'+where)
    assert calls.count('pouch-close')==2 and calls[-1]=='notes-game-close' and read(POUCH_OBJECT+0xb8)==0
    assert calls.count('materials-destroyed')==calls.count('materials-made')==2,'and with the menu close'
    menu_call('wl_notes_close_'+where)
    assert calls.count('pouch-close')==2
    word(MENU+0x48,1)
    # The real Item Pouch drawing later is left alone; a screen still titled WishFinder's (the menu closed under the
    # page) is given back on its next draw.
    pouch_colours.clear()
    call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
    assert pouch_colours=={}
    # Every other row is the game's page.
    word(MENU+0x50,2)
    assert menu_call('wl_notes_page_'+where)==0 and calls.count('notes-game-page')==1
    # The quest tutorial's two rows, and a help array too short for a seventh row, leave the menu as the game made it.
    menu_rows[0]=2
    menu_call('wl_notes_fill_'+where)
    assert read(ROWS_AT+52)==DATA+0x2fe000
    menu_call('wl_notes_count_'+where,5)
    assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==2
    menu_rows[0]=6
    word(MENU+0xcc,6)
    menu_call('wl_notes_fill_'+where)
    assert read(ROWS_AT+52)==DATA+0x2fe000
    word(MENU+0xfc+0x14,6)
    menu_call('wl_notes_count_'+where,5)
    assert struct.unpack('<H',u.mem_read(MENU+0xfc+0x14,2))[0]==6
    # Another top menu is never touched.
    word(MENU+0xcc,7)
    word(MENU+0x4c,4)
    menu_call('wl_notes_fill_'+where)
    assert read(ROWS_AT+52)==DATA+0x2fe000
    if where=='lobby':
        # The game's language (the session's byte +0xa5, 4 German): the row, title, help and Remove follow it.
        # The text file is read on the settings tick after the language shows, about a second later.
        u.mem_write(MEMBER+0xa5,b'\x04')
        tick(40)
        assert 'plugins/wishfinder/lang/lang_ger.txt' in app_reads
        word(MENU+0x4c,5)
        word(MENU+0xcc,7)
        menu_rows[0]=6
        menu_call('wl_notes_fill_'+where)
        assert text(u,read(ROWS_AT+52))=='Wunschliste'
        help_lines.clear()
        menu_call('wl_notes_help')
        assert help_lines==['Zeigt deine Wunschliste und die benötigten Materialien.'],help_lines
        word(MENU+0x50,6)
        word(MENU+0x58,0)
        press(0)
        side_texts.clear()
        menu_call('wl_notes_page_'+where)
        assert text(u,
                    read(POUCH_OBJECT+0xb8))=='Wunschliste' and help_lines[-1].startswith('Ausrüstung und Dekorationen')
        press(A_BUTTON)
        menu_call('wl_notes_page_'+where)
        press(0x4000)
        menu_call('wl_notes_page_'+where)
        press(0x4000)
        menu_call('wl_notes_page_'+where)
        press(0)
        assert side_texts=={0:'Entfernen'} and read(POUCH_OBJECT+0xb8)==0,side_texts
        u.mem_write(MEMBER+0xa5,b'\x00')
        tick(40)
    if where=='quest':
        # A on an entry opens the side menu with one entry, Remove; A there removes it, and the page refills
        # once the list is published, the next entry moving up.
        word(MENU+0x4c,5)
        word(MENU+0xcc,7)
        menu_rows[0]=6
        menu_call('wl_notes_fill_'+where)
        word(MENU+0x50,6)
        word(MENU+0x58,0)
        press(0)
        side.clear()
        side_texts.clear()
        menu_call('wl_notes_page_'+where)
        assert row_text(0)=="[C] Giant's Tower lv2" and row_text(1)=='[C] Crisis Jwl 1'
        sounds.clear()
        press(A_BUTTON)
        menu_call('wl_notes_page_'+where)
        press(0)
        assert side==[('shown',0),('count',
                1)] and side_texts=={0:'Remove'} and sounds==[1] and read(SIDE_ENABLED+5)&255==1,(side,side_texts)
        assert read(MENU+0x220+0x30+4)==0,'the menu cursor is active'
        assert menu_geometry()==WIDE,'the menu takes the wide twin\'s scales, 62 further left'
        assert extras()==[(15,'Help'),None,None,None],'L and R do nothing in the side menu, so their labels go'
        sounds.clear()
        press(A_BUTTON)
        menu_call('wl_notes_page_'+where)
        press(0)
        assert sounds==[1] and side[-1]==('hidden',0) and read(MENU+0x220+0x30+4)==2
        assert extras()==[(15,'Help'),(5,'Material'),None,None],'back with the side menu closed'
        tick()
        menu_call('wl_notes_page_'+where)
        assert b'entry = 0107003B ' not in disk and disk.count(b'entry =')==2 and row_text(0)=='[C] Crisis Jwl 1',(disk,
                row_text(0))
        # B closes the side menu without removing anything, and the page stays.
        press(A_BUTTON)
        menu_call('wl_notes_page_'+where)
        press(0x4000)
        sounds.clear()
        assert menu_call('wl_notes_page_'+where)==0
        press(0)
        assert sounds==[2] and side[-1]==('hidden',0) and disk.count(b'entry =')==2
        assert menu_geometry()==WIDE,'it stays wide while the page owns the screen'
        press(0x4000)
        menu_call('wl_notes_page_'+where)
        press(0)
        assert menu_geometry()==NARROW,'the page gives the pouch its narrow menu back'
        # Put the entry back for the tests that follow.
        press()
        smithy_row(0x03)
        call(MODULE+names['wl_smithy'],SMITHY)
        tick()
        press(0)
        assert b'entry = 0107003B ' in disk and disk.count(b'entry =')==3,disk
    calls[:]=[c for c in calls if c not in ('pouch-open','pouch-close','pouch-drawn','notes-game-page',
            'pouch-no-confirm','pouch-no-delivery') and not c.startswith(('notes-','materials-'))]
pouch.clear()
box.clear()
sounds.clear()
press(0)
