//! Editors.
use crate::app::hud_edit_history;
use crate::app::egui_menu::{
    scene, theme, ui, App, HudElementId, HudLayout, MapEditTool, OverlayMode,
};

/// HUD items have different stock origins and anchor conventions. Align the
/// screen rectangle, then turn the correction back into an offset so snap
/// always follows the editor's visible grid and the neighbor's real edges.
fn snap_gameplay_hud_position(
    id: HudElementId, mut layout: ui::HudElementLayout,
    context: &ui::HudRectContext, w: u32, h: u32,
    grid: f32, neighbors: &[(HudElementId, ui::HudRect)],
) -> (ui::HudElementLayout, [bool; 2]) {
    let rect = ui::hud_element_rect(id, layout, context, w, h);
    let (position, matched) = ui::snap_hud_rect_position(
        rect, neighbors.iter().filter(|(other, _)| *other != id).map(|(_, rect)| *rect),
        grid, 12.0, 32.0,
    );
    let delta = ui::hud_pixel_delta_to_offset(
        [position[0] - rect.x, position[1] - rect.y], w, h);
    layout.offset[0] += delta[0];
    layout.offset[1] += delta[1];
    (layout, matched)
}

/// A sliver smaller than eight physical pixels is not a usable drag handle.
/// Leave other partially visible panels alone; they may be intentionally clipped.
fn hud_rect_offscreen(rect: ui::HudRect, w: u32, h: u32) -> bool {
    if w == 0 || h == 0 || rect.width <= 0.0 || rect.height <= 0.0
        || ![rect.x, rect.y, rect.width, rect.height].iter().all(|v| v.is_finite()) {
        return false;
    }
    let visible_w = (rect.x + rect.width).min(w as f32) - rect.x.max(0.0);
    let visible_h = (rect.y + rect.height).min(h as f32) - rect.y.max(0.0);
    visible_w < rect.width.min(8.0) || visible_h < rect.height.min(8.0)
}

/// Fit the recovered default inside the viewport where possible. If the
/// default panel itself is larger than the screen, expose its top-left rather
/// than silently changing its scale or extent.
fn hud_rect_recovery_delta(rect: ui::HudRect, w: u32, h: u32) -> [f32; 2] {
    if w == 0 || h == 0 || rect.width <= 0.0 || rect.height <= 0.0
        || ![rect.x, rect.y, rect.width, rect.height].iter().all(|v| v.is_finite()) {
        return [0.0; 2];
    }
    [
        rect.x.clamp(0.0, (w as f32 - rect.width).max(0.0)) - rect.x,
        rect.y.clamp(0.0, (h as f32 - rect.height).max(0.0)) - rect.y,
    ]
}

fn reset_offscreen_native_hud(
    layout: &mut HudLayout, ctx: &ui::HudRectContext, w: u32, h: u32,
) -> bool {
    let defaults = HudLayout::default();
    let mut changed = false;
    for id in HudElementId::ALL {
        let original = layout.element(id);
        if !hud_rect_offscreen(ui::hud_element_rect(id, original, ctx, w, h), w, h) {
            continue;
        }
        let mut recovered = defaults.element(id);
        let rect = ui::hud_element_rect(id, recovered, ctx, w, h);
        // A configured default (including an imported default) may itself be
        // offscreen. Recover it using the same physical-pixel/reference-unit
        // conversion as normal dragging, without applying grid snapping.
        let delta = ui::hud_pixel_delta_to_offset(hud_rect_recovery_delta(rect, w, h), w, h);
        recovered.offset[0] += delta[0];
        recovered.offset[1] += delta[1];
        if recovered != original {
            *layout.element_mut(id) = recovered;
            changed = true;
        }
    }
    changed
}

fn draw_hud_edit_grid(painter: &egui::Painter, full: egui::Rect, pixels_per_point: f32, layout: &HudLayout) {
    let to_points = |value: f32| value / pixels_per_point;
    // The editor's grid and pointer input are in physical pixels; only
    // HUD layout offsets are stored in fixed 1280x720 reference units.
    if layout.snap_to_grid {
        let spacing_px = layout.grid_size.clamp(1.0, 64.0);
        let spacing = to_points(spacing_px);
        let line = crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(128, 180, 220, 24), egui::Color32::from_rgba_premultiplied(105, 128, 102, 24));
        let major = crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(128, 180, 220, 42), egui::Color32::from_rgba_premultiplied(105, 128, 102, 42));
        let mut x = full.left();
        let mut column = 0usize;
        while x <= full.right() {
            painter.line_segment(
                [egui::pos2(x, full.top()), egui::pos2(x, full.bottom())],
                egui::Stroke::new(1.0_f32, if column % 4 == 0 { major } else { line }),
            );
            x += spacing;
            column += 1;
        }
        let mut y = full.top();
        let mut row = 0usize;
        while y <= full.bottom() {
            painter.line_segment(
                [egui::pos2(full.left(), y), egui::pos2(full.right(), y)],
                egui::Stroke::new(1.0_f32, if row % 4 == 0 { major } else { line }),
            );
            y += spacing;
            row += 1;
        }
    }
}

impl App {
    fn hud_edit_snapshot(&self) -> hud_edit_history::HudEditState {
        hud_edit_history::HudEditState {
            layout: self.hud_layout,
            extension_placements: self.extensions.hud_layouts.clone(),
        }
    }

    fn handle_hud_edit_history_shortcuts(&mut self, root: &egui::Ui) {
        // HUD Edit owns these shortcuts while the overlay is open.
        let (undo_key, redo_key) = root.input(|input| {
            let ctrl = input.modifiers.ctrl && !input.modifiers.alt;
            (ctrl && !input.modifiers.shift && input.key_pressed(egui::Key::Z),
             ctrl && (input.key_pressed(egui::Key::Y)
                 || (input.modifiers.shift && input.key_pressed(egui::Key::Z))))
        });
        if undo_key || redo_key {
            let current = self.hud_edit_snapshot();
            let restored = if undo_key {
                self.hud_edit_history.undo(current)
            } else {
                self.hud_edit_history.redo(current)
            };
            if let Some(state) = restored {
                self.hud_layout = state.layout;
                self.extensions.hud_layouts = state.extension_placements;
                self.extensions.save_widget_layouts();
                self.publish_extension_hud_editor_state();
                self.mark_config_dirty();
                self.publish_ui();
                self.hud_edit_drag_origin = None;
                self.hud_edit_chat_resize_origin = None;
                self.hud_edit_chat_resize_corner = None;
            }
        }
    }

    pub(in crate::app::egui_menu) fn egui_hud_editor(&mut self, root: &mut egui::Ui) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let pixels_per_point = root.ctx().pixels_per_point().max(0.001);
        let to_points = |value: f32| value / pixels_per_point;
        let painter = root.painter().clone();
        let full = egui::Rect::from_min_size(
            root.max_rect().min,
            egui::vec2(to_points(size.width as f32), to_points(size.height as f32)),
        );

