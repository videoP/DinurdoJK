use super::{studio_paint_clip, sui, theme, App, StudioTimelineGeometry};
use crate::app::render_studio::RenderStudio;
use crate::app::render_studio_environment::{read, read_stage};
use jka_studio::environment::{Clip, Curve, Ease, Property as P, Track, WorldLighting};

impl App {
    pub(super) fn environment_lanes(
        &mut self,
        ui: &mut egui::Ui,
        g: &StudioTimelineGeometry,
        locked: bool,
    ) {
        let bounds =
            egui::Rect::from_min_max(egui::pos2(g.x0, g.draw.top()), g.draw.right_bottom())
                .intersect(ui.clip_rect());
        let p = ui.painter().with_clip_rect(bounds);
        let s = &mut self.render_studio;
        let base = s.timeline.audio_row(s.timeline.audio_tracks.len());
        let mut select = None;
        let mut seek = None;
        let mut focus = None;
        use crate::app::render_studio_timeline::StudioTrackRow::*;
        let mut toggle = None;
        let mut move_key = None;
        for (row, kind) in s.timeline.environment_rows().enumerate() {
            let y = g.row_y((base + row) as f32);
            let header = egui::Rect::from_min_max(
                egui::pos2(g.draw.left(), y),
                egui::pos2(g.x0, y + g.lane_h),
            );
            if matches!(kind, EnvironmentGroup | Environment(_)) {
                let r = ui.interact(
                    header,
                    ui.make_persistent_id(("env_header", row)),
                    egui::Sense::click(),
                );
                if r.clicked() {
                    toggle = Some(kind);
                }
                r.on_hover_text("Expand or collapse environment tracks and animated properties");
            }
            let track = match kind {
                Environment(t) => t,
                EnvironmentKeys(prop) => {
                    for (i, c) in s
                        .timeline
                        .environment
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| c.track == prop.spec().0)
                    {
                        let Some((n, curve)) = c
                            .curves
                            .iter()
                            .enumerate()
                            .find(|(_, k)| k.property == prop)
                        else {
                            continue;
                        };
                        for (k, &(key, v)) in curve.keys.iter().enumerate() {
                            let time = c.start + (key - c.offset);
                            if time < c.start || time >= c.end() {
                                continue;
                            }
                            let pos = egui::pos2(g.time_x(time), y + g.lane_h * 0.5);
                            let r = egui::Rect::from_center_size(pos, egui::vec2(14., 14.));
                            if !r.intersects(bounds) {
                                continue;
                            }
                            p.add(egui::Shape::convex_polygon(
                                vec![
                                    r.center_top(),
                                    r.right_center(),
                                    r.center_bottom(),
                                    r.left_center(),
                                ],
                                theme::WARNING(),
                                egui::Stroke::NONE,
                            ));
                            if locked {
                                continue;
                            }
                            let hit = ui.interact(
                                r.intersect(bounds),
                                ui.make_persistent_id(("env_key", i, n, k)),
                                egui::Sense::click_and_drag(),
                            );
                            if hit.clicked() || hit.dragged() {
                                select = Some(i);
                                seek = Some(time);
                            }
                            if hit.dragged() {
                                if let Some(point) = hit.interact_pointer_pos() {
                                    let lo = if k > 0 {
                                        curve.keys[k - 1].0 + 0.00001
                                    } else {
                                        0.
                                    };
                                    let hi = curve
                                        .keys
                                        .get(k + 1)
                                        .map_or(c.offset + c.duration, |v| v.0)
                                        - 0.00001;
                                    if lo <= hi {
                                        let local = c
                                            .local(g.time_at(point.x))
                                            .clamp(lo, hi)
                                            .min(c.offset + c.duration - 0.00001);
                                        move_key = Some((i, n, k, local));
                                        seek = Some(c.start + local - c.offset);
                                    }
                                }
                            }
                            hit.on_hover_text(format!(
                                "{} · {:.3} s · {:.3}",
                                prop.spec().1,
                                time,
                                v
                            ));
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            for (i, c) in s
                .timeline
                .environment
                .iter()
                .enumerate()
                .filter(|(_, c)| c.track == track)
            {
                let rect = egui::Rect::from_min_max(
                    egui::pos2(g.time_x(c.start), y + 3.),
                    egui::pos2(g.time_x(c.end()), y + g.lane_h - 3.),
                );
                if s.env_ui.focus && s.env_ui.selected == Some(i) {
                    focus = Some(rect)
                }
                let color = if c.enabled && s.env_ui.solo.is_none_or(|k| k == track) {
                    sui::SCENE
                } else {
                    theme::TEXT_FAINT()
                };
                studio_paint_clip(
                    &p,
                    rect,
                    color,
                    s.env_ui.selected == Some(i),
                    &c.name,
                    if c.enabled { "" } else { "Muted" },
                );
                for curve in &c.curves {
                    for &(key, _) in &curve.keys {
                        let t = key - c.offset + c.start;
                        if t >= c.start && t < c.end() {
                            let pos = egui::pos2(g.time_x(t), rect.bottom() - 5.);
                            p.circle_filled(pos, 3., theme::WARNING());
                        }
                    }
                }
                if locked || !rect.intersects(bounds) {
                    continue;
                }
                let r = ui.interact(
                    rect.intersect(bounds),
                    ui.make_persistent_id(("env_clip", i)),
                    egui::Sense::click_and_drag(),
                );
                let pointer = r
                    .interact_pointer_pos()
                    .or_else(|| r.hover_pos())
                    .unwrap_or(rect.center());
                let edge = if rect.width() < 18. {
                    0
                } else if pointer.x < rect.left() + 6. {
                    -1
                } else if pointer.x > rect.right() - 6. {
                    1
                } else {
                    0
                };
                if r.clicked() || r.drag_started() {
                    select = Some(i)
                }
                if r.double_clicked() {
                    seek = Some(g.time_at(pointer.x))
                }
                if r.drag_started() {
                    let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
                    let edge = if rect.width() < 18. {
                        0
                    } else if start.x < rect.left() + 6. {
                        -1
                    } else if start.x > rect.right() - 6. {
                        1
                    } else {
                        0
                    };
                    s.env_ui.drag = Some((i, c.start, c.duration, c.offset, edge));
                }
                r.on_hover_cursor(if edge == 0 {
                    egui::CursorIcon::Grab
                } else {
                    egui::CursorIcon::ResizeHorizontal
                })
                .on_hover_text("Drag to move or trim · Double-click to seek · K to split");
            }
        }
        if let Some((i, n, k, time)) = move_key {
            s.timeline.environment[i].curves[n].keys[k].0 = time;
        }
        match toggle {
            Some(EnvironmentGroup) => {
                s.timeline.environment_collapsed = !s.timeline.environment_collapsed
            }
            Some(Environment(t)) => {
                s.timeline.expanded_environment =
                    (s.timeline.expanded_environment != Some(t)).then_some(t)
            }
            _ => {}
        }
        if let Some(rect) = focus {
            ui.scroll_to_rect(rect, None);
            s.env_ui.focus = false;
        }
        if let Some(i) = select {
            s.select_environment(i);
        }
        if let Some(t) = seek {
            s.timeline.seek(t);
        }
        if let Some((i, start, d, offset, edge)) = s.env_ui.drag {
            let delta = ui.input(|i| {
                i.pointer
                    .interact_pos()
                    .zip(i.pointer.press_origin())
                    .map(|(p, a)| f64::from((p.x - a.x) / g.zoom))
            });
            if let (Some(dx), Some(c)) = (delta, s.timeline.environment.get_mut(i)) {
                match edge {
                    -1 => {
                        let dx =
                            dx.clamp(-start.min(offset), (d - 0.01).max(0.).min(36000. - offset));
                        c.start = start + dx;
                        c.duration = d - dx;
                        c.offset = offset + dx;
                    }
                    1 => c.duration = (d + dx).clamp(0.01, (36000. - start).max(0.01)),
                    _ => c.start = (start + dx).clamp(0., 36000. - d),
                }
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                s.env_ui.drag = None;
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(i) = s.env_ui.look_drag.take() {
                if let Some(pos) = ui
                    .input(|i| i.pointer.latest_pos())
                    .filter(|p| bounds.contains(*p) && !locked)
                {
                    self.apply_look(i, g.time_at(pos.x));
                }
            }
        }
    }

    pub(super) fn environment_inspector(&mut self, ui: &mut egui::Ui, index: usize) {
        let now = self.render_studio.timeline_time();
        let light = self.studio_scene_light(now);
        // Base values are what the Studio shows now, not gameplay settings.
        let current = self.studio_scene_video(now);
        let s = &mut self.render_studio;
        let stage = s.timeline.demo_at(now).is_none();
        // Overlapping looks use insertion order. Keep covered clips reachable.
        if let Some(current) = s.timeline.environment.get(index) {
            let mut picked = index;
            let track = current.track;
            if s.timeline
                .environment
                .iter()
                .filter(|c| c.track == track)
                .nth(1)
                .is_some()
            {
                egui::ComboBox::from_id_salt("environment_clip")
                    .selected_text(format!("{} · {:.2}s", current.name, current.start))
                    .show_ui(ui, |ui| {
                        for (n, c) in s
                            .timeline
                            .environment
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.track == track)
                        {
                            ui.selectable_value(
                                &mut picked,
                                n,
                                format!("{} · {:.2}s", c.name, c.start),
                            );
                        }
                    });
                if picked != index {
                    s.select_environment(picked);
                    return;
                }
            }
        }
        let Some(c) = s.timeline.environment.get_mut(index) else {
            return;
        };
        let track = c.track;
        sui::inspector_title(
            ui,
            sui::SCENE,
            "Environment",
            track.label(),
            "Later clips override shared properties. Right-click a property for options.",
        );
        ui.text_edit_singleline(&mut c.name);
        if c.name.len() > 256 {
            c.name = c.name.chars().take(64).collect();
        }
        ui.horizontal(|ui| {
            ui.checkbox(&mut c.enabled, "Enabled");
            let mut solo = s.env_ui.solo == Some(track);
            if ui
                .checkbox(&mut solo, "Solo")
                .on_hover_text("Preview only")
                .changed()
            {
                s.env_ui.solo = solo.then_some(track);
            }
        });
        let mut jump = None;
        let mut delete = false;
        let mut split = false;
        let mut copy = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Go to start").clicked() {
                jump = Some(c.start);
            }
            copy = ui.button("Copy").clicked();
            split = ui
                .add_enabled(now > c.start && now < c.end(), egui::Button::new("Split"))
                .clicked();
            delete = ui.button("Delete").clicked();
        });
        sui::section(ui, ("env_range", index), "Timing", None, false, |ui| {
            for (label, value, max, min) in [
                ("Start", &mut c.start, 36000. - c.duration, 0.),
                ("Fade in", &mut c.fade_in, c.duration, 0.),
                ("Fade out", &mut c.fade_out, c.duration, 0.),
            ] {
                sui::prop_row(ui, label, |ui| {
                    ui.add(
                        egui::DragValue::new(value)
                            .speed(0.02)
                            .range(min..=max)
                            .suffix(" s"),
                    )
                });
            }
            sui::prop_row(ui, "Duration", |ui| {
                ui.add(
                    egui::DragValue::new(&mut c.duration)
                        .speed(0.02)
                        .range(0.01..=36000. - c.start)
                        .suffix(" s"),
                )
            });
        });
        let t = c.local(now);
        let inside = now >= c.start && now < c.end();
        if !inside {
            sui::hint(ui, "Move the playhead onto the clip to edit animation.");
        }
        let mut remove = None;
        if ui
            .small_button("Reset properties")
            .on_hover_text("Remove all overrides and keys from this clip")
            .clicked()
        {
            c.curves.clear();
        }
        if track == Track::Sky {
            sui::prop_row(ui, "World lighting", |ui| {
                sui::segmented(ui, &mut c.world, &[(WorldLighting::Off, "Off"), (WorldLighting::Relit, "Relit")])
            });
            sui::hint(ui, match c.world {
                WorldLighting::Off => "The map's own lighting. Sun and lighting keys do not light the world while this clip is active.",
                WorldLighting::Relit => "The world follows this sky. Bakes once while lighting holds still; renders live for clips where it changes.",
            });
        }
        let inspector = ui.min_rect();
        ui.push_id(("environment", index), |ui| {
            if track==Track::Lighting {
                sui::hint(ui,"Sun and ambient affect all animation tracks. Fill color applies to characters. Map lighting caps sun at 4 and ambient at 1.");
                let base=|p|if stage || P::FILL_COLOR.contains(&p) {
                    read_stage(light,p).unwrap_or(0.)
                } else {read(&current,p)};
                for (label,keys) in [("Sun color",P::SUN_COLOR),("Fill color",P::FILL_COLOR),("Toward sun",P::SUN_DIRECTION)] {
                    ui.push_id(label,|ui|light_vector(ui,c,label,keys,keys.map(base),t,inside));
                }
            }
            for (n, curve) in c.curves.iter_mut().enumerate() {
                if curve.property.light_component(){continue}
                ui.push_id(n, |ui| {
                    if property(ui, curve, t, inside, c.start - c.offset, &mut jump) {
                        remove = Some(n);
                    }
                });
            }
            ui.menu_button("+ Property", |ui| {
                for &p in P::ALL {
                    let (kind, label, min, max) = p.spec();
                    if kind != track || p.light_component() || c.curves.iter().any(|x| x.property == p) {
                        continue;
                    }
                    if ui.button(label).clicked() {
                        let value=if stage {read_stage(light,p)}else{None}.unwrap_or_else(||read(&current,p));
                        c.curves.push(Curve::new(p,value.clamp(min,max)));
                        ui.close();
                    }
                }
            });
        });
        if let Some(n) = remove {
            c.curves.remove(n);
        }
        // A drag that started on this inspector's values (not the timeline).
        let area = inspector.union(ui.min_rect());
        s.env_ui.live_edit = ui.ctx().dragged_id().is_some()
            && ui.input(|i| i.pointer.press_origin()).is_some_and(|p| area.contains(p));
        if let Some(time) = jump {
            s.timeline.seek(time.max(0.));
        }
        if copy {
            s.copy_selection();
        }
        if split {
            s.split_environment(now);
        }
        if delete {
            s.remove_environment();
        }
    }
}

