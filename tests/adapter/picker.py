# The value-material picker on the smithy's Wishlist page, for a row the game built with a value category.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
def value_row():
    # Category 188 worth 8 on row 0 (row +6 and +0xa), each candidate item worth 5 (its record's +0x24).
    half(SMITHY+0x28d4+6,188)
    u.mem_write(SMITHY+0x28d4+0xa,b'\x08')
    u.mem_write(ITEM_RECORD+0x24,b'\x05')
def page(bits=0):
    word(SMITHY+0x6c,bits)
    call(MODULE+names['wl_smithy'],SMITHY)
    word(SMITHY+0x6c,0)
def sub():
    return read(SMITHY+4)>>8&255
# A opens the picker: the list and panels off, its three windows on and filled from no picks, the game's own help line.
value_row()
crafting.clear()
screen.clear()
sounds.clear()
help_lines.clear()
page(0x2000)
assert sub()==0xb and sounds==[1] and crafting==['pick-fill'] and read(SMITHY+0x84)==0,(sub(),sounds,crafting)
assert [s for s in screen if isinstance(s,tuple) and s[0] in ('show','hide')]==[('hide',10),('hide',11),('hide',11),
        ('hide',6),('hide',5),('hide',2),('show',14),('show',15),('show',16)],screen
# The header block is written as in the Forge list's state 3 with the picker's sub-state, and the page's state comes
# back.
assert ('pick-detail',0xb03) in screen and read(SMITHY+4)&255==0x57,(screen,hex(read(SMITHY+4)))
# The page's header hook leaves the list's header to the game while the picker is up.
shop_list=DATA+0x2fc000
word(shop_list+0x50,SMITHY+0x2d50)
list_panes.clear()
call(MODULE+names['wl_shop_list'],shop_list)
assert list_panes==[],list_panes
assert help_lines==[('game',94)] and guides[-1]==(2,0x21) and screen[-1]=='pick-side',(help_lines,guides[-1:],
        screen[-1:])
# B with no picks goes back to the page, which fills again.
crafting.clear()
screen.clear()
sounds.clear()
page(0x4000)
assert sub()==0 and sounds==[2] and 'fill' in crafting,(sub(),sounds,crafting)
assert [s for s in screen if isinstance(s,tuple) and s[0] in ('show','hide')][:5]==[('hide',14),('hide',15),('hide',16),
        ('hide',17),('show',2)],screen
# A on the held item: the amount opens on the fewest that reach 8 at 5 each (2), at most the three held.
value_row()
page(0x2000)
sounds.clear()
screen.clear()
page(0x2000)
assert sub()==0xc and read(SMITHY+0x3204)&0xffff==2 and read(SMITHY+0x3208)==5 and sounds==[1],(sub(),
        read(SMITHY+0x3204),sounds)
assert ('hide',15) in screen and ('show',17) in screen,screen
# Taking 2 gives 10, past 8: the total's Yes/No, message 99 shown as table 14's 97, with no price.
crafting.clear()
screen.clear()
page(0x2000)
assert crafting[0]==('pick',1500,2) and sub()==0xd and read(SMITHY+0x80)==99 and crafting[1][:4]==('dialog',97,0,
        0),crafting
assert screen[-2:]==[('show',15),('hide',17)],screen
# No takes every pick back and returns to the list.
crafting.clear()
help_lines.clear()
page(0x4000)
assert sub()==0xb and read(SMITHY+0x84)==0 and read(SMITHY+0x8c)==0 and crafting==['unpick'] and help_lines==[('game',
        94)],(sub(),crafting,help_lines)
# Again, and Yes: the page's own craft confirm with the row's price, the rows not filled again so the picks stay.
page(0x2000)
page(0x2000)
crafting.clear()
screen.clear()
page(0x2000)
assert sub()==1 and read(SMITHY+0x84)==1 and crafting==[('dialog',0x44,0,1,1400)],(sub(),crafting)
assert ('show',2) in screen and ('hide',14) in screen and 'records' in screen and 'materials' in screen,screen
# Yes crafts with the pick, and the page fills again.
crafting.clear()
page(0x2000)
assert crafting[:3]==[('craft',0,1),('sound',0x75),'fill'] and sub()==0,crafting
# A full box: A on a candidate is refused with the deny tone, and the picker stays.
value_row()
page(0x2000)
box_room[0]=0
sounds.clear()
page(0x2000)
assert sounds==[3] and sub()==0xb,(sounds,sub())
box_room[0]=1
page(0x4000)
assert sub()==0
u.mem_write(ITEM_RECORD+0x24,b'\0')
