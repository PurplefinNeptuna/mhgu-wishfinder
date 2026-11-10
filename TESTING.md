# Testing Wishlist r39

Run on Eden or Ryubing with `key-quest-markers` r20 and
`wishlist` r39 installed. Send the emulator's log afterwards
(`~/.local/share/eden/log/eden_log.txt` on Eden), and your own words on what you saw.
The KatSmithy steps run on MHGURecomp, the install that uses KatSmithy; its log is
`recomplog.txt` beside the executable.

## Ready popups and the pickup jingle

New in r37; r38 shows the popup only after loading a save and after a quest. The log lines below show on MHGU Recomp; Eden's log leaves them out.

1. **After loading a save.** Have at least one item on your list that you can make now (white on the Hunter's
   Notes page) and one you can't. Load the save. About three seconds after the village appears, the centre
   popup should show one line per item you can make now, `Giant's Tower lv5 is ready to upgrade.` or
   `Crisis Jwl 1 is ready to craft.`, with the name and level in red and the rest in the popup's usual colour,
   after any of the game's own popups. Items you can't make yet don't appear. Expect the log line
   `Wishlist arrival: N ready lines queued`, N matching the lines you saw.
2. **Chains.** With a weapon line queued from KatSmithy's tree (a target and the levels below it), only the target
   gets a line, and only when you can make the whole chain; the levels below it never do.
3. **Back from a quest.** Return to the village or hub: the same lines show again, every time. Moving between
   areas of the village or hub, or between the village and the hub, shows nothing.
4. **Diagnostic (r39).** Run this on MHGU Recomp. In a quest, gather one material your list needs and one it doesn't, one at a time, a few seconds apart, and say which you gathered first. Send `recomplog.txt`: the lines `Wishlist add item=...`, `Wishlist sound slot ...` and `Wishlist sound realtime ...` around each gather show which sound request is the pickup jingle.
5. **The pickup jingle.** In a quest, gather, mine or carve a material your list still needs more of (red on the
   materials page). Instead of the normal pickup jingle you should hear the rare one (`item_gets02`). Picking
   up something the list doesn't need, or a material you already have enough of, plays the usual jingle. Each
   pickup jingle logs `Wishlist pickup jingle kind=K needed item=I swapped=true/false`: send those lines,
   with what you picked up. Try fishing for a needed fish too; that one may not change.

## Hunter's Notes

These run anywhere, KatSmithy or not.

1. **The row.** In the village, open the menu, then Hunter's Notes. Expect seven rows, the last one "Wishlist" under
   Manual. On Wishlist the help line at the bottom left reads "View your wishlist and the materials it needs."; moving back to Manual shows Manual's line again.
