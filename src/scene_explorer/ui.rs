use crate::types::SceneHierarchy;

mod xsi {
    // Light-theme colours. `theme::c` returns the dark counterpart in dark mode.
    #![allow(non_snake_case)]
    use egui::Color32;
    pub fn PANEL_BG() -> Color32 {
        crate::theme::c(118, 118, 118)
    }
    pub fn HEADER() -> Color32 {
        crate::theme::c(248, 248, 248)
    }
    pub fn NAME() -> Color32 {
        crate::theme::c(238, 238, 238)
    }
    pub fn TYPE_LABEL() -> Color32 {
        crate::theme::c(210, 210, 210)
    }
    pub fn SEL_BG() -> Color32 {
        crate::theme::selection()
    }
    pub fn SEL_NAME() -> Color32 {
        crate::theme::c(240, 238, 230)
    }
    /// A row with a selected prim below it: a subtle grey, lighter than the
    /// panel.
    pub fn ABOVE_SEL_BG() -> Color32 {
        crate::theme::c(134, 134, 134)
    }
    pub fn DIVIDER() -> Color32 {
        crate::theme::c(90, 90, 90)
    }
}

// Scene Explorer (object-centric)

const ROW_H: f32 = 20.0;
const INDENT: f32 = 16.0;
const EXPANDER_W: f32 = 14.0;
const TREE_LINE_X: f32 = 7.0;

