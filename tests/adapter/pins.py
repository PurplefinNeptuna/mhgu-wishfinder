# R3 capture on the smithy lists, quest and smithy pins, the native draw walker, the panel.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# Capture refuses everything but a pressed R3 on a list row of the smithy.
press(0)
smithy_row(0x03)
call(MODULE+names['wl_smithy'],SMITHY)
assert not sounds
# The guide shows the right stick's label beside the game's own Help while R3 lists the row, added once.
# The game's wrapper lays the guide out after the add; an unchanged frame adds and lays out nothing.
assert extras()==[(15,'Help'),(131,'Toggle Wishlist'),None,None] and len(relaid)==1,(extras(),relaid)
call(MODULE+names['wl_smithy'],SMITHY)
assert extras()==[(15,'Help'),(131,'Toggle Wishlist'),None,None] and len(relaid)==1
press(8)
call(MODULE+names['wl_smithy'],SMITHY)
assert not sounds
press();
for state in [0x01,0x0103,0x0105,0x07,0x011907,0x1907&0xff00]:
    word(SMITHY+4,state)
    call(MODULE+names['wl_smithy'],SMITHY)
    assert not sounds,hex(state)
# An Insect Glaive's kinsect screens (state 7, type 0x14, +0x4a 1) list nothing off the level-up list (jelly feeding).
smithy_row(0x011907,index=0,number=20,level=6,category=0x14)
u.mem_write(SMITHY+0x4a,b'\1')
call(MODULE+names['wl_smithy'],SMITHY)
assert not sounds,sounds
u.mem_write(SMITHY+0x4a,b'\0')
word(SMITHY+4,0x07)
# Off the list (a dialog, the menu) the label goes, the game's Help stays, and the guide is laid out again once.
assert extras()==[(15,'Help'),None,None,None] and len(relaid)==2,(extras(),relaid)
word(SMITHY,VFT)
smithy_row(0x03)
call(MODULE+names['wl_smithy'],SMITHY)
assert not sounds
word(SMITHY,GAME+0x177d988)
smithy_row(0x03,number=0)
call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[3]
sounds.clear()
smithy_row(0x03,materials=())
call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[3]
sounds.clear()
assert calls.count('smithy-original')==13 and read(MODULE+names['wl_smithy_original'])==ENGINE+0x810
tick()
assert disk==saved,'refused captures changed the file'
if item_count is not None:
    # A material past 1.4.0's last item (2990) is kept only while the loaded table holds it.
    smithy_row(0x03,materials=((1300,5),(3000,2),(537,5),(375,1)))
    call(MODULE+names['wl_smithy'],SMITHY)
    tick()
    kept=b" 1300:5 3000:2 537:5 375:1 | " if item_count>3000 else b" 1300:5 0:0 537:5 375:1 | "
    assert disk is not None and kept in disk,disk
    CASES+=1
    raise Finished({'case':label,'item_max':(item_count or 2991)-1})
if kinsect:
    # On the kinsect level-up list (sub-states 0x19, 0) R3 lists the kinsect: kind 3, type 0x14, its ID and
    # target level, under the kinsect's own name.
    word(KINSECT_DATA+0x34,7)
    u.mem_write(KINSECT_NAME,b'Bullshroud\0')
    smithy_row(0x001907,index=0,number=20,level=6,category=0x14)
    u.mem_write(SMITHY+0x4a,b'\1')
    call(MODULE+names['wl_smithy'],SMITHY)
    assert sounds==[1],sounds
    tick()
    assert disk is not None and b'entry = C6140014 1300:5 1303:2 537:5 375:1 | Bullshroud\n' in disk,disk
    CASES+=1
    raise Finished({'case':label,'kinsect_key':'C6140014'})
# A real capture: sound, then saved on the next update, from the row's own fields.
smithy_row(0x03)
call(MODULE+names['wl_smithy'],SMITHY)
assert sounds==[1] and lookups==[(7,59)]
sounds.clear()
assert disk==saved
# While the game is in a save op its mutex is taken: nothing is written, and the next second saves.
game_saving[0]=True
tick()
assert disk==saved and mounted==locks==0,'wrote while the game was saving'
game_saving[0]=False
tick()
listing=b"entry = C0000000"
assert disk is not None and b" 1300:5 1303:2 537:5 375:1 | Giant's Tower\n" in disk,disk
assert b'[Sources]\nguaranteed = on FFC800\n' in disk
assert b'entry = 0107003B ' in disk,disk
written=commits
assert written==1 and mounted==contexts==0 and not handles
tick(3)
assert commits==written,'an unchanged list was written again'
# Pins: one colour per best source on the quest, nothing on the two empty rows.
press(0)
row7()
if fail_at:
    # One texture fails: its row stays as it was with nothing leaked, the other
    # rows carry on, and the next row update repairs it with no duplicates.
    assert read(roots[0]+0xa4)==original_caches[0]
    assert bytes(u.mem_read(DATA+0x2a000,48))==arrays[0]
    assert read(DATA+0x28000+0xd8)==DATA+0x2a000
    first=[p for p in created[:1]]
    assert all(p in freed for p in first),'the unpublished shadow leaked'
    assert read(roots[1]+0xa4)!=original_caches[1]
    row7()
    assert read(roots[0]+0xa4)!=original_caches[0]
    tick()
    assert sum('allocation or initialization failed' in m for m in startup_logs)<=1
    CASES+=1
    raise Finished({'case':label,'row_repaired_next_update':True})