// Three scalar curves share a picker and key button. The timeline can
// still display and retime each channel independently.
fn light_vector(
    ui: &mut egui::Ui,
    clip: &mut Clip,
    label: &str,
    keys: [P; 3],
    base: [f32; 3],
    t: f64,
    inside: bool,
) {
    let channels = keys.map(|p| clip.curves.iter().find(|c| c.property == p));
    let mut value = std::array::from_fn(|i| channels[i].map_or(base[i], |c| c.sample(t)));
    let animated = channels.iter().flatten().any(|c| !c.keys.is_empty());
    let keyed = channels
        .iter()
        .all(|c| c.is_some_and(|c| c.keys.iter().any(|k| (k.0 - t).abs() < 0.0001)));
    let mut toggle = false;
    let mut reset = false;
    let mut changed = false;
    let direction = keys == P::SUN_DIRECTION;
    ui.horizontal(|ui| {
        toggle = ui
            .add_enabled(inside, egui::Button::new(if keyed { "◆" } else { "◇" }))
            .on_hover_text("Add or remove keys for all three channels")
            .clicked();
        ui.label(label);
        if !direction {
            changed = ui
                .add_enabled_ui(inside || !animated, |ui| {
                    ui.color_edit_button_rgb(&mut value)
                })
                .inner
                .changed();
        }
        if channels.iter().any(Option::is_some) {
            reset = ui
                .small_button("×")
                .on_hover_text("Remove this override and its keys")
                .clicked();
        }
    });
    if direction {
        changed = sui::prop_vec3(
            ui,
            "",
            &mut value,
            0.02,
            ["X", "Y", "Z"],
            inside || !animated,
        );
        value = value.map(|v| v.clamp(-1., 1.));
        if glam::Vec3::from_array(value).length_squared() < 1e-6 {
            return;
        }
    }
    if reset {
        clip.curves.retain(|c| !keys.contains(&c.property));
        return;
    }
    if !changed && !toggle {
        return;
    }
    for (property, x) in keys.into_iter().zip(value) {
        let i = clip
            .curves
            .iter()
            .position(|c| c.property == property)
            .unwrap_or_else(|| {
                clip.curves.push(Curve::new(property, x));
                clip.curves.len() - 1
            });
        let curve = &mut clip.curves[i];
        let at = curve.keys.iter().position(|k| (k.0 - t).abs() < 0.0001);
        if toggle && keyed {
            if let Some(i) = at {
                curve.keys.remove(i);
            }
            curve.value = x;
        } else if toggle || animated {
            curve.set_key(at.map_or(t, |i| curve.keys[i].0), x);
        } else {
            curve.value = x;
        }
    }
}