2. **Entries.** Pick Wishlist. Expect the game's Item Pouch screen titled "Wishlist", your list's entries as its rows:
   decorations with their icon, no number, and their description in the box below. Weapons and armor show their own equipment icon, and in the box below their icon, rarity and description, as the Equipment Box shows them, in a quest too. Rows read `[C]` (craft, decorations too) or `[U]` (upgrade)
   before the name and the level after it (`lv3`). An entry's name is white when you can craft it now, grey when not;
   a step of a chain counts the materials of the steps before it, so a later step is grey until all of them are covered. On a weapon or armor row the box below is empty. No Yes/No and no Sort guide; the button guide at the
   bottom right shows only "(R) Material" (ZR with the game's L/R setting swapped), nothing for A or B, and the help line at the bottom left has two lines, starting "The equipment and decorations you want
   to craft.". Up/down moves, left/right turns 8-row pages (`1 / N` in the header), with the game's
   own sounds.
3. **Materials.** Press R. The title becomes "Wishlist Materials" and the rows are every material your list
   needs, its count as owned/needed (owned is pouch plus box, `22/1` is 22 owned of 1 needed), right-aligned as the game aligns counts: red when that is below what the list needs, white otherwise. The box
   below describes the selected material, and the button guide shows only "(L) Wishlist". R again does nothing; L goes back to the entries, and L there does nothing.
4. **Remove.** On the entries list, press A on an entry: a small menu like the pouch's Discard menu opens with
   one line, Remove. While it is open the L or R label leaves the button guide, and come back when it closes. A removes the entry (the list below moves up); B closes the menu and keeps it. A step that
   a chain target still needs refuses with the deny sound.
5. **Back.** B closes it with the cancel sound, back on the Wishlist row. Open it again and press (+), also with the Remove menu open: the whole menu closes and the Wishlist screen goes with it, in the village, the hub and a quest. Then open Item Pouch from the main menu:
   it must look exactly as before, its own title and your real pouch, with no Wishlist name left on an empty row.
6. **Nothing else moved.** Open each of the other six rows once (Control Type, Request Log, Hunter Info, Monster List,
   Weapon Controls, Manual). Each opens its own page as before.
7. **In a quest.** Repeat 1 to 5 from the menu during a quest. Weapon and armor names show, and no delivery window
   appears on the left.
8. **Another language.** With the Switch (emulator) system language set to French, Spanish, German, Italian or
   Chinese, the row, titles, help lines and Remove are in that language.
9. **Gunner armor.** In KatSmithy's armor page, a gunner set's cell (and its pieces) can be added like a blademaster
   one.
10. **Log.** Expect `Wishlist Hunter's Notes: rows=7 help=7` once. If help is below 7 the row stays hidden on purpose;
   send the line.

## Steps

1. **Smithy, weapons.** Forge Weapons. Without KatSmithy the button guide at the bottom right shows
   "(right stick) Toggle Wishlist" below the game's own labels and above Help, here and on Forge Armor,
   Decorations and the Upgrade Equipment list; it goes when a confirm box opens or you back out. With KatSmithy
   it shows on Decorations and the Upgrade Equipment list (weapons and armor), never on KatSmithy's own screens. Highlight an item, click the right stick.
   Expect a confirm sound. Open **Plugin UI > Wishlist**: the entry reads
   `Craft: <name> lvN`, `N` being the level the row makes (`lv1` for a new weapon), its
   materials match the screen with the real owned count, and
   the item's icon gets a pin.
2. **Upgrade and decorations.** Upgrade Equipment, pick a piece, click the right
   stick on the Level Up row: the entry reads `Upgrade: <name> lvN` for a weapon
   (the level the step reaches) and `Upgrade: <name>` for armor. A decoration reads
   `Decoration: <name>`. Craft and upgrade of the same weapon are two entries. On a decoration
   listed twice (Antidote Jwl 2), R3 on one row pins that row only, and the other row adds a second entry.
3. **Remove.** Click the right stick on a listed row. Expect a cancel sound and the
   entry gone.
4. **Quest icons.** Put Firestone on the list, through any item that needs it, and
   own fewer than it needs. Open the counter that lists it. "Fight or Uragaan!" should take
   turns once a second between an orange ticket, a red head and a teal pickaxe.
   "You're under a Rath" should take turns between a purple head (an intruder) and a
   teal pickaxe. Each icon should stay for about a second, not flicker. Each has a
   black shadow and sits where the r4 pin did.
5. **Shape and colour.** Check that a fish icon shows on a fishing-only quest and a
   gold ticket on a quest that always rewards the item. Say whether the icons read
   well at their size, and whether one overlaps the row's own quest icon.
6. **Paging.** Scroll the counter. Icons follow their quests and never stick to a
   reused row. In the smithy, the paw-shield pin stays on its item as before.
7. **Sources.** Turn "Monster: large intruder" off, then Save & apply. The purple
   head goes from "You're under a Rath", leaving the pickaxe alone without switching.
8. **Owned counts.** Get enough of one material. Reopen the counter, and its icons
   should go.
9. **Finished items.** Craft a listed weapon, armor piece, decoration and upgrade.
   Each should leave the list by itself.
10. **Restart.** The list and settings should come back, with the new setting at its
    default if your `wishlist.ini` came from r4.
11. **Together.** A row with both a Key Quest Markers badge and an icon should show
    both, and leaving and reopening the counter should be stable.

## With the smithy's own mod

My Weapon Tree and KatSmithy conflict with each other, so test one at a time.

12. **My Weapon Tree, its screens.** Install My Weapon Tree 0.50 beside it. Its weapon tree and armor
    forge should work as without Wishlist, including steering the game's list. R3 there
    does only what My Weapon Tree does.
13. **My Weapon Tree, ours.** On Upgrade Equipment for an armor piece, and on Decorations, R3 still adds
    and removes, with a pin on the row.
14. **KatSmithy, its screens.** Install KatSmithy with KatLib, and Wishlist, and open the
    Smithy. KatSmithy's weapon tree and armor forge should work as without Wishlist, with
    its owned icons, preview zoom and steering of the game's list; R3 there does only what
    KatSmithy does. Its log should show `hook[0] smithy_win main+0x6f1ae8 guard OK
    (E92D41F0 E24DD018)` and then `installed`; a `GUARD MISMATCH` line there means Wishlist
    took the site first, which it should only do once KatSmithy's own hook is there.
15. **KatSmithy, ours.** Start the game and wait a few seconds, since the smithy hook
    arrives after KatSmithy's. The upgrade screen is the game's with KatSmithy, so on
    Upgrade Equipment for a weapon, for an armor piece, and on Decorations, R3 adds and
    removes, with a pin on the row. Crafting what you added should take it off the list.
16. **KatSmithy, probe off.** In `katsmithy.ini` in the save folder, comment out the
    `hook = 0x6F1AE8 smithy_win …` line. KatSmithy should work, and Wishlist's smithy
    hook should arrive by itself, a little over three seconds after the game starts, so
    R3 works on decorations and on upgrades.

## What Wishlist reads for the KatSmithy bridge

These steps need KatSmithy with KatLib, Wishlist r18 and the bridge r9; the bridge's own
`TESTING.md` has the R3 walk over the weapon tree. Wishlist's part is that the numbers it
answers with match what you see on screen.

17. **Open the Smithy and walk the weapon tree**, then leave it. The log should end the visit with
    `Wishlist smithy node: N fills in that session`, `N` being roughly the number of updates the
    weapon list was open, and never `0 fills`.
18. **Your gear, as the game sees it.** At that same visit you should get one `Wishlist gear` line
    for the player's own parameter block. Read it against your save: `kind` is your equipped
    weapon's category minus 7, the seven `idx` values are the box copies of your seven gear slots, an
    empty slot reading `FFFF`, and `wep` is the weapon in hand: its gear word, then its level, then
    its number. Tell us if it says `unreadable`.
19. **Owned levels.** Equip a weapon whose box copies are a lower level than the weapon in hand.
    The bridge's `owned=` figure should be the higher one, the weapon you are carrying.

20. **Finished steps.** With a step of the bridge on the list, craft it in KatSmithy's tree, and upgrade a listed step on the upgrade screen. Each should leave the list, and the log should show `Wishlist finish key=` for it. Send those lines, since a craft inside KatSmithy's tree is the case no run has covered.
21. **A chain stays together.** Queue a weapon at level 4 or above from KatSmithy's tree. In
    **Plugin UI > Wishlist** the top level reads `(chain)` and every level below it reads
    `(needed for <name> lvN)` with no **Remove** button. R3 on one of those lower levels on the
    Upgrade Equipment screen should play the deny tone and leave it listed. **Remove** on the top
    level should take the whole line off. Restart the game with a chain listed: it should still
    show `(chain)`.

## What each log line means

| Line | Meaning |
| --- | --- |
| `Wishlist r39 loaded` | All sixteen hooks installed at start-up. With My Weapon Tree or KatSmithy fifteen do, and the smithy one follows once that mod's hook is at the site, a few seconds at most. Forge's default filter hides this one. |
| `Wishlist Hunter's Notes: equipment rows=N empty names=M first empty key=K` | Logged each time the entry page fills. M counts entries with no stored name whose game lookup also failed; it should stay 0, in a quest too. K is the first one's key. |
| `Wishlist Hunter's Notes: rows=N help=M` | The start menu's submenu row and help array sizes, logged once. The Wishlist row needs both at 7 or more. |
| `Wishlist: MHGU 1.4.0 code mismatch at a required function` | A signature differs. Nothing was hooked. |
| `Wishlist: quests.bin not found; quest pins are off` | The table file is missing from the package. |
| `Wishlist: quests.bin is damaged; quest pins are off` | The table is not version 2, for example an r4 file left in place. |
| `Wishlist pins hidden: native row or atlas validation failed; stage=N` | A row failed its checks. N is where, 1..8, in `Row::read`. |
| `Wishlist pins hidden: native pin allocation or initialization failed; stage=N` | Creating a pin failed. N is the step in `gui.rs`. |
| `Wishlist: My Weapon Tree found; R3 and smithy pins stay on decorations and armor upgrades` | It saw `my_weapon_tree.nro`. Forge's default filter hides this one. |
| `Wishlist: KatSmithy found; R3 and smithy pins stay on decorations and upgrades` | It saw `katsmithy.nro`, so weapon and armor crafting are left to KatSmithy and the upgrade screen stays Wishlist's. Forge's default filter hides this one. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 guard OK (E92D41F0 E24DD018)`, then `installed` | KatSmithy's own line: its smithy probe took the site, so Wishlist deferred. |
| `[KatSmithy] f=N hook[0] smithy_win main+0x6f1ae8 GUARD MISMATCH: found ... expected E92D41F0 E24DD018: NOT hooked` | KatSmithy found the site already hooked at its start-up, so its smithy window probe is missing. Wishlist should install that hook only once KatSmithy's branch is at the site, or after the 90-update wait with the probe off. |
| `Wishlist smithy hook: ...` | The late smithy hook failed; R3 and smithy pins are off, the rest works. |
| `Wishlist weaponPath v3 rows=10911 classes=14` | The smithy step table loaded: 10,911 one-step rows over 14 weapon classes. Forge's default filter hides this one. |
| `Wishlist: weaponPath.bin not found; weapon steps are off` | The file is not in the package or not readable; the bridge's step lookups then all fail. |
| `Wishlist: weaponPath.bin is the wrong version; weapon steps are off` | A file from another build is in place; nothing is read from it. |
| `Wishlist: weaponPath.bin is damaged; weapon steps are off` | The file is cut short or its rows do not add up; nothing is read from it. |
| `Wishlist smithy node: N fills in that session` | One line per visit to the Smithy: how many updates the weapon-row read ran in. Forge's default filter hides this one. |
| `Wishlist gear kind=K idx=…,…,… wep=REC/LEVEL/NUMBER` | Your equipped items as the game stores them in the player's own parameter block: `kind` is the equipped weapon's category minus 7, the seven `idx` are the box copies of the seven gear slots, `wep` is the weapon's box record word, its level and its number. Forge's default filter hides this one. |
| `Wishlist finish key=KKKKKKKK` | A craft or upgrade finished on the Smithy, and the key the game's row gave it, whether or not it was listed. The top two bits are the kind and the next six the level counted from 0. Forge's default filter hides this one. |
| `Wishlist gear: the main player's pack is unreadable` | The chain from the player singleton to that block did not resolve, so the weapon in hand counts as unowned. |
| `Wishlist arrival: N ready lines queued` | You stood in the village or hub for about three seconds, the first time after loading or after a quest; N items on your list (not chain steps) can be made now and went to the popup. Forge's default filter hides this one. |
| `Wishlist pickup jingle kind=K needed item=I swapped=B` | A pickup jingle in a quest: K is the game's kind (0 normal, 1 rare, 4 egg, 2/3/130/131 carried), I the item the pickup before it added when your list still needed it (0 for none), B whether Wishlist played the rare jingle instead. Forge's default filter hides this one. |
| `Wishlist add item=I amount=A needed=B at=T` | Diagnostic, in a quest: your hunter added A of item I; B says whether your list still needed it; T counts updates. |
| `Wishlist sound slot kind=K id=N at=T` / `Wishlist sound realtime word=W id=N at=T` | Diagnostic, in a quest: a new sound request in the game's sound controller, in its request slots (kind 2 is a jingle) or its on-demand slots. |
| `Wishlist: Could not write wishlist.ini` | A save failed. It retries once a second. |
