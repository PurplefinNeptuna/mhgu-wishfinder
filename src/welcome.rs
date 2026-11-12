//! The welcome window: four pages drawn in Forge's free-render pass, once per launch at the first
//! arrival after loading a save (`native::notices_update` opens it). Render thread only: it reads
//! Forge's own controller state (`forge::input`, read from `nn::hid`, not from the game) and the
//! atomics in `native`, and never game memory. While it is open, `native::clear_pads` keeps the
//! game from reading the same buttons. The layout is the mockup's, in 1920x1080 units scaled to
//! the display; the legend's icons are shapes in each source's colour, so no art ships.
use crate::native;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};
use forge::{
    imgui::{DrawList, ImFont, get_io},
    input::{Button, Input},
    sys::imgui::{
        ImDrawFlags, ImDrawList_AddText_FontPtr, ImGuiBackendFlags, ImTextureData, ImTextureData_Create,
        ImTextureData_GetPixels, ImTextureData_GetTexRef, ImTextureData_ImTextureData, ImTextureData_destroy,
        ImTextureFormat, igRegisterUserTexture, igUnregisterUserTexture, ImFont as RawFont, ImFontConfig_ImFontConfig, ImFontConfig_destroy,
        ImFontFlags, ImFont_CalcTextSizeA, ImGuiContext, ImGuiContextHook, ImGuiContextHookType, ImVec2,
        igAddContextHook, igGetCurrentContext,
    },
};
use wishfinder_core::{icons, wrap::wrap};