/// The scene at the view flag, as its own tree. Clicking a row shows that prim,
/// or that group and what is below it, in the Primitive Inspector; clicking it
/// again shows the whole scene there again. Ctrl (Cmd) adds or takes out a row,
/// Shift selects the rows between. It does not change which operator is
/// selected. A prim selected in the Viewer is selected here too; the rows above
/// it are marked in a lighter grey, not opened.
pub fn draw_scene_explorer(ui: &mut egui::Ui, hierarchy: &mut SceneHierarchy) {
    egui::Frame::NONE
        .fill(xsi::PANEL_BG())
        .inner_margin(6.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(xsi::HEADER(),
                    egui::RichText::new("Scene Explorer").strong().size(14.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut all = hierarchy.show_all_geometry;
                    // Imago's checkbox: its box on the panel
                    let check = ui.scope(|ui| {
                        let w = &mut ui.visuals_mut().widgets;
                        for s in [&mut w.inactive, &mut w.hovered] {
                            s.bg_stroke = egui::Stroke::new(1.0, crate::properties::form::ink::LABEL());
                        }
                        w.inactive.bg_fill = crate::properties::form::ink::PANEL_BG();
                        ui.checkbox(&mut all, egui::RichText::new("Show all geometry").color(xsi::NAME()))
                    }).inner;
                    if check
                        .on_hover_text("Draw every composed stage as geometry. Off, a closed prim is drawn as the box around what is below it, and opening it shows what is inside")
                        .changed()
                    {
                        hierarchy.set_show_all_geometry(all);
                    }
                    ui.separator();
                    // USD purposes drawn in the viewport. Laid out right to left.
                    use crate::types::PurposeKind;
                    for (kind, label, tip) in [
                        (PurposeKind::Render, "render", "Draw render-purpose geometry. Where the same asset also has proxy geometry and proxy is on, the proxy is drawn instead. Off, render geometry without a proxy is drawn as its box, and stages are read without the render meshes; turned on, they are read"),
                        (PurposeKind::Proxy,  "proxy",  "Draw proxy-purpose geometry: the light stand-ins assets carry for their render geometry"),
                        (PurposeKind::Guide,  "guide",  "Draw guide-purpose geometry: helpers that are never rendered"),
                    ] {
                        let mut on = hierarchy.purpose_shown(kind);
                        if ui.toggle_value(&mut on, egui::RichText::new(label).size(11.5)).on_hover_text(tip).changed() {
                            hierarchy.set_purpose_shown(kind, on);
                            // Shown: read, where stages were read without them.
                            if kind == PurposeKind::Render && on {
                                crate::usd_scene::read_render_meshes();
                            }
                        }
                    }
                });
            });
            ui.separator();

            let mut toggle_id = None;
            let mut geometry_toggle: Option<String> = None;
            // A draw mode chosen with a right-click: the row's path, and the mode.
            let mut draw_set: Option<(String, Option<crate::types::DrawMode>)> = None;
            // The row clicked, with Ctrl (Cmd) and Shift.
            let mut clicked: Option<(Option<String>, bool, bool)> = None;
            // A collection's row clicked: its key.
            let mut collection_clicked: Option<String> = None;
            // Prims to edit: Edit Selected on a row's right-click.
            let mut edit: Option<Vec<String>> = None;
            // A variant chosen on a row's right-click.
            let mut chosen: Option<crate::core::variant::Choice> = None;
            // Payloads loaded or unloaded on a row's right-click.
            let mut payload: Option<(Vec<String>, bool)> = None;
            let selected_now = hierarchy.selected_prim_paths();

            let n = hierarchy.objects.len();
            // Whether each row is the last of its siblings, in one pass
            // from the end: the next row at its depth or shallower is
            // shallower.
            let mut last_of_siblings = vec![true; n];
            {
                let mut next_at: Vec<usize> = vec![];   // depths of rows seen below, nearest last
                for i in (0..n).rev() {
                    let d = hierarchy.objects[i].depth;
                    while next_at.last().is_some_and(|&x| x > d) { next_at.pop(); }
                    last_of_siblings[i] = next_at.last() != Some(&d);
                    next_at.push(d);
                }
            }
            // The rows to show (none inside a closed row), each with which of
            // its levels end there: what its tree lines need. Only the rows in
            // view are then laid out and drawn, so a stage of tens of
            // thousands of prims costs no more than the rows on screen.
            let mut shown: Vec<(usize, u16)> = Vec::with_capacity(n);
            {
                let mut last_mask: u16 = 0;
                let mut collapsed_at_depth: Option<usize> = None;
                for idx in 0..n {
                    let obj = &hierarchy.objects[idx];
                    if let Some(cd) = collapsed_at_depth {
                        if obj.depth > cd { continue; }
                        collapsed_at_depth = None;
                    }
                    if obj.depth < 16 {
                        if last_of_siblings[idx] { last_mask |= 1 << obj.depth; } else { last_mask &= !(1 << obj.depth); }
                    }
                    shown.push((idx, last_mask));
                    if obj.has_children && !obj.expanded { collapsed_at_depth = Some(obj.depth); }
                }
            }

            // F asked for a prim: its row's place, once it is listed, in the
            // middle of the view.
            let row_step = ROW_H + ui.spacing().item_spacing.y;
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("scene_explorer_scroll")
                .auto_shrink([false, false]);
            if let Some((path, tries)) = hierarchy.focus.take() {
                let row = shown
                    .iter()
                    .position(|&(i, _)| hierarchy.objects[i].path.as_deref() == Some(path.as_str()));
                match row {
                    Some(r) => {
                        let view = ui.available_height();
                        scroll = scroll.vertical_scroll_offset((r as f32 * row_step - view * 0.5).max(0.0));
                    }
                    // Not listed yet (a stage's rows are made again): the
                    // next frames look again.
                    None if tries > 0 => {
                        hierarchy.focus = Some((path, tries - 1));
                        ui.ctx().request_repaint();
                    }
                    None => {}
                }
            }
            scroll
                .show_rows(ui, ROW_H, shown.len(), |ui, range| {
                    for &(idx, last_mask) in &shown[range] {
                        let obj   = &hierarchy.objects[idx];
                        let depth = obj.depth;
                        let is_last = last_of_siblings[idx];

                        // A collection's row: selected, its members are.
                        let collection = hierarchy.collection_of(&obj.key).map(str::to_string);
                        let is_sel = hierarchy.is_selected(obj.path.as_deref())
                            || (collection.is_some() && hierarchy.is_collection_selected(&obj.key));

                        // Allocate a full-width row
                        let (row_rect, row_resp) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), ROW_H),
                            egui::Sense::click_and_drag(),
                        );
                        // Dragged out, prims' paths can be dropped on an
                        // operator or its Prims Location tab: every selected
                        // row when the one dragged is selected, else that one.
                        if row_resp.drag_started() {
                            // A collection goes as `%name`, for a Prims
                            // Location list.
                            if let Some(name) = &collection {
                                egui::DragAndDrop::set_payload(ui.ctx(), crate::types::DraggedPrims(vec![format!("%{name}")]));
                            }
                            if let Some(path) = &obj.path {
                                // An instance goes as its instancer: a prim path.
                                let prim = crate::core::instancing::instance_path(path).map(|(i, _)| i.to_string()).unwrap_or_else(|| path.clone());
                                let paths = if is_sel { hierarchy.selected_prim_paths() } else { vec![prim] };
                                egui::DragAndDrop::set_payload(ui.ctx(), crate::types::DraggedPrims(paths));
                            }
                        }
                        if row_resp.clicked() {
                            let m = ui.input(|i| i.modifiers);
                            if collection.is_some() {
                                collection_clicked = Some(obj.key.clone());
                            } else {
                                clicked = Some((obj.path.clone(), m.command, m.shift));
                            }
                        }
                        let row_resp = if collection.is_some() {
                            row_resp.on_hover_text("A collection: click to select its members. Drag it to a Prims Location list for %name")
                        } else {
                            row_resp
                        };
                        // Right-click a prim: edit it (the selection, when it
                        // is in it), and how the Viewer draws it and what is
                        // below it (not an instance: its instancer's row).
                        if let Some(path) = obj.path.as_ref().filter(|p| crate::core::instancing::instance_path(p).is_none()) {
                            let set_here = hierarchy.draw_mode_set(path);
                            let sets = hierarchy.variant_sets(path);
                            let of_stage = obj.stage_path.is_some();
                            let unloaded = hierarchy.is_unloaded(path);
                            row_resp.context_menu(|ui| {
                                if ui.button("Edit Selected").on_hover_text("An Edit Primitive naming it, after the viewed operator: its form shows the prim's values (Enter does it too)").clicked() {
                                    edit = Some(if is_sel { selected_now.clone() } else { vec![path.clone()] });
                                    ui.close();
                                }
                                // Its variant sets: a Variant choosing one.
                                if !sets.is_empty() {
                                    ui.menu_button("Variant Select", |ui| {
                                        for set in sets {
                                            ui.menu_button(set.name.as_str(), |ui| {
                                                for v in &set.variants {
                                                    if ui.selectable_label(*v == set.selection, v.as_str()).clicked() {
                                                        chosen = Some(crate::core::variant::Choice {
                                                            prim: path.clone(),
                                                            set: set.name.clone(),
                                                            variant: v.clone(),
                                                        });
                                                        ui.close();
                                                    }
                                                }
                                            });
                                        }
                                    });
                                }
                                // Its payload, and those below it (the
                                // selection's, when it is in it).
                                if of_stage {
                                    let (label, tip) = if unloaded {
                                        ("Load Payload", "Load the payload here and those below it: read with the rest of the stage. Kept in its Load USD operator's Payloads")
                                    } else {
                                        ("Unload Payload", "Unload the payloads here and below: each is its prim alone, drawn as the box of its extentsHint, and nothing below it is read. Kept in its Load USD operator's Payloads")
                                    };
                                    if ui.button(label).on_hover_text(tip).clicked() {
                                        let paths = if is_sel { selected_now.clone() } else { vec![path.clone()] };
                                        payload = Some((paths, unloaded));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                ui.label(egui::RichText::new("Draw in the Viewer as").small());
                                for m in crate::types::DrawMode::ALL {
                                    if ui.selectable_label(set_here == Some(m), m.label()).clicked() { draw_set = Some((path.clone(), Some(m))); ui.close(); }
                                }
                                if ui.selectable_label(set_here.is_none(), "As the scene says").on_hover_text("The prim's model:drawMode, or the one above it; geometry when none says").clicked() {
                                    draw_set = Some((path.clone(), None)); ui.close();
                                }
                            });
                        }

                        let line_col  = xsi::DIVIDER();
                        let stroke    = egui::Stroke::new(1.0, line_col);
                        let indent_x  = row_rect.min.x + depth as f32 * INDENT;
                        let mid_y     = row_rect.center().y;
                        let exp_rect  = egui::Rect::from_center_size(
                            egui::pos2(indent_x + EXPANDER_W * 0.5, mid_y),
                            egui::vec2(EXPANDER_W, EXPANDER_W),
                        );

                        // Handle expander click BEFORE borrowing the painter
                        if obj.has_children {
                            if ui.allocate_rect(exp_rect, egui::Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                toggle_id = Some(obj.id);
                            }
                        }

                        // Prims of a composed stage: drawn as a box or as geometry.
                        let geo_rect = egui::Rect::from_center_size(
                            egui::pos2(row_rect.max.x - GEO_RIGHT, mid_y), egui::vec2(14.0, 14.0));
                        let geometry_on = obj.stage_path.as_deref().map(|p| hierarchy.shows_geometry(p));
                        if let (Some(path), Some(on)) = (&obj.stage_path, geometry_on) {
                            let tip = if on { "Drawn as geometry. Click to draw it as a box when closed" }
                                      else  { "Drawn as a box when closed. Click to draw it as geometry" };
                            if ui.allocate_rect(geo_rect, egui::Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text(tip)
                                .clicked()
                            {
                                geometry_toggle = Some(path.clone());
                            }
                        }

                        // Now safe to take the painter
                        let painter = ui.painter();

                        // Selection background; a lighter grey on a row with a
                        // selected prim below it.
                        if is_sel {
                            painter.rect_filled(row_rect, 0.0, xsi::SEL_BG());
                        } else if obj.path.as_ref().is_some_and(|p| hierarchy.above_selected().contains(p)) {
                            painter.rect_filled(row_rect, 0.0, xsi::ABOVE_SEL_BG());
                        }

                        // The geometry toggle, over the selection: Imago's
                        // checkbox, its tick dimmed under Show all geometry.
                        if let Some(on) = geometry_on {
                            geometry_check(ui, painter, geo_rect, on || hierarchy.show_all_geometry, hierarchy.show_all_geometry);
                        }

                        // Tree lines

                        for d in 0..depth {
                            if d < 16 && (last_mask >> d) & 1 == 0 {
                                let x = row_rect.min.x + d as f32 * INDENT + TREE_LINE_X;
                                painter.line_segment(
                                    [egui::pos2(x, row_rect.min.y),
                                     egui::pos2(x, row_rect.max.y)],
                                    stroke,
                                );
                            }
                        }

                        if depth > 0 {
                            let x     = row_rect.min.x + (depth - 1) as f32 * INDENT + TREE_LINE_X;
                            let bot_y = if is_last { mid_y } else { row_rect.max.y };
                            painter.line_segment(
                                [egui::pos2(x, row_rect.min.y), egui::pos2(x, bot_y)],
                                stroke,
                            );
                            let elbow_end = row_rect.min.x + depth as f32 * INDENT;
                            painter.line_segment(
                                [egui::pos2(x, mid_y), egui::pos2(elbow_end, mid_y)],
                                stroke,
                            );
                        }

                        // Expander: a chevron, down when open
                        if obj.has_children {
                            chevron(painter, exp_rect.center(), obj.expanded, xsi::TYPE_LABEL());
                        }

                        // Type, in a column at the right, before the
                        // geometry square.
                        let type_right = row_rect.max.x - GEO_RIGHT - 14.0;
                        // A draw mode chosen here shows before the type, and
                        // before that whether the prim has variant sets.
                        let mut type_text = match obj.path.as_deref().and_then(|p| hierarchy.draw_mode_set(p)) {
                            Some(m) => format!("{} · {}", m.label(), obj.type_name),
                            None => obj.type_name.clone(),
                        };
                        if obj.path.as_deref().is_some_and(|p| !hierarchy.variant_sets(p).is_empty()) {
                            type_text = format!("variants · {type_text}");
                        }
                        if obj.path.as_deref().is_some_and(|p| hierarchy.is_unloaded(p)) {
                            type_text = format!("unloaded · {type_text}");
                        }
                        let type_left = if type_text.is_empty() { type_right } else {
                            painter.text(egui::pos2(type_right, mid_y), egui::Align2::RIGHT_CENTER, &type_text,
                                egui::FontId::proportional(10.5), xsi::TYPE_LABEL()).min.x
                        };
                        // The name stops short of it.
                        let painter = painter.with_clip_rect(
                            egui::Rect::from_min_max(row_rect.min, egui::pos2(type_left - 8.0, row_rect.max.y)).intersect(painter.clip_rect()));

                        // Icon + label
                        let text_x   = indent_x + EXPANDER_W + 4.0;
                        let text_col = if is_sel { xsi::SEL_NAME() } else { xsi::NAME() };
                        // Joints get a drawn dot: filled when the joint has children.
                        if obj.icon == "●" || obj.icon == "○" {
                            let c = egui::pos2(text_x + 4.0, mid_y);
                            if obj.icon == "●" { painter.circle_filled(c, 2.6, xsi::TYPE_LABEL()); }
                            else { painter.circle_stroke(c, 2.4, egui::Stroke::new(1.0, xsi::TYPE_LABEL())); }
                            painter.text(egui::pos2(text_x + 13.0, mid_y), egui::Align2::LEFT_CENTER,
                                &obj.name, egui::FontId::proportional(12.0), text_col);
                        } else {
                            painter.text(
                                egui::pos2(text_x, mid_y),
                                egui::Align2::LEFT_CENTER,
                                format!("{} {}", obj.icon, obj.name),
                                egui::FontId::proportional(12.0),
                                text_col,
                            );
                        }

                    }
                });

            if let Some(id) = toggle_id {
                hierarchy.toggle_expanded(id);
            }
            if let Some(path) = &geometry_toggle {
                hierarchy.toggle_geometry(path);
            }
            if let Some((path, mode)) = draw_set.take() {
                hierarchy.set_draw_mode(&path, mode);
            }
            // F, the pointer over the explorer: the selected prim brought
            // into view, the rows above it opened.
            if ui.rect_contains_pointer(ui.max_rect())
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.key_pressed(egui::Key::F) && i.modifiers.is_none())
            {
                hierarchy.reveal_selected();
            }
            // Enter, the pointer over the explorer: edit the selected prims.
            let enter = ui.rect_contains_pointer(ui.max_rect())
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if enter && !selected_now.is_empty() {
                edit = Some(selected_now.clone());
            }
            if edit.is_some() {
                hierarchy.edit_request = edit;
            }
            if chosen.is_some() {
                hierarchy.variant_request = chosen;
            }
            if payload.is_some() {
                hierarchy.payload_request = payload;
            }
            // A click on the geometry square is not a click on the row.
            // What is being dragged, under the pointer, over every pane: the
            // path, or how many.
            if let (Some(p), Some(at)) = (egui::DragAndDrop::payload::<crate::types::DraggedPrims>(ui.ctx()), ui.ctx().pointer_latest_pos()) {
                let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("dragged_prim")));
                let text = match p.0.as_slice() { [one] => one.clone(), many => format!("{} prims", many.len()) };
                let galley = painter.layout_no_wrap(text, egui::FontId::monospace(11.0), xsi::NAME());
                let r = egui::Rect::from_min_size(at + egui::vec2(14.0, 10.0), galley.size()).expand(4.0);
                painter.rect_filled(r, 3.0, xsi::SEL_BG());
                painter.galley(r.min + egui::vec2(4.0, 4.0), galley, xsi::NAME());
            }

            // A row without a path (a joint, a plain mesh) has nothing of its
            // own to show: a click on it selects nothing, and the Inspector
            // shows the whole scene. Shift takes the rows in view between.
            if let Some(key) = &collection_clicked {
                hierarchy.select_collection(key);
            }
            if let (Some((path, toggle, range)), None) = (clicked, geometry_toggle) {
                match path {
                    Some(p) => {
                        let owned: Vec<String> = shown.iter().filter_map(|(i, _)| hierarchy.objects[*i].path.clone()).collect();
                        let listed: Vec<&str> = owned.iter().map(String::as_str).collect();
                        hierarchy.click(&p, toggle, range, &listed);
                    }
                    None => hierarchy.clear_selection(),
                }
            }
        });
}

