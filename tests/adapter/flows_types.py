# Material types from the village's tables to a quest: the points owned, the pickup jingle and the ready popup.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
def needs():
    # `lists::NeedRow`: item, count, owned.
    block=read(MODULE+next(v for k,v in names.items() if '5NEEDS' in k))
    rows=read(block+4)
    return [struct.unpack('<3I',u.mem_read(rows+i*12,12)) for i in range(read(block))]
if flow=='types':
    word(QUEST_VT+0x360,GAME+0x3015e0)
    word(TOWN_VT+0x360,GAME+0x28806c)
    # A list saved without types, as a posted WishFinder saved it: the smithy's tables give the vest's 10 points.
    box.update({1300:7,1303:2})
    tick(10)
    assert needs()==[(1300,5,7),(0x8005,10,0)],needs()
    types_load()
    tick()
    types_unload()
    # Five of 1300 are the tower's, so two are left for the type, and two of 1303 give 3 each.
    tick()
    assert needs()==[(1300,5,7),(0x8005,10,8)],needs()
    box[1300]=3
    tick()
    assert needs()==[(1300,5,3),(0x8005,10,6)],needs()
    word(PLAYER_BASE,QUEST_VT)
    tick()
    def picked(item):
        calls.clear()
        call(MODULE+names['wl_pouch_add'],POUCH,item,1,7)
        calls.clear()
        call(MODULE+names['wl_call_realtime_jingle'],DATA+0x600800,2,0,0)
        return calls[0][2][1]==3
    assert picked(1303) and picked(1300)
    assert not picked(999)
    tick()
    assert popups==[],popups
    # On its own the vest has 3 + 6 points; one more 1303 completes it.
    assert picked(1303)
    box[1303]=3
    tick()
    assert [p[2] for p in popups]==['Vest lv2</COL> is ready to craft.<COL FF0000FF>'],popups
    assert needs()[1]==(0x8005,10,9),needs()
    # A quest page: the type's own line, its two materials' percents in the one reward list added up.
    QP=DATA+0xd00000
    word(QP+0x50,QP+0x3000)
    word(QP+0x100+0x38,QP+0x2000)
    word(QP+0x2100+8,405)
    call(GAME+0x54edec,QP+0x28,4,9,0)
    u.mem_write(QP+0x28+0xd,b'\3')
    page_texts.clear()
    call(MODULE+names['wl_counter_detail'],QP,QP+0x100,0)
    page=page_texts[(QP+0x3000,0x19)]
    assert page.startswith('<COL 4E320BFF>') and '(High) 9/10\r\n  Reward (50%)</COL>' in page,page
    # The type covered, only the tower's own material still counts as wanted.
    box[1303]=4
    tick()
    assert not picked(1303) and picked(1300)
    box[1300]=5
    box[1303]=2
    tick()
    assert needs()==[(1300,5,5),(0x8005,10,6)] and picked(1300),'enough for the tower, but the type is short'
    word(PLAYER_BASE,0)
    press(0)
    CASES+=1
    raise Finished({'case':label,'types':True})