        self.handle_hud_edit_history_shortcuts(root);
        // Snapshot prior to this frame's drag, resize, toolbar, and reset edits.
        let frame_before = self.hud_edit_snapshot();

        // Recover from a drag that was interrupted by focus loss, reset, or an
        // egui ownership change. A stale resize state must never disable chat
        // movement/resizing on subsequent frames.
        if self.hud_edit_chat_resize_origin.is_some()
            && !root.input(|input| input.pointer.primary_down())
        {
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
        }

        draw_hud_edit_grid(&painter, full, pixels_per_point, &self.hud_layout);

        let mut rect_ctx = ui::HudRectContext::new(
            self.movement_keys_hud,
            &self.video,
            &self.perf,
            crate::ui::ThreadPerfStats::listed_count(&self.threads),
            &self.japro_cg,
            self.strafe_helper,
            self.video.draw_timer,
            [self.draw_score_x, self.draw_score_y],
            self.draw_scores,
        );
        rect_ctx.set_corner_content(self.mini_scores_ui().as_ref(), self.enemy_info_ui().as_ref());
        rect_ctx.powerups = self.powerups_ui().len() as u8;
        rect_ctx.jk2_mode = self.fs_roots.active_jk2.is_some() || self.live_input.is_jk2();
        rect_ctx.flag_status_rows = if rect_ctx.jk2_mode
            && self.game_session.as_ref().is_some_and(|session| session.client_game.jk2_ctf3_active())
        { 3 } else { 2 };
        let neighbors: Vec<_> = HudElementId::ALL.into_iter()
            .filter(|id| self.hud_edit_element_enabled(*id)
                && !ui::hud_element_replaced(self.extensions.native_hidden, self.video.draw_hud, *id))
            .map(|id| (id, ui::hud_element_rect(id, self.hud_layout.element(id),
                &rect_ctx, size.width, size.height)))
            .collect();
        // Register broad panels first so small readouts remain grabbable when
        // their bounds overlap a graph, compass, guide, or profiler panel.
        let mut draw_order = HudElementId::ALL.to_vec();
        draw_order.sort_by(|a, b| {
            let area = |id| {
                let bounds = ui::hud_element_rect(id, self.hud_layout.element(id), &rect_ctx, size.width, size.height);
                bounds.width * bounds.height
            };
            area(*b).total_cmp(&area(*a))
        });

