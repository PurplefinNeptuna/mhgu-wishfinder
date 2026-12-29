# A type-only upgrade in the smithy, on its Wishlist page and in Hunter's Notes.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
types_load()
tick()
# R3 on a row with no materials, only 10 points of type 5.
TYPE_ROW=SMITHY+0x28d4+0x30
def type_row(number,level,points):
    half(TYPE_ROW+6,number)
    u.mem_write(TYPE_ROW+8,bytes([level]))
    u.mem_write(TYPE_ROW+0xa,bytes([points]))
def capture():
    press()
    smithy_row(0x001907,index=1,number=1172,level=1,category=2,materials=())
    type_row(5,1,10)
    sounds.clear()
    call(MODULE+names['wl_smithy'],SMITHY)
    tick()
    press(0)
    return sounds
assert capture()==[1] and b'entry = 41020494 0:0' in disk and b'type = 41020494 5:10\n' in disk,(sounds,disk)
# With no materials and no type there is nothing to list.
press()
smithy_row(0x001907,index=1,number=1173,level=1,category=2,materials=())
type_row(0,0,0)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'020495' not in disk,disk
types_unload()
# Hunter's Notes in a quest: the entry's type is in its materials window, and the materials list ends with it.
# Four of 1303: enough for this entry alone, but the tower needs two of them, which leaves 6 points on the list.
box.update({1303:4})
tick()
word(MENU+0x4c,5)
word(MENU+0xcc,7)
word(MENU+0x50,6)
word(MENU+0x58,0)
menu_call('wl_notes_page_quest')
for _ in range(3):
    press(0x40)
    menu_call('wl_notes_page_quest')
press(0)
assert read(CURSOR+0xd)&255==3 and row_text(3).startswith('[U] '),row_text(3)
block=read(WINDOW+0x4c)
record=struct.unpack('<IHBxHHII',u.mem_read(block+4,20))
assert record[:5]==(0xff000002,9,1,10,12) and text(u,record[6])=='Ore (High)',record
press(0x200)
menu_call('wl_notes_page_quest')
press(0)
for _ in range(read(CURSOR+0x12)&0xffff):
    shown=[i for i in range(8) if row_text(i)=='Ore (High)']
    if shown:
        break
    press(0x20)
    menu_call('wl_notes_page_quest')
    press(0)
assert len(shown)==1 and row_item(shown[0])[0]==0,[row_text(i) for i in range(8)]
at=(POUCH_OBJECT,rows[shown[0]])
call(MODULE+names['wl_notes_pouch'],POUCH_OBJECT)
assert pouch_texts[at+(3,)]=='6/10' and pouch_colours[at+(3,)]==0x7000+3,(pouch_texts[at+(3,)],pouch_colours[at+(3,)])
assert icons[at+(1,'sheet')]==(0,9) and pouch_colours[at+(1,)]==0xff000002,icons[at+(1,'sheet')]
assert all(icons[at+(part,'shown')]==1 for part in (1,2,3))
press(0x4000)
menu_call('wl_notes_page_quest')
press(0)
# The smithy's Wishlist page: the entry can be made, so it is first, and the row and window carry its type.
u.mem_write(SMITHY+0x4b,b'\0')
word(SMITHY+4,1)
cursor=SMITHY+0x1f64
u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]))
word(SMITHY+0x2d38,0)
word(SMITHY+0x2d3c,0)
call(GAME+0x54edec,cursor,4,1,0)
word(SMITHY+0x6c,0)
call(MODULE+names['wl_smithy'],SMITHY)
u.mem_write(cursor+0xd,b'\4')
u.mem_write(SMITHY+0x4c,b'\4')
word(SMITHY+0x6c,0x2000)
call(MODULE+names['wl_smithy'],SMITHY)
assert read(SMITHY+4)==0x57,hex(read(SMITHY+4))
word(SMITHY+0x6c,0)
listed_rows=[bytes(u.mem_read(SMITHY+0x28d4+i*0x30,0x30)) for i in range(8)]
at=[i for i,r in enumerate(listed_rows) if r[2:4]==struct.pack('<H',1172)]
assert at==[0] and listed_rows[0][6:11]==bytes([5,0,1,1,10]),[r[:12].hex() for r in listed_rows]
assert u.mem_read(SMITHY+0x4b,1)==b'\1','the selected type is high'
word(SMITHY+0x6c,0x4000)
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x6c,0)
u.mem_write(SMITHY+0x4c,b'\0')
# R3 again takes it off.
assert capture()==[2] and b'type =' not in disk and disk.count(b'entry =')==3,(sounds,disk)
type_row(0,0,0)
box.clear()
sounds.clear()
