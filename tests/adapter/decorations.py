# Crafts off the list, and decoration recipes crafted from the smithy page.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# A craft of something unlisted, or under the wrong screen, changes nothing.
smithy_row(0x03,index=3,number=60,selected=3)
call(MODULE+names['wl_equipment_done'],SMITHY)
tick()
assert disk.count(b'entry =')==3
smithy_row(0x09,index=0,number=59)
call(MODULE+names['wl_equipment_done'],SMITHY)
tick()
assert disk.count(b'entry =')==3
# Three here and earlier, and two pay steps inside the KatSmithy case's upgrades.
assert calls.count('equipment-original')==5
smithy_row(0x03,index=0,number=59,selected=0)
call(MODULE+names['wl_equipment_done'],SMITHY)
tick()
assert b'entry = 0107003B ' not in disk and disk.count(b'entry =')==2,disk
smithy_row(0x07,index=2,number=6,level=4,category=18,selected=2)
call(MODULE+names['wl_equipment_done'],SMITHY)
tick()
assert disk.count(b'entry =')==1,disk
smithy_row(0x05,index=1,number=2825,level=0,category=0,selected=1)
call(MODULE+names['wl_decoration_done'],SMITHY)
tick()
assert b'entry =' not in disk and calls.count('decoration-original')==1,disk
# Two recipes of one decoration: the recipe index at row+4 marks the second with level 1, and only
# that row's pin, R3 and finish match it.
recipes=DATA+0x184000+0xfa00
word(SMITHY+0x1f18,recipes)
word(recipes+0x64,3)
word(recipes+0x6c,recipes+0x100)
word(VFT+0xc00+0x18,GAME+0x10a0)
for i,item in enumerate([2824,2825,2825]):
    word(recipes+0x100+i*20,VFT+0xc00)
    word(recipes+0x104+i*20,item)
def recipe_row(index,recipe):
    smithy_row(0x05,index=index,number=2825,level=0,category=6,materials=((341,1),(396,2)),selected=index)
    half(SMITHY+0x28d4+index*0x30+4,recipe)
press()
recipe_row(2,2)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'entry = 81060B09 ' in disk and disk.count(b'entry =')==1,disk
recipe_row(1,1)
call(MODULE+names['wl_decoration_done'],SMITHY)
tick()
assert b'entry = 81060B09 ' in disk,disk
recipe_row(2,2)
call(MODULE+names['wl_decoration_done'],SMITHY)
tick()
assert b'entry =' not in disk,disk
# The second recipe crafted from the smithy's Wishlist page. Its row is the decoration list's: the recipe walk
# finds recipe 2 (the item's second), scored and filled by the game. A recipe with a material never obtained gets
# no game row, and A refuses it.
press()
recipe_row(2,2)
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
for slot,fake in ((0x1c,0x10c0),(0x20,0x10c4),(0x24,0x10c8)):
    word(VFT+0xc00+slot,GAME+fake)
def open_page():
    word(SMITHY+4,1)
    u.mem_write(SMITHY+0x2d14,bytes([7,0,0,0]))
    call(GAME+0x54edec,cursor,4,1,0)
    word(SMITHY+0x6c,0)
    call(MODULE+names['wl_smithy'],SMITHY)
    u.mem_write(cursor+0xd,b'\4')
    u.mem_write(SMITHY+0x4c,b'\4')
    word(SMITHY+0x6c,0x2000)
    call(MODULE+names['wl_smithy'],SMITHY)
    word(SMITHY+0x6c,0)
    assert read(SMITHY+4)==0x57,hex(read(SMITHY+4))
unseen.add(396)
crafting.clear()
screen.clear()
open_page()
assert not crafting and 'decoration-records' in screen,(crafting,screen)
sounds.clear()
word(SMITHY+0x6c,0x2000)
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x6c,0)
assert sounds==[3] and read(SMITHY+4)&0xff00==0,(sounds,hex(read(SMITHY+4)))
word(SMITHY+0x6c,0x4000)
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x6c,0)
assert read(SMITHY+4)==1
unseen.clear()
open_page()
assert crafting==[('decoration-fill',2)] and struct.unpack('<HHH',u.mem_read(SMITHY+0x28d4,6))==(0,2825,2),(crafting,
        u.mem_read(SMITHY+0x28d4,8).hex())
# A asks the list's confirm with the decoration's price; Yes runs the decoration craft at once (no scraps check,
# no equip warnings) through WishFinder's own hook on it, which finishes the entry.
crafting.clear()
calls.clear()
word(SMITHY+0x6c,0x2000)
call(MODULE+names['wl_smithy'],SMITHY)
assert crafting==[('dialog',0x44,0,1,400)],crafting
crafting.clear()
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x6c,0)
tick()
assert calls.count('decoration-original')==1 and not any(isinstance(c,
        tuple) and c[0]=='craft' for c in crafting),(calls,crafting)
assert b'entry =' not in disk and read(SMITHY+4)&0xff00==0,disk
word(SMITHY+0x6c,0x4000)
call(MODULE+names['wl_smithy'],SMITHY)
word(SMITHY+0x6c,0)
word(SMITHY+4,5)
word(SMITHY+0x1f18,0)
