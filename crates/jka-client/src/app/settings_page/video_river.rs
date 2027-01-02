//! Setup > Video > Fluid editor: fluid and drain selection, sources, water
//! material and foam (egui `egui_river`, `egui_river_target`,
//! `egui_river_drains`). Map river settings are on the Water page.
use super::video::{act, act_n, act_text};
use super::{Rows, Value};
use crate::app::App;
use crate::river_authoring::{DrainParameters, SourceParameters};
use crate::river_runtime::{FluidKind, SourceMode};
use crate::river_settings::Settings as RiverSettings;
use crate::ui::kit::Tone;

/// The RGB part of a colour (some river colours carry a fourth value).
fn rgb<const N: usize>(v: [f32; N]) -> [f32; 3] {
    [v[0], v[1], v[2]]
}

/// Parse a typed number, or ignore the edit.
fn number(text: &str) -> Option<f64> {
    text.trim().trim_end_matches("ft³/s").trim_end_matches('×').trim().parse().ok()
}

/// River colour channels as `color * 3 + channel`.
fn river_color(s: &mut RiverSettings, n: u32) -> Option<&mut f32> {
    let channel = (n % 3) as usize;
    Some(match n / 3 {
        0 => &mut s.water.scattering[channel],
        1 => &mut s.water.water_albedo[channel],
        2 => &mut s.foam.base_color[channel],
        _ => return None,
    })
}

impl App {
    /// Appearance shown: the selected river's, or the new-river defaults.
    pub(super) fn river_view(&self) -> RiverSettings {
        self.river_editor.selected
            .and_then(|id| self.river_editor.entries.iter().find(|e| e.definition.id == id))
            .map_or(self.video.river_settings, |e| e.definition.appearance)
    }

    /// Edit the river appearance and commit it like the egui page.
    pub(super) fn edit_river(&mut self, edit: impl FnOnce(&mut RiverSettings)) {
        let target = self.river_editor.selected;
        let mut s = self.river_view();
        edit(&mut s);
        if let Some(id) = target {
            if let Some(entry) = self.river_editor.entry_mut(id) {
                entry.definition.appearance = s;
            }
            self.render_command(crate::renderer::RenderCommand::RiverMaterial(id, s));
            // The view inside lava and slime is a viewer preference: also the defaults.
            let mut defaults = self.video.river_settings;
            defaults.underwater_visibility = s.underwater_visibility;
            defaults.underwater_darkening = s.underwater_darkening;
            self.commit_river_defaults(defaults);
        } else {
            self.commit_river_defaults(s);
        }
    }

    fn river_source_view(&self) -> (SourceParameters, bool, Option<String>) {
        match self.river_editor.selected.and_then(|id| self.river_editor.entries.iter().find(|e| e.definition.id == id)) {
            Some(entry) => (entry.draft, entry.pending, entry.error.clone()),
            None => (self.river_editor.defaults, false, None),
        }
    }

    /// Edit the selected river's source draft (live controls apply at
    /// once) or the defaults for the next source.
    fn edit_river_source(&mut self, edit: impl FnOnce(&mut SourceParameters)) {
        let (mut params, pending, _) = self.river_source_view();
        if pending {
            return;
        }
        let previous = params.live();
        edit(&mut params);
        let Some(id) = self.river_editor.selected else {
            self.river_editor.set_defaults(params);
            return;
        };
        if let Some(entry) = self.river_editor.entry_mut(id) {
            entry.draft = params;
        }
        if params.live() != previous {
            let request = self.river_editor.entry_mut(id).and_then(|entry| {
                let controls = params.live();
                match controls.apply(entry.definition.source) {
                    Ok(_) => { entry.error = None; Some(controls) }
                    Err(error) => { entry.error = Some(error); None }
                }
            });
            if let Some(controls) = request {
                self.render_command(crate::renderer::RenderCommand::RiverSource(id, controls));
            }
        }
    }

    fn selected_drain(&self) -> Option<crate::river_authoring::Id> {
        self.river_editor.selected_drain.filter(|id| self.river_editor.drains.iter().any(|d| d.id == *id))
    }

    fn drain_view(&self) -> DrainParameters {
        match self.selected_drain().and_then(|id| self.river_editor.drains.iter().find(|d| d.id == id)) {
            Some(entry) => DrainParameters::from_drain(entry.drain),
            None => self.river_editor.drain_defaults,
        }
    }

