// WishFinder example for a C++ Forge plugin.
// Copyright (c) 2026 PurplefinNeptuna, MIT license.
//
// This plugin uses every call in WishFinder's table. It does four things:
//
// - Keeps two items of its own on the player's WishFinder, tagged [EXA] in the panel (sync).
// - In the Smithy's armor list, adds or removes the piece under the cursor (smithy_entry, search,
//   protected_, add, remove, smithy_sound).
// - Adds every piece of an armor set the player doesn't have listed yet (armor_piece).
// - In the Smithy's weapon list, queues what the player still needs to reach the end of the weapon
//   under the cursor, including the weapons it is derived from, and marks the last step as a chain
//   target (smithy_node, weapon_owned, weapon_step, weapon_parent, target).
//
// It still loads and works when WishFinder isn't installed: every function checks for the table
// first. It builds like the C++ plugin template (g++ -std=c++17, no exceptions, no RTTI, no
// standard library). Copy the `wishlist` namespace into your plugin.cpp along with
// wishfinder_on_register and forge_onUpdate at the bottom, and add wishfinder_on_register to the
// symbols your plugin exports (the template's src/exports.txt, next to forge_onInit).
//
// WishFinder calls wishfinder_on_register once, on its first forge_onUpdate. Forge has run every
// plugin's forge_onInit by then, so load order doesn't matter. wishfinder.h describes each field,
// and the WishFinder book (wishfinder-book/index.html in the API kit) has the full rules and the
// key format.
#include <stdint.h>
#include "wishfinder.h"

