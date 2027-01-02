# WishFinder: the smithy page

Worked example from `mods/wishfinder/`. Game facts it rests on are in `mhgu-understanding`.

## Smithy

The smithy window's fields, rows, finish functions, name lookups, sounds and the owned-count helper are in `.agents/skills/mhgu-understanding/references/equipment-box.md` (Smithy window and its code).

Key is kind, the row's 0-based level, category and number in one word.
Equipment name: `0x13c208(sEquip, category, number)`, then virtual +0xbc with the level.
Item name: `sItem::getItemData` `0x194228`, then `rGUIMessage::getMessage` `0xb84114` with data+8 times two on the table at cell `0x18583ac`.

Pad: `*0x188c670` +0x6bfc is menu pressed, the word the smithy copies to +0x6c.
Table `0x162aa24` of {output, menu bit}, read by `0x3de4b0`, holds bits 0x2 and 0x4.
Select 0x1 and Start 0x8 are verified by `0x65f808` and `0x65f830`; L3 0x2 and R3 0x4 are inference from that layout; both have run as the toggle (L3 under `[Smithy] stick = left`, on Eden).
No smithy handler, preview slot or cursor mode (table `0x162d0c0`) tests 0x2 or 0x4.

Sounds: `0x54f260(0, n)`, with 1 accept, 2 cancel, 3 deny, as the smithy uses them.

