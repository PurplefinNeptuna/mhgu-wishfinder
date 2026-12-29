# WishFinder's pages in the start menu's Quest Info (src/native/quest_info.rs), in town and in a quest.
# A part of `test_case` in tests/native_adapter.py: it runs in the case's namespace, after the parts before it.
# The list is as the quest page part left it: quest 202 gives 537 (intruder) and 375 (gathering), 105 nothing short.
# The page cursor is sized by the game's own 0x54edec/0x54ee34; its page getter and the setters are doubles.
QI=DATA+0xd10000
WINDOW,CHILD,CURSOR,CVT,QD,SQ,RD=QI,QI+0x200,QI+0x300,QI+0x400,QI+0x500,QI+0x600,QI+0x700
word(CURSOR,CVT)
word(CVT+0x24,GAME+0x10e8)
word(WINDOW+0x54,CHILD)
word(CHILD+0x7c,CURSOR)
def open_page(mode,pages):
    # As the page's open 0x672930: one row a page, then the game's pages in page mode 3.
    call(GAME+0x54edec,CURSOR,1,3,0)
    call(GAME+0x54ee34,CURSOR,pages,3)
    word(WINDOW+0x4c,mode)
def draw(page):
    info_page[0]=page
    list_panes.clear()
    pouch_texts.clear()
    icons.clear()
    mark=len(calls)
    call(MODULE+names['wl_quest_info'],WINDOW)
    assert calls[mark:]==[('info-original',WINDOW)],calls[mark:]
    calls[mark:]=[]
rows=lambda:struct.unpack('<H',u.mem_read(CURSOR+0x14,2))[0]
parts=lambda:{k[2]:v for k,v in icons.items() if k[:2]==(WINDOW,10)}
# The window is narrower than the counter's panel, so the longest line wraps.
INFO_202=LINES_202.replace('Front Legs (68%)','Front Legs\r\n    (68%)')
# Town: the accepted quest, three game pages.
word(GAME+0x188ae38,QD+0x80)
info_quest[0]=QD
word(QD+8,202)
open_page(1,3)
draw(0)
assert rows()==4 and not pouch_texts and not list_panes,'a game page draws nothing of ours'
draw(3)
assert list_panes==[(WINDOW,0xb,1),(WINDOW,8,1)],list_panes
assert (parts()[1],parts()[4],parts()[7],parts()[3],parts()[6])==(0,0,0,1,1),icons
band=lambda:{k[2]:v for k,v in icons.items() if k[:2]==(WINDOW,9)}
assert band()=={**{p:0 for p in (1,4,5,6,7,8,10,11,12,13)},2:1},('only the monsters page top band shows',band())
assert pouch_texts[(WINDOW,10,3)]=='Wishlist'
assert pouch_texts[(WINDOW,10,6)]==INFO_202,pouch_texts
draw(2)
assert parts()=={1:1,4:1,7:1} and band()=={p:1 for p in (1,4,5,6,7,8,10,11,12,13)},('a game page gets its parts back',
        icons)
draw(1)
assert not icons,'once'
# In a quest: sQuest's mpQuestData (+0xa4) is the running quest's cQuestData itself, as sQuest::initQuest reads it;
# four game pages (the status page first). Quest 202 has materials, so a wrong lookup cannot pass as an empty quest.
word(GAME+0x188ad90,SQ)
word(SQ+0xa4,RD)
word(RD+8,202)
open_page(0,4)
draw(0)
assert rows()==5
draw(4)
assert pouch_texts[(WINDOW,10,6)]==INFO_202,pouch_texts
draw(3)
assert parts()=={1:1,4:1,7:1}
# A quest that gives nothing short: one page saying so.
word(RD+8,105)
open_page(0,4)
draw(4)
assert pouch_texts[(WINDOW,10,6)]=='No wishlist materials from this quest.',pouch_texts
# No accepted quest: nothing at all.
word(WINDOW+0x4c,1)
info_quest[0]=0
open_page(1,3)
draw(3)
assert rows()==3 and not pouch_texts
word(GAME+0x188ae38,0)
word(GAME+0x188ad90,0)
word(GAME+0x1899220,0)
del doubles[GAME+0x55bda4],doubles[GAME+0x55bc4c]