// Operator Stack (node-graph mirror)

/// A small triangle: pointing down when open, right when closed.
fn chevron(painter: &egui::Painter, c: egui::Pos2, open: bool, col: egui::Color32) {
    let r = 3.5;
    let pts = if open {
        vec![
            egui::pos2(c.x - r, c.y - r * 0.6),
            egui::pos2(c.x + r, c.y - r * 0.6),
            egui::pos2(c.x, c.y + r * 0.8),
        ]
    } else {
        vec![
            egui::pos2(c.x - r * 0.6, c.y - r),
            egui::pos2(c.x + r * 0.8, c.y),
            egui::pos2(c.x - r * 0.6, c.y + r),
        ]
    };
    painter.add(egui::Shape::convex_polygon(pts, col, egui::Stroke::NONE));
}

/// The geometry toggle's centre, in from the row's right edge.
const GEO_RIGHT: f32 = 18.0;

/// A checkbox as `form::check` draws it (its box on the panel, a tick), here
/// painted: a row's square is not a parameter.
fn geometry_check(ui: &egui::Ui, painter: &egui::Painter, rect: egui::Rect, on: bool, dim: bool) {
    use crate::properties::form::ink;
    let (small, big) = ui.spacing().icon_rectangles(rect);
    let w = &ui.visuals().widgets.inactive;
    painter.rect(
        big,
        w.corner_radius,
        ink::PANEL_BG(),
        egui::Stroke::new(1.0, ink::LABEL()),
        egui::StrokeKind::Inside,
    );
    if on {
        let mut stroke = w.fg_stroke;
        if dim {
            stroke.color = xsi::DIVIDER();
        }
        painter.add(egui::Shape::line(
            vec![
                egui::pos2(small.left(), small.center().y),
                egui::pos2(small.center().x, small.bottom()),
                egui::pos2(small.right(), small.top()),
            ],
            stroke,
        ));
    }
}
