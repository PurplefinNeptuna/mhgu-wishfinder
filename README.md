# WishFinder

Adds items to a wishlist from the smithy, adds up the materials they need, and
pins the quests that can give you what you're short of.

## Requirements

- MHGU 1.4.0 for Nintendo Switch, on Eden, Ryujinx or MHGURecomp.
- [Fexty's Forge 1.5.1](https://github.com/Fexty12573/forge/releases/tag/v1.5.1).
- If you also use Key Quest Markers, version r20 or later. Earlier versions
  can crash the quest counter.
- If you also use MHGU Definitive Edition, version 6.1.0 or later. With earlier versions its
  quests show the wrong monsters.

Recommended:

- Purple-lib r19 or later.
- KatSmithy 8f93b or later.

## Installation

1. Close the emulator.
2. Extract the `wishfinder` ZIP.
3. Copy the whole `wishfinder` folder into your emulator's MHGU mod directory:
   - Eden: `~/.local/share/eden/load/0100770008DD8000/`
   - Ryujinx: `mods/contents/0100770008dd8000/` inside its data directory.
   - MHGURecomp: `mods/` next to the game's executable.
4. Enable `wishfinder` and launch MHGU.

## Usage

| Action | Input |
| --- | --- |
| Add or remove the highlighted item in the smithy's lists | Right stick click |
| See the list's materials in Hunter's Notes, then go back | R, then L |
| Remove an entry in Hunter's Notes | A, then **Remove** |
| Turn to the wishlist pages in the quest details | L and R |

### The wishlist

Weapons, armor, decorations and upgrades can go on the list, and each leaves it once you make it.
Each save slot has its own list.

An upgrade can also ask for points of a material type, such as Ore (High). The type gets its own row
in the materials list, and every material of that type you own adds its points. Pieces your list
already needs aren't counted again.

The smithy's menu has a **Wishlist** row where you can craft what's on the list. Hunter's Notes has
one too, in the village and during quests. Gray entries can't be crafted yet, and a red number means
you need more of that material.

A popup lists what you can craft after you load your save and after each quest. It also appears
during a quest when a pickup completes an item's materials. Picking up a material you still need
plays the rare item jingle.

### Quest icons

At the quest counter, a quest that can give a missing material gets an icon:

| Icon | Color | How the quest gives it |
| --- | --- | --- |
| Ticket | Gold | Guaranteed reward |
| Ticket | Orange | Possible reward |
| Monster part | Red | Large monster |
| Monster part | Green | Small monster |
| Monster part | Purple | Large monster that may intrude |
| Pickaxe | Teal | Gathering |
| Pickaxe | Gold | Gathering in a secret area |
| Fish | Blue | Fishing |

The rank, star, Event and Deviant rows get icons for the quests you've unlocked under them. This
includes the Apex Deviants row from MHGU Definitive Edition. Another mod's row gets its icon once
you've opened it, until you close the game.

The quest details at the counter, on the quest board and in Quest Info have extra pages after the
game's own. They list the missing materials the quest can give and how to get each one, such as
`Rajang: break Horn (90%)` or `Gathering (35%): Areas 1, 2, 6, 10`. The percentage is the chance for
each try. `(Intruder 35%)` is the chance that monster appears at your hunter rank.

Fishing percentages are without bait. A fish that only bites on one bait names it, such as
`Fishing with Goldenfish Bait (100%): Area 3`. Fish that only a Prowler with Goldenfish Catcher can
get aren't listed.

### Settings

Open **Plugin UI > WishFinder** in Forge's overlay (Insert on a keyboard), and press **Save & apply**
after a change. On Ryujinx, turn on Direct Keyboard Access in the input settings first. With
Purple-lib, every setting except the colors is also in the game's **Options > Mod Options**.

| Setting | Default | Effect |
| --- | --- | --- |
| Reward: guaranteed | On, `FFC800` | Icon and color for guaranteed rewards. The smithy's pins use this color too. |
| Reward: chance | On, `FF8020` | Icon and color for possible rewards. |
| Monster: large | On, `E84040` | Icon and color for large monsters. |
| Monster: small | On, `40C860` | Icon and color for small monsters. |
| Monster: large intruder | On, `B060FF` | Icon and color for intruders. |
| Gathering | On, `40C8D8` | Icon and color for gathering. |
| Fishing | On, `5080FF` | Icon and color for fishing. |
| Gathering: secret area | On, `FFC800` | Icon and color for secret areas. |
| Popup when an entry can be made | On | Shows the ready-to-craft popup. |
| Welcome window after loading a save | On | Shows the welcome window once per game start. |
| Wishlist pickup sound | On | Plays the rare item jingle. |
| Wishlist button | R Stick | The stick that adds and removes items. |

### INI settings

Settings and lists are saved in `wishfinder.ini` in MHGU's save folder. The settings look like this:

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
```

### Translations

WishFinder follows the game's language, and Korean works with a Korean patch. The text is in
`lang/lang_<code>.txt` in the `wishfinder` folder beside the plugin, and you can edit it. An empty
translation shows the English.

## Update and removal

Close the emulator before updating or removing the mod. To update, replace its
`wishfinder` folder with the one from the new ZIP. To remove it, disable the
package or delete its folder from the emulator's mod directory. Your lists stay
in `wishfinder.ini` until you delete that file.

## Compatibility and known issues

- The first start takes a few seconds longer while WishFinder reads the game's quest files. A small
  window shows its progress.
- Quests added by other mods get icons too. If a mod changes a quest and the icons stay the same,
  delete `wishfinder_quests.bin` in MHGU's save folder and restart.
- With umhguex, the wishlist also covers its quests, its monsters' drops, Accel Axes and Tonfas.
- WishFinder hasn't been tested on a Switch.

## Credits

- [MHGU Forge](https://github.com/Fexty12573/forge) by Fexty
- [Original Forge](https://github.com/jeffi6375/forge) by Jeffi and the Skyline Project
- [forge-rs](https://github.com/Fexty12573/forge-rs) by Fexty
- [Noto Sans CJK](https://github.com/notofonts/noto-cjk) by Adobe and Google
- Monster part names: [Kiranico](https://mhgu.kiranico.com/),
  [Twelve-eight/MHGU](https://github.com/Twelve-eight/MHGU),
  [MHGenDatabase](https://github.com/gatheringhallstudios/MHGenDatabase) and
  [MHGU Definitive Edition](https://github.com/Scrimas/MHGU-Definitive-Edition)

## License

Copyright (c) 2026 PurplefinNeptuna. WishFinder is licensed under the GNU GPL, version 3 or
later. The source code and the license text are at
https://github.com/PurplefinNeptuna/mhgu-wishfinder.
