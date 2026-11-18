# The smithy's top menu row and Wishlist page, craft and upgrade captures and finishes.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The smithy's top menu (state 1): the game set four rows with its own cursor setter and four labels; WishFinder
# adds the fifth after the update, keeps the row, replaces the help line on it once, and answers A there.
cursor=SMITHY+0x1f64;word(SMITHY+4,1);u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]));word(SMITHY+0x6c,0)
for i in range(4):word(SMITHY+0x2d18+i*8,1);word(SMITHY+0x2d1c+i*8,DATA+0x2fe000)
word(SMITHY+0x2d38,0);word(SMITHY+0x2d3c,0)
call(GAME+0x54edec,cursor,4,1,0);u.mem_write(cursor+0xd,b'\2')
help_lines.clear();sounds.clear();call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5 and read(cursor+0xe)&255==5 and read(cursor+0xd)&255==2,'five rows, row kept'
assert read(SMITHY+0x2d38)==1 and text(u,read(SMITHY+0x2d3c))=='Wishlist' and not help_lines and not sounds
u.mem_write(cursor+0xd,b'\4');call(MODULE+names['wl_smithy'],SMITHY);call(MODULE+names['wl_smithy'],SMITHY)
assert help_lines==['Craft the equipment and decorations on your wishlist.'],help_lines
# A there opens WishFinder's page on the smithy's list screen, in a state of its own (one entry listed here).
u.mem_write(GAME+0x165000c,native_image[0x165000c:0x165000c+24])
word(GAME+0x1885b58,GEAR)
word(CRAFT_RECORD,CRAFT_VFT);word(CRAFT_VFT+0x18,GAME+0x10b0);half(CRAFT_RECORD+4,2)
# The box holds the entry (type 7 number 59, shown level 2) twice, plus level 1 and another number: the card
# counts the two (record level bits count from 0).
box_test=[(7,1,59),(7,1,59),(7,0,59),(7,1,58)]
for i,(kind,level,number) in enumerate(box_test,1990):half(EQUIP_BOX+0x1c+i*44+4,kind|(level<<5));half(EQUIP_BOX+0x1c+i*44+6,number)
# A game list left the card off (header flags bit 3, other bits kept).
u.mem_write(SMITHY+0x2d5c,b'\x0d')
word(SMITHY+0x6c,0x2000);u.mem_write(SMITHY+0x4c,b'\4');screen.clear();call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==0x57 and sounds==[1],(hex(read(SMITHY+4)),sounds)
assert screen[:9]==[('hide',0),('hide',1),('hide',4),('hide',7),('hide',11),('show',3),('show',2),('show',5),('show',10)],screen
assert screen[9:]==['records',('hide',20),('show',5),'materials',('cursor-reset',0x1f88,0),('preview',0)] and guides[-1]==(2,0x21),(screen,guides[-1:])
assert u.mem_read(SMITHY+0x2d5c,1)==b'\x05','the selection turns the card back on'
assert u.mem_read(SMITHY+0x2d52,1)==b'\x01','every entry on the helm and weapon card'
assert struct.unpack('<H',u.mem_read(SMITHY+0x2d56,2))[0]==2,u.mem_read(SMITHY+0x2d50,8).hex()
for i in range(1990,1994):half(EQUIP_BOX+0x1c+i*44+4,0);half(EQUIP_BOX+0x1c+i*44+6,0)
# A weapon craft above level 0 costs twice +0x158 at its level (700 here), in the row block and the display record.
assert read(SMITHY+0x28d4+0x10)==1400 and read(SMITHY+0x2d60+8)==1400,(read(SMITHY+0x28d4+0x10),read(SMITHY+0x2d60+8),prices)
# The detail panels' arrows show L and R (mode 1), and their page cursor reads L and R (mode 5) with the
# page count of the weapon's gear entry.
panel=SMITHY+0x1f88
assert arrows==[(5,1),(6,1)] and struct.unpack('<H',u.mem_read(panel+0x14,2))[0]==2 and read(panel+0x18)==5,(arrows,u.mem_read(panel,0x24).hex())
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==1 and read(cursor+0xe)&255==8 and read(cursor+0xd)&255==0
# Row 0 is the entry: the craft key's number and level, its type for the header, the preview and the materials,
# and its display record (weapon icon from the game's table, rarity colour, the page's name). Row 1 is empty.
assert struct.unpack('<HH',u.mem_read(SMITHY+0x28d4,4))[1]==59 and struct.unpack('<H',u.mem_read(SMITHY+0x5c,2))[0]==7
assert struct.unpack('<H',u.mem_read(SMITHY+0x28d4+0x30,2))[0]==0x10
assert struct.unpack('<H',u.mem_read(SMITHY+0x2d64,2))[0]==55 and read(SMITHY+0x2d60)>>24==0xff
assert text(u,read(SMITHY+0x2d70)).startswith("[C] Giant's Tower") and read(SMITHY+0x2d70)==read(SMITHY+0x2d74)
assert help_lines[-1].startswith('The equipment and decorations you want to craft.'),help_lines
# The game's list code does not run on it: the update leaves the state and WishFinder's rows alone.
word(SMITHY+0x6c,0);screen.clear();call(MODULE+names['wl_smithy'],SMITHY);assert read(SMITHY+4)==0x57 and not screen
# With the list still, L and R page the detail panel, and the preview follows, as on the game's lists.
word(SMITHY+0x70,0x400);call(MODULE+names['wl_smithy'],SMITHY);word(SMITHY+0x70,0)
assert panel_pages==[1] and screen==[('preview',0)] and read(SMITHY+0x1f88+0x18)==5,(panel_pages,screen);screen.clear()
# The row is the Forge list's own (record 0 scored and filled by the game). A asks the list's confirm with its
# price; Yes checks the scraps and crafts that row with no value picks, and the help line comes back.
assert 'fill' in crafting;crafting.clear();sounds.clear()
word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY)
assert crafting==[('dialog',0x44,0,1,1400)] and sounds==[1] and read(SMITHY+4)&0xff00==0x100,(crafting,sounds,hex(read(SMITHY+4)))
crafting.clear();help_lines.clear();call(MODULE+names['wl_smithy'],SMITHY)
assert crafting[:2]==[('craft',0,0),('sound',0x75)] and read(SMITHY+4)&0xff00==0,(crafting,hex(read(SMITHY+4)))
assert help_lines and all(h.startswith('The equipment and decorations you want to craft.') for h in help_lines),help_lines
# A row the game scored short (8, a material) is refused with the deny tone and no dialog.
half(SMITHY+0x28d4,8);sounds.clear();word(SMITHY+0x6c,0x2000);call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[3] and not any(c[0]=='dialog' for c in crafting if isinstance(c,tuple)) and read(SMITHY+4)&0xff00==0,(sounds,crafting)
half(SMITHY+0x28d4,0)
word(SMITHY+0x6c,0);crafting.clear();screen.clear()
# The shop list's update (every shop's list object; its +0x50 is the header block, smithy +0x2d50): on the page
# its header reads the wishlist's name.
shop_list=DATA+0x2fc000;word(shop_list+0x50,SMITHY+0x2d50);calls.clear();list_panes.clear()
call(MODULE+names['wl_shop_list'],shop_list)
assert calls==['list-original'] and list_panes==[(shop_list,5,1,'Wishlist')],(calls,list_panes)
# B goes back to the top menu, cursor on the fifth row, through the game's own screen switch.
sounds.clear();word(SMITHY+0x6c,0x4000);call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==1 and screen==['menu-screen'] and sounds==[2] and guides[-1]==(2,0x21),(read(SMITHY+4),screen,sounds)
# Off the page the list is the game's own again.
list_panes.clear();call(MODULE+names['wl_shop_list'],shop_list);call(MODULE+names['wl_shop_list'],shop_list)
assert list_panes==[],list_panes
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5 and read(cursor+0xd)&255==4 and read(SMITHY+0x4c)&255==4
assert help_lines[-1]=='Craft the equipment and decorations on your wishlist.',help_lines[-1:]
# Back from a submenu the game sets four rows again: the fifth comes back. A submenu's labels are left alone.
call(GAME+0x54edec,cursor,4,1,0);word(SMITHY+0x6c,0);call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5
u.mem_write(SMITHY+0x2d14,bytes([8,0,1,0]));call(GAME+0x54edec,cursor,4,1,0);call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==4,'a submenu keeps its rows'
word(SMITHY+4,3);u.mem_write(SMITHY+0x4c,b'\0');sounds.clear();help_lines.clear()
# A craft capture of the level 1 row, keyed kind 0 at row byte 0, and an upgrade-screen
# capture of the next row level, which shows its kind and the level its key names (the row
# byte, shown one higher).
press();smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick()
press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick()
panel_text.clear();call(MODULE+names['forge_onImGuiRender'])
assert "Craft: Giant's Tower lv1" in '\n'.join(panel_text),panel_text
assert "Upgrade: Giant's Tower lv2" in '\n'.join(panel_text) and 'WishFinder (3/64)' in '\n'.join(panel_text),panel_text
# The upgrade made at that row level clears the capture and the craft twin of the same level;
# the level 1 craft entry stays.
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_equipment_done'],SMITHY);tick()
assert b'entry = 4107003B ' not in disk and b'entry = 0107003B ' not in disk and b'entry = 0007003B ' in disk,disk
# KatSmithy's tree upgrades through the game's upgrade with the Forge list up and the cursor on the
# listed lv1 craft row. The box record names the upgrade to lv2: that entry goes, the craft stays.
press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1)
u.mem_write(SMITHY+0x20bc,bytes([3,1,8,2]));half(SMITHY+0x20c0,5);u.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',7,59))
upgrade_to.append((7|1<<5,59));box_indexes.clear();call(MODULE+names['wl_upgrade'],SMITHY);tick()
assert box_indexes==[5*8*2+8*1+3] and calls[-2:]==['upgrade-original','equipment-original'],(box_indexes,calls[-2:])
assert b'entry = 4107003B ' not in disk and b'entry = 0007003B ' in disk,disk
# An upgrade that leaves the record as it was finishes nothing.
press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1);call(MODULE+names['wl_upgrade'],SMITHY);tick()
assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
press();smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1);call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
assert b'entry = 4107003B ' not in disk,disk
# R3 on a listed row removes it, with the cancel sound.
press();smithy_row(0x03,index=1,number=59,level=0,selected=1);sounds.clear();call(MODULE+names['wl_smithy'],SMITHY);assert sounds==[2];tick()
assert b'entry =' not in disk,disk;press(0)
# Each list screen captures under its own kind, and finishing removes only its own.
press();smithy_row(0x03);call(MODULE+names['wl_smithy'],SMITHY);tick()
smithy_row(0x05,index=1,number=2825,level=0,category=0,materials=((341,1),(396,2)));call(MODULE+names['wl_smithy'],SMITHY);tick()
# Five name lookups, three more from the KatSmithy upgrade case's three R3 presses, and the smithy page's rarity on
# opening and after its craft (its price is the game's row, not a lookup).
assert lookups.count((7,59))==10 and sounds[-1]==1,(lookups.count((7,59)),sounds[-3:])
smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),(856,4),(864,1)));call(MODULE+names['wl_smithy'],SMITHY);tick()
press(0)
assert b'entry = 0107003B ' in disk and b'entry = 80000B09 ' in disk and b'entry = 44120006 ' in disk,disk
assert b'| Crisis Jwl 1\n' in disk
