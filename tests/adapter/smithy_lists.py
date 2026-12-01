# The page's header and B, the top menu after it, and captures and upgrades on the game's lists.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
word(SMITHY+0x6c,0)
crafting.clear()
screen.clear()
# The shop list's update (every shop's list object; its +0x50 is the header block, smithy +0x2d50): on the page
# its header reads the wishlist's name.
shop_list=DATA+0x2fc000
word(shop_list+0x50,SMITHY+0x2d50)
calls.clear()
list_panes.clear()
call(MODULE+names['wl_shop_list'],shop_list)
assert calls==['list-original'] and list_panes==[(shop_list,5,1,'Wishlist')],(calls,list_panes)
# B goes back to the top menu, cursor on the fifth row, through the game's own screen switch.
sounds.clear()
word(SMITHY+0x6c,0x4000)
call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==1 and screen==['menu-screen'] and sounds==[2] and guides[-1]==(2,0x21),(read(SMITHY+4),screen,
        sounds)
# Off the page the list is the game's own again.
list_panes.clear()
call(MODULE+names['wl_shop_list'],shop_list)
call(MODULE+names['wl_shop_list'],shop_list)
assert list_panes==[],list_panes
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5 and read(cursor+0xd)&255==4 and read(SMITHY+0x4c)&255==4
assert help_lines[-1]=='Craft the equipment and decorations on your wishlist.',help_lines[-1:]
# Back from a submenu the game sets four rows again: the fifth comes back. A submenu's labels are left alone.
call(GAME+0x54edec,cursor,4,1,0)
word(SMITHY+0x6c,0)
call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==5
u.mem_write(SMITHY+0x2d14,bytes([8,0,1,0]))
call(GAME+0x54edec,cursor,4,1,0)
call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==4,'a submenu keeps its rows'
word(SMITHY+4,3)
u.mem_write(SMITHY+0x4c,b'\0')
sounds.clear()
help_lines.clear()
# A craft capture of the level 1 row, keyed kind 0 at row byte 0, and an upgrade-screen
# capture of the next row level, which shows its kind and the level its key names (the row
# byte, shown one higher).
press()
smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press()
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
panel_text.clear()
call(MODULE+names['forge_onImGuiRender'])
assert "Craft: Giant's Tower lv1" in '\n'.join(panel_text),panel_text
assert "Upgrade: Giant's Tower lv2" in '\n'.join(panel_text) and 'WishFinder (3/64)' in '\n'.join(panel_text),panel_text
# The upgrade made at that row level clears the capture and the craft twin of the same level;
# the level 1 craft entry stays.
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1)
call(MODULE+names['wl_equipment_done'],SMITHY)
tick()
assert b'entry = 4107003B ' not in disk and b'entry = 0107003B ' not in disk and b'entry = 0007003B ' in disk,disk
# KatSmithy's tree upgrades through the game's upgrade with the Forge list up and the cursor on the
# listed lv1 craft row. The box record names the upgrade to lv2: that entry goes, the craft stays.
press()
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1)
u.mem_write(SMITHY+0x20bc,bytes([3,1,8,2]))
half(SMITHY+0x20c0,5)
u.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',7,59))
upgrade_to.append((7|1<<5,59))
box_indexes.clear()
call(MODULE+names['wl_upgrade'],SMITHY)
tick()
assert box_indexes==[5*8*2+8*1+3] and calls[-2:]==['upgrade-original','equipment-original'],(box_indexes,calls[-2:])
assert b'entry = 4107003B ' not in disk and b'entry = 0007003B ' in disk,disk
# An upgrade that leaves the record as it was finishes nothing.
press()
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
smithy_row(0x03,index=1,number=59,level=0,category=7,selected=1)
call(MODULE+names['wl_upgrade'],SMITHY)
tick()
assert b'entry = 4107003B ' in disk and b'entry = 0007003B ' in disk,disk
press()
smithy_row(0x001907,index=1,number=59,level=1,category=7,selected=1)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'entry = 4107003B ' not in disk,disk
# R3 on a listed row removes it, with the cancel sound.
press()
smithy_row(0x03,index=1,number=59,level=0,selected=1)
sounds.clear()
call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[2]
tick()
assert b'entry =' not in disk,disk
press(0)
# Each list screen captures under its own kind, and finishing removes only its own.
press()
smithy_row(0x03)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
smithy_row(0x05,index=1,number=2825,level=0,category=0,materials=((341,1),(396,2)))
call(MODULE+names['wl_smithy'],SMITHY)
tick()
# Five name lookups, three more from the KatSmithy upgrade case's three R3 presses, and the smithy page's rarity on
# opening, after its craft and at the picker case's three fills and one selection (its price is the game's row).
assert lookups.count((7,59))==14 and sounds[-1]==1,(lookups.count((7,59)),sounds[-3:])
smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),(856,4),(864,1)))
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'entry = 0107003B ' in disk and b'entry = 80000B09 ' in disk and b'entry = 44120006 ' in disk,disk
assert b'| Crisis Jwl 1\n' in disk