        let mut layout_changed = false;
        let mut drag_ended = false;
        for id in draw_order {
            if !self.hud_edit_element_enabled(id) {
                if self.hud_edit_selected == Some(id) { self.hud_edit_selected = None; }
                continue;
            }
            // An extension replaced this element: nothing is drawn to grab.
            if ui::hud_element_replaced(self.extensions.native_hidden, self.video.draw_hud, id) {
                if self.hud_edit_selected == Some(id) {
                    self.hud_edit_selected = None;
                }
                continue;
            }
            let layout = self.hud_layout.element(id);
            let hud_rect = ui::hud_element_rect(id, layout, &rect_ctx, size.width, size.height);
            let rect = egui::Rect::from_min_size(
                egui::pos2(
                    full.left() + to_points(hud_rect.x),
                    full.top() + to_points(hud_rect.y),
                ),
                egui::vec2(to_points(hud_rect.width), to_points(hud_rect.height)),
            );
            // Keep the chat move target away from the corner grips. Previously the
            // full panel and all four resize handles competed for the same pointer
            // press, so egui could give the drag to the panel instead of the grip.
            // Make the handle size physical-pixel based and shrink it as the chat
            // becomes very short so opposite-corner hit boxes never overlap.
            let chat_selected = id == HudElementId::Chat && self.hud_edit_selected == Some(id);
            let chat_handle_px = if chat_selected {
                (hud_rect.height * 0.45).clamp(8.0, 16.0)
            } else {
                0.0
            };
            let move_rect = if chat_selected {
                let inset = to_points(chat_handle_px * 0.65);
                egui::Rect::from_center_size(
                    rect.center(),
                    egui::vec2(
                        (rect.width() - inset * 2.0).max(1.0),
                        (rect.height() - inset * 2.0).max(1.0),
                    ),
                )
            } else {
                rect
            };
            let response = root.interact(
                move_rect,
                egui::Id::new(("hud_edit_item", id)),
                egui::Sense::click_and_drag(),
            );
            let mut chat_resize_active =
                id == HudElementId::Chat && self.hud_edit_chat_resize_origin.is_some();
            if chat_selected {
                // Resize the chat bounds directly from its four corners. The bounds
                // control wrapping/capacity; glyph size remains owned by HUD Scale.
                let handle_size = to_points(chat_handle_px);
                let handles = [
                    (
                        "nw",
                        rect.left_top(),
                        true,
                        true,
                        egui::CursorIcon::ResizeNwSe,
                    ),
                    (
                        "ne",
                        rect.right_top(),
                        false,
                        true,
                        egui::CursorIcon::ResizeNeSw,
                    ),
                    (
                        "sw",
                        rect.left_bottom(),
                        true,
                        false,
                        egui::CursorIcon::ResizeNeSw,
                    ),
                    (
                        "se",
                        rect.right_bottom(),
                        false,
                        false,
                        egui::CursorIcon::ResizeNwSe,
                    ),
                ];
                for (corner, position, move_left, move_top, cursor) in handles {
                    let handle_rect = egui::Rect::from_center_size(
                        position,
                        egui::vec2(handle_size, handle_size),
                    );
                    let handle = root
                        .interact(
                            handle_rect,
                            egui::Id::new(("hud_edit_chat_resize", corner)),
                            egui::Sense::drag(),
                        )
                        .on_hover_cursor(cursor);

                    // Visible diagonal resize grip on the element corner itself.
                    let inward_x = if move_left { 1.0 } else { -1.0 };
                    let inward_y = if move_top { 1.0 } else { -1.0 };
                    let grip_outer = to_points((chat_handle_px * 0.58).max(4.0));
                    for fraction in [0.24_f32, 0.43, 0.62] {
                        let inset = to_points((chat_handle_px * fraction).max(1.0));
                        painter.line_segment(
                            [
                                position + egui::vec2(inward_x * inset, inward_y * grip_outer),
                                position + egui::vec2(inward_x * grip_outer, inward_y * inset),
                            ],
                            egui::Stroke::new(1.5_f32, theme::ACCENT()),
                        );
                    }

                    let this_corner = [move_left, move_top];
                    if handle.drag_started() {
                        // Snapshot the immutable start layout. Each resize frame is
                        // rebuilt from this layout plus egui's total drag displacement,
                        // so no per-frame delta can fight the live resized rectangle.
                        self.hud_edit_chat_resize_origin = Some(layout);
                        self.hud_edit_chat_resize_corner = Some(this_corner);
                        self.hud_edit_drag_origin = None;
                        self.hud_edit_drag_delta = [0.0, 0.0];
                        chat_resize_active = true;
                        self.egui_repaint_requested = true;
                    }
                    let active_corner = self.hud_edit_chat_resize_corner == Some(this_corner);
                    if active_corner && handle.dragged() {
                        chat_resize_active = true;
                        let start_layout = self.hud_edit_chat_resize_origin.unwrap_or(layout);
                        let start = ui::hud_element_rect(
                            HudElementId::Chat,
                            start_layout,
                            &rect_ctx,
                            size.width,
                            size.height,
                        );
                        let drag = handle
                            .total_drag_delta()
                            .unwrap_or(egui::Vec2::ZERO)
                            * pixels_per_point;
                        let mut left = start.x;
                        let mut top = start.y;
                        let mut right = start.x + start.width;
                        let mut bottom = start.y + start.height;
                        if move_left {
                            left += drag.x;
                        } else {
                            right += drag.x;
                        }
                        if move_top {
                            top += drag.y;
                        } else {
                            bottom += drag.y;
                        }

                        let alt_bypass = root.input(|input| input.modifiers.alt);
                        if self.hud_layout.snap_to_grid && !alt_bypass {
                            let grid = self.hud_layout.grid_size.clamp(1.0, 64.0);
                            if move_left {
                                left = (left / grid).round() * grid;
                            } else {
                                right = (right / grid).round() * grid;
                            }
                            if move_top {
                                top = (top / grid).round() * grid;
                            } else {
                                bottom = (bottom / grid).round() * grid;
                            }
                        }

                        // Neighbor-size snapping overrides grid rounding when
                        // a dragged chat edge nearly matches a nearby HUD
                        // element. The opposite edge stays fixed, so snapping
                        // adjusts the box's actual width/height, not its anchor.
                        let mut matched_size = [false; 2];
                        if self.hud_layout.snap_to_grid && !alt_bypass {
                            let proposed = ui::HudRect {
                                x: left, y: top,
                                width: (right - left).max(0.0),
                                height: (bottom - top).max(0.0),
                            };
                            let neighbors = HudElementId::ALL.into_iter()
                                .filter(|other| *other != HudElementId::Chat
                                    && self.hud_edit_element_enabled(*other)
                                    && !ui::hud_element_replaced(self.extensions.native_hidden,
                                        self.video.draw_hud, *other))
                                .map(|other| ui::hud_element_rect(other,
                                    self.hud_layout.element(other), &rect_ctx,
                                    size.width, size.height));
                            let (sizes, matched) = ui::snap_hud_neighbor_size(
                                proposed, neighbors, 14.0, 32.0);
                            matched_size = matched;
                            if matched[0] {
                                if move_left { left = right - sizes[0]; }
                                else { right = left + sizes[0]; }
                            }
                            if matched[1] {
                                if move_top { top = bottom - sizes[1]; }
                                else { bottom = top + sizes[1]; }
                            }
                        }

                        let mut base_layout = start_layout;
                        base_layout.offset = [0.0, 0.0];
                        base_layout.extent = [1.0, 1.0];
                        let base = ui::hud_element_rect(
                            HudElementId::Chat,
                            base_layout,
                            &rect_ctx,
                            size.width,
                            size.height,
                        );
                        let screen_w = size.width as f32;
                        let screen_h = size.height as f32;
                        let min_w = (base.width * 0.25).min(screen_w);
                        let min_h = (base.height * 0.25).min(screen_h);
                        let max_w = (base.width * 4.0).min(screen_w).max(min_w);
                        let max_h = (base.height * 8.0).min(screen_h).max(min_h);
                        if move_left {
                            left = left.clamp((right - max_w).max(0.0), right - min_w);
                        } else {
                            right = right.clamp(left + min_w, (left + max_w).min(screen_w));
                        }
                        if move_top {
                            top = top.clamp((bottom - max_h).max(0.0), bottom - min_h);
                        } else {
                            bottom = bottom.clamp(top + min_h, (top + max_h).min(screen_h));
                        }

                        // Small edge markers show which dimension locked to
                        // a neighbor. Never draw these into the actual game HUD.
                        if matched_size[0] && (right - left) > 0.0 {
                            painter.line_segment([
                                egui::pos2(full.left() + to_points(left), full.top() + to_points(bottom)),
                                egui::pos2(full.left() + to_points(right), full.top() + to_points(bottom)),
                            ], egui::Stroke::new(2.0, theme::ACCENT()));
                        }
                        if matched_size[1] && (bottom - top) > 0.0 {
                            painter.line_segment([
                                egui::pos2(full.left() + to_points(right), full.top() + to_points(top)),
                                egui::pos2(full.left() + to_points(right), full.top() + to_points(bottom)),
                            ], egui::Stroke::new(2.0, theme::ACCENT()));
                        }
                        let next_extent = [
                            ((right - left) / base.width.max(1.0)).clamp(0.25, 4.0),
                            ((bottom - top) / base.height.max(1.0)).clamp(0.25, 8.0),
                        ];
                        // Chat is bottom-left anchored. Left/top handles change the
                        // offset necessary to keep the opposite edge fixed; right/
                        // bottom handles naturally leave the corresponding origin.
                        let next_offset = ui::hud_pixel_delta_to_offset(
                            [left - base.x, bottom - (base.y + base.height)],
                            size.width, size.height);
                        let target = self.hud_layout.element_mut(HudElementId::Chat);
                        if target.extent != next_extent || target.offset != next_offset {
                            target.extent = next_extent;
                            target.offset = next_offset;
                            layout_changed = true;
                        }
                    }
                    if active_corner && handle.drag_stopped() {
                        // Keep the parent move response suppressed for this release
                        // frame even though the persistent resize state is cleared.
                        chat_resize_active = true;
                        self.hud_edit_chat_resize_origin = None;
                        self.hud_edit_chat_resize_corner = None;
                        drag_ended = true;
                    }
                }
            }

            if !chat_resize_active && (response.clicked() || response.drag_started()) {
                self.hud_edit_selected = Some(id);
                self.hud_edit_extension_selected = None;
                self.hud_edit_drag_origin = Some(layout.offset);
                self.hud_edit_drag_delta = [0.0, 0.0];
                self.hud_edit_chat_resize_origin = None;
                self.hud_edit_chat_resize_corner = None;
                self.egui_repaint_requested = true;
            }
            if !chat_resize_active && response.dragged() {
                let origin = self.hud_edit_drag_origin.unwrap_or(layout.offset);
                // Use total displacement from the immutable mouse-down snapshot.
                // `drag_delta()` is frame-local in egui and would pull the item
                // back toward its origin on every frame if used this way.
                let delta = response
                    .total_drag_delta()
                    .unwrap_or(egui::Vec2::ZERO)
                    * pixels_per_point;
                self.hud_edit_drag_delta = ui::hud_pixel_delta_to_offset(
                    [delta.x, delta.y], size.width, size.height);
                let mut offset = [
                    origin[0] + self.hud_edit_drag_delta[0],
                    origin[1] + self.hud_edit_drag_delta[1],
                ];
                let alt_bypass = root.input(|input| input.modifiers.alt);
                if self.hud_layout.snap_to_grid && !alt_bypass {
                    let grid = self.hud_layout.grid_size.clamp(1.0, 64.0);
                    let proposed = ui::HudElementLayout { offset, ..layout };
                    let (snapped, _) = snap_gameplay_hud_position(
                        id, proposed, &rect_ctx, size.width, size.height, grid, &neighbors);
                    offset = snapped.offset;
                }
                let target = self.hud_layout.element_mut(id);
                if target.offset != offset {
                    target.offset = offset;
                    layout_changed = true;
                }
            }
            if !chat_resize_active && response.drag_stopped() {
                drag_ended = true;
            }

            let selected = self.hud_edit_selected == Some(id);
            let outline = if selected {
                theme::ACCENT()
            } else if response.hovered() {
                theme::TEXT()
            } else {
                crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(170, 205, 230, 150), egui::Color32::from_rgba_premultiplied(175, 213, 170, 150))
            };
            painter.rect_stroke(
                // Draw the handle on the true snapped edge. The previous
                // 3-pixel expansion made even an 8-aligned default appear off-grid.
                rect,
                egui::CornerRadius::ZERO,
                egui::Stroke::new(if selected { 2.0_f32 } else { 1.0_f32 }, outline),
                egui::StrokeKind::Inside,
            );
            let disabled = match id {
                HudElementId::MovementKeys => self.movement_keys_hud.mode == 0,
                HudElementId::Fps => crate::performance::overlay::corner(self.video.draw_fps) == 0,
                HudElementId::KillFeed => !self.killfeed_settings.enabled,
                HudElementId::DepthMeter => !self.hud_layout.depth_meter_enabled,
                HudElementId::MiniScores => self.draw_scores == 0,
                HudElementId::Powerups => !self.draw_powerup_icons,
                _ => false,
            };
            let label = if disabled {
                format!("{} (off)", id.label())
            } else {
                if self.video.hud_style == 1 && id == HudElementId::Health {
                    "NATIVE HEALTH / ARMOR".to_owned()
                } else if self.video.hud_style == 1 && id == HudElementId::Ammo {
                    "NATIVE FORCE / AMMO".to_owned()
                } else { id.label().to_owned() }
            };
            // Keep the tag on screen for elements hugging the top edge.
            let (label_pos, label_align) = if rect.top() < 24.0 {
                (
                    rect.left_bottom() + egui::vec2(0.0, 8.0),
                    egui::Align2::LEFT_TOP,
                )
            } else {
                (
                    rect.left_top() + egui::vec2(0.0, -8.0),
                    egui::Align2::LEFT_BOTTOM,
                )
            };
            painter.text(
                label_pos,
                label_align,
                label,
                egui::FontId::proportional(11.0),
                outline,
            );
        }
        if drag_ended {
            self.hud_edit_drag_origin = None;
            self.hud_edit_drag_delta = [0.0, 0.0];
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
        }

        if let Some(selected) = self.hud_edit_selected {
            let (left, right, up, down, shift) = root.input(|input| {
                (
                    input.key_pressed(egui::Key::ArrowLeft),
                    input.key_pressed(egui::Key::ArrowRight),
                    input.key_pressed(egui::Key::ArrowUp),
                    input.key_pressed(egui::Key::ArrowDown),
                    input.modifiers.shift,
                )
            });
            let mut delta = [0.0_f32, 0.0_f32];
            let step = if shift {
                self.hud_layout.grid_size.clamp(1.0, 64.0)
            } else {
                1.0
            };
            if left {
                delta[0] -= step;
            }
            if right {
                delta[0] += step;
            }
            if up {
                delta[1] -= step;
            }
            if down {
                delta[1] += step;
            }
            if delta != [0.0, 0.0] {
                let delta = ui::hud_pixel_delta_to_offset(delta, size.width, size.height);
                let target = self.hud_layout.element_mut(selected);
                target.offset[0] += delta[0];
                target.offset[1] += delta[1];
                layout_changed = true;
            }

            // HUD edit owns the gameplay surface, so the wheel is free to be a
            // direct scale gesture. Keep it fine-grained; the toolbar slider is
            // still available for exact values.
            let scroll = root.input(|input| input.smooth_scroll_delta.y);
            if scroll.abs() > f32::EPSILON {
                let original = self.hud_layout.element(selected);
                let mut next = original;
                next.scale = (original.scale + scroll * 0.0025).clamp(0.5, 2.0);
                if self.hud_layout.snap_to_grid && !root.input(|i| i.modifiers.alt) {
                    let grid = self.hud_layout.grid_size.clamp(1.0, 64.0);
                    next.scale = ui::snap_hud_scale_to_grid(
                        selected, next, next.scale, &rect_ctx, size.width, size.height, grid);
                    next = snap_gameplay_hud_position(
                        selected, next, &rect_ctx, size.width, size.height, grid, &neighbors).0;
                }
                if original != next {
                    *self.hud_layout.element_mut(selected) = next;
                    layout_changed = true;
                }
            }
        }

        // Dynamic extension elements share the editor but not HudElementId.
        // IDs are stable across reloads and survive scripts being temporarily removed.
        self.egui_extension_hud_handles(root, full, pixels_per_point);

        let mut close_editor = false;
        let mut reset_selected = false;
        let mut reset_all = false;
        let mut reset_offscreen = false;
        let mut snap = self.hud_layout.snap_to_grid;
        let mut grid = self.hud_layout.grid_size;
        let mut selected_scale = self
            .hud_edit_selected
            .map(|id| self.hud_layout.element(id).scale)
            .or_else(|| self.hud_edit_extension_selected.as_ref().and_then(|key| {
                self.extensions.hud_widgets.iter().any(|widget| &widget.key == key)
                    .then(|| self.extensions.widget_placement(key).scale)
            }))
            .unwrap_or(1.0);
        let mut extension_layout_changed = false;
        let mut score_style = None;
        egui::Area::new(egui::Id::new("jka_hud_edit_toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 14.0))
            .order(egui::Order::Foreground)
            .show(root.ctx(), |ui| {
                egui::Frame::new()
                    .fill(crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(10, 15, 22, 236), theme::PANEL_FILL()))
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE_STRONG()))
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            theme::glow_label(ui, "HUD EDIT", 13.0, theme::TEXT());
                            ui.separator();
                            if ui.checkbox(&mut snap, "Snap").changed() {
                                layout_changed = true;
                            }
                            ui.label("Grid");
                            if ui
                                .add(egui::DragValue::new(&mut grid).range(1.0..=64.0).speed(1.0))
                                .changed()
                            {
                                layout_changed = true;
                            }
                            ui.separator();
                            ui.add_enabled_ui(
                                self.hud_edit_selected.is_some() || self.hud_edit_extension_selected.is_some(),
                                |ui| {
                                ui.label("Scale");
                                if ui
                                    .add(
                                        egui::Slider::new(&mut selected_scale, 0.5..=2.0)
                                            .show_value(true),
                                    )
                                    .changed()
                                {
                                    layout_changed = true;
                                }
                                if ui.button("RESET SELECTED").clicked() {
                                    reset_selected = true;
                                }
                            });
                            if ui.button("RESET ALL").clicked() {
                                reset_all = true;
                            }
                            if ui.button("RESET OFFSCREEN")
                                .on_hover_text("Reset lost HUD elements only (less than 8 pixels visible). Keeps other placements; Ctrl+Z to undo.")
                                .clicked() {
                                reset_offscreen = true;
                            }
                            if ui.button("DONE").clicked() {
                                close_editor = true;
                            }
                        });
                        if self.hud_edit_selected == Some(HudElementId::MiniScores) {
                            ui.horizontal(|ui| {
                                ui.label("Style");
                                for (value, label) in crate::app::hud::MINI_SCORE_STYLES {
                                    let on = value.parse() == Ok(self.draw_scores);
                                    if ui.selectable_label(on, label).clicked() && !on {
                                        score_style = Some(value);
                                    }
                                }
                            });
                        }
                        if self.hud_edit_selected == Some(HudElementId::DepthMeter) {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut self.hud_layout.depth_meter_enabled, "Show Depth Meter in game").changed() {
                                    layout_changed = true;
                                }
                                ui.label("Color");
                                if ui.color_edit_button_rgb(&mut self.hud_layout.depth_meter_color).changed() {
                                    layout_changed = true;
                                }
                            });
                        }
                        ui.horizontal(|ui| {
                            theme::label(
                                ui,
                                theme::plain(
                                    "Drag snaps actual panel edges to grid and nearby panels (align/touch). Wheel/Scale snaps dimensions to the grid; chat corners snap bounds and nearby sizes. ALT bypasses; arrows nudge 1 px, SHIFT+arrows use grid step. CTRL+Z undo, CTRL+Y redo.",
                                    10.5,
                                    theme::TEXT_FAINT(),
                                ),
                            );
                        });
                    });
            });

        if self.hud_layout.snap_to_grid != snap {
            self.hud_layout.snap_to_grid = snap;
        }
        let clamped_grid = grid.clamp(1.0, 64.0);
        if (self.hud_layout.grid_size - clamped_grid).abs() > f32::EPSILON {
            self.hud_layout.grid_size = clamped_grid;
        }
        if let Some(selected) = self.hud_edit_selected {
            let original = self.hud_layout.element(selected);
            let mut candidate = original;
            candidate.scale = selected_scale.clamp(0.5, 2.0);
            if candidate.scale != original.scale && self.hud_layout.snap_to_grid
                && !root.input(|i| i.modifiers.alt) {
                let grid = self.hud_layout.grid_size.clamp(1.0, 64.0);
                candidate.scale = ui::snap_hud_scale_to_grid(
                    selected, candidate, candidate.scale, &rect_ctx, size.width, size.height, grid);
                candidate = snap_gameplay_hud_position(
                    selected, candidate, &rect_ctx, size.width, size.height, grid, &neighbors).0;
            }
            let target = self.hud_layout.element_mut(selected);
            if *target != candidate {
                *target = candidate;
                layout_changed = true;
            }
            if selected == HudElementId::Chat {
                // Scaling glyphs also scales the chat bounds. Keep the current resized
                // extent physically recoverable on-screen; corner dragging is the only
                // UI for changing width/height.
                let mut unit = *target;
                unit.offset = [0.0, 0.0];
                unit.extent = [1.0, 1.0];
                let base = ui::hud_element_rect(
                    HudElementId::Chat,
                    unit,
                    &rect_ctx,
                    size.width,
                    size.height,
                );
                let max_x = (size.width as f32 / base.width.max(1.0)).clamp(0.25, 4.0);
                let max_y = (size.height as f32 / base.height.max(1.0)).clamp(0.25, 8.0);
                let extent = [target.extent[0].min(max_x), target.extent[1].min(max_y)];
                if target.extent != extent {
                    target.extent = extent;
                    layout_changed = true;
                }
            }
        }

        // The main HUD Edit toolbar must also scale the selected extension.
        // Extension placement is persisted separately in hud-layout.toml.
        if let Some(key) = self.hud_edit_extension_selected.as_deref() {
            if self.extensions.hud_widgets.iter().any(|widget| widget.key == key) {
                let mut placement = self.extensions.widget_placement(key);
                let scale = selected_scale.clamp(0.5, 2.0);
                if placement.scale != scale {
                    placement.scale = scale;
                    self.extensions.set_widget_placement(key, placement);
                    extension_layout_changed = true;
                }
            }
        }

        // HUD editor invariant: the resizable chat rectangle remains on-screen.
        // This also clamps a dragged box immediately instead of allowing it to
        // disappear and relying on a later reset to recover it.
        if self.hud_edit_selected == Some(HudElementId::Chat) {
            let layout = self.hud_layout.chat;
            let chat = ui::hud_element_rect(
                HudElementId::Chat,
                layout,
                &rect_ctx,
                size.width,
                size.height,
            );
            let mut correction = [0.0_f32, 0.0_f32];
            if chat.x < 0.0 {
                correction[0] -= chat.x;
            }
            if chat.x + chat.width > size.width as f32 {
                correction[0] -= chat.x + chat.width - size.width as f32;
            }
            if chat.y < 0.0 {
                correction[1] -= chat.y;
            }
            if chat.y + chat.height > size.height as f32 {
                correction[1] -= chat.y + chat.height - size.height as f32;
            }
            if correction != [0.0, 0.0] {
                let delta = ui::hud_pixel_delta_to_offset(
                    correction, size.width, size.height);
                self.hud_layout.chat.offset[0] += delta[0];
                self.hud_layout.chat.offset[1] += delta[1];
                layout_changed = true;
            }
        }
        if reset_selected {
            if let Some(selected) = self.hud_edit_selected {
                self.hud_layout.reset_element(selected);
                layout_changed = true;
            } else if let Some(key) = self.hud_edit_extension_selected.as_deref() {
                // Removing the override restores even a nonzero default offset
                // declared with hud_register(..., anchor, x, y).
                extension_layout_changed |= self.extensions.reset_widget_placement(key);
            }
            self.hud_edit_drag_origin = None;
            self.hud_edit_drag_delta = [0.0, 0.0];
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
        }
        if reset_all {
            // Restore authored defaults exactly; grid snapping is for edits,
            // not for changing the saved default layout at each resolution.
            self.hud_layout = HudLayout::default();
            extension_layout_changed |= self.extensions.reset_all_widget_placements();
            self.hud_edit_drag_origin = None;
            self.hud_edit_drag_delta = [0.0, 0.0];
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
            layout_changed = true;
        }
        if let Some(style) = score_style {
            match self.set_settings_cvar("cg_drawScores", style) {
                Ok(()) => layout_changed = true,
                Err(error) => self.console_status = error,
            }
        }
        if reset_offscreen {
            layout_changed |= reset_offscreen_native_hud(
                &mut self.hud_layout, &rect_ctx, size.width, size.height);
            extension_layout_changed |= self.reset_offscreen_extension_hud(size.width, size.height);
            self.hud_edit_drag_origin = None;
            self.hud_edit_drag_delta = [0.0, 0.0];
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
        }
        if extension_layout_changed {
            self.extensions.save_widget_layouts();
            self.publish_extension_hud_editor_state();
        }
        if layout_changed {
            self.mark_config_dirty();
            self.publish_ui();
            self.egui_repaint_requested = true;
        }
        // A slider, pointer drag, or corner resize is a single undo action,
        // no matter how many rendered frames it takes. Resets and key nudges
        // are recorded exactly like extension widget edits.
        let frame_after = self.hud_edit_snapshot();
        if frame_after != frame_before {
            self.hud_edit_history.mark_changed(frame_before);
        }
        if close_editor || !root.input(|input| input.pointer.primary_down()) {
            self.hud_edit_history.commit(&frame_after);
        }
        if close_editor {
            self.hud_edit_drag_origin = None;
            self.hud_edit_drag_delta = [0.0, 0.0];
            self.hud_edit_chat_resize_origin = None;
            self.hud_edit_chat_resize_corner = None;
            self.set_overlay(OverlayMode::None);
        }
    }

    /// `r_drawEntities` classname labels: one line of text above each
    /// positioned map entity, color-matched to its category and the box drawn
    /// by `App::rebuild_entity_markers`/`DebugVolumeRenderer`. Called first in
    /// `build_egui_menu`, before any menu/overlay content, and painted onto
    /// `ui`'s own layer (not a separate one — a same-order sibling layer
    /// created mid-frame paints on top of the frame's base layer regardless of
    /// call order, which is what put labels over the menu) so immediate-mode
    /// draw order does what it looks like: labels first, so anything the menu
    /// draws afterward on the same layer covers them.
    pub(in crate::app::egui_menu) fn egui_entity_labels(&mut self, ui: &mut egui::Ui) {
        const MAX_LABEL_DISTANCE: f32 = 4096.0;
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        let pixels_per_point = ui.ctx().pixels_per_point().max(0.001);
        let painter = ui.painter().clone();
        let eye = self.camera.position;
        let font = egui::FontId::proportional(12.0);
        // Staged models and effects (Map Mods / the placement tool).
        for (origin, text, [r, g, b]) in self.placement_marker_labels() {
            let render_point = glam::Vec3::from_array(scene::render_position(origin));
            if eye.distance(render_point) > MAX_LABEL_DISTANCE {
                continue;
            }
            let Some(screen) = self.camera.project_to_screen(size.width, size.height, render_point) else {
                continue;
            };
            let point = egui::pos2(screen.x / pixels_per_point, screen.y / pixels_per_point);
            theme::glow_text(&painter, point, egui::Align2::CENTER_BOTTOM, &text,
                font.clone(), egui::Color32::from_rgb(r, g, b));
        }
        let Some(graph) = self.entity_graph.as_deref() else {
            return;
        };
        for entity in &graph.entities {
            if !entity.positioned || entity.classname.is_empty() {
                continue;
            }
            let origin = self.live_entity_origin(entity);
            let render_point = glam::Vec3::from_array(scene::render_position(origin));
            if eye.distance(render_point) > MAX_LABEL_DISTANCE {
                continue;
            }
            let Some(screen) = self
                .camera
                .project_to_screen(size.width, size.height, render_point)
            else {
                continue;
            };
            let point = egui::pos2(screen.x / pixels_per_point, screen.y / pixels_per_point);
            let [r, g, b, _] = entity.category.color();
            theme::glow_text(
                &painter,
                point,
                egui::Align2::CENTER_BOTTOM,
                &entity.classname,
                font.clone(),
                egui::Color32::from_rgb(r, g, b),
            );
        }
    }

    pub(in crate::app::egui_menu) fn egui_map_editor(&mut self, root: &mut egui::Ui) {
        self.map_edit_toolbar_rect = None;
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }

        let pixels_per_point = root.ctx().pixels_per_point().max(0.001);
        let viewport_points = egui::vec2(
            size.width as f32 / pixels_per_point,
            size.height as f32 / pixels_per_point,
        );
        let view_proj = self.camera.view_projection(size.width, size.height);
        let project = |point_jka: [f64; 3]| -> Option<egui::Pos2> {
            let render = scene::render_position(point_jka.map(|v| v as f32));
            let clip = view_proj * glam::Vec3::from_array(render).extend(1.0);
            if clip.w <= 0.001 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            if ndc.z < -0.1 || ndc.z > 1.1 {
                return None;
            }
            Some(egui::pos2(
                (ndc.x * 0.5 + 0.5) * viewport_points.x,
                (1.0 - (ndc.y * 0.5 + 0.5)) * viewport_points.y,
            ))
        };

        if let Some(editor) = self.map_editor.as_ref() {
            let painter = root.painter().clone();
            let changed = editor.changed_geometries();
            let selected = editor.selected_geometry();
            let selected_face = editor.selected.map(|selection| selection.face);

            for geometry in changed {
                for face in geometry.faces {
                    if face.vertices.len() < 2 {
                        continue;
                    }
                    for edge in 0..face.vertices.len() {
                        let a = face.vertices[edge];
                        let b = face.vertices[(edge + 1) % face.vertices.len()];
                        if let (Some(a), Some(b)) = (project(a), project(b)) {
                            painter.line_segment(
                                [a, b],
                                egui::Stroke::new(
                                    0.75_f32,
                                    egui::Color32::from_rgba_unmultiplied(255, 166, 64, 90),
                                ),
                            );
                        }
                    }
                }
            }
            if let Some(geometry) = selected {
                for face in geometry.faces {
                    if face.vertices.len() < 2 {
                        continue;
                    }
                    let selected_face_line = selected_face == Some(face.face_index);
                    for edge in 0..face.vertices.len() {
                        let a = face.vertices[edge];
                        let b = face.vertices[(edge + 1) % face.vertices.len()];
                        if let (Some(a), Some(b)) = (project(a), project(b)) {
                            painter.line_segment(
                                [a, b],
                                egui::Stroke::new(
                                    if selected_face_line {
                                        1.75_f32
                                    } else {
                                        1.0_f32
                                    },
                                    if selected_face_line {
                                        egui::Color32::from_rgba_unmultiplied(255, 214, 92, 210)
                                    } else {
                                        crate::app::egui_theme::pick(egui::Color32::from_rgba_unmultiplied(80, 220, 255, 150), egui::Color32::from_rgba_unmultiplied(175, 213, 170, 150))
                                    },
                                ),
                            );
                        }
                    }
                }
            }
        }

        let mut save_requested = false;
        let mut revert_requested = false;
        let mut close_requested = false;
        let mut snapshot_refresh_requested = false;
        let toolbar = egui::Area::new(egui::Id::new("jka_map_edit_toolbar"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .order(egui::Order::Foreground)
            .show(root.ctx(), |ui| {
                egui::Frame::new()
                    .fill(crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(8, 13, 20, 242), theme::PANEL_FILL()))
                    .stroke(egui::Stroke::new(1.0_f32, theme::LINE_STRONG()))
                    .inner_margin(egui::Margin::symmetric(14, 9))
                    .show(ui, |ui| {
                        let Some(editor) = self.map_editor.as_mut() else {
                            ui.horizontal(|ui| {
                                theme::glow_label(ui, "MAP EDIT", 13.0, theme::TEXT());
                                ui.label(egui::RichText::new("This source map is not a writable loose .map file.").color(theme::WARNING()));
                                if ui.button("DONE").clicked() { close_requested = true; }
                            });
                            return;
                        };

                        ui.horizontal(|ui| {
                            theme::glow_label(ui, "MAP EDIT", 13.0, theme::TEXT());
                            ui.separator();
                            if ui.selectable_label(editor.tool == MapEditTool::MoveBrush, "BRUSH MOVE").clicked() {
                                editor.cancel_drag();
                                snapshot_refresh_requested = true;
                                editor.tool = MapEditTool::MoveBrush;
                                editor.status = "Brush Move: click a brush and drag in the camera plane.".into();
                            }
                            if ui.selectable_label(editor.tool == MapEditTool::MoveFace, "FACE RESIZE").clicked() {
                                editor.cancel_drag();
                                snapshot_refresh_requested = true;
                                editor.tool = MapEditTool::MoveFace;
                                editor.status = "Face Resize: click a face and drag along its normal.".into();
                            }
                            ui.separator();
                            ui.label("Grid");
                            ui.add(egui::DragValue::new(&mut editor.grid).range(0.125..=256.0).speed(1.0));
                            ui.separator();
                            let pending = editor.pending_changes;
                            ui.label(egui::RichText::new(format!("{pending} pending change{}", if pending == 1 { "" } else { "s" }))
                                .color(if pending == 0 { theme::TEXT_DIM() } else { theme::WARNING() }));
                            if ui.add_enabled(pending != 0, egui::Button::new("SAVE")).clicked() {
                                save_requested = true;
                            }
                            if ui.add_enabled(pending != 0, egui::Button::new("REVERT")).clicked() {
                                revert_requested = true;
                            }
                            if ui.button("DONE").clicked() { close_requested = true; }
                        });
                        ui.horizontal(|ui| {
                            let selection = editor.selected.map_or_else(
                                || "No brush selected".to_owned(),
                                |selection| format!(
                                    "entity {} / brush {} / face {}  {}",
                                    selection.entity,
                                    selection.brush,
                                    selection.face,
                                    editor.selected_shader().unwrap_or("<no shader>")
                                ),
                            );
                            theme::label(ui, theme::plain(
                                &format!("{}  ·  {}  ·  LMB selects/drags. ESC exits edit mode without discarding pending edits.", selection, editor.status),
                                10.5,
                                theme::TEXT_FAINT(),
                            ));
                        });
                    });
            });
        self.map_edit_toolbar_rect = Some(toolbar.response.rect);
        if snapshot_refresh_requested {
            self.publish_snapshot();
        }

        if revert_requested {
            if let Some(editor) = self.map_editor.as_mut() {
                editor.revert_all();
            }
            self.queue_map_edit_preview();
            self.publish_snapshot();
            self.egui_repaint_requested = true;
        }
        if save_requested {
            let result = self.map_editor.as_mut().map(|editor| {
                editor.save()?;
                Ok::<_, String>(editor.source_path.clone())
            });
            match result {
                Some(Ok(path)) => {
                    self.console_status = format!("MAP EDIT SAVED: {}", path.display());
                    self.push_console_path_line(format!("^2{}", self.console_status), path);
                    // Save may happen while a live textured drag preview is still
                    // building. Queue the newest reparsed document instead of
                    // superseding it with another full rebuild immediately.
                    self.queue_map_edit_preview();
                    self.publish_snapshot();
                }
                Some(Err(error)) => {
                    self.console_status = format!("MAP EDIT SAVE FAILED: {error}");
                    self.push_console_line(format!("^1{}", self.console_status));
                    if let Some(editor) = self.map_editor.as_mut() {
                        editor.status = error;
                    }
                }
                None => {}
            }
            self.egui_repaint_requested = true;
        }
        if close_requested {
            if let Some(editor) = self.map_editor.as_mut() {
                editor.cancel_drag();
            }
            self.set_overlay(OverlayMode::None);
            self.publish_snapshot();
        }
    }
}