if fail_object or fail_cache or fail_mapping:
    assert all(read(root+0xa4)==old for root,old in zip(roots,original_caches))
    assert all(p in freed for p in allocations),'failed preparation leaked'
    for i in range(8):
        assert bytes(u.mem_read(DATA+0x2a000+i*0x100,48))==arrays[i]
    tick()
    assert sum('allocation or initialization failed' in m for m in startup_logs)<=1
    pouch.clear()
    fail_was=(fail_object,fail_cache,fail_mapping,fail_at)
    CASES+=1
    raise Finished({'case':label,'row_left_untouched':True})
assert calls.count('row-original')==1
# Colour and shape per row; row 5 holds an intruder and a gathering source, so it
# shows one of them now and the other after the next second.
PURPLE,CYAN=0xffff60b0,0xffd8c840
expect={0:(0xff00c8ff,0),1:(0xff2080ff,0),2:(0xff4040e8,1),3:(0xff60c840,1),4:(CYAN,2),5:None,7:(0xffff8050,3)}
turn=lambda p:{PURPLE:1,CYAN:2}[colors[p]]
uv=lambda p:struct.unpack('<4f',u.mem_read(p+268,16))
children={}
for i in range(8):
    instance=DATA+0x28000+i*0x200
    table=read(instance+0xd8)
    root=roots[i]
    nodes=(14 if i in expect else 12)+int(foreign)
    mapped=[read(table+j*4) for j in range(nodes)]
    assert mapped[:12]==[struct.unpack_from('<I',arrays[i],j*4)[0] for j in range(12)]
    kids=[p for p in mapped[12:] if read(p+0x50) in (SHADOW_ID,PIN_ID)]
    assert len(kids)==(2 if i in expect else 0),(i,len(kids))
    if i in expect:
        shadow,pin=kids
        assert read(shadow+0x50)==SHADOW_ID and read(pin+0x50)==PIN_ID
        assert read(shadow+0x6c)==pin and read(pin+0x6c)==0 and read(pin+0x70)==parents[i]==read(shadow+0x70)
        color,shape=expect[i] if i!=5 else (colors[pin],turn(pin))
        assert states[shadow]==states[pin]==1 and colors[shadow]==0xff000000 and colors[pin]==color,(i,hex(colors[pin]))
        assert uv(pin)==uv(shadow)==ICONS[shape],(i,uv(pin))
        assert styles[shadow][0xa47a04]==3 and styles[pin][0xa47a04]==4
        x,y=struct.unpack('<2f',u.mem_read(pin+0x80,8))
        sx,sy=struct.unpack('<2f',u.mem_read(shadow+0x80,8))
        assert (x,y)==(4.,0.),'the accepted quest pin position moved'
        assert (sx-x,sy-y)==(2.,2.) and struct.unpack('<2f',u.mem_read(pin+0xb4,8))==(24.,24.)
        children[i]=(shadow,pin)
    if foreign:
        assert FOREIGN+i*0x200 in mapped and read(FOREIGN+i*0x200+0x50)==FOREIGN_ID
# Repeat: no second set of children.
count=len(created)
row7()
assert len(created)==count
# One second later row 5 shows its other shape on the same children; the rest stay.
first=turn(children[5][1])
tick()
row7()
assert len(created)==count
assert turn(children[5][1])==3-first and uv(children[5][0])==uv(children[5][1])==ICONS[3-first]
assert all(colors[children[i][1]]==expect[i][0] for i in expect if i!=5)
tick()
row7()
assert turn(children[5][1])==first
# Frames at 60 fps: the shape holds for a second's worth of updates, then moves on.
advance[0]=FREQUENCY//60
tick(59)
row7()
assert turn(children[5][1])==first,'pin changed shape within a second'
tick(2)
row7()
assert turn(children[5][1])==3-first
advance[0]=FREQUENCY
# Native draw walker: shadow paints first, and both quads are the pin's shape.
for root in roots:
    call(GAME+0xa494a0,root,context)
