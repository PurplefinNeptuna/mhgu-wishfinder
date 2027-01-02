# The smithy's top menu row and Wishlist page, craft and upgrade captures and finishes.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The smithy's top menu (state 1): the game set four rows with its own cursor setter and four labels; WishFinder
# adds the fifth after the update, keeps the row, replaces the help line on it once, and answers A there.
cursor=SMITHY+0x1f64
word(SMITHY+4,1)
u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]))
word(SMITHY+0x6c,0)
for i in range(4):
    word(SMITHY+0x2d18+i*8,1)
    word(SMITHY+0x2d1c+i*8,DATA+0x2fe000)
word(SMITHY+0x2d38,0)
word(SMITHY+0x2d3c,0)
call(GAME+0x54edec,cursor,4,1,0)
u.mem_write(cursor+0xd,b'\2')
help_lines.clear()
sounds.clear()
call(MODULE+names['wl_smithy'],SMITHY)
assert struct.unpack('<H',u.mem_read(cursor+0x14,
        2))[0]==5 and read(cursor+0xe)&255==5 and read(cursor+0xd)&255==2,'five rows, row kept'
assert read(SMITHY+0x2d38)==1 and text(u,read(SMITHY+0x2d3c))=='Wishlist' and not help_lines and not sounds
u.mem_write(cursor+0xd,b'\4')
call(MODULE+names['wl_smithy'],SMITHY)
call(MODULE+names['wl_smithy'],SMITHY)
assert help_lines==['Craft the equipment and decorations on your wishlist.'],help_lines
# Another plugin's fifth row (Free Transmog sets five rows, its label in row 4 and style byte 9 after every update):
# WishFinder's row is the sixth, and comes back after each of those updates.
rows=lambda:struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]
u.mem_write(SMITHY+0x2d14,bytes([9,0,0,0]))
word(SMITHY+0x2d3c,DATA+0x2fe000)
word(SMITHY+0x2d40,0)
word(SMITHY+0x2d44,0)
call(GAME+0x54edec,cursor,5,1,1)
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==6 and read(SMITHY+0x2d40)==1 and text(u,
        read(SMITHY+0x2d44))=='Wishlist' and read(SMITHY+0x2d3c)==DATA+0x2fe000,'the sixth row'