fn property(
    ui: &mut egui::Ui,
    c: &mut Curve,
    t: f64,
    inside: bool,
    origin: f64,
    jump: &mut Option<f64>,
) -> bool {
    let (_, label, min, max) = c.property.spec();
    let mut value = c.sample(t);
    let at = c.keys.iter().position(|k| (k.0 - t).abs() < 0.0001);
    let mut remove = false;
    ui.separator();
    ui.horizontal(|ui| {
        let diamond = if at.is_some() { "◆" } else { "◇" };
        if ui
            .add_enabled(inside, egui::Button::new(diamond))
            .on_hover_text("Add or remove a key here")
            .clicked()
        {
            if let Some(i) = at {
                c.keys.remove(i);
                c.value = value;
            } else {
                c.set_key(t, value);
            }
        }
        let r = ui.add(egui::Label::new(label).sense(egui::Sense::click()));
        if r.double_clicked() {
            c.keys.clear();
            c.value = read(&Default::default(), c.property).clamp(min, max);
            value = c.value;
        }
        r.context_menu(|ui| {
            if ui.button("Reset to default").clicked() {
                c.keys.clear();
                c.value = read(&Default::default(), c.property).clamp(min, max);
                value = c.value;
                ui.close();
            }
            if ui.button("Copy value").clicked() {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new("studio_env_value"), value));
                ui.close();
            }
            let copied = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(egui::Id::new("studio_env_value")));
            if let Some(x) = copied {
                if ui
                    .add_enabled(
                        inside || c.keys.is_empty(),
                        egui::Button::new("Paste value"),
                    )
                    .clicked()
                {
                    value = if c.property.discrete() { x.round() } else { x }.clamp(min, max);
                    if c.keys.is_empty() {
                        c.value = value;
                    } else {
                        c.set_key(at.map_or(t, |i| c.keys[i].0), value);
                    }
                    ui.close();
                }
            }
            if ui.button("Remove override").clicked() {
                remove = true;
                ui.close();
            }
        });
        if ui
            .small_button("×")
            .on_hover_text("Inherit the underlying value")
            .clicked()
        {
            remove = true;
        }
    });
    let before = value;
    ui.add_enabled_ui(inside || c.keys.is_empty(), |ui| {
        if c.property.discrete() {
            // Built-in looks, then installed .cube files.
            let options: Vec<String> = if c.property == P::Lut {
                crate::ui::ColorLutPreset::all().iter().map(|p| p.label().to_owned()).collect()
            } else {
                c.property.choices().unwrap_or(&[]).iter().map(|s| (*s).to_owned()).collect()
            };
            let labels = &options[..options.len().min(max as usize + 1)];
            let mut index = (value.round().max(0.) as usize).min(labels.len().saturating_sub(1));
            if !labels.is_empty() && egui::ComboBox::from_id_salt("choice")
                .show_index(ui, &mut index, labels.len(), |i| labels[i].clone())
                .changed()
            {
                value = index as f32;
            }
        } else {
            ui.spacing_mut().slider_width = (ui.available_width() - 65.).max(40.);
            let response = ui.add(egui::Slider::new(&mut value, min..=max));
            if response.dragged() && ui.input(|i| i.modifiers.shift) {
                value = (before
                    + ui.input(|i| i.pointer.delta().x) * (max - min)
                        / (10. * ui.spacing().slider_width))
                    .clamp(min, max);
            }
        }
    });
    if value != before {
        if c.keys.is_empty() {
            c.value = value;
        } else {
            c.set_key(at.map_or(t, |i| c.keys[i].0), value);
        }
    }
    if !c.keys.is_empty() {
        ui.horizontal(|ui| {
            if ui.small_button("‹").clicked() {
                if let Some(k) = c.keys.iter().rev().find(|k| k.0 < t - 0.0001) {
                    *jump = Some(origin + k.0);
                }
            }
            ui.label(format!("{} keys", c.keys.len()));
            if ui.small_button("›").clicked() {
                if let Some(k) = c.keys.iter().find(|k| k.0 > t + 0.0001) {
                    *jump = Some(origin + k.0);
                }
            }
            if c.property.discrete() {
                ui.label("Hold");
                return;
            }
            egui::ComboBox::from_id_salt("ease")
                .width(70.)
                .selected_text(format!("{:?}", c.ease))
                .show_ui(ui, |ui| {
                    for e in [Ease::Linear, Ease::Smooth, Ease::Hold] {
                        ui.selectable_value(&mut c.ease, e, format!("{e:?}"));
                    }
                });
        });
    }
    remove
}

