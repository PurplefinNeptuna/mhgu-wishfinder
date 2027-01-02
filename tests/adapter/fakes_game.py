# `fakes_game`: The game's own functions, first half: hook continuations and the smithy; `trace` in fakes.py calls it.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace.
def fakes_game(cpu,address,size,r,imported):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk
    global welcome_disk,old_cache,welcome_commits,locks
    site=continuations.get(address)
    if site==0x592ffc:
        # The top panel's body: the rows on the page, from the label table the panel points at during the call.
        table=read(r[0]+0x54)
        shown=read(read(r[0]+0x4c)+0xe)&255
        top_panels.append([(read(table+4+i*8),read(table+8+i*8)) for i in range(shown)])
        ret(cpu)
        return True
    if site in (0x7918d8,0x6793d0):
        # The fill copies one default over all seven entries, then writes its rows.
        rows=read(r[0]+0xb0)
        for i in range(7):
            word(rows+i*8,0)
            word(rows+i*8+4,DATA+0x2fe000)
        if read(r[0]+0x4c)==5:
            for i in range(menu_rows[0]):
                word(rows+i*8,1)
                word(rows+i*8+4,DATA+0x2fe100+i*16)
        calls.append('notes-fill')
        ret(cpu)
        return True
    if site in (0x792490,0x6786d0):
        # 0x670098(menu, rows, 1) stores the cursor's row count at +0xfc+0x14.
        if r[1]==5:
            half(r[0]+0xfc+0x14,menu_rows[0])
        calls.append('notes-count')
        ret(cpu,int(r[1]==5))
        return True
    if site in (0x790414,0x677ee0):
        calls.append('notes-game-page')
        ret(cpu,0)
        return True
    if site==0x5bb5ac:
        calls.append('pouch-drawn')
        ret(cpu)
        return True
    if site in (0x54d674,0x780bc4):
        calls.append(('detail-original',site,tuple(r[:3] if site==0x54d674 else r[:2])))
        ret(cpu)
        return True
    if site==0x614b14:
        calls.append(('info-original',r[0]))
        ret(cpu)
        return True
    if site==0x19b7fc:
        calls.append(('pouch-original',tuple(r[:4])))
        ret(cpu,1)
        return True
    if site==0x4ef090:
        calls.append(('sound-original',site,tuple(r[:4])))
        ret(cpu)
        return True
    # Quest Info: the accepted quest in town, and the page cursor's page getter (vtable +0x24).
    if address==GAME+0x3bd96c:
        ret(cpu,info_quest[0])
        return True
    if address==GAME+0x10e8:
        ret(cpu,info_page[0])
        return True
    # Quest pages: rQuestData::getData (its data 0x100 on), the page 2 fill, the detail's text setter, two
    # vtable stubs (show, hide) and the board's posted-quest lookups.
    if address==GAME+0x39b848:
        assert r[1]==0
        ret(cpu,r[0]+0x100)
        return True
    if address==GAME+0x613954:
        page_fills.append(tuple(r))
        ret(cpu)
        return True
    if address==GAME+0x56fc28:
        page_texts[(r[0],r[1])]=text(cpu,r[2])
        ret(cpu)
        return True
    if address in (GAME+0x10e0,GAME+0x10e4):
        page_fills.append(('show' if address==GAME+0x10e0 else 'hide',r[0]))
        ret(cpu)
        return True
    if address==GAME+0x3be79c:
        ret(cpu,board_posted[0])
        return True
    if address==GAME+0x3bf718:
        ret(cpu,board_quest[0])
        return True
    if address==GAME+0x3b9fd4:
        assert r[1]==board_quest[0]
        ret(cpu,board_data[0])
        return True
    if address==GAME+0x523da4:
        ret(cpu,0)
        return True
    if site==0x66fd7c:
        calls.append('notes-game-help')
        ret(cpu)
        return True
    if site in (0x79119c,0x6783bc):
        calls.append('notes-game-close')
        ret(cpu)
        return True
    # The Item Pouch screen's game side, as the page drives it.
    if address==GAME+0x1869ec:
        assert r[0]==MENU+0x220
        calls.append('pouch-open')
        ret(cpu)
        return True
    if address==GAME+0x188bec:
        assert r[0]==MENU+0x220
        calls.append('pouch-close')
        ret(cpu)
        return True
    if address==GAME+0x65cb3c and r[0]==SMITHY and r[1] in (5,6):
        ret(cpu,SMITHY_PANELS+0x100*(r[1]-5))
        return True
    if address==GAME+0x57e65c:
        arrows.append(((r[0]-SMITHY_PANELS)//0x100+5,r[1]))
        ret(cpu)
        return True
    if address==GAME+0xdae68:
        ret(cpu,0 if r[0] in (7,20) else 255)
        return True
    # The kinsect window on the smithy page: a copy of the source glaive (the box slot 0x143894 last named), its
    # kinsect getter and setters on the copy's +0x10 (ID) and +0x11 (level from 0), the window's equipment set
    # (+0x20f0) rebuilt around it, and the draw of panel 5 with the kinsect flags.
    if address==GAME+0xdaba4:
        kinsect_copy[0]=r[0]
        u.mem_write(r[0],bytes(44))
        ret(cpu)
        return True
    if address==GAME+0xdadf0 and r[0]==kinsect_copy[0]:
        assert r[1]==UPGRADE_RECORD
        u.mem_write(r[0],bytes(u.mem_read(UPGRADE_RECORD_OF[0],44)))
        ret(cpu)
        return True
    if address==GAME+0xdcb8c and r[0]==kinsect_copy[0]:
        ret(cpu,u.mem_read(r[0]+0x10,1)[0])
        return True
    if address in (GAME+0xdcba8,GAME+0xdcbd8) and r[0]==kinsect_copy[0]:
        u.mem_write(r[0]+(0x10 if address==GAME+0xdcba8 else 0x11),bytes([r[1]&255]))
        ret(cpu)
        return True
    if address in (GAME+0xddd48,GAME+0xdad24) and r[0]==kinsect_copy[0]:
        kinsect_window.append(hex(address-GAME))
        ret(cpu)
        return True
    if address in (GAME+0x26e43c,GAME+0x26e600,GAME+0x26fd98,GAME+0x26e580,GAME+0x26fc24) and r[0]==SMITHY+0x20f0:
        kinsect_window.append(hex(address-GAME))
        ret(cpu)
        return True
    if address==GAME+0x26e964 and r[0]==SMITHY+0x20f0:
        assert (r[1],r[2],r[3])==(kinsect_copy[0],0xffff,0)
        kinsect_window.append(('worn',tuple(u.mem_read(r[1]+0x10,2))))
        ret(cpu)
        return True
    if address==GAME+0x57e698:
        assert r[0]==SMITHY_PANELS
        kinsect_window.append('cleared')
        ret(cpu)
        return True
    if address==GAME+0x57f468:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        rest=struct.unpack('<4I',cpu.mem_read(sp,16))
        kinsect_window.append(('drawn',r[0]-SMITHY_PANELS,r[1]-(SMITHY+0x20f0),r[2],r[3]-SMITHY)+rest)
        ret(cpu)
        return True
    if address==GAME+0x57edac:
        # The page count for the gear entry the list reads: slot 0 of the player's gear (0x277454, 0xdf814).
        assert (r[0],r[1],r[2])==(GEAR+124+4+20,0,0x8048),(hex(r[0]),r[1],hex(r[2]))
        ret(cpu,2)
        return True
    if address==GAME+0x65cb3c:
        ret(cpu,POUCH_OBJECT if (r[0],r[1])==(MENU,4) else GUIDE if (r[0],r[1])==(GUIDE_MANAGER,5) else 0)
        return True
    if address==GAME+0x55d2b4:
        assert (r[0],r[1])==(GUIDE_MANAGER,0)
        ret(cpu,GUIDE_MANAGER)
        return True
    if address==GAME+0x6439ec:
        assert r[0]==GUIDE and r[3]==1
        relaid.append((r[1],r[2]))
        ret(cpu)
        return True
    if address==GAME+0x65f858:
        ret(cpu,swapped[0])
        return True
    if address in(GAME+0x65dce4,GAME+0x65dd24):
        # The popup group: begin opens one, end closes it as (first line, line count).
        if address==GAME+0x65dce4:
            assert not groups or type(groups[-1])is tuple,'groups nest'
            groups.append(len(popups))
        else:groups[-1]=(groups[-1],len(popups)-groups[-1])
        ret(cpu,0)
        return True
    if address==GAME+0x65ddc4:
        # The popup's type-2 request: refused (-1) while popup_refuse counts down, as while the game loads.
        if popup_refuse[0]:
            popup_refuse[0]-=1
            ret(cpu,0xffffffff)
            return True
        popups.append((r[0],r[1],text(cpu,r[2]),r[3]))
        ret(cpu,len(popups))
        return True
    if address==GAME+0x545a04:
        # The pouch screen's GUI node positions: node 0 and node 39, four floats each.
        # Nodes 6, 7, 25 and 49 are the side menu's (pane_at): the answer is the pane's +0x90.
        if r[1] in MENU_PANES:
            assert r[0]==POUCH_GUI
            ret(cpu,pane_at(r[1])+0x90)
            return True
        assert r[0]==POUCH_GUI and r[1] in (0,39)
        ret(cpu,POUCH_GUI+0x100+(16 if r[1] else 0))
        return True
    if address==GAME+0x5ba2b8:
        assert r[0]==DESC_WINDOW
        placed.append(struct.unpack('<4f',cpu.mem_read(r[1],16)))
        ret(cpu)
        return True
    if address==GAME+0x56e808:
        pouch_texts[(r[0],r[1],r[2])]=text(cpu,r[3])
        ret(cpu)
        return True
    if address==GAME+0x56e6fc:
        pouch_colours[(r[0],r[1],r[2])]=r[3]
        ret(cpu)
        return True
    if address==GAME+0x560e90:
        ret(cpu,0x7000+r[1])
        return True
    if address==GAME+0x5bc490:
        assert r[0]==POUCH_OBJECT
        calls.append('pouch-no-confirm')
        ret(cpu)
        return True
    if address==GAME+0x5bc304:
        assert (r[0],r[1])==(POUCH_OBJECT,0)
        calls.append('pouch-no-delivery')
        ret(cpu)
        return True
    if address==GAME+0x65e794:
        guides.append((r[0],r[1]))
        ret(cpu)
        return True
    if address==GAME+0x56ea08 and r[1] in (5,16):
        list_panes.append((r[0],r[1],r[2],text(cpu,r[3])))
        ret(cpu)
        return True
    if address==GAME+0x56e528:
        list_panes.append((r[0],r[1],r[2]))
        ret(cpu)
        return True
    if address==GAME+0x54ecc0 and r[0]==SMITHY+0x1f88:
        screen.append(('cursor-reset',r[0]-SMITHY,r[1]))
        ret(cpu)
        return True
    if address==GAME+0x56e530:
        icons[(r[0],r[1],r[2],'shown')]=r[3]
        ret(cpu)
        return True
    if address==GAME+0x56ea38:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        assert struct.unpack('<2I',cpu.mem_read(sp,8))==(0,1) and r[2] in (1,2)
        icons[(r[0],r[1])]=struct.unpack('<HH',cpu.mem_read(r[3]+4,4))
        ret(cpu)
        return True
    if address==GAME+0x65e5bc and r[0]==0x14 and (r[1],r[2],r[3])==(0,1,14):
        # A Yes/No with WishFinder's own text: group 0 file 1 (CommonMsg) message 14 is %s, the text its one argument.
        # Group 1 is the smithy's messages, where file 1 message 14 is "HR 3+".
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        choice,count,line=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert count==1
        crafting.append(('ask',choice,text(cpu,line)))
        ret(cpu)
        return True
    if address==GAME+0x65e5bc and r[0]==0x14:
        # The list's Yes/No in the help window: (0x14, 1, 14, message, choice, priced, price).
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        choice,priced,price=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert (r[1],r[2])==(1,0xe)
        crafting.append(('dialog',r[3],choice,priced,price))
        ret(cpu)
        return True
    if address==GAME+0x65e5bc and (r[0],r[1],r[2])==(4,1,14):
        # The game's own help line from table 14.
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        assert struct.unpack('<2I',cpu.mem_read(sp,8))==(0,0)
        help_lines.append(('game',r[3]))
        ret(cpu)
        return True
    if address==GAME+0x65e5bc:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        e,va,line=struct.unpack('<3I',cpu.mem_read(sp,12))
        assert (r[0],r[1],r[2],r[3],e,va)==(4,0,1,14,0,1)
        help_lines.append(text(cpu,line))
        ret(cpu)
        return True
    # The Forge list's record walk, scoring and row fill, for the page's game-built row: one record.
    if address==GAME+0x6f9658:
        assert r[0]==SMITHY
        ret(cpu,CRAFT_RECORD if (r[1],r[2])==(7,0) else 0)
        return True
    if address==GAME+0x10b0:
        assert r[0]==CRAFT_RECORD
        ret(cpu,59 if r[1]==0 else 0)
        return True
    if address==GAME+0x6f9798:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        flag,level=struct.unpack('<2I',cpu.mem_read(sp,8))
        assert (r[0],r[1],r[2],r[3],flag,level)==(SMITHY,CRAFT_RECORD,0,0,0,1),(r[:4],flag,level)
        ret(cpu,0)
        return True
    if address==GAME+0x6f53e4:
        assert (r[0],r[1],r[2])==(SMITHY,0,0) and struct.unpack('<HBBH',cpu.mem_read(SMITHY_LIST,6))==(0,0,0,1)
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        row=struct.pack('<HHHHB7xI',0,59,0,0,1,1400)+b''.join(struct.pack('<HBB',i,c,0) for i,c in ((1300,5),(1303,2),
                (537,5),(375,1)))
        cpu.mem_write(SMITHY+0x28d4,row)
        crafting.append('fill')
        ret(cpu)
        return True
    if address==GAME+0x6fcabc:
        assert (r[0],r[1],r[2])==(SMITHY,7,59)
        ret(cpu,1)
        return True
    # The decoration list's recipe walk, unlock check, scoring and row fill, over the recipes the two-recipe case
    # lays out (recipe virtual +0x1c count, +0x20 item, +0x24 count of material k).
    if address==GAME+0x4c0e60:
        table=r[0]
        ret(cpu,read(table+0x6c)+r[1]*20 if r[1]<read(table+0x64) else 0)
        return True
    if address==GAME+0x10c0:
        ret(cpu,2)
        return True
    if address==GAME+0x10c4:
        ret(cpu,(341,396)[r[1]])
        return True
    if address==GAME+0x10c8:
        ret(cpu,(1,2)[r[1]])
        return True
    if address==GAME+0x19443c:
        assert r[0]==ITEMS
        ret(cpu,0 if r[1] in unseen else 1)
        return True
    if address==GAME+0x6fad14:
        assert struct.unpack('<HBB',cpu.mem_read(SMITHY_LIST,4))[1:]==(0,
                255) and read(SMITHY+0x62)&0xffff==1 and read(SMITHY+0x3c)&255==1
        cpu.mem_write(SMITHY_LIST+3,bytes([deco_status[0]]))
        ret(cpu,1)
        return True
    if address==GAME+0x6fdb84:
        assert (r[0],r[1],r[2])==(SMITHY,0,0)
        recipe=struct.unpack('<H',cpu.mem_read(SMITHY_LIST,2))[0]
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        row=struct.pack('<HHH10xI',read(SMITHY_LIST+3)&255,2825,recipe,400)+struct.pack('<HBBHBB',341,1,0,396,2,0)
        cpu.mem_write(SMITHY+0x28d4,row)
        crafting.append(('decoration-fill',recipe))
        ret(cpu)
        return True
    if address==GAME+0x6f8a08:
        assert r[0]==SMITHY
        screen.append('decoration-records')
        ret(cpu)
        return True
    # The list's Yes/No input: A answers Yes, B back.
    if address==GAME+0x54fd94:
        assert r[0]==SMITHY+0x43
        ret(cpu,1 if r[1]&0x2000 else 2 if r[1]&0x4000 else 0)
        return True
    if address==GAME+0x6fd690:
        assert r[0]==SMITHY
        ret(cpu,1)
        return True
    if address==GAME+0x6fb224:
        assert r[0]==SMITHY
        crafting.append(('craft',read(SMITHY+0x44)&255,read(SMITHY+0x84)))
        ret(cpu)
        return True
    # The value-material picker: its candidate fill (two candidates, {item, count}), the list draws, a pick of the
    # amount at +0x3202 of the candidate under the row cursor (value of one at +0x3208), and taking the last back.
    if address==GAME+0x6fcbcc:
        assert r[0]==SMITHY and read(SMITHY+0x84)==read(SMITHY+0x8c)==0
        word(SMITHY+0x88,len(PICKER_CANDIDATES))
        for i,(item,count) in enumerate(PICKER_CANDIDATES):
            cpu.mem_write(SMITHY+0x2ad4+i*4,struct.pack('<Hh',item,count))
        crafting.append('pick-fill')
        ret(cpu)
        return True
    if address in (GAME+0x6fb8e4,GAME+0x6fcea8):
        assert r[0]==SMITHY
        screen.append(('pick-draw' if address==GAME+0x6fb8e4 else 'pick-page',r[1]))
        ret(cpu)
        return True
    if address==GAME+0x6f8e48:
        assert r[0]==SMITHY
        screen.append(('pick-detail',read(SMITHY+4)&0xffff))
        ret(cpu)
        return True
    if address==GAME+0x6fcfe4:
        assert r[0]==SMITHY
        screen.append('pick-side')
        ret(cpu)
        return True
    if address==GAME+0x6fd448:
        picks=read(SMITHY+0x84)
        amount=read(SMITHY+0x3202)&0xffff
        item=read(SMITHY+0x2ad4+(read(SMITHY+0x1ff4+0xd)&255)*4)&0xffff
        cpu.mem_write(SMITHY+0x2a54+picks*4,struct.pack('<Hh',item,amount))
        word(SMITHY+0x84,picks+1)
        word(SMITHY+0x8c,read(SMITHY+0x8c)+amount*read(SMITHY+0x3208))
        crafting.append(('pick',item,amount))
        ret(cpu)
        return True
    if address==GAME+0x6fb720:
        picks=read(SMITHY+0x84)
        assert picks
        item,amount=struct.unpack('<Hh',cpu.mem_read(SMITHY+0x2a54+(picks-1)*4,4))
        word(SMITHY+0x84,picks-1)
        word(SMITHY+0x8c,read(SMITHY+0x8c)-amount*read(SMITHY+0x3208))
        crafting.append('unpick')
        ret(cpu)
        return True
    # The amount input: A takes the most it offers (r1), B goes back.
    if address==GAME+0x54fa74:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        assert r[0]==SMITHY+0x3202 and struct.unpack('<I',cpu.mem_read(sp,4))[0]==SMITHY+0x320c
        if r[2]&0x2000:
            cpu.mem_write(r[0],struct.pack('<H',r[1]))
        ret(cpu,1 if r[2]&0x2000 else 2 if r[2]&0x4000 else 0)
        return True
    if address==GAME+0x54fbb0:
        assert (r[0],r[2],r[3])==(SMITHY+0x43,0x80,0x20)
        ret(cpu,1 if r[1]&0x2000 else 2 if r[1]&0x4000 else 0)
        return True
    if address==GAME+0x142a38:
        assert r[1]==0
        ret(cpu,box_room[0])
        return True
    if address==GAME+0x5ba1b4:
        assert r[0]==DESC_WINDOW and r[2]==2
        described.append(r[1])
        cpu.mem_write(r[0]+0x50,struct.pack('<H',r[1]))
        cpu.mem_write(r[0]+0x52,b'\1')
        ret(cpu)
        return True
    if address==GAME+0x1f80:
        u.mem_write(DESC_WINDOW+0x18,b'\1')
        described.append('show')
        ret(cpu)
        return True
    if address==GAME+0x1f84:
        u.mem_write(DESC_WINDOW+0x18,b'\0')
        described.append('hide')
        ret(cpu)
        return True
    if address==GAME+0x65f8c4:
        ret(cpu,0x100)
        return True
    if address==GAME+0x65f914:
        ret(cpu,0x200)
        return True
    if address==GAME+0x54ee98:
        # The game's cursor, rows mode 1 and pages mode 3: up/down wrap on the page, left/right turn it.
        c,bits=r[0],r[1]
        row=read(c+0xd)&255
        per=read(c+0xe)&255
        page,pages=struct.unpack('<2H',u.mem_read(c+0x10,4))
        if bits&0x40:
            row=(row+1)%per
        if bits&0x10:
            row=(row-1)%per
        if bits&0x20:
            page=(page+1)%pages
        if bits&0x80:
            page=(page-1)%pages
        if c==SMITHY+0x1f88:
            # The detail panel's page cursor: 0x400 stands for L or R here; it answers what it turned.
            if bits&0x400:
                panel_pages.append(1)
            ret(cpu,bits&0x400)
            return True
        u.mem_write(c+0xd,bytes([row]))
        u.mem_write(c+0x10,struct.pack('<H',page))
        ret(cpu,bits&0xf0)
        return True
    if address==MODULE+names['mwc_svc_query']:
        # The process as the plugin sees it: Forge's stubs (ENGINE) and the game's image and data (GAME) mapped
        # RWX, everything else unmapped, each gap reported up to the next mapping as the kernel does, so a walk
        # over the address space (`memory::code_mappings`) moves on.
        # The u64 address is r2/r3 (AAPCS).
        query=r[2]|r[3]<<32
        mapped=[(ENGINE,4096),(GAME,GAME_BYTES)]+(
            [(EQUIP_BOX,0x8a000)] if umhguex else [])+([(EXPANSION,0x10000)] if expansion else [])
        hit=next(((b,n) for b,n in mapped if b<=query<b+n),None)
        if hit:
            region,size,perm=hit[0],hit[1],7
        else:
            region=max([b+n for b,n in mapped if b+n<=query],default=0)
            size=min([b for b,_ in mapped if b>query],default=1<<32)-region
            perm=0
        cpu.mem_write(r[0],struct.pack('<QQ6I',region,size,0,0,perm,0,0,0))
        word(r[1],0)
        ret(cpu)
        return True
    if address==imports.get('forge_mem_getMainTextAddr'):
        ret(cpu,GAME)
        return True
    if site==0x616cb0:
        sp=cpu.reg_read(arm.UC_ARM_REG_SP)
        assert r+list(struct.unpack('<3I',cpu.mem_read(sp,12)))==[UI,0,2,0,0,0,ROWS]
        calls.append('row-original')
        ret(cpu)
        return True
    if site==0x6f1ae8:
        assert r[0]==SMITHY
        calls.append('smithy-original')
        # The top menu's A, when a case asks for it: the update copies the pad word unless it returns early, and
        # umhguex sends every row past the fourth to Upgrade Equipment (state 7), where the game does nothing.
        if top_menu_runs[0]=='runs':
            word(SMITHY+0x6c,read(PAD+0x6bfc))
            if read(SMITHY+4)&255==1 and read(SMITHY+0x6c)&0x2000:
                cpu.mem_write(SMITHY+0x4c,bytes(cpu.mem_read(SMITHY+0x1f71,1)))
                if umhguex and cpu.mem_read(SMITHY+0x4c,1)[0]>3:
                    word(SMITHY+4,7)
        ret(cpu)
        return True
    if site==0x6fbcfc:
        assert r[0]==SMITHY
        calls.append('equipment-original')
        ret(cpu)
        return True
    if site==0x6fdf14:
        assert r[0]==SMITHY
        calls.append('decoration-original')
        ret(cpu)
        return True
    if site==0x58b908:
        calls.append('list-original')
        ret(cpu)
        return True
    return False
