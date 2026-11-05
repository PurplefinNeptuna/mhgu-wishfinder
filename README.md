# Wishlist

Adds items to a wishlist from the smithy, adds up the materials they need, and
pins the quests that can give you what you're short of.

## Requirements

- MHGU 1.4.0 for Nintendo Switch.
- [Fexty's Forge 1.5.1](https://github.com/Fexty12573/forge/releases/tag/v1.5.1).
- If you also use Key Quest Markers, version r20 or later. Earlier versions
  can crash the quest counter when both mods add to the same quest row.

## Installation

1. Close the emulator.
2. Extract `wishlist-r2-candidate.zip`.
3. Copy the whole `wishlist` folder into your emulator's MHGU mod directory:
   - Eden: `~/.local/share/eden/load/0100770008DD8000/`
   - Ryujinx: `mods/contents/0100770008dd8000/` inside its data directory.
4. Enable `wishlist` and launch MHGU.

## Usage

Highlight a weapon, armor piece, decoration or upgrade in the smithy's list and
click the right stick. A sound confirms it, and a pin appears on the item's icon
in the smithy's lists. Clicking the same row again takes it off the list. An item
leaves the list by itself once you craft it.

| Action | Input |
| --- | --- |
| Add or remove the highlighted item | Right stick click |

When you open the quest counter, in the Village or the Hub, quests that can give
a material you're short of get a coloured pin at the top left of their row. You
count as short when your pouch and box together hold less than the list needs in
total. The rank of the quest decides which rewards, carves and gathering spots
count, so a low rank quest isn't pinned for a high rank material.

A quest gets one pin, in the colour of the best way it can give you the material:

| Pin colour | The quest can give it through |
| --- | --- |
| Gold | A reward you always get for slaying the target |
| Orange | Any other reward, including repel and subquest rewards |
| Red | Carving or breaking a large monster |
| Green | Carving a small monster |
| Teal | Gathering |
| Blue | Fishing |

### Settings

Open **Plugin UI > Wishlist** in Forge's overlay. It lists your items, with a
**Remove** button for each, and every material as owned / needed.

| Setting | Default | Effect |
| --- | --- | --- |
| Guaranteed reward | On, `FFC800` | Pins for rewards you always get, and their colour. The smithy's pins use this colour too. |
| Possible reward | On, `FF8020` | Pins for other rewards, and their colour. |
| Large monster | On, `E84040` | Pins for large monster carves and breaks, and their colour. |
| Small monster | On, `40C860` | Pins for small monster carves, and their colour. |
| Gathering | On, `40C8D8` | Pins for gathering, and their colour. |
| Fishing | On, `5080FF` | Pins for fishing, and their colour. |

Turning a source off lets the quest fall through to its next source, or shows no
pin if it has none. Edits stay pending until you press **Save & apply**. **Reset
defaults** fills in the defaults, and Save & apply then uses them.

**Pin X (test)** and **Pin Y (test)** move the quest pin on its row for the current
session, and **Smithy pin X (test)** and **Smithy pin Y (test)** do the same in the
smithy.

### INI settings

The list and settings are saved in `wishlist.ini` in MHGU's save folder, so every
hunter on that save shares one list. The list saves itself when it changes.

```ini
[Sources]
guaranteed = on FFC800
reward = on FF8020
large_monster = on E84040
small_monster = on 40C860
gathering = on 40C8D8
fishing = on 5080FF
[Wishlist]
entry = 0107003B 1300:5 1303:2 1305:4 537:5 | Giant's Tower
```

A missing or damaged file uses defaults.

## Update and removal

Close the emulator before updating or removing the mod. To update, replace its
`wishlist` folder with the one from the new ZIP. To remove it, disable the
package or delete its folder from the emulator's mod directory. Your list stays
in `wishlist.ini` until you delete that file.

## Compatibility and known issues

Quest data comes from the unmodified game. Mods that change quests, monster
drops or gathering won't change which quests get a pin.

The pin's art is checked against the English game. Other languages are untested.

Native Switch compatibility is unconfirmed.

## Credits

- [MHGU Forge](https://github.com/Fexty12573/forge) by Fexty
- [Original Forge](https://github.com/jeffi6375/forge) by Jeffi and the Skyline Project
- [forge-rs](https://github.com/Fexty12573/forge-rs) by Fexty
