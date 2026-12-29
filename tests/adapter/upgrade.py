# Upgrades from the smithy's Wishlist page, from the copy the main hunter wears.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# An upgrade of type 18 number 6 to level 4 (from 0), listed from the upgrade screen.
press()
smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),(856,4),(864,1)))
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
assert b'entry = 44120006 ' in disk,disk
# With no copy of its source in the box the page has no game row: grey (display flags 2) even with its materials in the
# pouch, A plays the deny tone, and the update logs why.
held_before=dict(pouch)
pouch.update({862:2,856:4,864:1})
open_page()
assert u.mem_read(SMITHY+0x2d60+6,1)==b'\2',u.mem_read(SMITHY+0x2d60,0x18).hex()
pouch.clear()
pouch.update(held_before)
sounds.clear()
startup_logs.clear()
page(0x2000)
tick()
assert sounds==[3] and sub()==0,(sounds,sub())
# The line is at INFO, so a case logging only warnings has none.
line=('WishFinder page: A refused on 44120006: game row no, status 0x0008, warnings 0x0;'
      ' upgrade: no copy of number 6 level 3 (from 0) in the box')
assert (line in startup_logs)==(log_level<=1),(log_level,startup_logs[-3:])
page(0x4000)
word(SMITHY+4,5)
# Two copies of its source (number 6, level 3) in the box; the second is worn.
for i in (1995,1996):
    half(EQUIP_BOX+0x1c+i*44+4,18|3<<5)
    half(EQUIP_BOX+0x1c+i*44+6,6)
worn.add(1996)
u.mem_write(UPGRADE_RECORD+4,struct.pack('<HH',18|3<<5,6))
saved_cursor=bytes(u.mem_read(SMITHY+0x20bc,6))
# The page's row is the upgrade screen's own target row (number 6, level 4), built from the worn copy, and the box
# cursor is the screen's again after.
crafting.clear()
word(SMITHY+0x2e20,0)
open_page()
assert crafting.index('source-analyzed')<crafting.index(('upgrade-rows',1996,18,6)) and bytes(u.mem_read(SMITHY+0x20bc,
        6))==saved_cursor,(crafting,saved_cursor)
assert struct.unpack('<HH',u.mem_read(SMITHY+0x28d4,4))==(0,6) and u.mem_read(SMITHY+0x28d4+9,1)==b'\4'
assert read(SMITHY+0x28d4+0x10)==2000
# A: the upgrade list's confirm, message 98 for row flag 1 with the price, and no equip warnings asked.
crafting.clear()
calls.clear()
page(0x2000)
assert crafting==['source-analyzed',('dialog',98,0,1,2000)] and sub()==1,crafting
# Yes: the scraps check, then the upgrade on the worn copy (WishFinder's hook sees it under the box cursor), the
# weapon registered, the worn copy equipped again and the upgrade sound (118 for row flag bit 0); the entry leaves the
# list.
word(GAME+0x1857668,DATA+0x2fd000)
crafting.clear()
box_indexes.clear()
upgrade_to.append((18|4<<5,6))
page(0x2000)
tick()
assert [c for c in calls if c!='smithy-original'][:2]==['upgrade-original',
        'equipment-original'] and 1996 in box_indexes,(calls,box_indexes)
assert ('weapon-log',18) in crafting and ('re-equip',1996) in crafting and ('sound',118) in crafting,crafting
assert b'entry =' not in disk and bytes(u.mem_read(SMITHY+0x20bc,6))==saved_cursor,disk
page(0x4000)
word(SMITHY+4,5)
worn.clear()
for i in (1995,1996):
    half(EQUIP_BOX+0x1c+i*44+4,0)
    half(EQUIP_BOX+0x1c+i*44+6,0)
# A kinsect level-up: kinsect 20 to level 7 (from 0), listed on the kinsect level-up list of the glaive in box
# slot 1997 (the screen's box cursor), which the entry keeps.
word(KINSECT_DATA+0x34,7)
u.mem_write(KINSECT_NAME,b'Bullshroud\0')
def list_kinsect(slot):
    u.mem_write(SMITHY+0x20bc,bytes([0,0,1,1]))
    half(SMITHY+0x20c0,slot)
    press()
    smithy_row(0x001907,index=0,number=20,level=7,category=0x14)
    u.mem_write(SMITHY+0x4a,b'\1')
    call(MODULE+names['wl_smithy'],SMITHY)
    tick()
    press(0)
    u.mem_write(SMITHY+0x4a,b'\0')
