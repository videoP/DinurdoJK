//! Commands cvars.
use crate::app::{App, ApplyLatchedScope, ConsoleCvarSetResult, VideoSettings};

impl App {
    pub(in crate::app) fn console_cvar_value(&self, name: &str) -> Option<String> {
        super::registry::cvar_registry()
            .get(self, name)
            .map(|value| value.to_string())
            .or_else(|| self.network.user_cvar(name).map(|cvar| cvar.value.clone()))
    }

    pub(in crate::app) fn parse_console_bool(value: &str) -> Option<bool> {
        match value.trim().to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "yes" => Some(true),
            "0" | "off" | "false" | "no" => Some(false),
            _ => None,
        }
    }

    pub(in crate::app) fn parse_cvar_bool(name: &str, value: &str) -> Result<bool, String> {
        Self::parse_console_bool(value)
            .ok_or_else(|| format!("{name}: expected 0/1, off/on, false/true"))
    }
    pub(in crate::app) fn parse_cvar_finite(name: &str, value: &str) -> Result<f32, String> {
        value
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| format!("{name}: expected a finite number"))
    }
    pub(in crate::app) fn normalize_latched_console_value(
        &self,
        name: &str,
        value: &str,
    ) -> Result<String, String> {
        let def = super::registry::cvar_registry()
            .find(name)
            .ok_or_else(|| format!("Cvar {name} does not exist."))?;
        def.normalize_for_latch(value)
    }

    /// Menu/preset writers use the same registry as console writes. Existing
    /// typed desired-state rows already track their requested value against the
    /// resident display/map; other latched settings must use the actual latch
    /// queue or their pending state would disappear before Apply.
    pub(in crate::app) fn set_settings_cvar(&mut self, name: &str, value: &str) -> Result<(), String> {
        let key = name.to_ascii_lowercase();
        let tracked = matches!(key.as_str(),
            "r_backend" | "r_gpuadapter" | "r_fullscreen" | "r_mode" |
            "r_customwidth" | "r_customheight" | "r_picmip" | "r_ext_compress_textures" |
            "r_subdivisions" | "r_pbr" | "r_gennormalmaps" | "r_floatlightmap" |
            "fs_allowassetoverrides");
        if tracked {
            // Only replace a previous console choice after validation succeeds.
            self.set_console_cvar(name, value)?;
            self.latched_console_cvars.remove(&key);
        } else {
            self.set_console_cvar_from_console(name, value)?;
        }
        self.egui_repaint_requested = true;
        self.publish_ui();
        Ok(())
    }

    pub(in crate::app) fn requested_settings_cvar_value(&self, name: &str) -> Option<String> {
        self.latched_console_cvars.get(&name.to_ascii_lowercase()).cloned()
            .or_else(|| self.console_cvar_value(name))
    }

    pub(in crate::app) fn set_console_cvar_from_console(
        &mut self,
        name: &str,
        value: &str,
    ) -> Result<ConsoleCvarSetResult, String> {
        // Consult the actual registry, never a second console metadata table.
        // User-created cvars remain the only unregistered write path.
        let Some(def) = super::registry::cvar_registry().find(name) else {
            self.set_console_cvar(name, value)?;
            return Ok(ConsoleCvarSetResult::Applied);
        };
        if def.entry.latch == crate::console::LatchScope::None {
            self.set_console_cvar(def.entry.name, value)?;
            // Stored, but the loaded map or renderer lacks what it needs: every
            // console path prints the same latch message for it.
            let pending = def.restart_required.is_some_and(|required| required(self));
            return Ok(if pending { ConsoleCvarSetResult::Latched } else { ConsoleCvarSetResult::Applied });
        }

        let normalized = def.normalize_for_latch(value)?;
        let key = def.entry.name.to_ascii_lowercase();
        let current = (def.get)(self).to_string();

        // Match OpenJK's Cvar_Set2: reverting to the active value removes the
        // pending latch, including a case-only string change.
        if normalized == current {
            if self.latched_console_cvars.remove(&key).is_some() {
                self.mark_config_dirty();
            }
            return Ok(ConsoleCvarSetResult::Unchanged);
        }
        if self.latched_console_cvars.get(&key).is_some_and(|pending| pending == &normalized) {
            return Ok(ConsoleCvarSetResult::Unchanged);
        }
        self.latched_console_cvars.insert(key, normalized);
        self.mark_config_dirty();
        Ok(ConsoleCvarSetResult::Latched)
    }

    pub(in crate::app) fn apply_latched_console_cvars(&mut self, scope: ApplyLatchedScope) {
        let ready: Vec<_> = self
            .latched_console_cvars
            .iter()
            .filter_map(|(name, value)| {
                let def = super::registry::cvar_registry().find(name)?;
                let apply = match (scope, def.entry.latch) {
                    (
                        ApplyLatchedScope::MapLoad,
                        crate::console::LatchScope::MapLoadOrVidRestart,
                    ) => true,
                    (
                        ApplyLatchedScope::VidRestart,
                        crate::console::LatchScope::VidRestart
                        | crate::console::LatchScope::MapLoadOrVidRestart,
                    ) => true,
                    _ => false,
                };
                apply.then(|| (def.entry.name.to_owned(), value.clone()))
            })
            .collect();

        for (name, value) in ready {
            self.latched_console_cvars
                .remove(&name.to_ascii_lowercase());
            if let Err(error) = self.set_console_cvar(&name, &value) {
                // Validation normally happened when staging. A runtime state
                // dependency can still fail; don't silently lose that request.
                self.latched_console_cvars.insert(name.to_ascii_lowercase(), value);
                self.push_console_line(format!("^1{error}"));
            }
        }
    }

    pub(in crate::app) fn apply_latched_values_to_settings(&self, settings: &mut VideoSettings) {
        for (name, value) in &self.latched_console_cvars {
            if let Some(def) = super::registry::cvar_definition(name) {
                def.apply_latched(settings, value);
            }
        }
    }
    /// Set a user-created cvar with Quake set/seta/setu/sets flag semantics.
    pub(in crate::app) fn set_user_created_cvar(
        &mut self, name: &str, value: &str, flags: crate::net::UserCvarFlags,
    ) -> Result<(), String> {
        if crate::console::find(name).is_some() {
            return Err(format!("{name} is already a registered command or cvar"));
        }
        let previous = self.network.user_cvar(name);
        let newly_created = previous.is_none();
        let was_archived = previous.is_some_and(|cv| cv.flags.contains(crate::net::UserCvarFlags::ARCHIVE));
        let had_userinfo = previous.is_some_and(|cv| cv.flags.contains(crate::net::UserCvarFlags::USERINFO));
        let changed = self.network.set_user_cvar(name, value, flags)?;
        if newly_created {
            // Cvar argument completion includes dynamic names.
            self.console_arg_suggest_cache.get_mut().take();
        }
        let Some(updated) = self.network.user_cvar(name) else { unreachable!() };
        let archived = updated.flags.contains(crate::net::UserCvarFlags::ARCHIVE);
        let userinfo = updated.flags.contains(crate::net::UserCvarFlags::USERINFO);
        if changed && (was_archived || archived) { self.mark_config_dirty(); }
        if changed && (had_userinfo || userinfo) { self.request_userinfo_send(); }
        Ok(())
    }

    /// TaystJK `Cvar_Set_f`: after the value, `seta`/`setu` add their flag to
    /// the cvar. `sets` has no consumer for built-ins (no custom serverinfo).
    pub(in crate::app) fn add_set_verb_flag(&mut self, name: &str, verb: &str) {
        use crate::console::cvars::CvarFlags;
        let Some(def) = super::registry::cvar_registry().find(name) else { return };
        let name = def.entry.name;
        if verb.eq_ignore_ascii_case("seta") {
            if super::registry::seta_adds_archive(def) {
                if !self.seta_cvars.contains_key(name) {
                    let value = (def.get)(self).to_string();
                    self.seta_cvars.insert(name.to_owned(), value);
                }
                self.mark_config_dirty();
            } else if super::registry::SECRET_CVARS.iter().any(|secret| secret.eq_ignore_ascii_case(name)) {
                self.push_console_line(format!("^3{name} is never saved to the config."));
            }
        } else if verb.eq_ignore_ascii_case("setu") && !def.flags.contains(CvarFlags::USERINFO) {
            self.network.setu_cvars.entry(name.to_owned()).or_default();
            self.refresh_setu_cvars();
            self.request_userinfo_send();
        }
    }

    /// Copy current values into the built-ins `setu` added to userinfo.
    pub(in crate::app) fn refresh_setu_cvars(&mut self) {
        if self.network.setu_cvars.is_empty() {
            return;
        }
        let values: Vec<_> = self.network.setu_cvars.keys()
            .filter_map(|name| Some((name.clone(), self.console_cvar_value(name)?)))
            .collect();
        self.network.setu_cvars.extend(values);
    }

    /// The `seta`-added built-ins as the config should write them: a pending
    /// latch wins, as in `Cvar_WriteVariables`.
    pub(in crate::app) fn seta_cvar_snapshot(&self) -> std::collections::BTreeMap<String, String> {
        self.seta_cvars.iter().map(|(name, saved)| {
            let value = self.latched_console_cvars.get(&name.to_ascii_lowercase()).cloned()
                .or_else(|| self.console_cvar_value(name))
                .unwrap_or_else(|| saved.clone());
            (name.clone(), value)
        }).collect()
    }

    /// Startup: apply the saved `seta` built-ins that have no config loader.
    pub(in crate::app) fn restore_seta_cvars(&mut self) {
        let dirty = self.config_dirty;
        let saved: Vec<_> = self.seta_cvars.clone().into_iter().collect();
        for (name, value) in saved {
            if let Err(error) = self.set_console_cvar(&name, &value) {
                self.push_console_error(format!("^1{error}"));
            }
        }
        self.config_dirty = dirty;
    }

    /// TaystJK `Cvar_Print`: value, default, pending latch and description.
    pub(in crate::app) fn describe_cvar(&self, name: &str) -> Option<String> {
        if let Some(def) = super::registry::cvar_registry().find(name) {
            return crate::console::find(def.entry.name).map(|entry| self.format_console_entry(entry));
        }
        self.network.user_cvar(name).map(|cvar| format!(
            "^3{}^7 = \"{}\"  default: \"{}\"  (user-created)",
            cvar.name, cvar.value, cvar.reset_value
        ))
    }

    pub(in crate::app) fn set_console_cvar(
        &mut self,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        if let Some(def) = super::registry::cvar_registry().find(name) {
            super::registry::cvar_registry().set(self, name, value)?;
            if self.seta_cvars.contains_key(def.entry.name) {
                self.mark_config_dirty();
            }
            if self.network.setu_cvars.contains_key(def.entry.name) {
                self.refresh_setu_cvars();
                self.request_userinfo_send();
            }
            return Ok(());
        }
        if self.network.user_cvar(name).is_some() {
            return self.set_user_created_cvar(name, value, crate::net::UserCvarFlags::NONE);
        }
        Err(format!("Cvar {name} does not exist."))
    }
}