impl App {
    fn egui_extension_hud_handles(&mut self, root: &mut egui::Ui, full: egui::Rect, ppp: f32) {
        let widgets = self.extensions.hud_widgets.clone();
        if widgets.is_empty() { self.hud_edit_extension_selected = None; return; }
        let painter = root.painter().clone();
        let mut save_layout = false;
        let mut visual_changed = false;
        let Some(window) = self.window.as_ref() else { return; };
        let screen = window.inner_size();
        for widget in &widgets {
            let p = self.extensions.widget_placement(&widget.key);
            let to_pt = |n: f32| n / ppp;
            let (ox, oy) = crate::extensions::hud_widget_origin(
                widget.anchor, p, widget.width, widget.height, screen.width as f32, screen.height as f32);
            let rect = egui::Rect::from_min_size(
                full.min + egui::vec2(to_pt(ox), to_pt(oy)),
                egui::vec2(to_pt(widget.width*p.scale), to_pt(widget.height*p.scale)),
            );
            let response = root.interact(rect, egui::Id::new(("ext_hud", &widget.key)), egui::Sense::click_and_drag());
            if response.clicked() || response.drag_started() {
                self.hud_edit_extension_selected = Some(widget.key.clone());
                self.hud_edit_selected = None;
                self.hud_edit_drag_origin = Some([p.x,p.y]);
            }
            if response.dragged() {
                let origin = self.hud_edit_drag_origin.unwrap_or([p.x,p.y]);
                let delta = response.total_drag_delta().unwrap_or(egui::Vec2::ZERO)*ppp;
                let (mut x,mut y)=(origin[0]+delta.x,origin[1]+delta.y);
                if self.hud_layout.snap_to_grid && !root.input(|i| i.modifiers.alt) {
                    let grid=self.hud_layout.grid_size.clamp(1.0,64.0);
                    x=(x/grid).round()*grid; y=(y/grid).round()*grid;
                }
                self.extensions.set_widget_placement(&widget.key,
                    crate::extensions::HudPlacement { x,y,..p });
                visual_changed=true;
            }
            if response.drag_stopped() {
                self.hud_edit_drag_origin=None;
                save_layout=true;
            }
            let selected = self.hud_edit_extension_selected.as_deref() == Some(widget.key.as_str());
            let outline = if selected { theme::ACCENT() }
                else if response.hovered() { theme::TEXT() }
                else { crate::app::egui_theme::pick(egui::Color32::from_rgba_premultiplied(170,205,230,150), egui::Color32::from_rgba_premultiplied(175,213,170,150)) };
            painter.rect_stroke(rect,egui::CornerRadius::ZERO,
                egui::Stroke::new(if selected {2.0}else{1.0},outline),egui::StrokeKind::Inside);
            painter.text(rect.left_top()+egui::vec2(0.0,-8.0),egui::Align2::LEFT_BOTTOM,
                format!("EXT: {}{}", widget.name, if p.visible {""} else {" (hidden)"}),
                egui::FontId::proportional(11.0),outline);
        }
        if let Some(id) = self.hud_edit_extension_selected.clone() {
            if widgets.iter().any(|w|w.key==id) {
                let mut p=self.extensions.widget_placement(&id);
                let old=p;
                let mut reset_widget=false;
                egui::Area::new(egui::Id::new("extension_hud_toolbar"))
                    .anchor(egui::Align2::CENTER_BOTTOM,egui::vec2(0.0,-15.0))
                    .order(egui::Order::Foreground)
                    .show(root.ctx(),|ui| {
                        egui::Frame::new().fill(egui::Color32::from_black_alpha(225))
                            .inner_margin(egui::Margin::same(9)).show(ui,|ui|{
                            ui.horizontal(|ui| {
                                ui.label(format!("EXT: {id}"));
                                ui.checkbox(&mut p.visible,"Visible");
                                ui.label("Scale");
                                ui.add(egui::Slider::new(&mut p.scale,0.5..=2.0));
                                if ui.button("RESET").clicked() { reset_widget=true; }
                            });
                        });
                    });
                if reset_widget {
                    if self.extensions.reset_widget_placement(&id) {
                        save_layout=true; visual_changed=true;
                    }
                    self.hud_edit_drag_origin=None;
                } else {
                    let scroll=root.input(|i|i.smooth_scroll_delta.y);
                    if scroll.abs()>f32::EPSILON {
                        p.scale=(p.scale+scroll*0.0025).clamp(0.5,2.0);
                    }
                    if p!=old {
                        self.extensions.set_widget_placement(&id,p);
                        save_layout=true; visual_changed=true;
                    }
                }
            }
        }
        if save_layout { self.extensions.save_widget_layouts(); }
        if visual_changed { self.publish_extension_hud_editor_state(); }
    }

