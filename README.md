# WishFinder

Adds items to a wishlist from the smithy, adds up the materials they need, and
pins the quests that can give you what you're short of.

## Requirements

- MHGU 1.4.0 for Nintendo Switch.
- [Fexty's Forge 1.5.1](https://github.com/Fexty12573/forge/releases/tag/v1.5.1).
- If you also use Key Quest Markers, version r20 or later. Earlier versions
  can crash the quest counter when both mods add to the same quest row.

Recommended:

- Purple-lib r19 or later.
- KatSmithy 8f93b or later.

With Free Transmog 1.7.3 installed, the smithy menu's Wishlist row is the one below Free Transmog's.
With the Frontier Style weapon mods (`mhgu-sdk.nro`) installed, the Wishlist row is the smithy menu's last row.

## Installation

1. Close the emulator.
2. Extract `wishfinder-r162.zip`.
3. Copy the whole `wishfinder` folder into your emulator's MHGU mod directory:
   - Eden: `~/.local/share/eden/load/0100770008DD8000/`
   - Ryujinx: `mods/contents/0100770008dd8000/` inside its data directory.
4. Enable `wishfinder` and launch MHGU.

## Usage

The first time you arrive in the village or hub after loading a save, a welcome window walks you
through the mod in four pages. Its pictures are imitations of the game's own screens: WishFinder draws them
from your game's textures and names, in your game's language, while the window is open. Turn pages with the D-pad or L and R, move between **Never show this window again**
and **Close Menu** with up and down, and press A. B closes it too. The game ignores your buttons while
it is open. It comes back at the next game start unless you tick **Never show this window again**. To see it again
after that, tick **Welcome window after loading a save** in **Plugin UI > WishFinder** and press
**Save & apply**.

Highlight a weapon, armor piece, decoration or upgrade in the smithy's list and
click the right stick. A sound confirms it, and a pin appears on the item's icon
in the smithy's lists. Clicking the same row again takes it off the list. An item
leaves the list by itself once you craft it.

| Action | Input |
| --- | --- |
| Add or remove the highlighted item | Right stick click, or left stick click when **Wishlist button** is L Stick |

The game's button guide at the bottom right shows that stick as "Toggle Wishlist" on those
screens.

To use the left stick instead, choose **L Stick** for **Wishlist button** in **Plugin UI > WishFinder**
and press **Save & apply**.

When you open the quest counter, in the Village or the Hub, quests that can give
a material you're short of get an icon at the top left of their row. You
count as short when your pouch and box together hold less than the list needs in
total. The rank of the quest decides which rewards, carves and gathering spots
count, so a low rank quest isn't pinned for a high rank material.

The icon's shape says how the quest gives the material, and its colour how sure it is:

| Icon | Colour | The quest can give it through |
| --- | --- | --- |
| Ticket | Gold | A reward you always get for slaying the target |
| Ticket | Orange | Any other reward, including repel and subquest rewards |
| Monster part | Red | Carving, breaking or capturing a large monster that is part of the quest |
| Monster part | Green | Carving a small monster |
| Monster part | Purple | Carving, breaking or capturing a large monster that only sometimes intrudes |
| Pickaxe | Teal | Gathering |
| Fish | Blue | Fishing |
| Pickaxe | Gold | Gathering that only the map's secret area gives, on a quest that can start you there |

A quest can only start you in a secret area when it picks your starting area at random. Every low
rank quest starts at camp, so low rank quests never show the gold pickaxe.

Each icon shows the surest colour of its kind. A quest that can give the material
more than one way switches between those icons once a second.

The rank rows (Low, High, G Rank, Special Permit, Hunt of the Day) and the star and Event rows
before the quest list get the same icons, so you can tell where to look. A row is marked when a
quest you can take under it can give a material you're short of. Quests you haven't unlocked yet,
such as the next part of a chain you haven't started, don't count, and neither do locked ranks.
These rows show every kind of icon their quests have, one after another, not only the surest one.
MHGU Definitive Edition 5.0.0 adds an Apex Deviants row at the Hub counter, and it gets icons for
the Apex Deviant quests under it.

The quest details on the left of the quest counter, and on the quest board where you join another
hunter's quest, have more pages after the game's own. Turn to them with L and R (Q and E on PC). They
list each material you're short of that the quest can give, with how many you own and need and how
you get it, such as `Rajang Hardhorn 0/2 - Reward (12%)`. The sources read Reward (100%) for a
reward you always get, Reward (N%) for one you might get, Monster (Large), Monster (Small),
Monster (Intruder), Gathering, Gathering (Secret) and Fishing. The percent is the chance of each
draw of that reward, and a quest usually draws several rewards, so your chance of getting it at least
once is higher. A material the quest gives in more than one way gets a line for each way, surest
first, and sources you turned off for the icons are left out here too. A reward you always get shows
only as Reward (100%). Eleven lines fit on a page, and a longer list takes more pages. A quest that
gives nothing you need shows one page saying so.

Quest Info in the start menu gets the same pages after its own, twelve lines a page, for the quest
you accepted or, during a quest, the one you're on.

When you load your save and each time you come back from a quest, a popup lists every item on your
list that you can craft or upgrade now, such as "**Giant's Tower lv5** is ready to craft." An upgrade is named by the level it reaches,
so this line means you can upgrade to Giant's Tower lv5. One popup holds up to six items. A weapon
line queued as a chain shows only its last level, once you can make the whole line. In a quest, the popup
also appears as soon as something you pick up completes the materials for an item, and that item shows
again in the popup after the quest. To turn the popup
off, untick **Popup when an entry can be made** in **Plugin UI > WishFinder** and press **Save & apply**.

When you pick up a material your list still needs, the rare item jingle plays instead of the usual
one, so you can tell by ear. It also plays when your pouch is full and the game offers to swap an
item out for it. To keep the usual jingle, untick **Wishlist pickup sound** in
**Plugin UI > WishFinder** and press **Save & apply**.

The menu's Hunter's Notes has a Wishlist row under Manual, in the village and during
quests. It opens a screen like the Item Pouch with your list's entries, white when you
can craft one now and grey when you can't yet. Press R
to see every material the list needs as owned/needed (`22/1`: you own 22, the list needs 1): red means you
have fewer than the list needs, and L takes you back to the entries. The button guide at the bottom right
shows the button for the other list. Press A on an entry and choose Remove to take it off the list. For an
entry in an upgrade chain the choice reads Remove chain and takes the whole chain off.
B closes it.

### Settings

Open **Plugin UI > WishFinder** in Forge's overlay. It lists your items, with a
**Remove** button for each, and every material as owned / needed.

Forge opens its overlay with the Insert key on a keyboard; `[menu] key` in Forge's
`config.ini` changes the key. On Ryujinx, turn on Direct Keyboard Access in the input
settings first. On MHGU Recomp, press Insert or choose **Open the Forge menu** on the
Mods tab of its settings menu (F1, or Plus and Minus on a controller).

Each item shows whether it is a craft or an upgrade, the level a weapon step
reaches, or that it is a decoration. Some weapon levels can be crafted or upgraded,
such as Bone Bludgeon 1 or Super Nova 5; the list keeps one of the two, the way
you picked it.

A weapon line another mod queues is a chain. It takes the shortest way:
a line to Super Nova 7 starts by crafting Super Nova 5. Its last
level shows `(chain)`, and the levels below it show `(needed for ...)` with no
**Remove** button. Those stay until you make them or take the chain's last level
off, which removes the levels below it too, except any you had listed on your own
before. The wishlist button on the upgrade screen can't remove them either.

| Setting | Default | Effect |
| --- | --- | --- |
| Reward: guaranteed | On, `FFC800` | Icons for rewards you always get, and their colour. The smithy's pins use this colour too. |
| Reward: chance | On, `FF8020` | Icons for other rewards, and their colour. |
| Monster: large | On, `E84040` | Icons for carves and breaks of the quest's large monsters, and their colour. |
| Monster: small | On, `40C860` | Icons for small monster carves, and their colour. |
| Monster: large intruder | On, `B060FF` | Icons for carves of large monsters that may intrude, and their colour. |
| Gathering | On, `40C8D8` | Icons for gathering, and their colour. |
| Fishing | On, `5080FF` | Icons for fishing, and their colour. |
| Gathering: secret area | On, `FFC800` | Icons for gathering only in a secret area, and their colour. |
| Popup when an entry can be made | On | The ready-to-craft popup after loading a save, after quests, and in a quest when a pickup completes an item. |
| Welcome window after loading a save | On | The welcome window at the first arrival after each game start. |
| Wishlist pickup sound | On | The rare item jingle when you pick up a material the list still needs. |
| Wishlist button | R Stick | The stick you click in the smithy's lists to add or remove an item. |

Turning a source off lets the quest fall through to the next source of the same
icon, or drops that icon if it has none. Edits stay pending until you press **Save & apply**. **Reset
defaults** fills in the defaults, and Save & apply then uses them.

### INI settings

The settings and your lists are saved in `wishfinder.ini` in MHGU's save folder. Each of the
game's three save slots has its own list, under `[Hunter 1]`, `[Hunter 2]` and `[Hunter 3]`,
and all three share the settings. A list saves itself when it changes.

```ini
[Sources]
guaranteed = on FFC800
reward = on FF8020
large_monster = on E84040
small_monster = on 40C860
large_monster_chance = on B060FF
gathering = on 40C8D8
fishing = on 5080FF
secret_gathering = on FFC800
[Popup]
notify = on
[Welcome]
show = on
[Pickup]
jingle = on
[Smithy]
stick = right
[Hunter 1]
entry = 0007003B 1300:5 1303:2 1305:4 537:5 | Giant's Tower
entry = 40070008 318:5 320:2 321:5 0:0 | Defender
[Hunter 2]
[Hunter 3]
```

The first key is a craft (kind `0`) at level 1 (`00` means the row's level 0, which the
Smithy shows as 1), of equipment type `07` and number `003B`; the second is an upgrade
step (kind `4` is kind 1 in the top two bits) reaching level 1 of number `0008` of type
`07`, and the panel shows it as `Upgrade: Defender lv1`. Unused material slots read `0:0`.

A missing or damaged file uses defaults, and any setting the file lacks gets its default.

## Update and removal

Close the emulator before updating or removing the mod. To update, replace its
`wishfinder` folder with the one from the new ZIP. To remove it, disable the
package or delete its folder from the emulator's mod directory. Your lists stay
in `wishfinder.ini` until you delete that file. If you update from r149 or earlier, each of
your three save slots starts with a copy of the list you had. `wishfinder_quests.bin` beside it
holds only the quest data WishFinder read, so you can delete it at any time.

## Compatibility and known issues

The quest icons come from the game's own quest, monster and map files, including
any mod's copies of them. WishFinder reads those files the first time the game starts
with it, which takes a few seconds. A small window at the bottom left shows how far it has
got, and quest icons show once it's done. It saves the
result as `wishfinder_quests.bin` in MHGU's save folder and uses it at later starts.
When you add, remove or update a mod that changes those files, WishFinder reads them
again on its own, so quests a mod adds get icons too. A mod that edits a quest file without changing its size isn't noticed: delete
`wishfinder_quests.bin` and WishFinder reads the files again at the next start.

The icons come from the game's own item icons, which are the same in every
language's files. Other languages are untested in play. For Chinese and Korean the welcome window uses the three
Noto Sans CJK font files in the `wishfinder` folder beside the plugin.

WishFinder shows Korean when the game's English text has been replaced with Korean: it looks at that text once per
launch and switches to Korean when it finds Korean in it.

### Text and translations

Every word WishFinder shows in the game is in `wishfinder/lang/lang_<code>.txt` beside the plugin, one file
per game language (`eng`, `fre`, `spa`, `ger`, `ita`, `chT`, `chS`), plus `kor` for Korean. Each entry
holds the English and its
translation:

```ini
[smithy.toggle]
eng = Toggle Wishlist
fre = Souhait oui/non
```

Edit the translated line to change what the game shows; leave it empty to show the English. `\n` starts a new
line. The Chinese and Korean font files hold only the characters WishFinder's own text and the welcome window's
example names use, so a new character shows as a box in the welcome window until a WishFinder release adds it.

Other mods can add items to the list. An item a mod adds for you, as if you had
pressed the right stick, joins your own list. A mod can also keep its own items on the
list; those show in **Plugin UI > WishFinder** with the mod's tag, change only through
that mod, and aren't saved.

Native Switch compatibility is unconfirmed.

## Credits

- [MHGU Forge](https://github.com/Fexty12573/forge) by Fexty
- [Original Forge](https://github.com/jeffi6375/forge) by Jeffi and the Skyline Project
- [forge-rs](https://github.com/Fexty12573/forge-rs) by Fexty
- [Noto Sans CJK](https://github.com/notofonts/noto-cjk) by Adobe and Google, SIL Open Font License 1.1,
  cut down to the characters the welcome window uses
