//! The Plugin UI panel and the build progress overlay.
use super::*;

pub(super) struct Tree;
impl Drop for Tree {
    fn drop(&mut self) {
        forge::imgui::tree_pop();
    }
}
pub(super) fn rgb(value: u32) -> [f32; 3] {
    [(value >> 16) as f32 / 255.0, ((value >> 8) & 255) as f32 / 255.0, (value & 255) as f32 / 255.0]
}
pub(super) fn packed(value: [f32; 3]) -> Option<u32> {
    if value.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let c = value.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
    Some((c[0] << 16) | (c[1] << 8) | c[2])
}
pub(super) const SOURCE_LABELS: [(&CStr, &CStr); SOURCES] = [
    (c"Reward: guaranteed##wl-on0", c"##wl-color0"),
    (c"Reward: chance##wl-on1", c"##wl-color1"),
    (c"Monster: large##wl-on2", c"##wl-color2"),
    (c"Monster: small##wl-on3", c"##wl-color3"),
    (c"Monster: large intruder##wl-on4", c"##wl-color4"),
    (c"Gathering##wl-on5", c"##wl-color5"),
    (c"Fishing##wl-on6", c"##wl-color6"),
    (c"Gathering: secret area##wl-on7", c"##wl-color7"),
];
pub(super) fn kind_label(key: u32) -> &'static str {
    match (key >> 30) as u8 {
        KIND_UPGRADE => "Upgrade",
        KIND_DECORATION => "Decoration",
        KIND_KINSECT => "Kinsect",
        _ => "Craft",
    }
}
/// The level a weapon key names, as the Smithy shows it (the key holds the row byte, which counts
/// from 0, so row 0 is lv1). Armor row levels are unverified and decoration keys hold none, so only
/// weapon-category keys get a level in the panel line.
pub(super) fn level_label(key: u32) -> String {
    let (kind, level, category) = ((key >> 30) as u8, (key >> 24) & 0x3f, (key >> 16) & 0xff);
    if matches!(kind, KIND_UPGRADE | KIND_CRAFT) && weapon_category(category) || kind == KIND_KINSECT {
        format!(" lv{}", level + 1)
    } else {
        String::new()
    }
}
/// Forge's free-render pass, every frame on the render thread: while the quest table builds, a small
/// window at the bottom left with the files read so far, and nothing otherwise. It reads only the
/// two progress atomics and mints no ImGui object (no font, texture or context call), so MHGU
/// Recomp's shared mirror pool keeps its size; the viewport it reads is one reused mirror.
pub fn progress() {
    use forge::{
        imgui as ui,
        sys::imgui::{ImGuiCond, ImGuiWindowFlags as W, ImVec2, igGetMainViewport},
    };
    let total = native::BUILD_TOTAL.load(Ordering::Acquire);
    if total == 0 {
        return;
    }
    let done = native::BUILD_DONE.load(Ordering::Relaxed).min(total);
    // SAFETY: the current ImGui context is Forge's; the viewport lives for the whole frame.
    let Some(viewport) = (unsafe { igGetMainViewport().as_ref() }) else { return };
    const MARGIN: f32 = 16.0;
    let corner = ImVec2 { x: viewport.WorkPos.x + MARGIN, y: viewport.WorkPos.y + viewport.WorkSize.y - MARGIN };
    ui::set_next_window_pos(corner, ImGuiCond::Always, ImVec2 { x: 0.0, y: 1.0 });
    ui::set_next_window_bg_alpha(0.75);
    let flags =
        W::NoDecoration | W::NoInputs | W::AlwaysAutoResize | W::NoSavedSettings | W::NoFocusOnAppearing | W::NoNav;
    if ui::begin(c"##wishfinder-quest-table", None, flags) {
        ui::text(&format!("WishFinder is reading the game's files ({done} of {total})"));
        // -FLT_MIN fills the content width, so the bar ends where the text line does and both sides keep
        // the window's own padding.
        ui::progress_bar(done as f32 / total as f32, ImVec2 { x: -f32::MIN_POSITIVE, y: 0.0 }, None);
    }
    ui::end();
}
/// Invoked inside Forge's Plugin UI. The paired guard preserves TreePop on every
/// opened path; closing this tree never disables capture or pins.
pub fn panel() {
    use forge::{
        imgui as ui,
        sys::imgui::{ImGuiColorEditFlags as Flags, ImVec2},
    };
    if !ui::tree_node(c"WishFinder###wishfinder") {
        return;
    }
    let _tree = Tree;
    with_state(|state| {
        let mut removed = None;
        let chains = chains();
        ui::text(&format!("WishFinder ({})", state.store.own().count()));
        for (i, entry) in state.store.entries.iter().enumerate() {
            let mut what = format!("{}: {}{}", kind_label(entry.key), entry.name_str(), level_label(entry.key));
            if entry.owner == OWN && state.store.targets.contains(&entry.key) {
                what.push_str(" (chain)");
            }
            if entry.owner != OWN {
                // Another mod's entry: it changes only through that mod.
                let mut tag = [0; 4];
                ui::text(&format!("[{}] {what}", wishfinder_core::api::owner_label(entry.owner, &mut tag)));
                continue;
            }
            // A step its chain target still needs has no Remove: it goes with the target.
            if let Some(&(_, target)) = state.needed.iter().find(|(key, _)| *key == entry.key) {
                let name = state.store.own().find(|e| e.key == target).map_or("", |e| e.name_str());
                ui::text(&format!("{what} (needed for {name}{})", level_label(target)));
                continue;
            }
            ui::push_id(ui::Id::Int(i as u32));
            if ui::button(c"Remove##wl-remove", ImVec2::new(0.0, 0.0)) {
                removed = Some(entry.key);
            }
            ui::pop_id();
            ui::same_line(0.0, -1.0);
            ui::text(&what);
        }
        if let Some(key) = removed {
            state.store.withdraw(&chains, key);
            state.dirty = true;
            publish_list(state);
            state.retry = 0.0;
            state.list_changed = true;
        }
        ui::separator();
        ui::text("Materials (owned / needed)");
        for (i, need) in state.needs.iter().enumerate() {
            let name = state.names.iter().find(|(item, _)| *item == need.item).map_or("...", |(_, name)| name.as_str());
            let owned =
                native::NEEDS.get().get(i).map_or(native::OWNED_UNKNOWN, |row| row.owned.load(Ordering::Relaxed));
            if owned == native::OWNED_UNKNOWN {
                ui::text(&format!("{name}: ? / {}", need.count));
            } else {
                ui::text(&format!("{name}: {owned} / {}", need.count));
            }
        }
        ui::separator();
        ui::text("Quest pins");
        let mut draft = state.draft;
        let mut changed = false;
        for (i, (toggle, color)) in SOURCE_LABELS.iter().enumerate() {
            let mut on = draft.enabled & (1 << i) != 0;
            let mut components = rgb(draft.colors[i]);
            if ui::color_edit3(color, &mut components, Flags::DisplayHex | Flags::Uint8 | Flags::NoInputs)
                && let Some(value) = packed(components)
            {
                draft.colors[i] = value;
                changed = true;
            }
            ui::same_line(0.0, -1.0);
            if ui::checkbox(toggle, &mut on) {
                draft.enabled = (draft.enabled & !(1 << i)) | u32::from(on) << i;
                changed = true;
            }
        }
        ui::separator();
        if ui::checkbox(c"Popup when an entry can be made##wl-popup", &mut draft.popup) {
            changed = true;
        }
        if ui::checkbox(c"Welcome window after loading a save##wl-welcome", &mut draft.welcome) {
            changed = true;
        }
        if ui::checkbox(c"Wishlist pickup sound##wl-jingle", &mut draft.jingle) {
            changed = true;
        }
        ui::text("Wishlist button:");
        ui::same_line(0.0, -1.0);
        if ui::radio_button(c"R Stick##wl-stick-r", !draft.left_stick) {
            draft.left_stick = false;
            changed = true;
        }
        ui::same_line(0.0, -1.0);
        if ui::radio_button(c"L Stick##wl-stick-l", draft.left_stick) {
            draft.left_stick = true;
            changed = true;
        }
        if ui::button(c"Reset defaults##wl-reset", ImVec2::new(0.0, 0.0)) {
            draft = Settings::DEFAULT;
            changed = true;
        }
        if changed {
            state.draft = draft;
            state.feedback = "Pending changes; Save & apply to use them";
        }
        if ui::button(c"Save & apply##wl-save", ImVec2::new(0.0, 0.0)) {
            state.applied = state.draft;
            publish_settings(&state.applied);
            native::GENERATION.fetch_add(1, Ordering::AcqRel);
            state.dirty = true;
            state.feedback = "Applied; saved to wishfinder.ini";
        }
        if !state.feedback.is_empty() {
            ui::text(state.feedback);
        }
    });
}