    /// Recover registered extension widgets using their own pixel-space anchors.
    /// Keep hidden widgets hidden and leave unloaded extension layouts alone.
    fn reset_offscreen_extension_hud(&mut self, w: u32, h: u32) -> bool {
        let mut changed = false;
        for widget in self.extensions.hud_widgets.clone() {
            let rect_for = |placement: crate::extensions::HudPlacement| {
                let (x, y) = crate::extensions::hud_widget_origin(
                    widget.anchor, placement, widget.width, widget.height, w as f32, h as f32);
                ui::HudRect { x, y, width: widget.width * placement.scale,
                    height: widget.height * placement.scale }
            };
            let original = self.extensions.widget_placement(&widget.key);
            if !hud_rect_offscreen(rect_for(original), w, h) { continue; }
            let mut recovered = crate::extensions::HudPlacement::for_anchor(widget.anchor);
            recovered.x += widget.default_offset[0];
            recovered.y += widget.default_offset[1];
            recovered.visible = original.visible;
            let delta = hud_rect_recovery_delta(rect_for(recovered), w, h);
            recovered.x += delta[0];
            recovered.y += delta[1];
            if recovered != original {
                self.extensions.set_widget_placement(&widget.key, recovered);
                changed |= self.extensions.widget_placement(&widget.key) != original;
            }
        }
        changed
    }