call(GAME+0x54edec,cursor,5,1,1)
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==6,'back after their update'
help_lines.clear()
u.mem_write(cursor+0xd,b'\5')
call(MODULE+names['wl_smithy'],SMITHY)
call(MODULE+names['wl_smithy'],SMITHY)
assert help_lines==['Craft the equipment and decorations on your wishlist.'],help_lines
# Without it the game's four rows give the fifth again.
u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]))
call(GAME+0x54edec,cursor,4,1,0)
u.mem_write(cursor+0xd,b'\4')
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==5 and text(u,read(SMITHY+0x2d3c))=='Wishlist',rows()
# The MHGU SDK's copy: the panel draws from a stack copy of the header and five rows, the SDK's row at 3 and the
# game's fourth at 4. Inside the panel's body WishFinder's copy adds its row as the sixth; the count goes to six, the
# real table holds the row too, and the panel's pointer goes back after the body.
PANEL,SDK_COPY,SDK_LABEL=DATA+0x2f7000,DATA+0x2f7100,DATA+0x2f7200
u.mem_write(SDK_LABEL,b'Upgrade Frontier\0')
word(PANEL+0x4c,cursor)
u.mem_write(SDK_COPY,bytes(u.mem_read(SMITHY+0x2d14,4+3*8)))
word(SDK_COPY+4+3*8,1)
word(SDK_COPY+8+3*8,SDK_LABEL)
u.mem_write(SDK_COPY+4+4*8,bytes(u.mem_read(SMITHY+0x2d18+3*8,8)))
word(PANEL+0x54,SDK_COPY)
top_panels.clear()
call(MODULE+names['wl_top_panel'],PANEL)
sdk_rows=[(read(SDK_COPY+4+i*8),read(SDK_COPY+8+i*8)) for i in range(5)]
drawn=top_panels[-1]
assert len(top_panels)==1 and drawn[:5]==sdk_rows and drawn[5][0]==1 and text(u,drawn[5][1])=='Wishlist',drawn
assert rows()==6 and read(PANEL+0x54)==SDK_COPY and text(u,read(SMITHY+0x2d44))=='Wishlist','the sixth row'
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==6,'the smithy update keeps it'
# On it the help line goes up on two updates: the SDK puts the game's back after the first when it runs later.
help_lines.clear()
u.mem_write(cursor+0xd,b'\5')
call(MODULE+names['wl_smithy'],SMITHY)
call(MODULE+names['wl_smithy'],SMITHY)
call(MODULE+names['wl_smithy'],SMITHY)
assert help_lines==['Craft the equipment and decorations on your wishlist.']*2,help_lines
# B from the game's fourth entry: four rows, the cursor on 3. WishFinder's row goes straight to the sixth and the
# cursor moves to 4, the game's fourth row in the SDK's copy, as the SDK moves it when it adds its row.
call(GAME+0x54edec,cursor,4,1,0)
u.mem_write(cursor+0xd,b'\3')
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==6 and read(cursor+0xd)&255==4 and text(u,read(SMITHY+0x2d44))=='Wishlist',(rows(),read(cursor+0xd))
call(MODULE+names['wl_top_panel'],PANEL)
assert top_panels[-1][:5]==sdk_rows and text(u,top_panels[-1][5][1])=='Wishlist',top_panels[-1]
# The game's own table again (the copy stopped): back to five rows, WishFinder's the fifth.
word(PANEL+0x54,SMITHY+0x2d14)
call(MODULE+names['wl_top_panel'],PANEL)
assert rows()==5 and top_panels[-1][4][0]==1 and text(u,top_panels[-1][4][1])=='Wishlist',top_panels[-1]
call(MODULE+names['wl_smithy'],SMITHY)
assert rows()==5 and read(PANEL+0x54)==SMITHY+0x2d14,rows()
# Another shop's top panel is left alone.
word(PANEL+0x4c,DATA+0x2f7300)
word(PANEL+0x54,SDK_COPY)
call(MODULE+names['wl_top_panel'],PANEL)
assert read(PANEL+0x54)==SDK_COPY and len(top_panels[-1])==read(DATA+0x2f7300+0xe)&255
# A there opens WishFinder's page on the smithy's list screen, in a state of its own (one entry listed here).
u.mem_write(GAME+0x165000c,native_image[0x165000c:0x165000c+24])
word(GAME+0x1885b58,GEAR)
word(CRAFT_RECORD,CRAFT_VFT)
word(CRAFT_VFT+0x18,GAME+0x10b0)
half(CRAFT_RECORD+4,2)
# The box holds the entry (type 7 number 59, shown level 2) twice, plus level 1 and another number: the card
# counts the two (record level bits count from 0).
box_test=[(7,1,59),(7,1,59),(7,0,59),(7,1,58)]
for i,(kind,level,number) in enumerate(box_test,1990):
    half(EQUIP_BOX+0x1c+i*44+4,kind|(level<<5))
    half(EQUIP_BOX+0x1c+i*44+6,number)
# A game list left the card off (header flags bit 3, other bits kept).
u.mem_write(SMITHY+0x2d5c,b'\x0d')
# The press comes from the pad. An update that returns early opens nothing, and the pad word is whole again each time.
assert read(cursor+0xd)&255==4,'the cursor is on the Wishlist row'
press(0x2000)
word(SMITHY+0xa8,0)
word(SMITHY+0x6c,0)
u.mem_write(SMITHY+0x4c,b'\4')
top_menu_runs[0]='early'
call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==1 and not read(SMITHY+0x6c)&0x2000 and read(PAD+0x6bfc)==0x2000 and not sounds
u.mem_write(SMITHY+0x4c,b'\0')
top_menu_runs[0]='runs'
screen.clear()
call(MODULE+names['wl_smithy'],SMITHY)
assert read(PAD+0x6bfc)==0x2000 and read(SMITHY+0x6c)==0x2000 and u.mem_read(SMITHY+0x4c,1)==b'\4'
top_menu_runs[0]=''
press(0)
assert read(SMITHY+4)==0x57 and sounds==[1],(hex(read(SMITHY+4)),sounds)
assert screen[:9]==[('hide',0),('hide',1),('hide',4),('hide',7),('hide',11),('show',3),('show',2),('show',5),('show',
        10)],screen
