# Failed saves, the empty list, and native cleanup and destructors over the grown tree.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# Failed saves keep the session, report once, and write when storage returns.
press()
smithy_row(0x03)
fs_fail='write'
call(MODULE+names['wl_smithy'],SMITHY)
press(0)
tick(2)
assert sum('Could not write' in m
           for m in startup_logs)==1,startup_logs # Disk contents after a failed write are not guaranteed.
fs_fail=''
tick()
assert b'entry = 0107003B ' in disk and not handles and mounted==contexts==0
# Empty list: every pin goes away, with the children kept for later.
remove_clicked=True
call(MODULE+names['forge_onImGuiRender'])
remove_clicked=False
tick()
assert b'entry =' not in disk
for _ in range(2):
    row7()
assert all(states[pin]==0==states[shadow] for shadow,pin in children.values())
# Real cleanup and destructors over the grown tree.
for i in range(8):
    call(GAME+0x5456e4,0,DATA+0x28000+i*0x200)
for i,root in enumerate(roots):
    instance=DATA+0x28000+i*0x200
    table=read(instance+0xd8)
    assert table==read(root+0xa0) and bytes(u.mem_read(table,48))==arrays[i]
    call(GAME+0xa38b58,instance)
    assert read(instance+0xd8)==read(instance+0xdc)==0
for i in range(8):
    instance=MENU_ROWS+i*0x1000
    if read(instance+0xd8):
        call(GAME+0x5456e4,0,instance)
        call(GAME+0xa38b58,instance)
assert all(p in freed for p in allocations),('native cleanup leaked',[hex(p) for p in allocations if p not in freed])
assert not handles and mounted==contexts==tree_balance==0
CASES+=1
raise Finished({'case':label,'pins':len(expect),'native_draws':len(drawn),'ownership_cleanup':True})
