# WishFinder's quest pages on the detail panel of the quest counter and the quest board (src/native/quest_page.rs).
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The pins part leaves Giant's Tower short of 1303 (2), 537 (5) and 375 (1), with large monster sources off. The
# cursor sizing runs the game's own 0x54edec; the page 2 fill and the text setter are doubles.
QP=DATA+0xd00000
LIST,INFO,RDATA,DETAIL,DVT=QP,QP+0x100,QP+0x2000,QP+0x3000,QP+0x3100
QDATA=RDATA+0x100
BOARD,POSTED,SELECTOR,CLEAR,BOARD_DETAIL,PLAYERS,BOARD_QUEST=(QP+0x4000,QP+0x6000,QP+0x7000,QP+0x8000,QP+0x9000,QP
        +0x9100,QP+0x9200)
CURSOR=LIST+0x28
BOARD_CURSOR=BOARD+0x1370
word(DVT+0x20,GAME+0x10e0)
word(DVT+0x24,GAME+0x10e4)
for o in (DETAIL,BOARD_DETAIL,PLAYERS):
    word(o,DVT)
rows=lambda c:struct.unpack('<H',u.mem_read(c+0x14,2))[0]
row=lambda c,n:u.mem_write(c+0xd,bytes([n]))
def counter(quest):
    # The game sizes the panel's cursor to three pages (mode 9) whenever the selected quest changes.
    call(GAME+0x54edec,CURSOR,3,9,0)
    word(LIST+0x50,DETAIL)
    u.mem_write(INFO+8,struct.pack('<h',0))
    word(INFO+0x38,RDATA)
    word(QDATA+8,quest)
    u.mem_write(INFO+0x1154,b'\1')
    u.mem_write(INFO+1,b'\1')
    u.mem_write(DETAIL+0x58,b'\1')
def draw(n=None):
    if n is not None:
        row(CURSOR,n)
    page_fills.clear()
    page_texts.clear()
    list_panes.clear()
    mark=len(calls)
    call(MODULE+names['wl_counter_detail'],LIST,INFO,1)
    assert calls[mark:]==[('detail-original',0x54d674,(LIST,INFO,1))],calls[mark:]
    calls[mark:]=[]
owned=lambda item:pouch.get(item,0)+box.get(item,0)
# The game's monster names by index; the last is a monster only Definitive Edition's hook knows, with an empty name.
MONSTERS={0x2c:(3,'Barroth'),1:(0,'Rathian'),2:(1,'Rathalos'),0x59:(4,'')}
TEXTS=QP+0xa000
word(GAME+0x1899220,TEXTS)
for i,name in MONSTERS.values():
    u.mem_write(TEXTS+0x100+i*0x40,name.encode()+b'\0')
def monster_text(r):
    assert r[:2]==[TEXTS,3],r
    return TEXTS+0x100+r[2]*0x40
doubles[GAME+0x55bda4]=lambda r:MONSTERS[r[1]][0]
doubles[GAME+0x55bc4c]=monster_text
traced|=set(doubles)
starts[:]=sorted(traced)
HIDDEN={0x17,0x39,0x3c,0x1b,0x1e,0x1f,0x3a,0x22,0x23,0x1a,0x1d,0x21}
# Quest 202 gives 537 from an intruder and 375 from gathering: one page after the game's three.
counter(202)
draw()
assert rows(CURSOR)==4 and not page_fills and not page_texts,'a game page draws nothing of ours'
assert struct.unpack('<I',u.mem_read(CURSOR+0x18,4))[0]==9,'the game row mode stays'
draw(3)
assert page_fills==[(DETAIL,1,QDATA,1)],page_fills
assert {(o,i) for o,i,v in list_panes if v==0}=={(DETAIL,i) for i in HIDDEN},list_panes
assert page_texts[(DETAIL,0x16)]=='Wishlist'
# The dispatcher's closing 0x613d8c runs again after the fill (the game's own code): 2, 0x40, 0x3e by +0x58 and its
# condition, mode 1 and info+1 set.
assert list_panes[-3:]==[(DETAIL,2,1),(DETAIL,0x40,1),(DETAIL,0x3e,1)],list_panes[-3:]
LINES_202=(f'Crisis Jwl 1 {owned(537)}/5\r\n  Barroth (Intruder 35%): carve (40%)\r\n'
           f'  Barroth (Intruder 35%): break Front Legs (68%)\r\n'
           f'Crisis Jwl 1 {owned(375)}/1\r\n  Gathering (35%): Areas 2, 5')
