# `fakes_screens`: The game's own functions, second half: lists, GUI objects and drawing; `trace` in fakes.py calls it.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace.
def fakes_screens(cpu,address,size,r,imported):
    global object_attempts,factory_index,hook_count,draw_object,vertex_offset
    global disk,next_handle,mounted,contexts,commits,tree_balance,cache_disk,cache_commits,last_write,old_disk
    global welcome_disk,old_cache,welcome_commits,locks
    site=continuations.get(address)
    if site==0x70301c:
        # The game's upgrade writes the new record, then calls the pay step (0x7035d0) on the smithy.
        assert r[0]==SMITHY
        calls.append('upgrade-original')
        crafting.append(('upgrade-mode',read(SMITHY+0x4a)&255,read(SMITHY+0x5c)&0xffff))
        if upgrade_to:
            cpu.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',*upgrade_to.pop()))
        cpu.reg_write(arm.UC_ARM_REG_PC,MODULE+names['wl_equipment_done'])
        return True
    # The Upgrade Equipment screen's pieces the page drives: the target rows of the record under the box cursor, the
    # worn check, the confirm's choice helper, the weapon registration and the re-equip.
    if address==GAME+0x6ffd40:
        assert (r[0],r[1],r[2])==(SMITHY,0,0)
        c=SMITHY+0x20bc
        col,row,cols,rows=struct.unpack('<4B',cpu.mem_read(c,4))
        index=(struct.unpack('<H',cpu.mem_read(c+4,2))[0]*cols*rows+((cols*row+col)&255))&0xffff
        crafting.append(('upgrade-rows',index,read(SMITHY+0x5c)&0xffff,read(SMITHY+0x5e)&0xffff))
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        # As 0x700024: without the source's analysis (+0x2e20 bit 0) no target is built.
        targets=UPGRADE_TARGETS if read(SMITHY+0x2e20)&1 else []
        for i,(number,level,price) in enumerate(targets):
            cpu.mem_write(SMITHY+0x28d4+i*0x30,struct.pack('<HH5xB2xB3xI',0,number,level,1,price)+struct.pack('<HBB',
                    862,2,0))
        half(SMITHY+0x64,len(targets))
        ret(cpu)
        return True
    # The selection's analysis of a source copy: the flags at +0x2e20 (bit 0 a next level) and its number at +0x5e.
    if address==GAME+0x70a5fc:
        assert r[0]==SMITHY and r[1]==UPGRADE_RECORD
        word(SMITHY+0x2e20,1)
        half(SMITHY+0x5e,read(UPGRADE_RECORD+6)&0xffff)
        half(SMITHY+0x60,read(UPGRADE_RECORD+4)>>5&31)
        crafting.append('source-analyzed')
        ret(cpu)
        return True
    # The kinsect level-up rows: one, the glaive's own kinsect one level up, in kinsect mode after the analysis.
    if address==GAME+0x70181c:
        assert (r[0],r[1],r[2])==(SMITHY,0,0) and read(SMITHY+0x4a)&255==1 and read(SMITHY+0x5c)&0xffff==20
        c=SMITHY+0x20bc
        col,row,cols,rows=struct.unpack('<4B',cpu.mem_read(c,4))
        index=(struct.unpack('<H',cpu.mem_read(c+4,2))[0]*cols*rows+((cols*row+col)&255))&0xffff
        kin_id,_=struct.unpack('<BB',cpu.mem_read(EQUIP_BOX+0x1c+index*44+0x10,2))
        kin_id=kinsect_into.get(index,kin_id)
        kin_level=read(SMITHY+0x60)&0xffff
        crafting.append(('kinsect-rows',index))
        cpu.mem_write(SMITHY+0x28d4,bytes(0x180))
        built=read(SMITHY+0x2e20)&1
        if built:
            cpu.mem_write(SMITHY+0x28d4,struct.pack('<HH5xB2xB3xI',0,kin_id,kin_level+1,1,0)+struct.pack('<HBB',1500,1,
                    0))
        half(SMITHY+0x64,built)
        ret(cpu)
        return True
    # The kinsect level of a glaive record (+0x11) and the analysis's +0x60, the glaive's own level bits.
    if address==GAME+0xdcbbc:
        ret(cpu,read(UPGRADE_RECORD_OF[0]+0x11)&255)
        return True
    if address==GAME+0x144590:
        assert r[0]==EQUIP_BOX
        ret(cpu,1 if r[1] in worn else 0)
        return True
    if address==GAME+0x708cdc:
        assert r[0]==SMITHY
        ret(cpu,0)
        return True
    if address==GAME+0x162b54:
        assert r[0]==DATA+0x2fd000
        crafting.append(('weapon-log',r[1]))
        ret(cpu)
        return True
    if address==GAME+0x26e964:
        assert r[0]==GEAR+124 and r[1]==UPGRADE_RECORD and r[3]==1
        crafting.append(('re-equip',r[2]))
        ret(cpu)
        return True
    if address==GAME+0x143894:
        assert r[0]==EQUIP_BOX and r[1]==0
        box_indexes.append(r[2])
        UPGRADE_RECORD_OF[0]=EQUIP_BOX+0x1c+r[2]*44
        ret(cpu,UPGRADE_RECORD)
        return True
    if address==GAME+0x54f260 and r[0]==1:
        crafting.append(('sound',r[1]))
        ret(cpu)
        return True
    if address==GAME+0x54f260:
        assert r[0]==0
        sounds.append(r[1])
        ret(cpu)
        return True
    if address==GAME+0x198f04:
        # The box's slot count, asked before both stores' slots {item, count} at +0x1a are read in one pass.
        for store,held_items in ((BOX,box),(POUCH,pouch)):
            assert len(held_items)<=50
            slots=b''.join(struct.pack('<Hh',*slot) for slot in held_items.items())
            u.mem_write(store+0x1a,slots.ljust(200,b'\0'))
        ret(cpu,50)
        return True
    if address==GAME+0x19c21c:
        assert r[0]==POUCH
        ret(cpu,pouch.get(r[1],0))
        return True
    if address==GAME+0x199048:
        assert r[0]==BOX
        ret(cpu,box.get(r[1],0))
        return True
    if address==GAME+0x13c208:
        assert r[0]==EQUIP
        lookups.append((r[1],r[2]))
        ret(cpu,EQUIP_OBJECT if r[1] and not quest_names[0] else 0)
        return True
    # The getter takes the row's level; the double answers with one name for any level.
    if address==GAME+0x10a0:
        assert r[1]==0
        ret(cpu,read(r[0]+4))
        return True
    if address==GAME+0x1f90:
        assert r[0]==EQUIP_OBJECT
        ret(cpu,5)
        return True
    if address==GAME+0x1f94:
        assert r[0]==EQUIP_OBJECT and 0<=r[1]<15
        ret(cpu,DATA+0x2fd100)
        return True
    if address==GAME+0x5bc188:
        assert r[0]==POUCH_OBJECT
        side.append(('shown' if r[1] else 'hidden',r[2]))
        ret(cpu)
        return True
    if address==GAME+0x5c5500:
        assert r[0]==SIDE_LIST
        side.append(('count',r[1]))
        ret(cpu)
        return True
    if address==GAME+0x5c55b0:
        assert r[0]==SIDE_LIST
        side_texts[r[1]]=text(cpu,r[2])
        ret(cpu)
        return True
    if address==GAME+0x56e704:
        rarities[(r[0],r[1],r[2])]=r[3]
        ret(cpu)
        return True
    if address==GAME+0x1090:
        assert r[0]==EQUIP_OBJECT and 0<=r[1]<15,(hex(r[0]),r[1],lookups[-3:])
        ret(cpu,NAME)
        return True
    # The table object's +0x20 value, which a craft's price is made from.
    if address==GAME+0x1098:
        assert r[0]==EQUIP_OBJECT
        ret(cpu,300)
        return True
    # +0x158(level, flag, extra): a weapon's price at a level.
    if address==GAME+0x109c:
        assert r[0]==EQUIP_OBJECT and (r[2],r[3])==(0,0),r[:4]
        prices.append(r[1])
        ret(cpu,700)
        return True
    if address==GAME+0x152960:
        # The game's find by file ID: a loaded resource with one reference taken, or 0.
        if smithy_loaded[0] and r[1] in SMITHY_RESOURCES:
            held[0]+=1
            ret(cpu,SMITHY_RESOURCES[r[1]])
            return True
        ret(cpu,0)
        return True
    if address==GAME+0x887660:
        assert r[0] in SMITHY_RESOURCES.values()
        released[0]+=1
        ret(cpu)
        return True
    if address==GAME+0x194228:
        assert r[0]==ITEMS
        word(ITEM_RECORD+8,r[1])
        ret(cpu,ITEM_RECORD)
        return True
    # The smithy's Req. Materials window (cUIOShopCmnWindow): its title texts, the factory that makes it with
    # the real vtable, show and hide, the item colour table and its deleting destructor (vtable slot 4).
    if address==GAME+0x55bc7c:
        assert (r[0],r[1])==(MESSAGES,14) and r[2] in (0x1d,0x99)
        ret(cpu,ITEM_NAME)
        return True
    # The page loads the window's layout by path first (sResource::create, blocking) and drops its reference.
    if address==GAME+0xbcad18:
        assert (r[0],r[1],r[3])==(RESOURCES,GAME+0x212619c,1) and text(cpu,
                r[2])[3:]=='\\GUI\\04_lobby\\shop\\shop_cmn_win',text(cpu,r[2])
        layouts.append(text(cpu,r[2])[:3])
        calls.append('materials-layout')
        ret(cpu,LAYOUT)
        return True
    if address==GAME+0xbc8414:
        assert (r[0],r[1])==(RESOURCES,LAYOUT)
        calls.append('materials-layout-released')
        ret(cpu)
        return True
    if address==GAME+0x65c1e0:
        assert calls[-1]=='materials-layout','the layout is loaded before the factory looks for it'
        assert (r[0],r[1],r[2],r[3])==(FACTORY,GAME+0x189a7d8,0,0),[hex(x) for x in r]
        u.mem_write(WINDOW,bytes(84))
        word(WINDOW,GAME+0x176e640)
        u.mem_write(WINDOW+0x18,b'\1')
        calls.append('materials-made')
        ret(cpu,WINDOW)
        return True
    if address==GAME+0x56de60:
        assert r[0]==WINDOW
        u.mem_write(WINDOW+0x18,b'\1')
        ret(cpu)
        return True
    if address==GAME+0x56dfac:
        assert r[0]==WINDOW
        u.mem_write(WINDOW+0x18,b'\0')
        ret(cpu)
        return True
    if address==GAME+0x560d3c:
        assert r[2]==1
        ret(cpu,0xff000000|r[1])
        return True
    # The smithy screen's UI objects and the selected row's followers, recorded in call order.
    if address in (GAME+0x65cba0,GAME+0x65cbc4):
        assert r[0]==SMITHY
        screen.append(('show' if address==GAME+0x65cba0 else 'hide',r[1]))
        ret(cpu)
        return True
    if address==GAME+0x6f8648:
        assert r[0]==SMITHY
        screen.append('records')
        ret(cpu)
        return True
    if address==GAME+0x6fa3d8:
        assert r[0]==SMITHY
        screen.append('materials')
        ret(cpu)
        return True
    if address==GAME+0x56e6a8:
        icons[(r[0],r[1],r[2],'sheet')]=(r[3],read(cpu.reg_read(arm.UC_ARM_REG_SP)))
        ret(cpu)
        return True
    # The preview re-sizes the panel's page cursor with mode 7 while the smithy's +0x3a is set (0x552988).
    if address==GAME+0x6f9b18:
        assert r[0]==SMITHY
        screen.append(('preview',r[1]))
        word(SMITHY+0x1f88+0x18,7)
        ret(cpu)
        return True
    if address==GAME+0x6f4dc4:
        assert r[0]==SMITHY
        screen.append('menu-screen')
        ret(cpu)
        return True
    if address==GAME+0x560ef0:
        assert r[2]==1
        ret(cpu,0xff000000|r[1])
        return True
    if address==GAME+0x58a880:
        assert r[0]==WINDOW
        calls.append('materials-destroyed')
        ret(cpu)
        return True
    # Its draw (vtable slot 0x4c) consumes the dirty bit; the title setter takes instance 1, parts 1 and 2.
    if address==GAME+0x58a900:
        assert r[0]==WINDOW
        word(WINDOW+0x50,read(WINDOW+0x50)&~1)
        calls.append('materials-drawn')
        ret(cpu)
        return True
    if address==GAME+0x56ea08:
        assert (r[0],r[1])==(WINDOW,1) and r[2] in (1,2)
        titles_set[r[2]]=text(cpu,r[3])
        ret(cpu)
        return True
    if address==GAME+0xb84114 and r[0]==KINSECT_TEXT:
        assert r[1]==7,r[1]
        ret(cpu,KINSECT_NAME)
        return True
    if address==GAME+0xb84114 and r[0]==TYPE_TEXT:
        # Asked only while the village has the names loaded.
        assert read(ITEMS+0x3c)==TYPE_TEXT and r[1]<6
        ret(cpu,TYPE_TEXT+0x100 if r[1] else 0)
        return True
    if address==GAME+0xb84114:
        assert r[0]==ITEM_TEXT
        ret(cpu,ITEM_NAME)
        return True
    # The kinsect table: Bullshroud (20), message index 7.
    if address==GAME+0x13f518:
        assert r[0]==EQUIP and r[1]==20,r[:2]
        ret(cpu,KINSECT_DATA)
        return True
    if address==GAME+0x546f28:
        assert r[0]==HOLDER
        ret(cpu,gui_identity)
        return True
    if address==GAME+0x7aef68:
        ret(cpu,
                MAP_DTI if r[0]==0x57fd7fb5 else DTI if r[0]==0x1b6313a3 else MESSAGE_DTI if r[0]==TITLE_CRC
                    else UNUSED_TEXT_DTI if r[0]==0x313f6cc4 else ROOT_DTI)
        return True
    if address==GAME+0x1000:
        ret(cpu,DTI)
        return True
    if address==GAME+0x1014:
        ret(cpu,ROOT_DTI)
        return True
    if address==GAME+0x1080:
        ret(cpu,ANIM_DTI)
        return True
    if address==GAME+0x1084:
        ret(cpu,NULL_DTI)
        return True
    if address==GAME+0xb80f94:
        assert r[:2]==[GUI_RESOURCE,20]
        ret(cpu,DATA+0x60000+constructing*0x40)
        return True
    if address==GAME+0x1038:
        assert r[0]==ALLOCATOR and r[2]==16
        if r[1]==48:
            ret(cpu,DATA+0x2a000+constructing*0x100)
        elif r[1]==152:
            ret(cpu,original_caches[constructing])
        else:
            assert r[1]==(200 if foreign else 184) or r[1]==6*16+8
            ret(cpu,0 if fail_cache else allocate(r[1]))
        return True
    if address==GAME+0x1064:
        objects=DATA+0x2a000+constructing*0x100
        pointer=read(objects+factory_index*4)
        factory_index+=1
        ret(cpu,pointer)
        return True
    if address in [GAME+0xa484c4,GAME+0xa49bac,GAME+0xa49bb8,GAME+0x1060]:
        ret(cpu)
        return True
    if address==GAME+0xb80fd0:
        assert r[0]==GUI_RESOURCE and r[1] in ATLAS_SIZE
        word(ATLAS,r[1])
        word(ATLAS+12,ATLAS_SIZE[r[1]])
        ret(cpu,ATLAS)
        return True
    if address==GAME+0x7aa47c:
        ret(cpu,MAP_ALLOCATOR if r[0]==MAP_DTI else ALLOCATOR)
        return True
    if address==GAME+0x1070:
        assert r[0]==MAP_ALLOCATOR and r[2]==16
        if r[1]==48:
            ret(cpu,DATA+0x2a000+constructing*0x100)
        else:
            assert r[1]==(60 if foreign else 56) or r[1]==7*4
            pointer=0 if fail_mapping else allocate(r[1])
            if pointer:
                mapping_allocations.append(pointer)
            ret(cpu,pointer)
        return True
    if address==GAME+0x1074:
        assert r[0]==MAP_ALLOCATOR
        release(r[1])
        ret(cpu)
        return True
    if address==GAME+0x1030:
        assert r==[ALLOCATOR,304,16,0x1b6313a3]
        object_attempts+=1
        ret(cpu,0 if fail_object or object_attempts==fail_at else allocate(304))
        return True
    if address==GAME+0x1034:
        release(r[1])
        ret(cpu)
        return True
    if address==GAME+0xa4f60c:
        assert r[0]in allocations
        created.append(r[0]) # Execute the real constructor below.
    if address in [GAME+0xa56a7c,GAME+0xa56a8c]:
        ret(cpu,DTI)
        return True
    if address in [GAME+0xba2544,GAME+0xba28c4]:
        ret(cpu)
        return True
    if address==GAME+0x1040:
        release(r[0])
        ret(cpu)
        return True
    # Style calls execute the original game instructions.
    if address==GAME+0xa4faf0:
        assert r[1] in ATLAS_SIZE
    if address==GAME+0xa4fb58:
        assert tuple(struct.unpack('<4f',cpu.mem_read(r[1],16))) in ICONS+[SHIELD]
    if address-GAME in STYLE:
        styles.setdefault(r[0],{})[address-GAME]=r[1]
    if address==GAME+0xba2280:
        assert r[:3]==[pool,draw_object+0xbc,96]
        word(r[1],vertex_offset)
        word(r[1]+4,0x01800060)
        vertex_offset+=96
        word(commands+0x138,read(r[1]))
        ret(cpu,1)
        return True
    if address in [GAME+0xa4eb9c,GAME+0xa3e3b0,GAME+0x541624,GAME+0x541844,GAME+0x542aa0,
                   GAME+0x8826fc,GAME+0x882760]:
        ret(cpu)
        return True
    if address==GAME+0x93eff4:
        quads.append((draw_object,bytes(cpu.mem_read(vertices+read(draw_object+0xbc),96))))
        ret(cpu)
        return True
    if address in [GAME+0xb375c4,GAME+0xb37dcc,GAME+0xb38004,GAME+0xb3880c]:
        raise AssertionError(('badge entered native mask pass instead of color rendering',hex(address)))
    if address==GAME+0xa47950:
        states[r[0]]=r[1]
    if address==GAME+0xa4e0b8:
        assert r[2]<4
        colors[r[0]]=read(r[1])
    if address in [GAME+0x1050,GAME+0x1054,GAME+0x1058,GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc]:
        if address in [GAME+0xa4e628,GAME+0xa4fc9c,GAME+0xa4eddc] and read(r[0]+0x50) in (SHADOW_ID,PIN_ID):
            if address==GAME+0xa4e628:
                # Bounding-box calculation precedes this dispatch in the game;
                # suppress that separate stage, without changing material mode.
                word(r[0]+0xd0,read(r[0]+0xd0)&~1)
            if address==GAME+0xa4fc9c:
                drawn.append(r[0])
                draw_object=r[0]
        else:
            ret(cpu)
            return True
    if ENGINE+0x300<=address<ENGINE+4096:
        raise AssertionError(('unexpected import',import_by_address.get(address),hex(address)))
    return False