impl RenderStudio {
    pub(in crate::app) fn select_environment(&mut self, index: usize) {
        self.timeline.clear_selection();
        self.director_selected = None;
        self.selected_background = false;
        self.audio.selected = None;
        self.audio.selected_track = None;
        self.audio.selected_demo_audio = None;
        self.light_ui = Default::default();
        self.cinematic_preview = None;
        self.timeline.environment_collapsed = false;
        self.env_ui.selected = Some(index);
        self.panels.inspector_collapsed = false;
    }

    pub(super) fn remove_environment(&mut self) {
        if let Some(i) = self.env_ui.selected.take() {
            let c = self.timeline.environment.remove(i);
            if self.env_ui.solo == Some(c.track)
                && !self.timeline.environment.iter().any(|v| v.track == c.track)
            {
                self.env_ui.solo = None;
            }
        }
        self.env_ui.drag = None;
    }

    pub(super) fn split_environment(&mut self, t: f64) {
        let Some(i) = self.env_ui.selected else {
            return;
        };
        let c = &mut self.timeline.environment[i];
        if t - c.start < 0.01 || c.end() - t < 0.01 || c.local(t) > 36000. {
            return;
        }
        let mut right = c.clone();
        right.duration = c.end() - t;
        right.start = t;
        right.offset = c.local(t);
        right.fade_in = 0.;
        c.duration = t - c.start;
        c.fade_out = 0.;
        self.timeline.environment.insert(i + 1, right);
        self.env_ui.selected = Some(i + 1);
    }
}