assert len(drawn)==2*len(children),('walker',len(drawn))
for i,(shadow,pin) in children.items():
    assert drawn.index(shadow)<drawn.index(pin)
assert len(quads)==len(drawn)
for p,quad in quads:
    f=struct.unpack('<24f',quad)
    words=struct.unpack('<24I',quad)
    assert [words[j]for j in [3,9,15,21]]==[colors[p]]*4
    assert [f[j]for j in [0,6,12,18]]==[0.,24.,0.,24.] and [f[j]for j in [1,7,13,19]]==[0.,0.,24.,24.]
    rect=uv(p)
    assert [f[j]for j in [4,10,16,22]]==[rect[0]+.5,rect[2]-.5,rect[0]+.5,rect[2]-.5]
for p,size in allocations.items():
    assert bytes(u.mem_read(p+size,16))==b'\xa5'*16,('overflow',hex(p))
# The smithy list pins exactly the row on the list, and moves with the page.
press(0)
smithy_row(0x03,index=0,number=60,level=1)
for i in (1,2,3,4,5,6,7):
    smithy_row(0x03,index=i,number=100+i,level=1,materials=())
smithy_row(0x03,index=2,number=59,level=1)
u.mem_write(SMITHY+0x1f71,b'\0')
drawn.clear()
quads.clear()
call(MODULE+names['wl_smithy'],SMITHY)
menu_map=read(MENU_ROWS+2*0x1000+0xd8)
shadow,pin=read(menu_map+5*4),read(menu_map+6*4)
assert read(shadow+0x50)==SHADOW_ID and read(pin+0x50)==PIN_ID and read(shadow+0x70)==menu_roots[2]==read(pin+0x70)
assert states[pin]==states[shadow]==1 and colors[pin]==0xff00c8ff and colors[shadow]==0xff000000
assert struct.unpack('<2f',u.mem_read(pin+0xb4,8))==(16.,21.) and struct.unpack('<2f',u.mem_read(pin+0x80,8))==(-8.,-4.)
assert struct.unpack('<2f',u.mem_read(shadow+0x80,8))==(-6.5,-2.5)
assert all(read(MENU_ROWS+i*0x1000+0xd8)==MENU_ROWS+i*0x1000+0x100 for i in range(8) if i!=2),'unlisted rows changed'
made=len(created)
call(MODULE+names['wl_smithy'],SMITHY)
assert len(created)==made,'duplicate smithy pin'
call(GAME+0xa494a0,menu_roots[2],context)
assert drawn==[shadow,pin],drawn
smithy_row(0x03,index=2,number=61,level=1)
smithy_row(0x03,index=0,number=59,level=1)
u.mem_write(SMITHY+0x1f71,b'\0')
call(MODULE+names['wl_smithy'],SMITHY)
assert states[pin]==0==states[shadow]
row0=read(MENU_ROWS+0xd8)
assert states[read(row0+6*4)]==1
word(SMITHY+4,0x01)
[call(MODULE+names['wl_smithy'],SMITHY) for _ in range(2)]
assert states[read(row0+6*4)]==0,'pin on a non-list screen'
smithy_row(0x03,index=0,number=60,level=1)
press(0)
drawn.clear()
quads.clear()
pouch.clear()
# Enough material hides the pin on the next refresh, and reuses the children.
pouch.update({1300:2})
box.update({1300:3})
count=len(created)
tick()
row7()
assert (states[children[0][1]]==0 and states[children[0][0]]==0
        and states[children[1][1]]==0),'owned materials left a pin'
assert states[children[2][1]]==1 and len(created)==count
# Toggling a source off moves the quest to its next source, or hides it.
toggle_off=2
call(MODULE+names['forge_onImGuiRender'])
toggle_off=None
assert read(MODULE+names['wl_row_original'])==ENGINE+0x800
save_clicked=True
call(MODULE+names['forge_onImGuiRender'])
save_clicked=False
tick()
assert b'large_monster = off E84040\n' in disk,disk
row7()
assert states[children[2][1]]==0,'a disabled source still shows'
assert tree_balance==0
# Panel lists the entry and materials with their counts from the row hook.
panel_text.clear()
call(MODULE+names['forge_onImGuiRender'])
joined='\n'.join(panel_text)
assert "Craft: Giant's Tower" in joined and 'WishFinder (1/64)' in joined and 'Crisis Jwl 1: 5 / 5' in joined,joined