Added top row (`native::smithy_menu`, after the smithy update; the sixth beside the MHGU SDK, [WishFinder and other mods](wishfinder-other-mods.md#the-mhgu-sdk)): on state 1 with the top label block (style 7), when the cursor `+0x1f64` counts 4 rows, `0x54edec(cursor, 5, 1, 1)` keeps the row and label row 4 becomes `{1, words().label}`.
When it counts 5 and row 4's text is not the one WishFinder last wrote (`MENU_LABEL`), another plugin has the fifth row, and WishFinder's is the sixth (`MENU_AT`), set the same way with 6 and written again each time the count reads 5.
Style byte 9 counts as the top block too (Free Transmog stores it).
`page_close` returns to `MENU_AT`.
The game sets four rows only on the open, on B from a submenu and on leaving Upgrade Equipment, so this runs after each.
On the selected WishFinder row (MENU_AT) the help line is WishFinder's (`smithy.row_help`), once per arrival or twice for a foreign label copy, over the game's table entry 4 ("Select a weapon category."); A there (+0x4c = MENU_AT) opens the page, or plays the deny tone with an empty list.

The game ignores A past its fourth row, but umhguex opens Upgrade Equipment for it, so the update never sees that A.
`native::hold_a` takes A out of the pad word before the update and sets it in the window's copy +0x6c.
`native::give_back_a` puts it back after the update, then sets +0x6c and +0x4c as the game leaves them for a row.
An update that returned early did not refresh +0x6c: the A set there is still on, and nothing opens.

The page (`native::page_*`) runs in state 0x57, which the smithy update's switch ignores, so the game's list code does not run on it.
Opening hides UI objects 0, 1, 4, 7 (the Blademaster/Gunner box) and 11 and shows 3, 2, 5 and 10 (`0x65cbc4`/`0x65cba0`), as entering a list does apart from 7, with +0x49 = 0 and guide preset 2 (Back and Select; the lists' 0x34 adds Toggle Display and Skills, which the page does not do); the cursor `+0x1f64` gets 8 rows a page and the entry count (`0x54edec`, `0x54ee34` mode 3) and moves through `0x54ee98` with the repeat word +0x70.
When it did not move (no 0xf0 bit in its answer), the detail panel's page cursor `+0x1f88` (UI object 5's +0x4c, `0x57e938`) takes the same word, so L and R page the panel, and a turn redraws the preview, as the game's list does at `0x6f48f0`.
Opening sets panels 5 and 6 to arrow mode 1 (`0x57e65c`, the L and R icons, as `0x6f2d60` does on entering a list), and each selection sizes that cursor as the list fill does (`native::panel_cursor`, `0x6f57f4`) before the preview, whose `0x552988` re-sizes it from the shown item, keeps the page and sets mode 5, or 7 (right stick, 0x80000/0x20000) while the smithy's +0x3a is set, so `native::preview` writes mode 5 (+0x18) back after every preview the page draws: the page count `0x57edac(record, 0, 0x8048)` for the player's gear entry of the selected type (sPlayer cell `0x1885b58`, `0x277454`, `0xdf814`, slot `0xdae68(type)`, 255 none, then 1 page), `0x54edec(+0x1f88, pages, 5, 0)` (mode 5: L and R) and page 0.
Left as the screen before set them, they showed and read the left stick.
Each page fill writes the eight row blocks together (every game fill zeroes all eight).
A weapon or armor craft's block is the Forge list's own (`native::game_craft_row`): its create record found as `0x6f9438` walks them (`0x6f9658(window, type, i)`, four pieces a record for armor, the number the record's virtual +0x18(piece), a weapon's level its +4 less 1), put in as the list's only entry (`native::list_entries`, +0x62 = 1), scored by `0x6f9798(window, record, i, piece, 0, level)` and filled by `0x6f53e4(window, 0, 0)` into row 0; the page keeps which rows the game built (`PAGE_GAME_ROWS`).
A decoration's block is the decoration list's (`native::game_decoration_row`): its recipe found as `0x6f2db0` walks the table at +0x1f18 (`0x4c0e60(table, id)`, the item its virtual +0x18(0), the key's level 1 the item's second recipe), none for a recipe with a material never obtained (`0x19443c(item data, item)`, as the list leaves it out), put in as the only entry (`native::list_entries` {id, 0, 255}, +0x62 = 1, +0x68 = +0x6a = 0, +0x3c = 1), scored by `0x6fad14` (2 box full, 4 money, 8 materials) and filled by `0x6fdb84(window, 0, 0)`.
Other entries get WishFinder's block (status 8, gray, since A refuses a row the game did not build; 0x10 empty; number, level, the price by the lists' rule, `native::price`, four materials).
Both searches run to the end of the table: the lookups return 0 past its count.
The entries sit at window +0xcc, or where the `add` at `0x6f9454` says (`smithy_list::entries`).
Display records take their gray flag and price from the block.
Then the selection: +0x5c and +0x5e from the selected entry (6 for a decoration), bit 3 of the header block's flags +0xc (+0x2d5c) cleared as the game's lists do on a selection (`0x6f4318`; while it is set, the list update skips the selected entry's card under the rows, `0x58c754`), `0x6f8648` and the equipment panel (UI object 5) for equipment, the decoration list's `0x6f8a08` and its panel (UI object 20, `cUIOSkillDeco`, bound to +0x30b8) for a decoration, the card's owned count (header +6) for equipment as the box records of that type, number and level (`native::owned_at`; the game's `0x142de4` counts every level), WishFinder's eight display records over its rows (equipment: `0x165000c` icon by type and rarity color `0x560ef0`; a decoration: its item's icon +0x18 and color `0x560d3c` of +0x19, flags 1 or 2, the price, the page's name), `0x6fa3d8` for the Req.
Materials window, `0x6f9b18(window, 0)` for the preview, and the entries' help line.
The smithy orders directly makeable entries first, keeping list order within each group.
A requires a game-built row with status zero. Upgrades and decorations bypass the equipment warning check.
For equipment crafts, deny when 0x6fcabc returns zero or mask 0x2 is set.
Mask 0xc also denies when window +0x4c is 1.
A row with a value category (+0x28da, R, XR, EX and GX armor) first opens the value-material picker (`native::picker_*`, `src/native/smithy_picker.rs`), driven from the page as the Forge list's sub-states 0xb, 0xc and 0xd of `0x6f31d8` drive it (KatSmithy hooks that function): entry as `0x6f4908` (`0x6fcbcc` fill from no picks, window 11 hidden again after `0x6fa3d8`, which shows it for a value row, windows 14..16, cursors +0x2018 and +0x1ff4, help line 94/95, `0x6fcfe4`); the candidates are drawn by `0x6fb8e4` into the list's own display records (+0x2d60) and the header block by `0x6f8e48`, which reads the state byte +4 once and writes the picker's kind 3 (+0x2d52; no card, quantities), message 30 and +0x2d5e 1 only in state 3 with sub-state 0xb..0xd, so the page calls it with +4 at 3 and puts 0x57 back, and `native::shop_list` leaves the header alone in those sub-states; A on a candidate as `0x6f3d74` (deny with no candidates, no room `0x142a38(*0x1856fe8, 0)`, an empty slot or an item outside 1..0xbae; the amount `0x54fa74` on +0x3202 opens on ceil(missing value / item value +0x24), at most the count, window 17), a take `0x6fd448`, B `0x6fb720` or back to the page, and on reaching the value (+0x8c against row +0xa) the Yes/No `0x54fbb0` of message 98 or 99 (table `0x16500cc`: table-14 messages 96, 97); No takes back up to 64 picks.
Yes switches the windows back and runs `page_select` without a refill (the list fill could clear the picks) and opens the page's confirm; the craft then keeps +0x84, and the pay step `0x6fbcfc` spends the picks (+0x2a54, {item, count}).
Upgrades: [the upgrade flow](wishfinder-smithy-upgrades.md).
The list object's own update (`0x58b908`, hooked, every shop's `cUIOFacilityShopMenu`; its +0x50 is the smithy's +0x2d50) writes the header (pane 5, text 1) from a message table by the block's +0xd each frame and draws the selected entry's card by the header kind +2 (`0x58c754`; pane 28 for kind 1, which the headers give helms and weapons, pane 16 for kind 2, other armor and decorations, which also holds the armor filter's "Displaying" line, `0x58cb8c`).
Each selection on the page writes kind 1 after the header call, so every entry shows the helm's card and no "Displaying"; only the list update reads the byte.
After the update, on the page, `native::shop_list` writes `words().guide[0]` ("Wishlist") to the header with `0x56ea08`; other shops' lists are left alone.
Facts: `work/wishfinder/SMITHY_MENU_FINDINGS.md`.
The native facts are in the menus reference, Smithy top menu.

Enough: `0x54ff2c` is pouch `0x19c21c` (`*0x18584b8`) plus box `0x199048` (`*0x1858438`).
Both only read their arrays (`0x525878`, called by the box count, reads a flag word), so `forge_onUpdate` re-reads them once a second and when the list changes, and does nothing until both cells are set.
Pins use the result.

The row list is UI object slot 2 (`*(this+0x34)+8`), class `cUIOFacilityShopMenu`, in all three list screens.
Its update `0x58b908` draws row i on instance `0x16254dc[i]`, which is 7+i, from `+0x2d50 + 0x10 + i*0x18`, the display side of the rows above.
Each is `shop_menu.gui` animation 25: root plus Tex_icon (index 1, ID 2, 34x34, at -7,-2), Mes_name, Mes_num and Mes_runk, four sequences, four drawables, no cache prefix, all directly under the root.
Atlas `HD_lobby00` is ID 9 there.
The update hook checks rows when the page or list signature changes and every eighth frame, because row checks are syscalls.
