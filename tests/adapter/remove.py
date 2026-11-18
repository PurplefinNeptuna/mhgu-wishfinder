# Y on the smithy's Wishlist page: the Yes/No that takes the row's entry off the list.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
press();smithy_row(0x001907,index=2,number=6,level=4,category=18,materials=((862,2),(856,4),(864,1)));call(MODULE+names['wl_smithy'],SMITHY);tick();press(0)
assert b'entry = 44120006 ' in disk,disk
open_page();crafting.clear();sounds.clear()
# Y asks in the help window with WishFinder's own question, on Yes; an entry in no chain is asked about alone.
call(MODULE+names['wl_smithy'],SMITHY)
assert (0,'Remove') in extras(),'the page\'s guide offers Y Remove'
page(0x8000)
assert crafting==[('ask',0,'Remove this from your wishlist?')] and sub()==3 and sounds==[1],(crafting,sub(),sounds)
call(MODULE+names['wl_smithy'],SMITHY)
assert (0,'Remove') not in extras(),'Y Remove leaves the guide while the question is up'
# No (B) closes it and keeps the entry.
sounds.clear();page(0x4000);tick()
assert sub()==0 and read(SMITHY+4)&255==0x57 and sounds==[2] and b'entry = 44120006 ' in disk,(sub(),sounds)
# Yes removes it; the page fills again once the list changes.
page(0x8000);crafting.clear();sounds.clear();page(0x2000);tick()
assert sounds==[1] and sub()==0 and b'entry =' not in disk,(sounds,disk)
page(0x4000);word(SMITHY+4,5)
