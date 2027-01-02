# Testing WishFinder r190

Run on Eden or Ryubing with `key-quest-markers` r20 and `wishfinder` r190 installed. Send the emulator's log afterwards (`~/.local/share/eden/log/eden_log.txt` on Eden), and your own words. The KatSmithy steps run on MHGURecomp, the install that uses KatSmithy; its log is `recomplog.txt` beside the executable.

## A wishlist per save slot

You need hunters in two save slots, and the `wishfinder.ini` r149 saved. Keep a copy of that file if you want your list back afterwards.

1. **The old list is in every slot.** Start the game and load slot 1. The log has `WishFinder: using the wishlist of save slot 1` and the Wishlist page shows the list you had. `WishFinder/wishfinder.ini` now has `[Hunter 1]`, `[Hunter 2]` and `[Hunter 3]`, each holding that list.
2. **Each slot changes on its own.** In slot 1, add an item with R3. Go back to the title screen (or restart the game if you can't) and load slot 2. The log has `WishFinder: using the wishlist of save slot 2`, and the Wishlist page shows the old list without the new item. Load slot 1 again: the new item is there. Restart the game and load each slot once more: each keeps its own list.
3. **The game's own saves.** Save in each slot as you usually do. The game shows no save error, and after a restart each hunter's progress is in its own slot.

## Quest pages

1. **The lines.** Open a quest's details at the counter and turn past the game's pages. Each material has its own line, then one line per way to get it. No line runs past the panel, and none wraps where its next word would fit. One monster's materials are next to each other, and only the last page has much free space. In a quest, Quest Info shows the same lines, with monster names.
2. **Areas.** On two maps, compare one gathering spot, one fishing spot and one small monster with the area numbers on the game's map.
3. **Bait.** List a weapon or armor that needs Goldenfish. A low rank Primal Forest quest reads `Fishing with Goldenfish Bait (100%): Area 3`, with the bait named in the game's language. On another map that gives Goldenfish, the line reads `Fishing (N%)`. With Definitive Edition 7, on a Sandy Plains quest, Goldenfish reads `Fishing (8%): Area 7` at low rank and 10% at high and G rank. The log's `quest table built` line says `0 skipped`.
4. **Parts.** Break a part a line names and see the break message. An intruder's line reads `Rajang (Intruder 35%): carve (14%)`, with its own chances. Below an intruder's hunter rank (5, 6, 11 or 35), its line and mark are gone.

## Forge or upgrade (Bone Bludgeon 1 and Super Nova 5 can each be forged or upgraded)

1. R3 on Super Nova 5 in the Forge list: `Craft: Super Nova lv5`, Purecrystal 3, Commendation G 5, Eltalite Ore 5, Thunder Sac 6.
2. R3 on Bone Bludgeon 1 in Upgrade Equipment on a Bone Hammer 2: `Upgrade: Bone Bludgeon lv1`, Iron Ore 2, Mystery Bone 2, Jumbo Bone 1; its wishlist page row is that upgrade, and making it takes it off the list.
3. With KatSmithy, the Smithy opens and Super Nova 7 queues Super Nova 5 (forge), 6 and 7; Super Nova 5 as an upgrade and then 7 lists level 5 once. Tell us what an older KatSmithy queues for Super Nova 7.

## The rare pickup jingle

Picking up a material the list still needs plays `item_gets02` in place of `item_gets`, or of `item_non` when the pouch is full. MHGU Recomp is enough.

1. Put something on the list that needs Yukumo Hardwood. The first start rebuilds the quest table (a progress bar). Village 7-star **Harvest Tour: Misty Peaks** now shows a gathering pin, and its quest page lists Yukumo Hardwood.
2. In that quest, gather it and something unlisted, a few seconds apart; mining, a bug and a carve help too. Tell us what you got, in order, and which jingle each one played.
3. Turn **Mod Options > WishFinder > Wishlist pickup sound** off and gather the listed material again: the usual jingle plays, and `wishfinder.ini` has `jingle = off` under `[Pickup]`. Turn it back on.
4. With a full pouch, pick up the listed material: `item_gets02` plays as the swap prompt opens. An unlisted item plays `item_non`. Swap one out: if that completes an item, the ready popup shows.

In the log, `WishFinder pickup: item I is on the wishlist; rare jingle (item_gets02) in place of the game's` is each swap, and no other WishFinder line is about sounds.

## Purple-lib: Mod Options and the Help topic

Install Purple-lib r19 or later beside WishFinder. The log should say `WishFinder: settings added to Mod Options` and
`WishFinder: welcome window topic added to the village and hub Help`.

1. **Mod Options > WishFinder** lists eleven Off/On rows, then **Wishlist button** (R Stick/L Stick). The Off/On rows are the eight quest pin sources, named as in the welcome window's legend without its bracket (**Large monster**, **Intruder monster**), then the ready-to-craft popup, the welcome window and the rare pickup jingle. Each row's help shows at the bottom on at most three lines, none past the box. In French and in Chinese or Korean, the row names, Off/On and R Stick/L Stick are in that language.
2. Turn **Large monster** off and leave the page: the counter's large monster icons go, `WishFinder/wishfinder.ini` has `large_monster = off`, and **Plugin UI > WishFinder** shows it unticked. Turn it back on the same way.
3. **Wishlist button.** Set it to L Stick and leave the page: `wishfinder.ini` has `stick = left` under `[Smithy]`. In Forge Weapons the button guide shows the left stick's glyph beside Toggle Wishlist. A left stick click adds the highlighted item with the confirm sound, and a right stick click does nothing. The welcome window's smithy page says to press the left stick. Set it back to R Stick: the right stick works again, the left stick does nothing.
4. The Help topic still opens the welcome window on its first page, also with the welcome window row Off.
5. Without Purple-lib, WishFinder works as before and the log has neither line. **Plugin UI > WishFinder** has the same R Stick/L Stick choice under **Wishlist button:**.

## The welcome window's saved pictures

On MHGU Recomp, set `[Welcome] show = on` in `WishFinder/wishfinder.ini` and `level = info` in Forge's `config.ini`.
1. Load and wait for the welcome window. It opens with the pictures and names as before, and `WishFinder/welcome.bin` (about 150 KB) now exists.
2. Restart with `show = on` again and load: the log says `WishFinder welcome pictures read from the save`, and the window opens without the 2-second pause, with the same pictures and names.
3. Change the game's language and open it again: no `read from the save` line, and the names are in the new language.

Do this on Eden first. MHGU Recomp's `run.sh` copies back only files Eden already has, so a folder first made
there would not reach Eden. Afterwards, change a setting on MHGU Recomp and check that Eden has the change.

## The API table

WishFinder now hands its API to the plugins that export `wishfinder_on_register`. Run once without KatSmithy, then once with KatSmithy 8f93b or later, which registers itself. The log should say `WishFinder: wishfinder_on_register called in 0 plugins`, then `... in 1 plugins`, and KatSmithy should work as before.

## While the game saves

Change a setting or the list just as the game saves (after a quest, or when you save from the menu). The game never shows "An unknown error has occurred.", and the change is still there after a restart. If the log has `WishFinder waited for the game to finish saving before saving its own files`, the two met and WishFinder waited.

## Korean

The request: "1. detect korean, 2. change the mod language to korean (which mean update our cropped cjk fonts)".
Install MHGU-Korean 1.0.5 (SD or HD) beside WishFinder and leave the game in English, as the patch needs.

1. **Detected.** Start the game and load a save. The log has `WishFinder: the game's English text is Korean; using lang_kor.txt` once.
2. **The welcome window** is in Korean: titles, text, the legend and the two buttons. The example names in the pictures (weapons, materials, menu rows, quests) are the patch's Korean names. No character shows as a box or is
   missing, and lines break between words, never inside one.
3. **Hunter's Notes.** The row reads `찜 목록`; its page's titles (`찜 목록`, `필요한 소재`), help lines, the L and R
   guide labels and Remove (`제거`) are in Korean.
4. **Smithy.** The right stick's guide label reads `찜 목록 전환`.
5. **Popup.** Back in the village, each ready line reads `NAME lvN 제작 준비 완료`, the name in red.
6. **Without the patch.** Remove MHGU-Korean and start again: everything is English and the log line from step 1
   is gone.

## Welcome window

The request: "i want it to shown once after load save per launch, like the notification first spawn itself",
in the game's language, with the text matching the mod as it is now. No screenshots ship; the legend's icons are
the game's own, read from your game's files and tinted with each source's colour.

1. **Once per launch.** Start the game and load a save. When you arrive in the village or hub, the window opens
   where the ready-to-craft popup would. The popup appears right after you close the window, not before.
2. **The game ignores input while it is open.** Push the left stick and press A, B, X, Y, L, R, ZL, ZR and (+):
   the hunter does not move, no menu opens and the camera stays still. Touch in handheld mode is not blocked; say
   if a tap does anything.
3. **Pages.** D-pad left/right, L/R, ZL/ZR and the left stick turn the pages, 1 to 4, and stop at both ends. Up and
   down move the gold bar between **Never show this window again** and **Close Menu**.
4. **Closing.** A on **Close Menu** or B closes it. Holding the button you closed with does nothing in the game
   until you let go.
5. **Not again this launch.** Do a quest and come back: only the popup shows. Restart the game and load: the
   window shows again.
6. **Never show this window again.** Before ticking it, `wishfinder.ini` already has `[Welcome]` `show = on` (an older
   file gains the line a second after loading). Tick it with A, close, restart and load: no window. `wishfinder.ini` has
   `[Welcome]` `show = off`. Tick **Welcome window after loading a save** in **Plugin UI > WishFinder**, press
   **Save & apply**, restart: it shows again.
7. **Languages.** With the game set to French, German, Spanish, Italian, or Traditional or Simplified Chinese, the
   window uses that language. The Chinese text shows as characters, not boxes.
8. **Pictures.** Every page shows imitation panels like the game's screens, with names in the game's language:
   the smithy list, Hunter's Notes, the Wishlist, the quest counter and the ready popup. Only the window's own header
   shows a page number. The legend on page 4 lists the eight pin sources in your colors; one turned off is faded.
   If plain shapes or nameless rows show instead, the log says why.
9. **Each emulator.** Steps 1, 2 and 4 on Eden, Ryubing and MHGU Recomp. In MHGU Recomp (whose font is wider
   without a mod that ships Forge's Roboto), page 4's popup sits under the quest list, clear of the note.
10. **Text files.** Change a line in `wishfinder/lang/lang_eng.txt` (for example `[smithy.toggle]`), restart: the
   smithy's guide shows the new words. Delete your language's file: the game shows the English.
11. **Memory.** Open and close the window a few times across game starts and play on as usual; say if anything
   slows down or the game reports running out of memory.

## With and without MHGU Definitive Edition

1. **With it.** On MHGU Recomp, with `MHGU Definitive Edition` 6.1.0 enabled, start. The log has `WishFinder r190 loaded`, no `code mismatch` line, `quest table built: N quest files` with N above 1854, and `read Definitive Edition 6.1.0's quest list: 385 quests`, with no line about another mod's file. List a Red Khezu weapon: its quests show their counter icon, and village 8★ quest 846 is among them with its Red Khezu as an intruder. From KatSmithy, queue Bounding Dalamadur: the list shows Direspike Display and the four weapons after it as `(chain)`. Then do step 1 of "Items and gear a mod adds", which builds the weapon table from Definitive Edition's Smithy rows.
2. **Black Gravios and the Apex.** List a Black Gravios weapon: quest 11430 is among its quests. If a Definitive Edition weapon or armor needs a Zenith Wyvern Gem or a Frenzy Crystal, list it: the Apex quests, or the quests with a frenzied monster, are among its quests.
3. **G-rank Crimson Fatalis and without it.** With its gear listed, its quests 11497 to 11499 show what it carves or breaks. Then disable `MHGU Definitive Edition` and do step 1 again: the same pins and icons.
4. **A copy past box slot 2000.** With `MHGU Definitive Edition` 6.1.0, keep the only copy of a weapon in a box slot past 2000. In the smithy, press R3 on an upgrade of it, then open the Wishlist page. With its materials in your pouch or box, A on that row upgrades the copy.
5. **The Apex Deviants row.** With `MHGU Definitive Edition` and its Apex Deviants package, open the Hub counter. Each of the six rows shows an icon only when a quest inside shows the same icon. Open Apex Deviants, then go back: its icon stays right.
6. **Deviant names.** Open Special Permit. A Deviant's name shows an icon only when a quest you can see under it shows the same icon. Open a Deviant: each quest's icon matches its Wishlist page, taking turns when the page lists more than one kind. Do the same inside Apex Deviants.
7. **Without it.** Disable `MHGU Definitive Edition` and open the Hub counter and Special Permit once more. The page has the game's five rows, and each icon matches its quests.

## Beside umhguex

On MHGU Recomp, with umhguex on and Definitive Edition off.

1. **The row.** In the Smithy's top menu, A on Wishlist opens the Wishlist page. A on umhguex's own fifth row still opens its screen.
2. **The item.** List Recovery Jwl 2. Its row asks for Sunspire Jewel 1, Kut-Ku Shell 1 and Pale Extract 2. Craft it: you get that jewel, and it leaves the list.
3. **The start.** The log has `WishFinder found umhguex: 37 quests, 145 reward lists` (beta 0.0.5), then `quest table built: 1891 quest files, 0 skipped`, and no line about quests that could not be read. The next start reads the table from the save.
4. **A quest and its drops.** List a piece that needs a material of one of umhguex's new monsters. Its quest shows an icon at the counter, and its Wishlist page names how the monster gives the material. A break names its part, such as `Rukodiora: break Wings`. Without umhguex, a Ceanataur Shell says `Shogun Ceanataur: break Shell`.
5. **A new weapon.** List an upgrade of an Accel Axe or Tonfas weapon whose earlier steps you don't own. The steps show as `(chain)`, each with the right icon. Make one step from the Wishlist page: you get it, and it leaves the list.
6. **KatSmithy.** With KatSmithy on, open the Smithy and its Forge list. The log has `WF registered: WishFinder API version 9`, and nothing crashes.

## The quest table

The quest table is built from the game's files the first time, then read from the save. Set
`level = info` in Forge's `config.ini` to see the lines below.

1. **First start.** Close the emulator and delete `WishFinder/wishfinder_quests.bin` from the save folder if it is there (on Eden, the MHGU folder under `~/.local/share/eden/nand/user/save/`). Start the game. The log should show `WishFinder building the quest table from 1854 quest files` and, a few seconds later, `WishFinder quest table built: 1854 quest files, 0 skipped, 232 updates`. Meanwhile a small window at the bottom left reads `WishFinder is reading the game's files (N of 1901)` (the 47 smithy tables and the 1854 quest files, 1940 with Definitive Edition) above one filling bar as wide as that line, with the same space left and right, and goes away when the quest table is built. Later starts show no bar. It shows with Forge's menu closed. Quest icons on the counter show as before, and more quests have the red monster icon (step 5). The save folder should now hold `WishFinder/wishfinder_quests.bin`, 729,183 bytes. A table saved by r163 or earlier is built again once.
2. **Later starts.** Restart: `WishFinder quest table read from the save`, no building line, and the icons show at once.
3. **With MHGU Definitive Edition 6.1.0.** Enable it and start: the table is built again, from more than 1854 quest files, and the saved file grows. With a Stygian Zinogre weapon on the list, its G rank quests also pin Stygian materials that only a break or a capture gives. With one of its weapons on the list (Brimstren Drakebone needs Stygian Zinogre parts), its quests for that monster show the carve icon, and no Zinogre-only icon. Gogmazios' Battlequarters quests show that area's gathering; Stygian Zinogre's Heaven's Mount quests show no fishing icon. Disable it again and the next start builds the vanilla table.
4. **MHGU Recomp.** Do step 1 there. Report any `import ... is not provided` line in `recomplog.txt` that names `nn::fs` or `nn::util`, and any `quest files could not be listed` line.
5. **Captures and part breaks.** Start with an empty list. Put on it a weapon or armor piece whose only Rathian material is Rath Wingtalon, while you hold fewer than it needs. No carve gives Rath Wingtalon; capturing Rathian or breaking her parts does. At the Village quest counter, the low rank Rathian quest "Wrath of the Rathian" shows the red monster icon.
6. **Secret area gathering.** Put on the list an item that needs Novacrystal, while you hold fewer than it needs. Only the Dunes' secret area gives Novacrystal there. - High rank "Bag a Barroth!" (Village, Dunes) shows a gold pickaxe. - High rank "Harvest Tour: Dunes" starts at camp and shows no pickaxe for it. - No low rank Dunes quest shows one. Turn "Gathering: secret area" off and Save & apply: the gold pickaxe goes from "Bag a Barroth!".

## Items and gear a mod adds

With `level = info` set as above:

1. **Weapon table.** Load a save and enter the village or hub. Within two seconds the log should show
   `WishFinder weapon table built from the loaded smithy tables: 17078 rows` on an unmodded game, and
   a higher number with MHGU Definitive Edition 6.1.0. It shows once per session.
2. **Definitive Edition gear.** With Definitive Edition enabled, R3 on one of its weapons or armor
   pieces in the Smithy lists it with all its materials, its own items included (they are item IDs
   2991 and up). In **Plugin UI > WishFinder** its materials show as owned/needed like any other.
3. **KatSmithy.** Queue one of its weapons from KatSmithy's tree: the chain shows
   `(chain)` and `(needed for ...)` as for a game weapon.

## Ready popups

The popup shows after loading a save, after a quest, and in a quest when a pickup completes an item. It is on unless you turn it off.

1. **On by default.** Load a save with items you can make now, without changing any setting: the popup shows. Then open **Plugin UI > WishFinder** in Forge's overlay,
   untick "Popup when an entry can be made", press Save & apply, and do a quest: no WishFinder popup. Tick it again
   for the steps below.
2. **After loading a save.** Have at least one item on your list that you can make now (white on the Hunter's
   Notes page) and one you can't. Load the save. About three seconds after the village appears, the centre
   popup should show one line per item you can make now, up to six in one popup (seven or more fill a second popup right after the first), `Giant's Tower lv5 is ready to craft.` (an upgrade to lv5; upgrades and crafts
   share this wording) or `Crisis Jwl 1 is ready to craft.`, with the name and level in red and the rest in the popup's usual colour,
   after any of the game's own popups. Items you can't make yet don't appear.
3. **Chains.** With a weapon line queued from KatSmithy's tree (a target and the levels below it), only the target
   gets a line, and only when you can make the whole chain; the levels below it never do.
4. **Back from a quest.** Return to the village or hub: the same lines show again, every time. Moving between areas of the village or hub, or between the village and the hub, shows nothing.
5. **In a quest.** Pick up the last material an item on your list needs: `NAME is ready to craft.` shows once, after the game's pickup popup (for a chain, only the target). More of it shows nothing.

## Hunter's Notes

These run anywhere, KatSmithy or not.

1. **The row.** In the village, open the menu, then Hunter's Notes. Expect seven rows, the last one "Wishlist" under
   Manual. On Wishlist the help line at the bottom left reads "View your wishlist and the materials it needs."; moving back to Manual shows Manual's line again.
2. **Entries.** Pick Wishlist. Expect the game's Item Pouch screen titled "Wishlist", your list's entries as its rows:
   decorations with their icon, no number, and their description in the box below. Weapons and armor show their own equipment icon, and in the box below their icon, rarity and description, as the Equipment Box shows them, in a quest too. Rows read `[C]` (craft, decorations too) or `[U]` (upgrade)
   before the name and the level after it (`lv3`). An entry's name is white when you can craft it now, grey when not;
   a step of a chain counts the materials of the steps before it, so a later step is grey until all of them are covered. On a weapon or armor row the box below is empty. No Yes/No and no Sort guide; the button guide at the
   bottom right shows only "(R) Material" (ZR with the game's L/R setting swapped), nothing for A or B, and the help line at the bottom left has two lines, starting "The equipment and decorations you want
   to craft.". Up/down moves, left/right turns 8-row pages (`1 / N` in the header), with the game's own sounds.
3. **Materials.** Press R. The title becomes "Wishlist Materials" and the rows are every material your list
   needs, its count as owned/needed (owned is pouch plus box, `22/1` is 22 owned of 1 needed), right-aligned as the game aligns counts: red when that is below what the list needs, white otherwise. The box
   below describes the selected material, and the button guide shows only "(L) Wishlist". R again does nothing; L goes back to the entries, and L there does nothing.
4. **Remove.** On the entries list, A on an entry opens a small menu like the pouch's Discard menu, one line: Remove.
   While it is open the L or R label leaves the guide, back when it closes. A removes the entry (the list moves up); B
   keeps it. In a chain the line reads Remove chain; A takes the chain off. The menu is wider than the pouch's, growing left, so Remove chain fits inside its frame, and its separators and cursor span the width.
5. **Back.** B closes it with the cancel sound, back on the Wishlist row. Open it again and press (+), also with the Remove menu open: the whole menu closes and the Wishlist screen goes with it, in the village, the hub and a quest. Then open Item Pouch from the main menu:
   it must look exactly as before, its own title and your real pouch, with no Wishlist name left on an empty row, and A on an item opens its usual narrow Discard menu.
6. **Nothing else moved.** Open each of the other six rows once (Control Type, Request Log, Hunter Info, Monster List,
   Weapon Controls, Manual). Each opens its own page as before.
7. **In a quest.** Repeat 1 to 5 from the menu during a quest. Weapon and armor names show, and no delivery window
   appears on the left. Back in the village after the quest, the description box still sits at the bottom of the Wishlist
   screen, not in the middle of the screen.
8. **Another language.** With the Switch (emulator) system language set to French, Spanish, German, Italian or
   Chinese, the row, titles, help lines and Remove are in that language.
9. **Gunner armor.** In KatSmithy's armor page, a gunner set's cell (and its pieces) adds like a blademaster one.

## Steps

1. **Smithy, weapons.** Forge Weapons. Without KatSmithy the button guide at the bottom right shows
   "(right stick) Toggle Wishlist" below the game's own labels and above Help, here and on Forge Armor,
   Decorations and the Upgrade Equipment list; it goes when a confirm box opens or you back out. With KatSmithy
   it shows on Decorations and the Upgrade Equipment list (weapons and armor), never on KatSmithy's own screens. Highlight an item, click the right stick.
   Expect a confirm sound. Open **Plugin UI > WishFinder**: the entry reads `Craft: <name> lvN`, `N` being the level the
   row makes (`lv1` for a new weapon), its materials match the screen with the real owned count, and the icon gets a pin.
2. **Upgrade and decorations.** Upgrade Equipment, pick a piece, click the right
   stick on the Level Up row: the entry reads `Upgrade: <name> lvN` for a weapon
   (the level the step reaches) and `Upgrade: <name>` for armor. A decoration reads
   `Decoration: <name>`. Craft and upgrade of the same weapon are two entries. On a decoration
   listed twice (Antidote Jwl 2), R3 on one row pins that row only, and the other row adds a second entry.
3. **Remove.** Click the right stick on a listed row. Expect a cancel sound and the
   entry gone.
4. **Quest icons.** Put Firestone on the list, through any item that needs it, and
   own fewer than it needs. Open the counter that lists it. "Fight or Uragaan!" should take
   turns once a second between an orange ticket, a red monster part and a teal pickaxe.
   "You're under a Rath" should take turns between a purple monster part (an intruder) and a
   teal pickaxe. Each icon should stay for about a second, not flicker. Each has a
   black shadow.
5. **Shape and colour.** Check that a fish icon shows on a fishing-only quest and a gold ticket on a quest that always
   rewards the item. With Ancient Fish on the list, fish icons show only on high and G rank quests in Verdant Hills,
   Misty Peaks, Deserted Island, Marshlands, Ancestral Steppe and Frozen Seaway, as on Kiranico. Say whether the icons
   read well at their size, and whether one overlaps the row's own quest icon.
6. **Paging.** Scroll the counter. Icons follow their quests and never stick to a
   reused row. In the smithy, the paw-shield pin stays on its item as before.
7. **Sources.** Turn "Monster: large intruder" off, then Save & apply. The purple
   monster part goes from "You're under a Rath", leaving the pickaxe alone without switching.
8. **Owned counts.** Get enough of one material. Reopen the counter, and its icons
   should go.
9. **Finished items.** Craft a listed weapon, armor piece, decoration and upgrade.
   Each should leave the list by itself.
10. **Restart.** The list and settings should come back.
11. **Together.** A row with both a Key Quest Markers badge and an icon should show
    both, and leaving and reopening the counter should be stable.

## With the smithy's own mod

14. **KatSmithy, its screens.** Install KatSmithy with KatLib, and WishFinder, and open the
    Smithy. KatSmithy's weapon tree and armor forge should work as without WishFinder, with
    its owned icons, preview zoom and steering of the game's list; R3 there does only what
    KatSmithy does. Its log should show `hook[0] smithy_win main+0x6f1ae8 guard OK
    (E92D41F0 E24DD018)` and then `installed`; a `GUARD MISMATCH` line there means WishFinder
    took the site first, which it should only do once KatSmithy's own hook is there.
15. **KatSmithy, ours.** Start the game and wait a few seconds, since the smithy hook
    arrives after KatSmithy's. The upgrade screen is the game's with KatSmithy, so on
    Upgrade Equipment for a weapon, for an armor piece, and on Decorations, R3 adds and
    removes, with a pin on the row. Crafting what you added should take it off the list.
16. **KatSmithy, probe off.** In `katsmithy.ini` in the save folder, comment out the
    `hook = 0x6F1AE8 smithy_win …` line. KatSmithy should work, and WishFinder's smithy
    hook should arrive by itself, a little over three seconds after the game starts, so
    R3 works on decorations and on upgrades.
17. **Free Transmog 1.7.3.** Install it without KatSmithy and start the game. Its log should say `[free_transmog] native smithy and item box appearance hooks ready`, not `unsupported or modified equipment model functions`. In the Smithy menu, Free Transmog is the fifth row and Wishlist the sixth. A on each opens that mod's screen, and B on the Wishlist page brings you back to the sixth row.
18. **The Frontier Style weapons (MHGU SDK).** On MHGU Recomp, enable `0-mhgu-sdk` and its weapon folders, with `0-mhgu-sdk` first in the load order. The log has `WishFinder r190 loaded` and no `code mismatch` line. Open the smithy. The top menu shows the game's rows, the Frontier Style row and `Wishlist` last. On `Wishlist` the help line says "Craft the equipment and decorations on your wishlist." and stays, A opens WishFinder's page, and B from it comes back to `Wishlist`. A on the Frontier Style row opens their upgrade screen, and the row below it opens what it opens without them. Do the same on Eden, where the two load in the other order. With `0-mhgu-sdk` disabled, `Wishlist` is the fifth row again.

## What WishFinder reads for KatSmithy

These steps need KatSmithy 8f93b or later with KatLib; KatSmithy calls WishFinder itself. WishFinder's part is that what it answers matches what you see.

17. **Owned levels.** Equip a weapon whose box copies are a lower level than the weapon in hand.
    R3 on that weapon's next level in KatSmithy's tree should queue from the level you carry, not the box copy's.
18. **Finished steps.** Queue a weapon line from KatSmithy's tree (craft lv1 and upgrades above it). Craft lv1 in the tree, then upgrade it a level at a time
    in the tree (its direct upgrade): each step leaves the list as it is made. An upgrade on the game's upgrade screen should too.
19. **A chain stays together.** Queue a weapon at level 4 or above from KatSmithy's tree. In
    **Plugin UI > WishFinder** the top level reads `(chain)` and every level below it reads
    `(needed for <name> lvN)` with no **Remove** button. R3 on one of those lower levels on the
    Upgrade Equipment screen should play the deny tone and leave it listed. **Remove** on the top
    level should take the whole line off. Restart the game with a chain listed: it should still
    show `(chain)`.
20. **Your own entry stays.** Put one low level of a weapon on the list on its own (R3 in the smithy), then queue
    a higher level of the same line from KatSmithy's tree. `wishfinder.ini` gains an `own = ` line for the first one.
    **Remove** on the chain's top level takes the other levels off and leaves the one you listed yourself. Two chains
    that share their first levels (one branching off the other's line) keep the shared levels until both are off.

## What each log line means

| Line | Meaning |
| --- | --- |
| `WishFinder r190 loaded` | All twenty-four hooks installed at start-up. Beside umhguex a twenty-fifth follows. With KatSmithy twenty-three do, and the smithy one follows once that mod's hook is at the site, a few seconds at most. Forge's default filter hides this one. |
| `WishFinder: using the wishlist of save slot N` | WishFinder shows save slot N's list (from 1). Logged when the list loads, for slot 1 until the game has a save loaded, and each time the loaded slot changes. Forge's default filter hides this one. |
| `WishFinder waited for the game to finish saving before saving its own files` | Once a session: WishFinder had a file to save while the game was saving, so it waited and saved a second later. |
| `WishFinder can't find the game's save lock, so it won't save its files yet` | The game's save object was not where WishFinder expects it; WishFinder writes nothing until it is. Report this line. |
| `WishFinder: wishfinder_on_register called in N plugins` | At the first update WishFinder handed its API table to N plugins that export `wishfinder_on_register`, such as KatSmithy. Older plugins still find WishFinder their own way and are not counted. Forge's default filter hides this one. |
| `WishFinder read N downloaded event quests from the save` | The first time a counter page opens: N event quests found in the game's save file, which the Event rows use. Logged once per start; hidden by the default filter. |
| `WishFinder read N event quests from Definitive Edition's files` | The first time a counter page opens beside Definitive Edition 6.1.0 (N is 15). Event rows use them too. Hidden by the default filter. |
| `WishFinder: Not enough save data space for the wishlist` | A list over 64 KB (about 1,000 entries) and less than 1 MiB free. The game shows a popup too. Report this line. |
| `WishFinder: no event quests for the counter's Event rows: ...` | The game's save file could not be read or is not the known layout; Event rows go without downloaded quests. Logged once per start. |
| `WishFinder: MHGU 1.4.0 code mismatch at a hook site` or `build ID not found` | The game is not MHGU 1.4.0, or the bytes where a hook goes are neither the game's nor another mod's hook, or the smithy picker is not a supported version's. Nothing was hooked. Report this line. |
| `WishFinder building the quest table from N quest files` | No saved table, or the game's quest, monster or map files changed since it was saved. Forge's default filter hides this one. |
| `WishFinder quest table built: N quest files, S skipped, U updates` | The table is published. S files could not be read and were left out; it should be 0. Hidden by the default filter. |
| `WishFinder read Definitive Edition V's quest list: Q quests` | The table was built with the mod's own list of its quests; 6.1.0 has 385. Hidden by the default filter. A line about quests with `another mod's file` after it: those files name other monsters than the list, so it was not used for them. |
| `WishFinder: MHGU Definitive Edition must be 6.1.0 or later ...` or `... quest list could not be read ...` | Its files are there, but its quest list is missing, or is damaged or in a newer format. Its quests show the game monsters their files name. Report the second. |
| `WishFinder found umhguex: Q quests, R reward lists` | Its tables were read. Hidden by the default filter. |
| `WishFinder could not read umhguex's tables; ...` or `WishFinder can't read umhguex's quests: ...` | umhguex changed its tables, or the hook for its quests did not install. Report it. |
| `WishFinder could not read umhguex's new weapon types; ...` | Its smithy lookups are not hooked the known way. Report it. |
| `WishFinder: N of umhguex's quests could not be read this time` | N quests have no icons this session; the next start tries again. Report it. |
| `WishFinder: the item table says it has N items; only the game's own are used` | The count is past 32,768, which is no real table. Report it. |
| `WishFinder quest table read from the save` | The saved table matched the game's files. Hidden by the default filter. |
| `WishFinder: the game's quest files could not be listed; quest pins are off` | Listing `loc/arc/quest`, `arc/enemy` or `loc/arc/stage/map_com` failed 30 times, a second apart. |
| `WishFinder: the game's quest list file has no readable fishing table` or `WishFinder: a game file did not unpack` | `loc/arc/quest.arc` is missing or not the known layout, or the game's `DecompressZlib` refused an entry. The build stopped; no quest pins. |
| `WishFinder: the quest table built from the game's files is empty; quest pins are off` | No quest file gave a record. |
| `WishFinder weapon table built from the loaded smithy tables: N rows, T with a material type` | The Smithy tables the game loaded replaced the table from the game's files. Hidden by the default filter. |
| `WishFinder: a weapon derives into one with no level 1 step` (or `an armor piece is listed twice`, `a smithy table has no rows`, `a smithy row is out of range`) | The loaded tables broke one of the table's rules; the table from the game's files stays for the session. |
| `WishFinder left ... out` | Weapon upgrades are missing from chains. Report it. |
| `WishFinder: Not enough save data space to keep the quest table; it is rebuilt each start` | Quest pins work; the table is not saved. |
| `WishFinder: Could not ... the quest table file` | Saving the table failed. Quest pins work this session; the next start builds it again. |
| `WishFinder: ... the welcome pictures ...` | Saving `welcome.bin` failed or the save is nearly full. The window draws normally; the next opening reads the game's files again. |
| `WishFinder: welcome window opened by the arrival` / `by the Help topic` | The window opened, and what opened it. |
| `WishFinder: welcome window closed by the player` / `closed: no frame drawn for 60 pad updates` | Closed with B, (+) or A on Close Menu / Forge drew no frame for two seconds, so it closed to give the game its buttons back. |
| `WishFinder cutting the welcome pictures from the game's files (...)` | No usable `welcome.bin`; the reason is in brackets. |
| `WishFinder: could not remove its old files from the save folder's root` | The root copies stay; the next settings save tries again. |
| `WishFinder pins hidden: native row or atlas validation failed; stage=N` | A row failed its checks. N is where, 1..8, in `Row::read`. |
| `WishFinder pins hidden: native pin allocation or initialization failed; stage=N` | Creating a pin failed. N is the step in `gui.rs`. |
| `WishFinder: KatSmithy found; R3 and smithy pins stay on decorations and upgrades` | It saw `katsmithy.nro`, so weapon and armor crafting are left to KatSmithy and the upgrade screen stays WishFinder's. Forge's default filter hides this one. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 guard OK (E92D41F0 E24DD018)`, then `installed` | KatSmithy's own line: its smithy probe took the site, so WishFinder deferred. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 GUARD MISMATCH: found ... expected E92D41F0 E24DD018: NOT hooked` | KatSmithy found the site already hooked at its start-up, so its smithy window probe is missing. WishFinder should install that hook only once KatSmithy's branch is at the site, or after the 90-update wait with the probe off. |
| `WishFinder smithy hook: ...` | The late smithy hook failed; R3 and smithy pins are off, the rest works. |
| `WishFinder weapon table built from the game's files: 17078 rows, 9459 with a material type` | The smithy step table, built at every start from `blacksmith.arc` and `resident.arc` (17078 rows on 1.4.0; Definitive Edition's gear comes at the town load). Hidden by the default filter. |
| `WishFinder: the game's smithy tables are not in its files` | A table entry or archive is missing; weapon steps wait for a town load. |
| `WishFinder: cjk-hant.ttf missing; the welcome window uses Forge's font` (or `cjk-hans.ttf`, `cjk-kore.ttf`) | The Chinese or Korean font file is not in `romfs/nativeNX/plugins/wishfinder/`; that text shows as boxes. Logged once. |
| `WishFinder: the game's English text is Korean; using lang_kor.txt` | A Korean patch is installed: the game's English CommonMsg table holds Hangul, so WishFinder uses Korean. Checked once per launch, the first time the game shows English. Forge's default filter hides this one. |
| `WishFinder: ...; the Korean patch check stays English` | `eng/arc/resident_eng.arc` or its CommonMsg table could not be read; WishFinder stays English. Logged once. |
| `WishFinder: a game texture ...; the welcome window draws plain shapes` | A texture the pictures cut from `eng/arc/resident_eng.arc` could not be read (`is missing`, `did not unpack`, `is not the known layout`); the window draws plain shapes. Logged once. |
| `WishFinder: a game text table ...; the welcome window's pictures go without names` | A text table the pictures name things from could not be read; the rows show no names. Logged once. |
| `WishFinder: lang_<code>.txt: ...` | The game language's text file is missing (English is used), cannot be read, or lacks a welcome window line (the window stays closed). Logged once. |
| `WishFinder: Could not write wishfinder.ini` | A save failed. It retries once a second. |
| `WishFinder page: A refused on KEY: game row yes/no, status 0x..., warnings 0x...; ...` | A on a smithy Wishlist row played the deny tone. "game row no": the game built no row for it; for an upgrade the end says why (no copy of the source in the box, or the game's rows from it hold no such target). "yes": the game's status (4 money, 8 materials, 0x400 scraps won't fit) or warnings refused it. |

No other WishFinder line should appear in normal play: the per-visit and per-press lines of the test builds are gone.