list_kinsect(1997)
assert b'entry = C7140014 ' in disk and b'glaive = C7140014 1997\n' in disk,disk
# Two glaives with a level 6 kinsect: the worn one carries kinsect 21, the boxed one in slot 1997 kinsect 20. The
# kept glaive comes first, ahead of the worn one, and is the source.
for i,kin in ((1997,20),(1998,21)):
    half(EQUIP_BOX+0x1c+i*44+4,20|2<<5)
    half(EQUIP_BOX+0x1c+i*44+6,3)
    u.mem_write(EQUIP_BOX+0x1c+i*44+0x10,bytes([kin,6]))
worn.add(1998)
crafting.clear()
word(SMITHY+0x2e20,0)
open_page()
assert [c for c in crafting if isinstance(c,tuple) and c[0]=='kinsect-rows'][:1]==[('kinsect-rows',1997)],crafting
assert ('kinsect-rows',1998) not in crafting,crafting
assert struct.unpack('<HH',u.mem_read(SMITHY+0x28d4,4))==(0,20) and u.mem_read(SMITHY+0x28d4+9,
        1)==b'\7' and u.mem_read(SMITHY+0x4a,1)==b'\0'
# The kinsect window in panel 5: the kept glaive's copy with kinsect 20 at level 7, worn in the window's set, drawn
# from the set's weapon slot (slot 0, +4 + 20) with the kinsect flags 0x8004, the page cursor at two pages, panel 5
# shown.
assert ('worn',(20,7)) in kinsect_window and kinsect_window[-2:]==['cleared',('drawn',0,24,0,0x20f0,0,0x8004,0,
        0)],kinsect_window
assert ('show',5) in screen and struct.unpack('<H',u.mem_read(SMITHY+0x1f88+0x14,2))[0]==2,(screen,
        u.mem_read(SMITHY+0x1f88,0x20).hex())
# A: the kinsect confirm, message 178 without the price. Yes: the upgrade in kinsect mode, no weapon registered,
# nothing re-equipped (the boxed glaive is not worn), and the entry leaves the list.
crafting.clear()
page(0x2000)
assert crafting==['source-analyzed',('dialog',178,0,0,0)] and sub()==1,crafting
crafting.clear()
calls.clear()
upgrade_to.append((20|2<<5,3))
page(0x2000)
tick()
assert ('upgrade-mode',1,20) in crafting and not any(isinstance(c,tuple) and c[0] in ('weapon-log',
        're-equip') for c in crafting),crafting
assert b'entry =' not in disk and u.mem_read(SMITHY+0x4a,1)==b'\0',disk
# Listed again from a slot that no longer holds that glaive (a sorted box): the worn glaive is tried first, then
# the boxed one with the kinsect, which is the source.
page(0x4000)
word(SMITHY+4,5)
list_kinsect(1990)
assert b'glaive = C7140014 1990\n' in disk,disk
crafting.clear()
word(SMITHY+0x2e20,0)
open_page()
assert [c for c in crafting if isinstance(c,tuple) and c[0]=='kinsect-rows'][:2]==[('kinsect-rows',1998),
        ('kinsect-rows',1997)],crafting
page(0x4000)
word(SMITHY+4,5)
press()
smithy_row(0x001907,index=0,number=20,level=7,category=0x14)
u.mem_write(SMITHY+0x4a,b'\1')
call(MODULE+names['wl_smithy'],SMITHY)
tick()
press(0)
u.mem_write(SMITHY+0x4a,b'\0')
assert b'entry =' not in disk,disk
# Forty glaives with a level 6 kinsect. The kept one is the 33rd and is tried first; with none kept, only the 9th
# leads to the entry, and it is found.
worn.clear()
for i in range(1950,1990):
    half(EQUIP_BOX+0x1c+i*44+4,20|2<<5)
    half(EQUIP_BOX+0x1c+i*44+6,3)
    u.mem_write(EQUIP_BOX+0x1c+i*44+0x10,bytes([21,6]))
for i in (1997,1998):
    u.mem_write(EQUIP_BOX+0x1c+i*44,bytes(44))
for kept,source,tried in ((1982,1982,[1982]),(1990,1958,list(range(1950,1959)))):
    kinsect_into.clear()
    kinsect_into[source]=20
    list_kinsect(kept)
    assert b'entry = C7140014 ' in disk,disk
    crafting.clear()
    word(SMITHY+0x2e20,0)
    open_page()
    rows=[c[1] for c in crafting if isinstance(c,tuple) and c[0]=='kinsect-rows']
    assert rows and rows==tried*(len(rows)//len(tried)),(kept,rows)
    page(0x4000)
    word(SMITHY+4,5)
    list_kinsect(kept)
    assert b'entry =' not in disk,disk
# Back to the smithy's own state, the box as it was.
for i in range(1950,1990):
    u.mem_write(EQUIP_BOX+0x1c+i*44,bytes(44))