    fn edit_drain(&mut self, edit: impl FnOnce(&mut DrainParameters)) {
        let mut params = self.drain_view();
        let before = params;
        edit(&mut params);
        match self.selected_drain() {
            Some(id) => {
                if params != before {
                    let mut changed = false;
                    if let Some(entry) = self.river_editor.drains.iter_mut().find(|d| d.id == id) {
                        let updated = params.at(entry.drain.center);
                        if updated.validate().is_ok() {
                            entry.drain = updated;
                            changed = true;
                        }
                    }
                    if changed {
                        self.send_river_drains();
                    }
                }
            }
            None => self.river_editor.drain_defaults = params,
        }
    }

    pub(super) fn river_rows(&self, rows: &mut Rows) -> (String, String) {
        self.river_target_rows(rows);
        self.river_drain_rows(rows);
        // Water appearance does not apply to lava/slime, which use their own material.
        if self.river_source_view().0.kind == FluidKind::Water {
            rows.note("Sunlight and the reflection environment follow the scene's Sky settings.", Tone::Faint);
            self.river_appearance_rows(rows);
        }
        ("Fluid editor".to_owned(), "Place water, slime and lava sources and drains.".to_owned())
    }

    fn river_target_rows(&self, rows: &mut Rows) {
        let editor = &self.river_editor;
        rows.section("Fluids");
        let mut labels = vec!["New fluid defaults".to_owned()];
        labels.extend(editor.entries.iter().map(|entry| {
            let p = entry.definition.source.center;
            format!("{} ({:.0}, {:.0}, {:.0})", entry.name, p[0], p[1], p[2])
        }));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let selected = editor.selected.and_then(|id| editor.entries.iter().position(|e| e.definition.id == id)).map_or(0, |k| k + 1);
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.river_editor.selected = if k == 0 { None } else { app.river_editor.entries.get(k - 1).map(|e| e.definition.id) };
            }),
            "Fluid", "A placed fluid, or the defaults for the next source.", "", &refs, selected);
        let entry = editor.selected.and_then(|id| editor.entries.iter().find(|e| e.definition.id == id));
        if let Some(entry) = entry {
            rows.text(act_text(|app, text| if let Some(id) = app.river_editor.selected {
                    if let Some(entry) = app.river_editor.entry_mut(id) { entry.name = text.to_owned(); }
                }),
                "Name", "Name this river for the selector.", "", &entry.name, "", None, false);
            rows.current_last(&entry.name);
            let p = entry.definition.source.center;
            rows.note(&format!("Source at {:.0}, {:.0}, {:.0}", p[0], p[1], p[2]), Tone::Faint);
        }

        rows.section("Fluid source");
        rows.note("Mode and CFS apply live; height needs Rebuild fluid.", Tone::Faint);
        let (p, pending, error) = self.river_source_view();
        if entry.is_none() {
            rows.choice(act(|app, value| if let Value::Index(k) = value {
                    if let Some(&kind) = FluidKind::ALL.get(k) {
                        app.river_editor.select_default_kind(kind);
                    }
                }),
                "Fluid type", "Select the next source's resistance preset. The console commands always select their own fluid type.",
                "", &["Water", "Slime", "Lava"], p.kind.index());
        } else {
            rows.note(&format!("Fluid type: {}", p.kind.label()), Tone::Faint);
        }
        match p.kind {
            FluidKind::Water => {}
            FluidKind::Lava => rows.note("Drawn with the Fluid Ninja lava material; its crust settings are on the Lava & slime page. Without Fluid Ninja it falls back to the water preview.", Tone::Faint),
            FluidKind::Slime => rows.note("Drawn with the Fluid Ninja slime material: colour and emission are on the Lava & slime page. Without Fluid Ninja it falls back to the water preview.", Tone::Faint),
        }
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_river_source(|p| if k == 0 {
                    p.mode = SourceMode::WaterLevel;
                } else {
                    p.mode = SourceMode::Discharge;
                    p.discharge_cfs.get_or_insert(100.0);
                });
            }),
            "Source mode",
            "How the source supplies water. Water Height maintains a target level (optionally CFS-limited); Discharge continuously supplies a CFS volume without a height cap.",
            "", &["Water Height", "Discharge (CFS)"], usize::from(p.mode == SourceMode::Discharge));
        rows.disable_last(pending);
        if p.mode == SourceMode::WaterLevel {
            rows.switch(act(|app, value| if let Value::Bool(on) = value {
                    app.edit_river_source(|p| p.discharge_cfs = on.then_some(100.0));
                }),
                "Limit inflow (CFS)", "Volume limit while filling to the target height. Off keeps the original unlimited water-height source.",
                "", p.discharge_cfs.is_some());
            rows.disable_last(pending);
        }
        if let Some(cfs) = p.discharge_cfs {
            let label = if p.mode == SourceMode::WaterLevel { "Max inflow (CFS)" } else { "Discharge (CFS)" };
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.edit_river_source(|p| p.discharge_cfs = Some(n));
                }),
                label, "Cubic feet of water per simulated second. Independent of Solve Speed; a limited height source adds water only while below its target.",
                "", cfs, 0.01, 1_000_000.0, 0.01);
            // Half the track up to 1000 CFS, where most sources are.
            rows.segmented_last(1000.0);
            rows.disable_last(pending);
        }
        rows.slider(act(|app, value| if let Value::Number(n) = value {
                app.edit_river_source(|p| p.height = n);
            }),
            "Source height", "Height above the placement point, in map units. Water Height uses it as its target; Discharge uses it as the maximum inlet-bed elevation (not a water level clamp).",
            "", p.height, 0.1, 16384.0, 0.1);
        rows.segmented_last(512.0);
        rows.disable_last(pending);

        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.settings_page.fluid_advanced = on }),
            "Advanced source settings", "Flow resistance, patch size, source width, grid resolution and solve speed.",
            "", self.settings_page.fluid_advanced);
        if self.settings_page.fluid_advanced {
            rows.note("Resistance and solve speed apply live; radius, width and resolution need Rebuild fluid.", Tone::Faint);
            rows.text(act_text(|app, text| if let Some(v) = number(text).filter(|v| v.is_finite()) {
                    app.edit_river_source(|p| p.hydraulics.friction = v.clamp(0.0, 1.0) as f32);
                }),
                "Flow friction", "Manning friction. Larger values resist flow, especially in shallow cells. Applies at the next hydraulic frame.",
                "", &format!("{:.5}", p.hydraulics.friction), "", None, false);
            rows.current_last(&format!("{:.5}", p.hydraulics.friction));
            rows.disable_last(pending);
            rows.text(act_text(|app, text| if let Some(v) = number(text).filter(|v| v.is_finite()) {
                    app.edit_river_source(|p| p.hydraulics.velocity_dissipation = v.clamp(0.0, 1.0) as f32);
                }),
                "Velocity retention", "Fraction of velocity retained per hydraulic substep. Lower values damp flow more; the native 60 Hz solver uses ten substeps per frame.",
                "", &format!("{:.6}", p.hydraulics.velocity_dissipation), "", None, false);
            rows.current_last(&format!("{:.6}", p.hydraulics.velocity_dissipation));
            rows.disable_last(pending);
            rows.buttons("Restore this fluid type's original resistance values without resetting its simulation.", &[
                (act(|app, _| app.edit_river_source(|p| p.hydraulics = p.kind.hydraulics())).into(), "Reset resistance", false),
            ]);
            rows.button_enabled(0, !pending);
            rows.text(act_text(|app, text| if let Some(v) = number(text) {
                    app.edit_river_source(|p| p.radius = v.clamp(64.0, 65536.0) as f32);
                }),
                "Patch radius", "Half-width of the simulated square, in map units. Around the source.",
                "", &format!("{:.0}", p.radius), "", None, false);
            rows.current_last(&format!("{:.0}", p.radius));
            rows.disable_last(pending);
            rows.slider(act(|app, value| if let Value::Number(n) = value {
                    app.edit_river_source(|p| p.width = n);
                }),
                "Source width", "Width of the square inlet, in map units. Smaller inlets concentrate the same discharge into fewer cells.",
                "", p.width, 8.0, (p.radius * 2.0).max(8.0), 1.0);
            rows.logarithmic_last();
            rows.disable_last(pending);
            rows.text(act_text(|app, text| if let Some(v) = number(text) {
                    app.edit_river_source(|p| p.cells = v.round().clamp(16.0, 1024.0) as _);
                }),
                "Grid resolution", "Cells along the patch axis. Higher captures finer riverbed detail and uses more GPU memory.",
                "", &p.cells.to_string(), "", None, false);
            rows.current_last(&p.cells.to_string());
            rows.disable_last(pending);
            rows.text(act_text(|app, text| if let Some(v) = number(text) {
                    app.edit_river_source(|p| p.speed = v.clamp(0.01, 100.0) as f32);
                }),
                "Solve speed", "Initial simulation acceleration. Once steady flow is detected the river returns to 1×; CFS stays per simulated second.",
                "", &format!("{:.2}", p.speed), "×", None, false);
            rows.current_last(&format!("{:.2}", p.speed));
            rows.disable_last(pending);
        }

        match editor.selected {
            Some(_) => {
                if pending {
                    rows.note("Building river...", Tone::Dim);
                }
                if let Some(error) = error {
                    rows.note(&error, Tone::Warning);
                }
                let valid = p.at([0.0; 3]).validate();
                if let Err(error) = &valid {
                    rows.note(error, Tone::Warning);
                }
                rows.buttons("Rebuild applies height, width, radius and resolution.", &[
                    (act(|app, _| if let Some(id) = app.river_editor.selected { app.rebuild_river(id) }).into(), "Rebuild fluid", true),
                    (act(|app, _| if let Some(id) = app.river_editor.selected {
                        app.river_editor.entries.retain(|e| e.definition.id != id);
                        app.river_editor.selected = None;
                        app.render_command(crate::renderer::RenderCommand::RiverRemove(id));
                    }).into(), "Remove fluid", false),
                ]);
                rows.button_enabled(0, !pending && valid.is_ok());
            }
            None => rows.buttons("Place a new fluid source where you aim.", &[
                (act(|app, _| { match app.river_editor.defaults.kind {
                    FluidKind::Water => { let _ = app.cmd_spawnriver("spawnriver"); }
                    FluidKind::Slime => { let _ = app.cmd_spawnslime("spawnslime"); }
                    FluidKind::Lava => { let _ = app.cmd_spawnlava("spawnlava"); }
                } }).into(), "Place at crosshair", true),
            ]),
        }
    }

    fn river_drain_rows(&self, rows: &mut Rows) {
        let editor = &self.river_editor;
        rows.section("Drains");
        rows.note("Drains remove water from every river; without one water only accumulates. All drain settings apply live.", Tone::Faint);
        let mut labels = vec!["New drain defaults".to_owned()];
        labels.extend(editor.drains.iter().map(|entry| {
            let p = entry.drain.center;
            format!("{} ({:.0}, {:.0}, {:.0})", entry.name, p[0], p[1], p[2])
        }));
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let selected = self.selected_drain();
        rows.dropdown(act(|app, value| if let Value::Index(k) = value {
                app.river_editor.selected_drain = if k == 0 { None } else { app.river_editor.drains.get(k - 1).map(|d| d.id) };
            }),
            "Drain", "A placed drain, or the defaults for the next one.", "",
            &refs, selected.and_then(|id| editor.drains.iter().position(|d| d.id == id)).map_or(0, |k| k + 1));
        if let Some(entry) = selected.and_then(|id| editor.drains.iter().find(|d| d.id == id)) {
            rows.text(act_text(|app, text| if let Some(id) = app.selected_drain() {
                    if let Some(entry) = app.river_editor.drains.iter_mut().find(|d| d.id == id) { entry.name = text.to_owned(); }
                }),
                "Drain name", "Name this drain for the selector.", "", &entry.name, "", None, false);
            rows.current_last(&entry.name);
            let p = entry.drain.center;
            rows.note(&format!("Drain at {:.0}, {:.0}, {:.0}", p[0], p[1], p[2]), Tone::Faint);
        }
        let p = self.drain_view();
        rows.text(act_text(|app, text| if let Some(v) = number(text) {
                app.edit_drain(|p| p.radius = v.clamp(1.0, 4096.0) as f32);
            }),
            "Drain radius", "Radius of the drain circle, in map units. Every cell whose centre is inside drains (at least one cell).",
            "", &format!("{:.0}", p.radius), "", None, false);
        rows.current_last(&format!("{:.0}", p.radius));
        rows.choice(act(|app, value| if let Value::Index(k) = value {
                app.edit_drain(|p| if k == 0 { p.overflow_height = None } else { p.overflow_height.get_or_insert(32.0); });
            }),
            "Drain type", "What the drain removes. Floor drain empties the water inside its circle. Overflow only removes water above its height, holding a pond at that level (a spillway).",
            "", &["Floor drain", "Overflow"], usize::from(p.overflow_height.is_some()));
        if let Some(height) = p.overflow_height {
            rows.text(act_text(|app, text| if let Some(v) = number(text) {
                    app.edit_drain(|p| p.overflow_height = Some(v.clamp(-4096.0, 16384.0) as f32));
                }),
                "Overflow height", "Water level the overflow holds. In map units above its placement point.",
                "", &format!("{height:.0}"), "", None, false);
            rows.current_last(&format!("{height:.0}"));
        }
        rows.switch(act(|app, value| if let Value::Bool(on) = value { app.edit_drain(|p| p.max_cfs = on.then_some(100.0)) }),
            "Limit flow (CFS)", "Caps the drain's removal rate. Off removes all the water it can reach each solver frame; on removes at most the given volume per simulated second.",
            "", p.max_cfs.is_some());
        if let Some(cfs) = p.max_cfs {
            rows.text(act_text(|app, text| if let Some(v) = number(text) {
                    app.edit_drain(|p| p.max_cfs = Some(v.clamp(0.01, 1_000_000.0) as f32));
                }),
                "Max flow (CFS)", "Cubic feet per simulated second. Spread over the drain's cells.",
                "", &format!("{cfs:.2}"), "ft³/s", None, false);
            rows.current_last(&format!("{cfs:.2}"));
        }
        match selected {
            Some(_) => rows.buttons("", &[(act(|app, _| if let Some(id) = app.selected_drain() {
                app.river_editor.drains.retain(|d| d.id != id);
                app.river_editor.selected_drain = None;
                app.send_river_drains();
            }).into(), "Remove drain", false)]),
            None => rows.buttons("Place a new drain where you aim.", &[
                (act(|app, _| { let _ = app.cmd_spawndrain("spawndrain"); }).into(), "Place drain at crosshair", false),
            ]),
        }
    }

    fn river_appearance_rows(&self, rows: &mut Rows) {
        let s = self.river_view();
        let d = RiverSettings::default();
        macro_rules! river {
            ($label:literal, $help:literal, $cvar:literal, [$($f:tt)+], $lo:expr, $hi:expr, $step:expr) => {
                rows.slider(act(|app, value| if let Value::Number(n) = value { app.edit_river(|s| s.$($f)+ = n) }),
                    $label, $help, $cvar, s.$($f)+, $lo, $hi, $step);
                rows.set_default(Some(Value::Number(d.$($f)+)));
            };
        }
        let color = |rows: &mut Rows, color: u32, name: &str, help: &str, cvar: &str, value: [f32; 3], default: [f32; 3]| {
            rows.color(act_n(|app, n, value| if let Value::Color(rgb) = value {
                    app.edit_river(|s| for (channel, v) in rgb.into_iter().enumerate() {
                        if let Some(slot) = river_color(s, n * 3 + channel as u32) { *slot = v }
                    });
                }, color),
                name, help, cvar, value, &[]);
            rows.set_default(Some(Value::Color(default)));
        };

        rows.section("Water material");
        rows.note(if self.river_editor.selected.is_some() {
            "Appearance of the selected river. Changes apply immediately."
        } else {
            "Saved appearance defaults for new rivers. Existing rivers keep their own settings."
        }, Tone::Faint);
        color(rows, 0, "Scattering color", "Color of light scattered through the river.", "r_riverScatteringColor", rgb(s.water.scattering), rgb(d.water.scattering));
        color(rows, 1, "Surface albedo", "Diffuse surface color. Clear water is colored mainly by absorption and scattering.", "r_riverWaterAlbedo", rgb(s.water.water_albedo), rgb(d.water.water_albedo));
        color(rows, 2, "Foam color", "Base color of foam under scene lighting.", "r_riverFoamColor", rgb(s.foam.base_color), rgb(d.foam.base_color));
        river!("Scattering strength", "Amount of light scattered through the water.", "r_riverScatteringStrength", [water.scattering[3]], 0.0, 5.0, 0.01);
        river!("Red absorption distance", "Red-channel distance. Larger values transmit more red light.", "r_riverAbsorptionRed", [water.absorption[0]], 0.1, 200.0, 0.1);
        river!("Green absorption distance", "Green-channel distance. Larger values transmit more green light.", "r_riverAbsorptionGreen", [water.absorption[1]], 0.1, 200.0, 0.1);
        river!("Blue absorption distance", "Blue-channel distance. Larger values transmit more blue light.", "r_riverAbsorptionBlue", [water.absorption[2]], 0.1, 200.0, 0.1);
        river!("Absorption distance scale", "Multiplies all three absorption distances. Higher makes the river clearer.", "r_riverAbsorptionScale", [water.absorption[3]], 0.1, 100.0, 0.1);
        river!("Scattering direction", "Forward or backward scattering bias.", "r_riverAnisotropy", [water.anisotropy], -0.99, 0.99, 0.01);
        river!("Surface roughness", "Width of sun highlights and environment reflections.", "r_riverRoughness", [water.water_roughness], 0.02, 1.0, 0.01);
        river!("Grazing roughness", "Surface roughness viewed along the water.", "r_riverFresnelRoughness", [water.water_fresnel_roughness], 0.02, 1.0, 0.01);
        river!("Surface specular", "Dielectric reflectivity. Also changes the optical index of refraction.", "r_riverSpecular", [water.water_specular], 0.0, 1.0, 0.01);
        river!("Grazing specular", "Specular at grazing view angles.", "r_riverFresnelSpecular", [water.water_fresnel_specular], 0.0, 1.0, 0.01);
        river!("Refraction strength", "Bending of the scene through the water.", "r_riverRefraction", [water.refraction], 1.0, 2.0, 0.01);
        river!("Distant refraction", "Refraction at the distant-water transition.", "r_riverRefractionFar", [water.refraction_far], 1.0, 2.0, 0.01);
        river!("Refraction transition (cm)", "View depth where distant refraction is reached.", "r_riverRefractionDistance", [water.depth_for_min_refraction], 1.0, 50000.0, 1.0);

        rows.section("Surface detail");
        river!("Detail normal strength", "Strength of the flow-advected FFT detail normals.", "r_riverWaveAmount", [wave_amount], 0.0, 5.0, 0.01);
        river!("Wave height", "Multiplier of the flow-advected FFT displacement.", "r_riverWaveHeight", [wave_height], 0.0, 30.0, 0.05);

        rows.section("Foam generation");
        river!("Foam minimum depth", "No new foam in shallower water. Water-column thickness in map units (60 = 1.5 m); full strength at 3.333 times this depth, zero removes the gate. Existing foam keeps advecting and fading.", "r_riverFoamMinimumDepth", [foam_minimum_depth], 0.0, 200.0, 0.5);
        rows.note(&format!("Full depth weight at {:.2} map units", s.foam_minimum_depth * (500.0 / 150.0)), Tone::Faint);

        rows.section("Foam material");
        river!("Foam gain", "Amplifies existing simulated foam. Does not generate new foam.", "r_riverFoamGain", [foam.gain], 0.0, 5.0, 0.01);
        river!("Foam opacity", "Coverage of the water by existing foam.", "r_riverFoamOpacity", [foam.opacity], 0.0, 1.0, 0.01);
        river!("Foam roughness", "Width of highlights and reflections on foam.", "r_riverFoamRoughness", [foam.roughness], 0.02, 1.0, 0.01);
        river!("Foam specular", "Dielectric reflectivity of foam.", "r_riverFoamSpecular", [foam.specular], 0.0, 1.0, 0.01);
        river!("Foam normal flatness", "Flattens foam texture normals toward the surface normal.", "r_riverFoamNormalFlatness", [foam.normal_flatness], 0.0, 1.0, 0.01);
        rows.buttons("Restore every river appearance setting.", &[(act(|app, _| app.edit_river(|s| *s = RiverSettings::default())).into(), "Reset river", false)]);
    }
}