fn new_clip(track: Track, name: &str, start: f64, duration: f64) -> Clip {
    Clip {
        track,
        name: name.into(),
        start,
        duration,
        enabled: true,
        offset: 0.,
        fade_in: 0.,
        fade_out: 0.,
        curves: vec![],
        world: Default::default(),
    }
}

fn looks() -> Vec<(String, Vec<Clip>)> {
    use P::*;
    let presets: &[(&str, &[(P, f32)])] = &[
        (
            "Golden hour",
            &[(Hour, 17.5), (Sun, 1.2), (Temperature, 7500.), (EV, 0.3)],
        ),
        (
            "Blue hour",
            &[(Hour, 18.6), (Ambient, 0.22), (Temperature, 4700.)],
        ),
        (
            "Heavy rain",
            &[
                (Rain, 3.),
                (Wind, 12.),
                (Cover, 0.95),
                (Fog, 1.5),
                (Saturation, 0.7),
            ],
        ),
        (
            "Moonlight",
            &[
                (Hour, 24.),
                (Moon, 0.5),
                (Ambient, 0.16),
                (Temperature, 4200.),
            ],
        ),
        (
            "Snowfall",
            &[(Rain, 4.), (Wind, 3.), (Cover, 0.8), (EV, 0.45)],
        ),
        (
            "Rough seas",
            &[(Height, 8.), (Chop, 1.8), (Foam, 2.5), (Wind, 16.)],
        ),
        ("Monochrome", &[(Saturation, 0.), (Contrast, 1.15)]),
    ];
    presets
        .iter()
        .map(|&(name, settings)| {
            let mut clips = vec![];
            for track in Track::ALL {
                let mut c = new_clip(track, name, 0., 1.);
                for &(p, v) in settings {
                    if p.spec().0 == track {
                        c.curves.push(Curve::new(p, v));
                    }
                }
                if !c.curves.is_empty() {
                    clips.push(c);
                }
            }
            (name.into(), clips)
        })
        .collect()
}

