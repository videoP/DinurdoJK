//! Sky appearance and celestial positions. Map illumination lives in Relighting.
use super::*;

/// Float settings count as changed once they differ by more than a slider's
/// display precision.
fn differs(a: f32, b: f32) -> bool {
    (a - b).abs() > 1e-4
}

impl App {
    /// How many settings on the Sky page differ from their defaults. The custom
    /// sun axes count whenever custom sky sun or world relighting is active.
    pub(in crate::app) fn sun_page_changes(&self) -> usize {
        let v = &self.video;
        let d = VideoSettings::default();
        let s = &v.blue_water_environment;
        let e = crate::blue_water_environment::Settings::default();
        let mut flags = vec![
            v.sky_backend != d.sky_backend,
            v.blue_sky_cube_ab != d.blue_sky_cube_ab,
            v.environment_mode != d.environment_mode,
            v.sky_sun_custom != d.sky_sun_custom,
            v.sun_time_locks != d.sun_time_locks,
            differs(v.relight_time, d.relight_time),
            v.relight_match_system_time != d.relight_match_system_time,
            v.fast_sky != d.fast_sky,
            v.sky_fractal_override != d.sky_fractal_override,
            v.sun_visibility != d.sun_visibility,
            s.moon_custom != e.moon_custom,
            s.quality != e.quality,
            differs(s.moon_phase, e.moon_phase),
            s.moon_intensity_custom != e.moon_intensity_custom,
            s.moon_intensity_custom && differs(s.moon_intensity, e.moon_intensity),
            differs(s.moon_elevation, e.moon_elevation),
            differs(s.moon_azimuth, e.moon_azimuth),
            differs(s.rayleigh, e.rayleigh),
            differs(s.turbidity, e.turbidity),
            differs(s.mie, e.mie),
            differs(s.mie_g, e.mie_g),
            differs(s.multiple, e.multiple),
            differs(s.night_sky, e.night_sky),
            differs(s.sun_size, e.sun_size),
            differs(s.moon_size, e.moon_size),
        ];
        if v.sun_override || v.sky_sun_custom {
            flags.extend([
                differs(v.sun_yaw, d.sun_yaw),
                differs(v.sun_pitch, d.sun_pitch),
                differs(v.sun_intensity, d.sun_intensity),
                v.sun_color != d.sun_color,
            ]);
        }
        flags.into_iter().filter(|changed| *changed).count()
    }

    /// Restores every setting the Sky page shows. The Blue Water environment
    /// struct also holds clouds and weather, so only the sky fields are copied back.
    pub(in crate::app) fn reset_sun_page(&mut self) {
        let d = VideoSettings::default();
        let e = crate::blue_water_environment::Settings::default();
        let authored = self.map_sun_editor_values();
        let v = &mut self.video;
        v.sky_backend = d.sky_backend;
        v.environment_mode = d.environment_mode;
        v.relighting_mode = if v.sun_override { 1 } else { 0 };
        v.relight_time = d.relight_time;
        v.relight_match_system_time = d.relight_match_system_time;
        v.sky_sun_custom = d.sky_sun_custom;
        v.sun_time_locks = d.sun_time_locks;
        let reset_sky_cube = v.blue_sky_cube_ab != d.blue_sky_cube_ab;
        // r_fastsky also needs its dedicated render-thread command.
        let reset_fastsky = v.fast_sky != d.fast_sky;
        v.sky_fractal_override = d.sky_fractal_override;
        let (yaw, pitch, intensity, color) = authored.unwrap_or((d.sun_yaw, d.sun_pitch, d.sun_intensity, d.sun_color));
        v.sun_yaw = yaw;
        v.sun_pitch = pitch;
        v.sun_intensity = intensity;
        v.sun_color = color;
        v.sun_visibility = d.sun_visibility;
        let s = &mut v.blue_water_environment;
        s.quality = e.quality;
        s.moon_phase = e.moon_phase;
        s.moon_intensity = e.moon_intensity;
        s.moon_intensity_custom = e.moon_intensity_custom;
        s.moon_custom = e.moon_custom;
        s.moon_elevation = e.moon_elevation;
        s.moon_azimuth = e.moon_azimuth;
        s.rayleigh = e.rayleigh;
        s.turbidity = e.turbidity;
        s.mie = e.mie;
        s.mie_g = e.mie_g;
        s.multiple = e.multiple;
        s.night_sky = e.night_sky;
        s.sun_size = e.sun_size;
        s.moon_size = e.moon_size;
        // Reset appearance without changing the Relight map master switch.
        if reset_fastsky { let _ = self.set_console_cvar("r_fastsky", "0"); }
        // Unlike the other sky settings, this A/B has a dedicated render-thread
        // command. Reset through its cvar so the renderer updates immediately.
        if reset_sky_cube { let _ = self.set_console_cvar("r_blueSkyCubeAB", "1"); }
        self.relight_clock_effective = None;
        self.render_command(crate::renderer::RenderCommand::SetBlueSkyCubeAB(d.blue_sky_cube_ab));
        self.sun_custom_initialized = self.video.sun_override;
        self.baked_sun_debug_view = 0;
        self.sun_ray_until = None;
        self.sync_sun_ray();
        self.sync_post_effects();
        self.mark_config_dirty();
        self.publish_ui();
    }

}