assert page_texts[(DETAIL,0x19)]==f'<COL 4E320BFF>{LINES_202}</COL>',page_texts
# The installed expansion mod, which the start stored: Definitive Edition's list names 0x59's back.
INSTALLED=MODULE+next(int(line.split()[0],16) for line in SYMBOLS if line.endswith('::EXPANSION'))
assert u.mem_read(INSTALLED,1)==b'\0'
u.mem_write(INSTALLED,b'\1')
# More pages than one: 15 ways and their material's name on both pages, and a monster with no name.
counter(404)
draw()
assert rows(CURSOR)==5
draw(3)
first=page_texts[(DETAIL,0x19)]
draw(4)
both=[first.split('\r\n'),page_texts[(DETAIL,0x19)].split('\r\n')]
assert [len(x) for x in both]==[11,6] and all(x[0]==f'<COL 4E320BFF>Crisis Jwl 1 {owned(537)}/5' for x in both),both
assert '  Rathian (Intruder 20%): break Wings (1%)' in both[0],both
assert '  Monster (Intruder 20%): break Back (6%)</COL>' in both[1],both
assert (DETAIL,0x1b) not in page_texts
# Without that mod, or beside umhguex, its monster has no part name.
for other in 0,2:
    u.mem_write(INSTALLED,bytes([other]))
    counter(202)
    draw(3)
    counter(404)
    draw(4)
    assert '  Monster (Intruder 20%): break (6%)' in page_texts[(DETAIL,0x19)],(other,page_texts)
u.mem_write(INSTALLED,b'\0')
# The game sizes the cursor to three again (a new quest): the row goes back to 0 and WishFinder raises it.
counter(105)
assert rows(CURSOR)==3
draw()
assert rows(CURSOR)==4 and not page_fills
assert list_panes==[(DETAIL,0x1a,1),(DETAIL,0x1d,1),(DETAIL,0x21,1)],('a game page gets the rule lines back',list_panes)
draw()
assert not list_panes,'once'
draw(3)
assert page_texts[(DETAIL,0x19)]=='<COL 4E320BFF>No wishlist materials from this quest.</COL>',page_texts
# A row with no quest data: the panel is left as the game drew it.
word(INFO+0x38,0)
draw()
assert not page_fills and not page_texts
# An intruder above the hunter rank gives no line, and the other one takes its share. The page follows a new rank.
player_before=u.mem_read(GAME+0x1885b58,4)
word(GAME+0x1885b58,PLAYER)
counter(406)
for hunter_rank,intruders in ((4,{'(Intruder 60%)'}),(5,{'(Intruder 30%)'})):
    u.mem_write(PLAYER+0x7c+0x554,struct.pack('<H',hunter_rank))
    draw()
    draw(3)
    lines=page_texts[(DETAIL,0x19)]
    assert ('Rathian' in lines)==(hunter_rank==5),(hunter_rank,lines)
    assert set(re.findall(r'\(Intruder \d+%\)',lines))==intruders,(hunter_rank,lines)
u.mem_write(GAME+0x1885b58,bytes(player_before))
# The quest board: the posted quest of the selected slot, unless its hide bit is set.
word(GAME+0x188ae38,SELECTOR)
word(GAME+0x1897f78,CLEAR)
word(BOARD+0x13b8,BOARD_DETAIL)
word(BOARD+0x13c4,PLAYERS)
u.mem_write(BOARD+0x1359,b'\0')
u.mem_write(BOARD+0x13cc,b'\2')
word(POSTED,1)
board_posted[0]=POSTED
board_quest[0]=202
board_data[0]=BOARD_QUEST
word(BOARD_QUEST+8,202)
call(GAME+0x54edec,BOARD_CURSOR,3,9,0)
def board(show=1):
    page_fills.clear()
    page_texts.clear()
    mark=len(calls)
    call(MODULE+names['wl_board_detail'],BOARD,show)
    assert calls[mark:]==[('detail-original',0x780bc4,(BOARD,show))],calls[mark:]
    calls[mark:]=[]
u.mem_write(SELECTOR+0x1e6,b'\4')
board()
assert rows(BOARD_CURSOR)==3 and not page_fills,'a hidden slot is left alone'
u.mem_write(SELECTOR+0x1e6,b'\0')
board(0)
assert rows(BOARD_CURSOR)==3,'nothing while the board hides its panel'
board()
assert rows(BOARD_CURSOR)==4 and not page_fills
row(BOARD_CURSOR,3)
board()
assert page_fills==[('show',BOARD_DETAIL),('hide',PLAYERS),(BOARD_DETAIL,1,BOARD_QUEST,0)],page_fills
assert page_texts[(BOARD_DETAIL,0x19)]==f'<COL 4E320BFF>{LINES_202}</COL>'
assert page_texts[(BOARD_DETAIL,0x16)]=='Wishlist'
board_posted[0]=0
board()
assert not page_fills,'no posted quests'
word(GAME+0x188ae38,0)
word(GAME+0x1897f78,0)