impl App {
    pub(super) fn environment_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button("Environment", |ui| {
            for track in Track::ALL {
                if ui.button(track.label()).clicked() {
                    let t = self.render_studio.timeline_time();
                    let duration = self.environment_duration(t);
                    if duration >= 0.01 {
                        let mut c = new_clip(track, track.label(), t, duration);
                        // Start from what the Studio shows now, not gameplay settings.
                        let current = self.studio_scene_video(t);
                        if track == Track::Lighting {
                            let stage = self.render_studio.timeline.demo_at(t).is_none();
                            let light = self.studio_scene_light(t);
                            for p in [P::Sun, P::Ambient] {
                                let value = if stage { read_stage(light, p) } else { None }
                                    .unwrap_or_else(|| read(&current, p));
                                c.curves.push(Curve::new(p, value.clamp(0., 16.)));
                            }
                        } else {
                            let p = *P::ALL.iter().find(|p| p.spec().0 == track).unwrap();
                            let (_, _, lo, hi) = p.spec();
                            c.curves
                                .push(Curve::new(p, read(&current, p).clamp(lo, hi)));
                        }
                        self.insert_environment(vec![c]);
                    }
                    ui.close();
                }
            }
        });
    }

    fn environment_duration(&self, t: f64) -> f64 {
        let end = self.render_studio.timeline.duration();
        (if end > t + 0.1 { end - t } else { 5.0 }).min(36000. - t)
    }

    fn insert_environment(&mut self, clips: Vec<Clip>) {
        if clips.is_empty() || !clips.iter().all(Clip::valid) {
            return;
        }
        let s = &mut self.render_studio;
        let index = s.timeline.environment.len();
        s.timeline.environment.extend(clips);
        s.select_environment(index);
        s.env_ui.focus = true;
        self.profile_preview_key = None;
    }

    fn apply_look(&mut self, i: usize, t: f64) {
        let Some((_, clips)) = self
            .render_studio
            .env_ui
            .library
            .as_ref()
            .and_then(|v| v.get(i))
        else {
            return;
        };
        let mut clips = clips.clone();
        for c in &mut clips {
            c.start = t;
            c.duration = self.environment_duration(t);
        }
        self.insert_environment(clips);
    }

    fn save_look(&mut self) -> Result<(), String> {
        let s = &self.render_studio;
        let name = s.env_ui.look_name.trim();
        if name.is_empty()
            || name.len() > 60
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " _-".contains(c))
        {
            return Err("Use 1–60 letters, numbers, spaces, - or _".into());
        }
        let t = s.timeline_time();
        if s.env_ui.compare || s.env_ui.solo.is_some() {
            return Err("Exit comparison and Solo before saving a look".into());
        }
        let video = self.studio_scene_video(t);
        let light = self.studio_scene_light(t);
        let stage = s.timeline.demo_at(t).is_none();
        let mut clips = Vec::new();
        for track in Track::ALL {
            let mut clip = new_clip(track, name, 0., 1.);
            for &p in P::ALL {
                let (kind, _, lo, hi) = p.spec();
                if kind == track
                    && s.timeline
                        .environment
                        .iter()
                        .any(|c| c.weight(t) > 0. && c.curves.iter().any(|k| k.property == p))
                {
                    let value = if stage || P::FILL_COLOR.contains(&p) {
                        read_stage(light, p)
                    } else {
                        None
                    }
                    .unwrap_or_else(|| read(&video, p));
                    clip.curves.push(Curve::new(p, value.clamp(lo, hi)));
                }
            }
            if !clip.curves.is_empty() {
                clips.push(clip);
            }
        }
        if clips.is_empty() {
            return Err("Place the playhead on an enabled environment clip".into());
        }
        let dir = self.studio_media_root().join("looks");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = std::fs::File::create_new(dir.join(format!("{name}.json")))
            .map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(file, &clips).map_err(|e| e.to_string())?;
        self.render_studio.env_ui.library = None;
        self.render_studio.env_ui.look_name.clear();
        Ok(())
    }

    pub(super) fn looks_panel(&mut self, ui: &mut egui::Ui) {
        if self.render_studio.env_ui.library.is_none() {
            let mut library = looks();
            let dir = self.studio_media_root().join("looks");
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut files: Vec<_> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "json"))
                    .take(128)
                    .collect();
                files.sort();
                for path in files {
                    if !path.metadata().is_ok_and(|m| m.len() <= 65536) {
                        continue;
                    }
                    let Ok(bytes) = std::fs::read(&path) else {
                        continue;
                    };
                    let Ok(clips) = serde_json::from_slice::<Vec<Clip>>(&bytes) else {
                        continue;
                    };
                    if (1..=6).contains(&clips.len()) && clips.iter().all(Clip::valid) {
                        library.push((
                            path.file_stem().unwrap().to_string_lossy().into_owned(),
                            clips,
                        ));
                    }
                }
            }
            self.render_studio.env_ui.library = Some(library);
        }
        sui::hint(
            ui,
            "Click to apply at the playhead or drag onto the timeline. Each track stays editable.",
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.render_studio.env_ui.look_name)
                    .hint_text("New look name")
                    .desired_width((ui.available_width() - 60.).max(60.)),
            );
            if ui
                .button("Save")
                .on_hover_text("Save active environment values at this frame")
                .clicked()
            {
                self.render_studio.status = self
                    .save_look()
                    .err()
                    .unwrap_or_else(|| "Look saved".into());
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("looks")
            .show(ui, |ui| {
                let mut apply = None;
                let env = &mut self.render_studio.env_ui;
                for (i, (name, clips)) in env.library.iter().flatten().enumerate() {
                    let (rect, r) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 56.),
                        egui::Sense::click_and_drag(),
                    );
                    let p = ui.painter();
                    p.rect_filled(
                        rect,
                        4.,
                        if r.hovered() {
                            sui::LANE_B()
                        } else {
                            sui::WELL()
                        },
                    );
                    let value = |prop, default| {
                        clips
                            .iter()
                            .flat_map(|c| &c.curves)
                            .find(|c| c.property == prop)
                            .map_or(default, |c| c.value)
                    };
                    let hour = value(P::Hour, 12.);
                    let weather = value(P::Rain, 0.);
                    let sky = if hour > 20. {
                        [28, 36, 77]
                    } else if hour > 18. {
                        [80, 95, 155]
                    } else if hour > 16. {
                        [239, 141, 78]
                    } else if weather > 0. {
                        [96, 119, 137]
                    } else {
                        [80, 160, 189]
                    };
                    let swatch = egui::Rect::from_min_size(
                        rect.min + egui::vec2(4., 4.),
                        egui::vec2(64., 48.),
                    );
                    p.rect_filled(swatch, 3., egui::Color32::from_rgb(sky[0], sky[1], sky[2]));
                    let sun = swatch.left_top()
                        + egui::vec2(43., if hour > 16. && hour < 20. { 27. } else { 14. });
                    p.circle_filled(sun, 7., egui::Color32::from_rgb(255, 231, 185));
                    for j in 0..8 {
                        let x = swatch.left() + 4. + j as f32 * 8.;
                        let y = swatch.top() + 6. + (j * 13 % 28) as f32;
                        if weather >= 4. {
                            p.circle_filled(egui::pos2(x, y), 1.7, egui::Color32::WHITE);
                        } else if weather > 0. {
                            p.line_segment(
                                [egui::pos2(x, y), egui::pos2(x - 3., y + 7.)],
                                egui::Stroke::new(1., egui::Color32::WHITE),
                            );
                        }
                    }
                    p.rect_filled(
                        egui::Rect::from_min_max(
                            swatch.left_bottom() - egui::vec2(0., 12.),
                            swatch.right_bottom(),
                        ),
                        2.,
                        egui::Color32::from_black_alpha(95),
                    );
                    let p = p.with_clip_rect(rect);
                    p.text(
                        rect.min + egui::vec2(76., 9.),
                        egui::Align2::LEFT_TOP,
                        name,
                        egui::FontId::proportional(14.),
                        theme::TEXT(),
                    );
                    let tracks = clips
                        .iter()
                        .map(|c| c.track.label())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    p.text(
                        rect.min + egui::vec2(76., 30.),
                        egui::Align2::LEFT_TOP,
                        &tracks,
                        egui::FontId::proportional(11.),
                        theme::TEXT_DIM(),
                    );
                    if r.clicked() {
                        apply = Some(i)
                    }
                    if r.drag_started() {
                        env.look_drag = Some(i)
                    }
                    r.on_hover_text(tracks);
                }
                if let Some(i) = apply {
                    self.apply_look(i, self.render_studio.timeline_time());
                }
            });
    }
}