    /// Send a placement-only update without reloading HUD art or shaders.
    fn publish_extension_hud_editor_state(&mut self) {
        self.render_command(crate::app::RenderCommand::SetExtensionHud(
            self.extensions.placed_widgets(), self.extensions.native_hidden, {
                let mut images = self.extensions.hud_images.clone();
                crate::ui::append_native_hud_images(&mut images, self.video.hud_style,
                    self.fs_roots.active_jk2.is_some() || self.live_input.is_jk2());
                if self.fs_roots.active_jk2.is_some() || self.live_input.is_jk2() {
                    ui::append_jk2_ctf_images(&mut images);
                } else if self.video.jk2_enhanced_flag_status != 0 {
                    ui::append_flag_status_images(&mut images);
                }
                if self.japro_cg.spec_hud >= 2 {
                    ui::append_broadcast_flag_images(&mut images);
                }
                if self.draw_powerup_icons {
                    ui::append_powerup_images(&mut images, crate::items::powerup_icons().iter().flatten().map(String::as_str));
                }
                ui::append_mp_timer_image(&mut images, self.siege_timer_menu.as_ref());
                images
            }, self.extensions.hud_shaders.clone(),
        ));
        self.egui_repaint_requested = true;
    }
}

#[cfg(test)]
mod offscreen_hud_tests {
    use super::*;