assert screen[9:]==['records',('hide',20),('show',5),'materials',('cursor-reset',0x1f88,0),('preview',
        0)] and guides[-1]==(2,0x21),(screen,guides[-1:])
assert u.mem_read(SMITHY+0x2d5c,1)==b'\x05','the selection turns the card back on'
assert u.mem_read(SMITHY+0x2d52,1)==b'\x01','every entry on the helm and weapon card'
assert struct.unpack('<H',u.mem_read(SMITHY+0x2d56,2))[0]==2,u.mem_read(SMITHY+0x2d50,8).hex()
for i in range(1990,1994):
    half(EQUIP_BOX+0x1c+i*44+4,0)
    half(EQUIP_BOX+0x1c+i*44+6,0)
# A weapon craft above level 0 costs twice +0x158 at its level (700 here), in the row block and the display record.
assert read(SMITHY+0x28d4+0x10)==1400 and read(SMITHY+0x2d60+8)==1400,(read(SMITHY+0x28d4+0x10),read(SMITHY+0x2d60+8),
        prices)
# The detail panels' arrows show L and R (mode 1), and their page cursor reads L and R (mode 5) with the
# page count of the weapon's gear entry.
panel=SMITHY+0x1f88
assert arrows==[(5,1),(6,1)] and struct.unpack('<H',u.mem_read(panel+0x14,2))[0]==2 and read(panel+0x18)==5,(arrows,
        u.mem_read(panel,0x24).hex())
assert struct.unpack('<H',u.mem_read(cursor+0x14,2))[0]==1 and read(cursor+0xe)&255==8 and read(cursor+0xd)&255==0
# Row 0 is the entry: the craft key's number and level, its type for the header, the preview and the materials,
# and its display record (weapon icon from the game's table, rarity colour, the page's name). Row 1 is empty.
assert struct.unpack('<HH',u.mem_read(SMITHY+0x28d4,4))[1]==59 and struct.unpack('<H',u.mem_read(SMITHY+0x5c,2))[0]==7
assert struct.unpack('<H',u.mem_read(SMITHY+0x28d4+0x30,2))[0]==0x10
assert struct.unpack('<H',u.mem_read(SMITHY+0x2d64,2))[0]==55 and read(SMITHY+0x2d60)>>24==0xff
assert text(u,read(SMITHY+0x2d70)).startswith("[C] Giant's Tower") and read(SMITHY+0x2d70)==read(SMITHY+0x2d74)
assert help_lines[-1].startswith('The equipment and decorations you want to craft.'),help_lines
# The game's list code does not run on it: the update leaves the state and WishFinder's rows alone.
word(SMITHY+0x6c,0)
screen.clear()
call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==0x57 and not screen
# With the list still, L and R page the detail panel, and the preview follows, as on the game's lists.
word(SMITHY+0x70,0x400)
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x70,0)
assert panel_pages==[1] and screen==[('preview',0)] and read(SMITHY+0x1f88+0x18)==5,(panel_pages,screen)
screen.clear()
# The row is the Forge list's own (record 0 scored and filled by the game). A asks the list's confirm with its
# price; Yes checks the scraps and crafts that row with no value picks, and the help line comes back.
assert 'fill' in crafting
crafting.clear()
sounds.clear()
word(SMITHY+0x6c,0x2000)
call(MODULE+names['wl_smithy'],SMITHY)
assert crafting==[('dialog',0x44,0,1,1400)] and sounds==[1] and read(SMITHY+4)&0xff00==0x100,(crafting,sounds,
        hex(read(SMITHY+4)))
crafting.clear()
help_lines.clear()
call(MODULE+names['wl_smithy'],SMITHY)
assert crafting[:2]==[('craft',0,0),('sound',0x75)] and read(SMITHY+4)&0xff00==0,(crafting,hex(read(SMITHY+4)))
assert help_lines and all(h.startswith('The equipment and decorations you want to craft.')
                          for h in help_lines),help_lines
# A row the game scored short (8, a material) is refused with the deny tone and no dialog.
half(SMITHY+0x28d4,8)
sounds.clear()
word(SMITHY+0x6c,0x2000)
call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[3] and not any(c[0]=='dialog' for c in crafting if isinstance(c,
        tuple)) and read(SMITHY+4)&0xff00==0,(sounds,crafting)
half(SMITHY+0x28d4,0)