namespace wishlist {

// WishFinder's table. It stays null when WishFinder is missing or older than r70.
const WishFinderApi *g_api = nullptr;

// The tag shown in the panel: four ASCII bytes read as a little-endian word. 0 is the player's own
// list, so a mod never uses it.
constexpr uint32_t OWNER = 'E' | 'X' << 8 | 'A' << 16;
constexpr uint32_t PLAYER = 0;

// The standard library isn't linked, so names are copied by hand.
void set_name(WishFinderEntry &entry, const char *name) {
    uint32_t i = 0;
    for (; name[i] != 0 && i < sizeof entry.name - 1; ++i) entry.name[i] = name[i];
    for (; i < sizeof entry.name; ++i) entry.name[i] = 0;
}

// ---- 1. A list of the mod's own ----------------------------------------------------------------

WishFinderEntry g_list[2];
// Set when the list changes; cleared once WishFinder accepts it.
bool g_list_changed = false;

void build_list() {
    g_list[0] = WishFinderEntry{};
    // Any key works here, as long as it's unique within this mod's list.
    g_list[0].key = 1;
    g_list[0].items[0] = 318;
    g_list[0].counts[0] = 5;
    g_list[0].items[1] = 321;
    g_list[0].counts[1] = 5;
    set_name(g_list[0], "Defender");
    g_list[1] = WishFinderEntry{};
    g_list[1].key = 2;
    g_list[1].items[0] = 323;
    g_list[1].counts[0] = 3;
    set_name(g_list[1], "Defender II");
    g_list_changed = true;
}

// sync replaces everything this mod listed before. WishFinder doesn't save these entries, so send
// them again after every start. A false answer means WishFinder couldn't queue the list this
// frame; the next update tries again.
void send_list() {
    if (g_api && g_list_changed && g_api->sync(OWNER, g_list, 2)) g_list_changed = false;
}

// ---- 2. The armor piece under the cursor -------------------------------------------------------

// Adds the piece under the Smithy's armor-list cursor to the player's list, or removes it when it's
// already there. The entry carries the Smithy's own key, so crafting the piece takes it off the
// list. smithy_entry answers false anywhere but an armor row.
void toggle_armor_piece() {
    if (!g_api) return;
    WishFinderEntry piece{};
    if (!g_api->smithy_entry(&piece)) return;
    bool listed = g_api->search(PLAYER, piece.key);
    // A piece some chain target still needs can't be removed by the player.
    if (listed && g_api->protected_(piece.key)) {
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        return;
    }
    bool ok = listed ? g_api->remove(piece.key) : g_api->add(&piece);
    g_api->smithy_sound(!ok ? WISHFINDER_SOUND_DENY : listed ? WISHFINDER_SOUND_CANCEL : WISHFINDER_SOUND_ACCEPT);
}

// ---- 3. A whole armor set ----------------------------------------------------------------------

// The five pieces of a set share one number across the armor types 1 (head) to 5 (legs). Adds each
// piece that exists and isn't listed yet. Returns how many WishFinder queued.
uint32_t add_armor_set(uint16_t set) {
    if (!g_api) return 0;
    uint32_t added = 0;
    for (uint32_t type = 1; type <= 5; ++type) {
        WishFinderEntry piece{};
        // A set without a piece of this type answers false.
        if (!g_api->armor_piece(type, set, &piece) || g_api->search(PLAYER, piece.key)) continue;
        if (g_api->add(&piece)) ++added;
    }
    return added;
}

// ---- 4. A weapon's upgrade line ----------------------------------------------------------------

// Read once per update. A row counts as settled when two reads in a row are the same, which keeps a
// mod that rewrites the list for a frame from steering a press.
WishFinderSmithyNode g_node{};
bool g_node_settled = false;

bool same_node(const WishFinderSmithyNode &a, const WishFinderSmithyNode &b) {
    return a.state == b.state && a.category == b.category && a.number == b.number && a.frame == b.frame;
}

void read_node() {
    WishFinderSmithyNode now{};
    bool ok = g_api && g_api->smithy_node(&now);
    g_node_settled = ok && same_node(now, g_node);
    g_node = ok ? now : WishFinderSmithyNode{};
}

bool is_weapon(uint32_t category) {
    return category >= 7 && category <= 21 && category != 12;
}

// The weapon tables count levels from 1. A line ends at the first level with no step.
constexpr uint8_t MAX_LEVEL = 15;
uint8_t top_level(uint32_t category, uint16_t number) {
    uint8_t level = 0;
    WishFinderEntry step{};
    while (level < MAX_LEVEL && g_api->weapon_step(category, number, level + 1, &step)) ++level;
    return level;
}

// Steps to queue, oldest first. The player's list holds 64 items, so more can't be queued anyway.
WishFinderEntry g_steps[64];
uint32_t g_step_count = 0;

// Levels `from` to `to` of one weapon, both counted from 1.
struct Span {
    uint32_t category;
    uint16_t number;
    uint8_t from, to;
};

// Collects what the player still needs for the weapon on the settled row, by the shortest route: its
// own levels above the one they own, starting at the highest of them the Forge list makes directly
// (a step keyed as a craft, kind 0) when there is one. With none, and nothing owned, its first level
// is derived from another weapon, so that weapon's levels up to the one it's derived from come
// first, by the same rule. WishFinder follows derives six deep at most.
void collect_line(uint32_t category, uint16_t number) {
    Span spans[7];
    uint32_t count = 0;
    uint8_t to = top_level(category, number);
    while (count < 7 && to > 0) {
        uint8_t owned = g_api->weapon_owned(category, number);
        // A level the Forge list makes is where the line can start; levels below it are not needed.
        uint8_t forged = 0;
        WishFinderEntry step{};
        // The top two key bits are the kind: 0 when the Forge list makes this level, 1 for an upgrade.
        for (uint8_t level = to; level > owned && forged == 0; --level) {
            if (g_api->weapon_step(category, number, level, &step) && step.key >> 30 == 0) forged = level;
        }
        spans[count++] = Span{category, number, (uint8_t)(forged ? forged : owned + 1), to};
        uint32_t parent = 0;
        if (forged || owned > 0 || !g_api->weapon_parent(category, number, 1, &parent)) break;
        // (category << 16) | (number << 8) | level, ready for weapon_step and weapon_owned.
        category = parent >> 16;
        number = (parent >> 8) & 0xff;
        to = parent & 0xff;
    }
    // The oldest weapon's steps go first, so the list reads in the order the player crafts.
    g_step_count = 0;
    for (uint32_t i = count; i-- > 0;) {
        for (uint32_t level = spans[i].from; level <= spans[i].to && g_step_count < 64; ++level) {
            if (g_api->weapon_step(spans[i].category, spans[i].number, level, &g_steps[g_step_count])) ++g_step_count;
        }
    }
}

// Queues the line, or takes it off when its last step is already listed. Marking the last step as a
// chain target means the player can't remove a step in the middle by mistake, and removing the
// target later takes the whole line with it.
void toggle_weapon_line() {
    if (!g_api || !g_node_settled || !is_weapon(g_node.category) || g_node.number == 0) return;
    collect_line(g_node.category, g_node.number);
    if (g_step_count == 0) {
        // Owned up to the top already, or the tables have no steps for it.
        g_api->smithy_sound(WISHFINDER_SOUND_DENY);
        return;
    }
    const WishFinderEntry &last = g_steps[g_step_count - 1];
    if (g_api->search(PLAYER, last.key)) {
        // Another target that needs this step keeps it.
        bool removed = !g_api->protected_(last.key) && g_api->remove(last.key);
        g_api->smithy_sound(removed ? WISHFINDER_SOUND_CANCEL : WISHFINDER_SOUND_DENY);
        return;
    }
    bool all = true;
    for (uint32_t i = 0; i + 1 < g_step_count; ++i) {
        if (!g_api->search(PLAYER, g_steps[i].key) && !g_api->add(&g_steps[i])) all = false;
    }
    if (!g_api->target(&last)) all = false;
    // A false answer usually means the list is full; the deny tone tells the player.
    g_api->smithy_sound(all ? WISHFINDER_SOUND_ACCEPT : WISHFINDER_SOUND_DENY);
}

// End of namespace wishlist.
}

// ---- What the plugin exports (the template's plugin.cpp has the rest) ---------------------------

// WishFinder finds this function by name in your plugin's symbol table and calls it once.
extern "C" void wishfinder_on_register(const WishFinderApi *api) {
    if (api && api->version >= WISHFINDER_API_VERSION) wishlist::g_api = api;
}

extern "C" void forge_onUpdate(float) {
    if (!wishlist::g_api) return;
    if (!wishlist::g_list[0].key) wishlist::build_list();
    wishlist::send_list();
    wishlist::read_node();
    // Bind these to buttons of your own (forge_input_isPressed in forge/input.h) while the player is
    // in the Smithy:
    //   wishlist::toggle_armor_piece();
    //   wishlist::add_armor_set(1);
    //   wishlist::toggle_weapon_line();
}