    #[test]
    fn detect_lost_handles_on_all_edges_without_touching_visible_panels() {
        let rect = |x, y| ui::HudRect { x, y, width: 100.0, height: 50.0 };
        for (x, y) in [(-100.0, 20.0), (1280.0, 20.0), (20.0, -50.0), (20.0, 720.0),
                       (1277.0, 20.0), (20.0, 717.0)] {
            assert!(hud_rect_offscreen(rect(x, y), 1280, 720));
        }
        for (x, y) in [(0.0, 0.0), (1180.0, 670.0), (-20.0, 20.0), (20.0, 700.0)] {
            assert!(!hud_rect_offscreen(rect(x, y), 1280, 720));
        }
        assert!(!hud_rect_offscreen(ui::HudRect { width: 0.0, ..rect(-500.0, 0.0) }, 1280, 720));
    }

    #[test]
    fn recover_even_when_default_bounds_are_offscreen_or_oversized() {
        let rect = ui::HudRect { x: -100.0, y: 800.0, width: 100.0, height: 50.0 };
        assert_eq!(hud_rect_recovery_delta(rect, 1280, 720), [100.0, -130.0]);
        let rect = ui::HudRect { x: 10.0, y: -50.0, width: 1600.0, height: 800.0 };
        assert_eq!(hud_rect_recovery_delta(rect, 1280, 720), [-10.0, 50.0]);
    }

    #[test]
    fn recover_native_layout_without_grid_snapping_or_resetting_other_elements() {
        let ctx = ui::HudRectContext::new(
            Default::default(), &Default::default(), &Default::default(),
            1, &Default::default(), Default::default(), false, [0.0; 2], 0,
        );
        for (w, h) in [(1280, 720), (1920, 1080)] {
            let mut layout = HudLayout::default();
            layout.snap_to_grid = true;
            layout.grid_size = 37.0;
            layout.center_print.offset = [12.345, 7.891];
            let before = layout.center_print;
            layout.fps.offset = [4000.0, -4000.0];
            assert!(reset_offscreen_native_hud(&mut layout, &ctx, w, h));
            assert_eq!(layout.fps, HudLayout::default().fps);
            assert_eq!(layout.center_print, before);
            assert_eq!(layout.grid_size, 37.0);
            assert!(layout.snap_to_grid);
            let rect = ui::hud_element_rect(HudElementId::Fps, layout.fps, &ctx, w, h);
            assert!(!hud_rect_offscreen(rect, w, h));
        }
    }
}
