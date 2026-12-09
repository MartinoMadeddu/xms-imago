//! Menus that stay open while they are used.
//!
//! Since egui 0.32 a menu closes on any click inside it. Imago's menus hold
//! check boxes (the panes in Window, Invert zoom in Navigation) and filter
//! fields (Pick), which have to stay open while they are clicked; an item that
//! should close its menu calls `ui.close()` itself, as the menus have always
//! done. So every menu here closes only on a click outside it, as menus did
//! before 0.32.

use egui::containers::menu::{is_in_menu, MenuButton, MenuConfig, SubMenuButton};

/// Window `w` (its key `key`) as a popup opens: just left of the pointer, its
/// top right corner there, kept on the screen, on the frame it opens; moved
/// after, it stays where it is put. Called only on the frames it is shown.
pub fn at_pointer<'a>(ctx: &egui::Context, w: egui::Window<'a>, key: &str) -> egui::Window<'a> {
    let frame = ctx.cumulative_frame_nr();
    let id = egui::Id::new(("popup_shown", key));
    let last: Option<u64> = ctx.data(|d| d.get_temp(id));
    ctx.data_mut(|d| d.insert_temp(id, frame));
    let opening = last.is_none_or(|f| f + 1 < frame);
    let w = w.pivot(egui::Align2::RIGHT_TOP).constrain(true);
    match ctx.input(|i| i.pointer.latest_pos()).filter(|_| opening) {
        Some(p) => w.current_pos(p - egui::vec2(8.0, 0.0)),
        None => w,
    }
}

/// `ui.menu_button`, closing only on a click outside the menu (or on
/// `ui.close()`). Inside a menu it is a submenu, which follows its menu.
pub fn menu<'a, R>(
    ui: &mut egui::Ui,
    atoms: impl egui::IntoAtoms<'a>,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let (response, inner) = if is_in_menu(ui) {
        SubMenuButton::new(atoms).ui(ui, add_contents)
    } else {
        let config = MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let group = egui::Id::new(("menu_siblings", ui.id()));
        let (response, inner) = MenuButton::new(atoms).config(config).ui(ui, add_contents);
        crate::hold_menu::opener(&response, egui::Popup::default_response_id(&response));
        // As a menu bar: while one of its menus is open, moving onto another
        // opens that one, no click needed.
        let ctx = ui.ctx().clone();
        let me = egui::Popup::default_response_id(&response);
        let mut siblings: Vec<egui::Id> = ctx.data(|d| d.get_temp(group)).unwrap_or_default();
        if !siblings.contains(&me) {
            siblings.push(me);
            ctx.data_mut(|d| d.insert_temp(group, siblings.clone()));
        }
        if response.hovered() && !egui::Popup::is_id_open(&ctx, me) {
            if let Some(open) = siblings
                .iter()
                .find(|s| **s != me && egui::Popup::is_id_open(&ctx, **s))
            {
                egui::Popup::close_id(&ctx, *open);
                egui::Popup::open_id(&ctx, me);
                ctx.request_repaint();
            }
        }
        (response, inner)
    };
    egui::InnerResponse::new(inner.map(|i| i.inner), response)
}

/// The keys of an add menu's search: ↓ and ↑ move the highlight through the
/// `count` nodes found, Enter takes the one highlighted. The highlight goes
/// back to the first when the search text changes, or the menu opens. Kept
/// under `id`. Returns the highlighted row, whether it moved this frame (to
/// bring it into view), and whether Enter was pressed. The arrow keys are
/// taken, so the search line and the graph do not see them.
pub fn search_keys(ui: &mut egui::Ui, id: egui::Id, text: &str, count: usize, opened_now: bool) -> (usize, bool, bool) {
    use egui::{Key, Modifiers};
    let (mut hi, last): (usize, String) = if opened_now {
        (0, String::new())
    } else {
        ui.data(|d| d.get_temp(id)).unwrap_or_default()
    };
    if last != text {
        hi = 0;
    }
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            // Enter that picks is taken too: the graph would go into the
            // node just put down (a MaterialX one) on the same press.
            count > 0 && i.consume_key(Modifiers::NONE, Key::Enter),
        )
    });
    if down {
        hi = (hi + 1).min(count.saturating_sub(1));
    }
    if up {
        hi = hi.saturating_sub(1);
    }
    let hi = hi.min(count.saturating_sub(1));
    ui.data_mut(|d| d.insert_temp(id, (hi, text.to_string())));
    (hi, down || up, enter && count > 0)
}