/// The window's words in the game's language, in `native::language` order. The menu names are the
/// game's own (`StartMenuMsg`: Hunter's Notes, Manual); the rest are WishFinder's translations, in the
/// terms of `native::WORDS`.
struct Words {
    titles: [&'static str; 4],
    hello: &'static str,
    thanks: &'static str,
    intro: &'static str,
    steps: [&'static str; 3],
    smithy: [&'static str; 3],
    list: [&'static str; 3],
    quests: &'static str,
    /// In `LEGEND` order.
    legend: [&'static str; 8],
    popup: &'static str,
    never: &'static str,
    close: &'static str,
}
const WORDS: [Words; 7] = [
    Words {
        titles: ["Welcome to WishFinder", "Add Gear in the Smithy", "Check Your Wishlist", "Find the Quests"],
        hello: "Welcome, Hunter!",
        thanks: "Thank you for installing WishFinder!",
        intro: "Put the gear you want on a wishlist. WishFinder adds up the materials and marks the quests that can give you what you're short of.",
        steps: ["Pick gear in the smithy", "Check your Wishlist", "Hunt the marked quests"],
        smithy: [
            "Highlight a weapon, armor piece, decoration or upgrade in the smithy's list.",
            "Click the right stick (Toggle Wishlist). You hear a sound, and a pin appears on the item's icon.",
            "Click it again to take the item off. Once you craft an item, it leaves the list by itself.",
        ],
        list: [
            "Open the menu and choose Hunter's Notes, then Wishlist, below Manual.",
            "White entries can be crafted now, grey ones not yet. Press A on one and choose Remove to take it off.",
            "Press R for the materials as owned/needed. A red number means you're short. L goes back.",
        ],
        quests: "At the quest counter, a quest that can give you a material you're short of gets an icon. The rank, star and Event rows get one too, so you know where to look. The icon shows how:",
        legend: [
            "Reward you always get",
            "Chance reward",
            "Large monster carves and breaks",
            "Small monster carves",
            "Carves from a possible intruder",
            "Gathering",
            "Gathering only in the secret area",
            "Fishing",
        ],
        popup: "After you load your save and after each quest, a popup lists what's ready to craft.",
        never: "Never show again",
        close: "Close Menu",
    },
    Words {
        titles: ["Bienvenue dans WishFinder", "Ajouter de l'équipement à la forge", "Consulter la liste de souhaits", "Trouver les quêtes"],
        hello: "Bienvenue, chasseur !",
        thanks: "Merci d'avoir installé WishFinder !",
        intro: "Ajoutez l'équipement que vous voulez à une liste de souhaits. WishFinder additionne les matériaux et signale les quêtes qui peuvent vous donner ce qui vous manque.",
        steps: ["Choisir l'équipement à la forge", "Consulter la liste de souhaits", "Faire les quêtes signalées"],
        smithy: [
            "Sélectionnez une arme, une pièce d'armure, un joyau ou une amélioration dans la liste de la forge.",
            "Cliquez sur le stick droit (Souhait oui/non). Un son retentit et une épingle apparaît sur l'icône de l'objet.",
            "Cliquez de nouveau pour le retirer. Une fois l'objet fabriqué, il quitte la liste de lui-même.",
        ],
        list: [
            "Ouvrez le menu, puis Compendium > Liste de souhaits, sous Mode d'emploi.",
            "Les entrées blanches sont fabricables maintenant, les grises pas encore. Appuyez sur A sur une entrée et choisissez Retirer pour l'enlever.",
            "Appuyez sur R pour voir les matériaux possédés/nécessaires. Un nombre rouge signifie qu'il en manque. L pour revenir.",
        ],
        quests: "Au comptoir des quêtes, une quête qui peut vous donner un matériau manquant reçoit une icône. Les lignes de rang, d'étoiles et d'événement en reçoivent aussi, pour savoir où chercher. L'icône indique comment :",
        legend: [
            "Récompense assurée",
            "Récompense possible",
            "Découpe et casse de grands monstres",
            "Découpe de petits monstres",
            "Découpe d'un intrus possible",
            "Cueillette",
            "Cueillette dans la zone secrète seulement",
            "Pêche",
        ],
        popup: "Après le chargement de la sauvegarde et après chaque quête, une fenêtre liste ce que vous pouvez fabriquer.",
        never: "Ne plus afficher",
        close: "Fermer le menu",
    },
    Words {
        titles: ["Bienvenido a WishFinder", "Añadir equipo en la herrería", "Consultar la lista de deseos", "Encontrar misiones"],
        hello: "¡Bienvenido, cazador!",
        thanks: "¡Gracias por instalar WishFinder!",
        intro: "Pon el equipo que quieres en una lista de deseos. WishFinder suma los materiales y marca las misiones que pueden darte lo que te falta.",
        steps: ["Elige equipo en la herrería", "Consulta tu lista de deseos", "Haz las misiones marcadas"],
        smithy: [
            "Selecciona un arma, una pieza de armadura, una joya o una mejora en la lista de la herrería.",
            "Pulsa el stick derecho (Deseo sí/no). Oirás un sonido y aparecerá una chincheta en el icono del objeto.",
            "Vuelve a pulsarlo para quitarlo. Cuando fabriques el objeto, saldrá de la lista solo.",
        ],
        list: [
            "Abre el menú y elige Notas de cazador > Lista de deseos, debajo de Manual.",
            "Las entradas blancas se pueden fabricar ya; las grises, todavía no. Pulsa A sobre una y elige Quitar para eliminarla.",
            "Pulsa R para ver los materiales como tienes/necesitas. Un número rojo indica que te faltan. L vuelve atrás.",
        ],
        quests: "En el mostrador de misiones, una misión que puede darte un material que te falta lleva un icono. Las filas de rango, estrellas y eventos también, para que sepas dónde mirar. El icono indica cómo:",
        legend: [
            "Recompensa segura",
            "Recompensa posible",
            "Despiece y roturas de monstruos grandes",
            "Despiece de monstruos pequeños",
            "Despiece de un posible intruso",
            "Recogida",
            "Recogida solo en la zona secreta",
            "Pesca",
        ],
        popup: "Al cargar la partida y tras cada misión, una ventana muestra lo que ya puedes fabricar.",
        never: "No volver a mostrar",
        close: "Cerrar menú",
    },
    Words {
        titles: ["Willkommen bei WishFinder", "Ausrüstung in der Schmiede hinzufügen", "Wunschliste ansehen", "Quests finden"],
        hello: "Willkommen, Jäger!",
        thanks: "Danke, dass du WishFinder installiert hast!",
        intro: "Setz die gewünschte Ausrüstung auf eine Wunschliste. WishFinder zählt die Materialien zusammen und markiert die Quests, die dir geben können, was dir fehlt.",
        steps: ["Ausrüstung in der Schmiede wählen", "Wunschliste ansehen", "Markierte Quests spielen"],
        smithy: [
            "Wähle in der Liste der Schmiede eine Waffe, ein Rüstungsteil, eine Dekoration oder eine Verbesserung.",
            "Drück den rechten Stick (Wunsch ja/nein). Ein Ton erklingt und auf dem Symbol erscheint eine Nadel.",
            "Drück ihn erneut, um den Eintrag zu entfernen. Sobald du ihn schmiedest, verschwindet er von selbst.",
        ],
        list: [
            "Öffne das Menü und wähle Jägernotizen > Wunschliste, unter Anleitung.",
            "Weiße Einträge kannst du jetzt schmieden, graue noch nicht. Drück A auf einem Eintrag und wähle Entfernen.",
            "Drück R für die Materialien als Besitz/Bedarf. Eine rote Zahl heißt, dass dir welche fehlen. L geht zurück.",
        ],
        quests: "Am Quest-Schalter bekommt eine Quest ein Symbol, wenn sie dir ein fehlendes Material geben kann. Auch die Rang-, Stern- und Event-Zeilen bekommen eins, damit du weißt, wo du suchen musst. Das Symbol zeigt, wie:",
        legend: [
            "Sichere Belohnung",
            "Mögliche Belohnung",
            "Schnitzen und Brechen großer Monster",
            "Schnitzen kleiner Monster",
            "Schnitzen eines möglichen Eindringlings",
            "Sammeln",
            "Sammeln nur im geheimen Gebiet",
            "Angeln",
        ],
        popup: "Nach dem Laden des Spielstands und nach jeder Quest zeigt ein Fenster, was du schmieden kannst.",
        never: "Nicht mehr anzeigen",
        close: "Menü schließen",
    },
    Words {
        titles: ["Benvenuto in WishFinder", "Aggiungi equipaggiamento alla fucina", "Consulta la lista dei desideri", "Trova le missioni"],
        hello: "Benvenuto, cacciatore!",
        thanks: "Grazie per aver installato WishFinder!",
        intro: "Metti l'equipaggiamento che vuoi in una lista dei desideri. WishFinder somma i materiali e segna le missioni che possono darti ciò che ti manca.",
        steps: ["Scegli l'equipaggiamento alla fucina", "Consulta la lista dei desideri", "Affronta le missioni segnate"],
        smithy: [
            "Seleziona un'arma, un pezzo d'armatura, una decorazione o un potenziamento nella lista della fucina.",
            "Premi la levetta destra (Desiderio sì/no). Senti un suono e sull'icona compare una puntina.",
            "Premila di nuovo per toglierlo. Quando crei l'oggetto, esce dalla lista da solo.",
        ],
        list: [
            "Apri il menu e scegli Note di caccia > Lista dei desideri, sotto Manuale.",
            "Le voci bianche si possono creare ora, quelle grigie non ancora. Premi A su una voce e scegli Rimuovi per toglierla.",
            "Premi R per vedere i materiali come posseduti/necessari. Un numero rosso indica che ne mancano. L torna indietro.",
        ],
        quests: "Al bancone delle missioni, una missione che può darti un materiale che ti manca ha un'icona. Anche le righe di grado, stelle ed eventi ne hanno una, così sai dove guardare. L'icona indica come:",
        legend: [
            "Ricompensa sicura",
            "Ricompensa possibile",
            "Intaglio e rotture di mostri grandi",
            "Intaglio di mostri piccoli",
            "Intaglio di un possibile intruso",
            "Raccolta",
            "Raccolta solo nell'area segreta",
            "Pesca",
        ],
        popup: "Dopo aver caricato il salvataggio e dopo ogni missione, una finestra elenca ciò che puoi creare.",
        never: "Non mostrare più",
        close: "Chiudi menu",
    },
    Words {
        titles: ["歡迎使用 WishFinder", "在加工屋加入裝備", "查看願望清單", "尋找任務"],
        hello: "歡迎，獵人！",
        thanks: "感謝你安裝 WishFinder！",
        intro: "把想要的裝備加入願望清單。WishFinder 會加總所需素材，並標示能取得不足素材的任務。",
        steps: ["在加工屋選擇裝備", "查看願望清單", "前往有標示的任務"],
        smithy: [
            "在加工屋的清單中選擇武器、防具、裝飾品或強化。",
            "按下右類比搖桿（切換願望清單）。會響起音效，物品圖示上出現圖釘。",
            "再按一次即可移除。製作完成後，物品會自動從清單移除。",
        ],
        list: [
            "打開選單，選擇獵人筆記 > 願望清單，位於使用說明書下方。",
            "白色項目現在就能製作，灰色則還不行。在項目上按 A 並選擇移除即可刪除。",
            "按 R 查看素材的持有/所需數量。紅色數字表示數量不足。按 L 返回。",
        ],
        quests: "在任務櫃台，能取得不足素材的任務會顯示圖示。等級、星級與活動的列也會顯示，方便你知道該往哪找。圖示代表取得方式：",
        legend: [
            "必定獲得的報酬",
            "機率獲得的報酬",
            "大型魔物的剝取與部位破壞",
            "小型魔物的剝取",
            "可能亂入的魔物的剝取",
            "採集",
            "僅在秘境的採集",
            "釣魚",
        ],
        popup: "讀取存檔後以及每次任務結束後，會有視窗列出現在可以製作的物品。",
        never: "不再顯示",
        close: "關閉選單",
    },
    Words {
        titles: ["欢迎使用 WishFinder", "在加工屋加入装备", "查看愿望清单", "寻找任务"],
        hello: "欢迎，猎人！",
        thanks: "感谢你安装 WishFinder！",
        intro: "把想要的装备加入愿望清单。WishFinder 会汇总所需素材，并标示能获得不足素材的任务。",
        steps: ["在加工屋选择装备", "查看愿望清单", "前往有标示的任务"],
        smithy: [
            "在加工屋的列表中选择武器、防具、装饰品或强化。",
            "按下右摇杆（切换愿望清单）。会响起音效，物品图标上出现图钉。",
            "再按一次即可移除。制作完成后，物品会自动从清单移除。",
        ],
        list: [
            "打开菜单，选择猎人笔记 > 愿望清单，位于使用说明书下方。",
            "白色项目现在就能制作，灰色则还不行。在项目上按 A 并选择移除即可删除。",
            "按 R 查看素材的持有/所需数量。红色数字表示数量不足。按 L 返回。",
        ],
        quests: "在任务柜台，能获得不足素材的任务会显示图标。等级、星级与活动的行也会显示，方便你知道该去哪里找。图标代表获得方式：",
        legend: [
            "必定获得的报酬",
            "概率获得的报酬",
            "大型怪物的剥取与部位破坏",
            "小型怪物的剥取",
            "可能乱入的怪物的剥取",
            "采集",
            "仅在秘境的采集",
            "钓鱼",
        ],
        popup: "读取存档后以及每次任务结束后，会有窗口列出现在可以制作的物品。",
        never: "不再显示",
        close: "关闭菜单",
    },
];

/// The legend's sources, in `quests` order, as the README lists them with secret area gathering beside
/// gathering; and the shape each one draws.
const LEGEND: [usize; 8] = [0, 1, 2, 3, 4, 5, 7, 6];
/// In `icons::ICONS` order, which is the order of the game's cells in the strip.
#[derive(Clone, Copy)]
enum Shape {
    Ticket,
    Monster,
    Pickaxe,
    Fish,
}
const SHAPES: [Shape; 8] =
    [Shape::Ticket, Shape::Ticket, Shape::Monster, Shape::Monster, Shape::Monster, Shape::Pickaxe, Shape::Fish, Shape::Pickaxe];

/// The CJK subsets beside the NRO, Traditional and Simplified, each cut by `scripts/cjk_fonts.py` to
/// the characters of their `WORDS` entry. Forge's own font (Roboto) has no CJK glyphs.
const CJK_FILES: [&str; 2] = ["cjk-hant.otf", "cjk-hans.otf"];

const PAGES: u32 = 4;
static PAGE: AtomicU32 = AtomicU32::new(0);
/// The cursor's row: false "Never show again", true "Close Menu".
static ON_CLOSE: AtomicBool = AtomicBool::new(true);
static CHECKED: AtomicBool = AtomicBool::new(false);
/// The left stick's last direction (0 none, 1 right, 2 left, 3 up, 4 down), so a push moves once.
static STICK: AtomicU32 = AtomicU32::new(0);

/// The loaded CJK fonts belong to the context they were added to. A shutdown hook advances the epoch,
/// so a context reusing a freed one's address still loads its own (the Damage Numbers pattern).
static FONTS: [AtomicPtr<RawFont>; 2] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 2];
static TRIED: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
static CONTEXT: AtomicPtr<ImGuiContext> = AtomicPtr::new(core::ptr::null_mut());
static EPOCH: AtomicU32 = AtomicU32::new(0);
static CONTEXT_EPOCH: AtomicU32 = AtomicU32::new(u32::MAX);
static FONT_WARNED: AtomicBool = AtomicBool::new(false);

unsafe extern "C" fn context_ended(_context: *mut ImGuiContext, _hook: *mut ImGuiContextHook) {
    EPOCH.fetch_add(1, Ordering::Relaxed);
}

/// The font for this language: Forge's for the Latin ones, a CJK subset for Chinese, loaded once per
/// context on first use. A missing file logs once and falls back to Forge's font.
/// Forget the fonts and the icon texture of a context that ended or was replaced (their memory went with it).
fn this_context() {
    let context = unsafe { igGetCurrentContext() };
    let epoch = EPOCH.load(Ordering::Relaxed);
    if CONTEXT.load(Ordering::Relaxed) != context || CONTEXT_EPOCH.load(Ordering::Relaxed) != epoch {
        CONTEXT.store(context, Ordering::Relaxed);
        CONTEXT_EPOCH.store(epoch, Ordering::Relaxed);
        for (font, tried) in FONTS.iter().zip(&TRIED) {
            font.store(core::ptr::null_mut(), Ordering::Relaxed);
            tried.store(false, Ordering::Relaxed);
        }
        ICON_TEXTURE.store(core::ptr::null_mut(), Ordering::Relaxed);
        // SAFETY: the hook record is copied by ImGui; the callback touches only an atomic.
        unsafe {
            let hook = ImGuiContextHook {
                HookId: 0,
                Type: ImGuiContextHookType::Shutdown,
                Owner: 0,
                Callback: Some(context_ended),
                UserData: core::ptr::null_mut(),
            };
            igAddContextHook(context, &hook);
        }
    }
}

/// The game's icons (`native::ICON_STRIP`, `ICON_CELL` texels a cell) as a texture of this context, made once the strip is read. Null
/// until then, or when the renderer cannot take textures: the legend then draws its own shapes.
static ICON_TEXTURE: AtomicPtr<ImTextureData> = AtomicPtr::new(core::ptr::null_mut());
fn icon_texture() -> *mut ImTextureData {
    let made = ICON_TEXTURE.load(Ordering::Relaxed);
    let strip = native::ICON_STRIP.load(Ordering::Acquire);
    if !made.is_null() || strip.is_null() || get_io().BackendFlags.0 & ImGuiBackendFlags::RendererHasTextures.0 == 0 {
        return made;
    }
    // SAFETY: Forge's context and allocator are current; the strip is four cells of `ICON_CELL` leaked for the process;
    // the texture is registered with this context and destroyed by its shutdown hook (Damage Numbers' pattern).
    unsafe {
        let texture = ImTextureData_ImTextureData();
        if texture.is_null() {
            return texture;
        }
        let cell = native::ICON_CELL.load(Ordering::Relaxed) as usize;
        ImTextureData_Create(texture, ImTextureFormat::RGBA32, (icons::ICONS.len() * cell) as i32, cell as i32);
        let pixels = ImTextureData_GetPixels(texture).cast::<u8>();
        if pixels.is_null() {
            ImTextureData_destroy(texture);
            return core::ptr::null_mut();
        }
        core::ptr::copy_nonoverlapping(strip, pixels, icons::ICONS.len() * cell * cell * 4);
        igRegisterUserTexture(texture);
        let hook = ImGuiContextHook {
            HookId: 0,
            Type: ImGuiContextHookType::Shutdown,
            Owner: 0,
            Callback: Some(texture_ended),
            UserData: texture.cast(),
        };
        igAddContextHook(igGetCurrentContext(), &hook);
        ICON_TEXTURE.store(texture, Ordering::Relaxed);
        texture
    }
}
unsafe extern "C" fn texture_ended(_context: *mut ImGuiContext, hook: *mut ImGuiContextHook) {
    // SAFETY: registration hands this texture to its context's shutdown exactly once.
    unsafe {
        let texture = (*hook).UserData.cast::<ImTextureData>();
        igUnregisterUserTexture(texture);
        ImTextureData_destroy(texture);
    }
}

fn font(language: usize) -> *mut RawFont {
    let current = ImFont::current().raw();
    let Some(slot) = language.checked_sub(5).filter(|&i| i < 2) else { return current };
    if !TRIED[slot].swap(true, Ordering::Relaxed) {
        let path = alloc::ffi::CString::new(alloc::format!(
            "{}:/nativeNX/plugins/wishfinder/{}",
            forge::fs::romfs::mount_point(),
            CJK_FILES[slot]
        ))
        .unwrap();
        // SAFETY: the configuration uses Forge's ImGui allocator and is destroyed after the call; the atlas
        // owns the file data. NoLoadError makes a missing file return null instead of asserting.
        unsafe {
            let cfg = ImFontConfig_ImFontConfig();
            if !cfg.is_null() {
                (*cfg).FontDataOwnedByAtlas = true;
                (*cfg).Flags |= ImFontFlags::NoLoadError;
                if let Some(loaded) = ImFont::load_with(&path, 0.0, &*cfg, None) {
                    FONTS[slot].store(loaded.raw(), Ordering::Relaxed);
                }
                ImFontConfig_destroy(cfg);
            }
        }
        if FONTS[slot].load(Ordering::Relaxed).is_null() && !FONT_WARNED.swap(true, Ordering::Relaxed) {
            log::error!("WishFinder: {} missing; the welcome window uses Forge's font", CJK_FILES[slot]);
        }
    }
    let loaded = FONTS[slot].load(Ordering::Relaxed);
    if loaded.is_null() { current } else { loaded }
}

const fn rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    a << 24 | b << 16 | g << 8 | r
}
const YELLOW: u32 = rgba(236, 200, 40, 255);
const WHITE: u32 = rgba(238, 238, 238, 255);
const GREY: u32 = rgba(150, 150, 150, 255);
const MAROON: u32 = rgba(105, 50, 55, 255);
const SEPARATOR: u32 = rgba(63, 63, 65, 255);
const GOLD: u32 = rgba(149, 123, 12, 255);
const RED: u32 = rgba(181, 36, 33, 255);
const GREEN: u32 = rgba(82, 146, 16, 255);
const BLACK: u32 = rgba(0, 0, 0, 255);
const SHADOW: u32 = rgba(0, 0, 0, 160);
const BODY: u32 = rgba(38, 24, 30, 215);
const DIM: u32 = rgba(90, 80, 60, 255);

/// The mockup's frame, in 1920x1080 units.
const X0: f32 = 360.0;
const Y0: f32 = 70.0;
const X1: f32 = 1560.0;
const Y1: f32 = 1010.0;
const BODY_Y: f32 = Y0 + 110.0;
const LX: f32 = X0 + 40.0;
const WIDTH: f32 = X1 - X0 - 80.0;
const FOOTER: f32 = Y1 - 150.0;
const CX: f32 = (X0 + X1) / 2.0;

struct Canvas {
    list: DrawList,
    /// The current context's font for this language (`font`), valid for this frame.
    font: *mut RawFont,
    /// The game's icons (`icon_texture`), or null.
    icons: *mut ImTextureData,
    scale: f32,
    left: f32,
    top: f32,
}
impl Canvas {
    fn p(&self, x: f32, y: f32) -> ImVec2 {
        ImVec2::new(self.left + x * self.scale, self.top + y * self.scale)
    }
    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: u32) {
        self.list.add_rect_filled(self.p(x0, y0), self.p(x1, y1), color, 0.0);
    }
    fn width(&self, size: f32, text: &str) -> f32 {
        // SAFETY: the font belongs to the current context; the range is the slice itself.
        let measured = unsafe {
            ImFont_CalcTextSizeA(
                self.font,
                size * self.scale,
                f32::MAX,
                0.0,
                text.as_ptr().cast(),
                text.as_ptr().add(text.len()).cast(),
                core::ptr::null_mut(),
            )
        };
        measured.x / self.scale
    }
    /// One line with the mockup's drop shadow; `align` 0 left, 0.5 centred, 1 right, `y` its top.
    fn text(&self, x: f32, y: f32, size: f32, color: u32, align: f32, text: &str) {
        let x = x - self.width(size, text) * align;
        for (dx, color) in [(2.0, SHADOW), (0.0, color)] {
            // SAFETY: the draw list and font belong to the current frame's context; the range is the slice.
            unsafe {
                ImDrawList_AddText_FontPtr(
                    self.list.raw(),
                    self.font,
                    size * self.scale,
                    self.p(x + dx, y + dx),
                    color,
                    text.as_ptr().cast(),
                    text.as_ptr().add(text.len()).cast(),
                    0.0,
                    core::ptr::null(),
                )
            };
        }
    }
    /// Wrapped lines; returns the y after the last one.
    fn paragraph(&self, x: f32, y: f32, width: f32, size: f32, color: u32, align: f32, text: &str) -> f32 {
        let mut y = y;
        for line in wrap(text, width, |part| self.width(size, part)) {
            self.text(x, y, size, color, align, line);
            y += size * 1.3;
        }
        y
    }
    fn badge(&self, x: f32, y: f32, radius: f32, number: u32) {
        let r = radius * self.scale;
        self.list.add_circle_filled(self.p(x, y), r, MAROON, 24);
        self.list.add_circle(self.p(x, y), r, YELLOW, 24, 3.0 * self.scale);
        let digit = ["1", "2", "3"][(number as usize - 1).min(2)];
        let size = radius * 1.3;
        self.text(x, y - size * 0.55, size, YELLOW, 0.5, digit);
    }
    /// A legend icon, 40 units square: the game's own art tinted as the game tints it (vertex colour times
    /// the grey texel), or a drawn shape when the art could not be read.
    fn icon(&self, shape: Shape, x: f32, y: f32, color: u32) {
        if !self.icons.is_null() {
            let (k, n) = (shape as usize as f32, icons::ICONS.len() as f32);
            // SAFETY: the texture is registered with the current context and lives until its shutdown.
            let texture = unsafe { ImTextureData_GetTexRef(self.icons) };
            self.list.add_image(texture, self.p(x, y), self.p(x + 40.0, y + 40.0), ImVec2::new(k / n, 0.0), ImVec2::new((k + 1.0) / n, 1.0), color);
            return;
        }
        let s = self.scale;
        let l = &self.list;
        let p = |dx: f32, dy: f32| self.p(x + dx, y + dy);
        match shape {
            Shape::Ticket => {
                l.add_rect_filled(p(2.0, 8.0), p(38.0, 32.0), color, 3.0 * s);
                l.add_circle_filled(p(2.0, 20.0), 5.0 * s, BODY, 12);
                l.add_circle_filled(p(38.0, 20.0), 5.0 * s, BODY, 12);
            }
            Shape::Monster => {
                l.add_circle_filled(p(20.0, 23.0), 13.0 * s, color, 20);
                l.add_triangle_filled(p(9.0, 16.0), p(5.0, 3.0), p(17.0, 11.0), color);
                l.add_triangle_filled(p(31.0, 16.0), p(35.0, 3.0), p(23.0, 11.0), color);
            }
            Shape::Pickaxe => {
                l.add_line(p(10.0, 36.0), p(26.0, 10.0), color, 5.0 * s);
                l.add_bezier_quadratic(p(6.0, 18.0), p(22.0, 0.0), p(38.0, 14.0), color, 5.0 * s, 12);
            }
            Shape::Fish => {
                l.add_ellipse_filled(p(17.0, 20.0), ImVec2::new(13.0 * s, 8.0 * s), color, 0.0, 20);
                l.add_triangle_filled(p(27.0, 20.0), p(38.0, 11.0), p(38.0, 29.0), color);
                l.add_circle_filled(p(10.0, 18.0), 2.0 * s, BODY, 8);
            }
        }
    }
}

/// Whether any of these buttons went down this frame (`Button` is not `Copy`, so each is named).
macro_rules! pressed {
    ($($button:ident),+) => { false $(|| Input::is_button_pressed(Button::$button))+ };
}
/// Buttons only: a stick still pushed after the window closes just moves the hunter, and a drifting
/// stick must not hold the block.
fn any_held() -> bool {
    macro_rules! held {
        ($($button:ident),+) => { false $(|| Input::is_button_down(Button::$button))+ };
    }
    held!(A, B, X, Y, StickL, StickR, L, R, ZL, ZR, Plus, Minus, Left, Up, Right, Down)
}
/// Frames since the window closed with a button still held; a button held this long ends the block anyway.
static HELD_FRAMES: AtomicU32 = AtomicU32::new(0);
const HELD_LIMIT: u32 = 180;

/// The player's input this frame: page turns, the cursor, A and B.
fn input() {
    let (x, y) = Input::get_stick_l();
    let direction = if x > 0.6 {
        1
    } else if x < -0.6 {
        2
    } else if y > 0.6 {
        3
    } else if y < -0.6 {
        4
    } else {
        0
    };
    let pushed = if STICK.swap(direction, Ordering::Relaxed) == direction { 0 } else { direction };
    let page = PAGE.load(Ordering::Relaxed);
    if (pushed == 1 || pressed!(Right, R, ZR)) && page + 1 < PAGES {
        PAGE.store(page + 1, Ordering::Relaxed);
    }
    if (pushed == 2 || pressed!(Left, L, ZL)) && page > 0 {
        PAGE.store(page - 1, Ordering::Relaxed);
    }
    if pushed == 3 || pushed == 4 || pressed!(Up, Down) {
        ON_CLOSE.fetch_xor(true, Ordering::Relaxed);
    }
    let close = if pressed!(A) {
        if ON_CLOSE.load(Ordering::Relaxed) {
            true
        } else {
            CHECKED.fetch_xor(true, Ordering::Relaxed);
            false
        }
    } else {
        pressed!(B, Plus)
    };
    if close {
        if CHECKED.load(Ordering::Relaxed) {
            native::WELCOME_NEVER.store(true, Ordering::Release);
        }
        native::WELCOME_OPEN.store(false, Ordering::Release);
    }
}

/// Every frame from `forge_onImGuiFreeRender`.
pub fn render() {
    native::RENDER_FRAMES.fetch_add(1, Ordering::Relaxed);
    if !native::WELCOME_OPEN.load(Ordering::Acquire) {
        // The closing press, and anything else still held, stays from the game until it is let go.
        if native::INPUT_BLOCKED.load(Ordering::Acquire)
            && (!any_held() || HELD_FRAMES.fetch_add(1, Ordering::Relaxed) + 1 >= HELD_LIMIT)
        {
            HELD_FRAMES.store(0, Ordering::Relaxed);
            native::INPUT_BLOCKED.store(false, Ordering::Release);
        }
        return;
    }
    input();
    if !native::WELCOME_OPEN.load(Ordering::Acquire) {
        return;
    }
    let display = get_io().DisplaySize;
    if !(display.x > 0.0 && display.y > 0.0) {
        return;
    }
    this_context();
    let language = (native::WELCOME_LANGUAGE.load(Ordering::Relaxed) as usize).min(WORDS.len() - 1);
    let words = &WORDS[language];
    let scale = (display.x / 1920.0).min(display.y / 1080.0);
    let canvas = Canvas {
        list: DrawList::background(),
        font: font(language),
        icons: icon_texture(),
        scale,
        left: (display.x - 1920.0 * scale) / 2.0,
        top: (display.y - 1080.0 * scale) / 2.0,
    };
    let page = PAGE.load(Ordering::Relaxed);
    frame(&canvas, words, page);
    match page {
        0 => welcome_page(&canvas, words),
        1 => steps_page(&canvas, &words.smithy),
        2 => steps_page(&canvas, &words.list),
        _ => quests_page(&canvas, words),
    }
    footer(&canvas, words);
}

fn frame(c: &Canvas, words: &Words, page: u32) {
    // No dimming or blur behind the window: MHGU's own menus have none.
    c.rect(X0, Y0, X1, Y1, BODY);
    c.list.add_rect(c.p(X0, Y0), c.p(X1, Y1), BLACK, 0.0, 6.0 * c.scale, ImDrawFlags::None);
    // Rails: red over green on top, green over red below.
    for (y, flip) in [(Y0 - 14.0, false), (Y1 + 1.0, true)] {
        c.rect(X0, y, X1, y + 13.0, BLACK);
        let (red, green) = if flip { ((y + 5.0, y + 11.0), (y + 2.0, y + 4.0)) } else { ((y + 3.0, y + 9.0), (y + 9.0, y + 11.0)) };
        c.rect(X0 + 8.0, red.0, X1 - 8.0, red.1, RED);
        c.rect(X0 + 8.0, green.0, X1 - 8.0, green.1, GREEN);
    }
    for (x, y) in [(X0, Y0 - 7.0), (X1, Y0 - 7.0), (X0, Y1 + 7.0), (X1, Y1 + 7.0)] {
        c.rect(x - 15.0, y - 15.0, x + 15.0, y + 15.0, BLACK);
        c.rect(x - 11.0, y - 11.0, x + 11.0, y + 11.0, YELLOW);
        c.rect(x - 6.0, y - 6.0, x + 6.0, y + 6.0, BLACK);
    }
    c.rect(X0 + 6.0, Y0 + 6.0, X1 - 6.0, Y0 + 76.0, MAROON);
    c.text(X0 + 26.0, Y0 + 19.0, 38.0, YELLOW, 0.0, words.titles[page as usize]);
    let label = alloc::format!("{}  /  {PAGES}", page + 1);
    let right = X1 - 70.0;
    c.text(right, Y0 + 19.0, 38.0, WHITE, 1.0, &label);
    let w = c.width(38.0, &label);
    for (x, sign, on) in [(right - w - 30.0, -1.0f32, page > 0), (right + 25.0, 1.0, page + 1 < PAGES)] {
        let color = if on { YELLOW } else { DIM };
        let (tip, back) = (c.p(x + 10.0 * sign, Y0 + 41.0), [c.p(x - 8.0 * sign, Y0 + 25.0), c.p(x - 8.0 * sign, Y0 + 57.0)]);
        c.list.add_triangle_filled(tip, back[0], back[1], color);
    }
    c.rect(X0 + 6.0, Y0 + 76.0, X1 - 6.0, Y0 + 80.0, SEPARATOR);
}

fn footer(c: &Canvas, words: &Words) {
    let on_close = ON_CLOSE.load(Ordering::Relaxed);
    c.rect(X0 + 6.0, FOOTER, X1 - 6.0, FOOTER + 4.0, SEPARATOR);
    if !on_close {
        c.rect(X0 + 6.0, FOOTER + 4.0, X1 - 6.0, FOOTER + 72.0, GOLD);
    }
    let (bx, by) = (X0 + 34.0, FOOTER + 22.0);
    c.rect(bx, by, bx + 30.0, by + 30.0, BLACK);
    c.rect(bx + 3.0, by + 3.0, bx + 27.0, by + 27.0, rgba(200, 190, 170, 255));
    c.rect(bx + 5.0, by + 5.0, bx + 25.0, by + 25.0, rgba(20, 14, 16, 255));
    if CHECKED.load(Ordering::Relaxed) {
        let points = [c.p(bx + 7.0, by + 15.0), c.p(bx + 13.0, by + 23.0), c.p(bx + 25.0, by + 6.0)];
        c.list.add_polyline(&points, YELLOW, 5.0 * c.scale, ImDrawFlags::None);
    }
    c.text(bx + 48.0, by - 3.0, 32.0, WHITE, 0.0, words.never);
    c.rect(X0 + 6.0, FOOTER + 72.0, X1 - 6.0, FOOTER + 76.0, SEPARATOR);
    if on_close {
        c.rect(X0 + 6.0, FOOTER + 76.0, X1 - 6.0, Y1 - 6.0, GOLD);
    }
    c.text(CX, (FOOTER + 76.0 + Y1 - 6.0) / 2.0 - 20.0, 34.0, WHITE, 0.5, words.close);
}

fn welcome_page(c: &Canvas, words: &Words) {
    c.text(CX, BODY_Y + 5.0, 56.0, YELLOW, 0.5, words.hello);
    c.text(CX, BODY_Y + 85.0, 32.0, WHITE, 0.5, words.thanks);
    let y = c.paragraph(CX, BODY_Y + 145.0, 1000.0, 28.0, GREY, 0.5, words.intro);
    // The three steps the next pages explain, as numbered cards with arrows between.
    let (card, gap) = (300.0, (WIDTH - 900.0) / 2.0);
    let top = y + 50.0;
    for (i, step) in words.steps.iter().enumerate() {
        let x = LX + i as f32 * (card + gap);
        c.rect(x, top, x + card, top + 220.0, rgba(60, 34, 40, 230));
        c.list.add_rect(c.p(x, top), c.p(x + card, top + 220.0), BLACK, 0.0, 3.0 * c.scale, ImDrawFlags::None);
        c.badge(x + card / 2.0, top + 60.0, 34.0, i as u32 + 1);
        c.paragraph(x + card / 2.0, top + 115.0, card - 30.0, 27.0, WHITE, 0.5, step);
        if i < 2 {
            let (ax, ay) = (x + card + gap / 2.0, top + 110.0);
            c.list.add_triangle_filled(c.p(ax - 14.0, ay - 22.0), c.p(ax + 14.0, ay), c.p(ax - 14.0, ay + 22.0), YELLOW);
        }
    }
}

fn steps_page(c: &Canvas, steps: &[&str; 3]) {
    let mut y = BODY_Y + 20.0;
    for (i, step) in steps.iter().enumerate() {
        c.badge(LX + 22.0, y + 20.0, 22.0, i as u32 + 1);
        y = c.paragraph(LX + 64.0, y, WIDTH - 64.0, 30.0, WHITE, 0.0, step) + 40.0;
    }
}

fn quests_page(c: &Canvas, words: &Words) {
    let mut y = c.paragraph(LX, BODY_Y, WIDTH, 28.0, WHITE, 0.0, words.quests) + 10.0;
    let enabled = native::ENABLED.load(Ordering::Relaxed);
    for (row, &source) in LEGEND.iter().enumerate() {
        let on = enabled & (1 << source) != 0;
        // The colour each source's icons use (`native::COLORS` is 0xAABBGGRR, ImGui's order); an icon
        // turned off in the settings shows faded.
        let color = native::COLORS[source].load(Ordering::Relaxed);
        let color = if on { color } else { color & 0x00ff_ffff | 0x5000_0000 };
        c.icon(SHAPES[source], LX + 2.0, y + 2.0, SHADOW);
        c.icon(SHAPES[source], LX, y, color);
        c.text(LX + 58.0, y + 3.0, 27.0, if on { WHITE } else { GREY }, 0.0, words.legend[row]);
        y += 47.0;
    }
    c.paragraph(LX, y + 20.0, WIDTH, 28.0, GREY, 0.0, words.popup);
}
