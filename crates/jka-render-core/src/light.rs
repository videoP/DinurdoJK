//! Classic (lightgrid) entity lighting sample.

/// Rec. 709 luminance of a linear RGB triple.
pub fn light_luminance(rgb: [f32; 3]) -> f32 {
    rgb[0] * 0.2126 + rgb[1] * 0.7152 + rgb[2] * 0.0722
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ClassicEntityLight {
    /// OpenJK light units, nominally 0..255 after interpolation/scaling.
    pub ambient: [f32; 3],
    /// OpenJK light units, nominally 0..255 before the final vertex clamp.
    pub directed: [f32; 3],
    /// Unit incoming-light direction in renderer coordinates [x,z,-y].
    pub direction: [f32; 3],
    /// Part of `directed` that is the baked map sun, same units. Already
    /// included in `directed` until `relight_sun` moves it out.
    pub baked_sun: [f32; 3],
    /// Second directional light: the runtime sun after `relight_sun`. Zero
    /// (and ignored by the shaders) otherwise.
    pub sun_directed: [f32; 3],
    /// Unit incoming-light direction of `sun_directed`, renderer coordinates.
    pub sun_direction: [f32; 3],
    /// 0..1 agreement between the probes blended into `direction` (length of the
    /// blended direction over the total weight). Low means neighbouring probes
    /// point different ways, so the blended direction is unreliable. It cannot
    /// see lights cancelling inside one probe: q3map2 bakes only the normalized
    /// sum, so that disagreement is gone from the data.
    pub direction_coherence: f32,
    /// Multiply this light into the texture as rd-vanilla does, byte by byte in
    /// display space. False keeps the linear product (relighting, effects).
    pub byte_modulate: bool,
}

impl ClassicEntityLight {
    /// Moves the baked sun share out of the lightgrid's directed term and
    /// replaces it with a separate directional light: `baked_sun` scaled by the
    /// per-channel `gain` (runtime sun radiance / map sun radiance), arriving
    /// from `toward_sun` (unit, renderer coordinates).
    ///
    /// The remaining directed light keeps its own direction, recovered by
    /// subtracting the map sun's luminance-weighted direction from the probe's
    /// blended one, so torch and skylight shading does not swing toward the
    /// removed sun.
    pub fn relight_sun(&mut self, map_toward_sun: [f32; 3], toward_sun: [f32; 3], gain: [f32; 3]) {
        let sun_luma = light_luminance(self.baked_sun);
        if sun_luma <= 1e-4 {
            return;
        }
        let total_luma = light_luminance(self.directed).max(sun_luma);
        let mut rest_direction = [0.0_f32; 3];
        for axis in 0..3 {
            rest_direction[axis] =
                self.direction[axis] * total_luma - map_toward_sun[axis] * sun_luma;
        }
        let rest_len_sq: f32 = rest_direction.iter().map(|v| v * v).sum();
        // With nothing left over the remainder direction is irrelevant; keep the
        // probe direction so the shader never sees a zero vector for a live term.
        if rest_len_sq > 1e-8 {
            let inv = rest_len_sq.sqrt().recip();
            self.direction = rest_direction.map(|v| v * inv);
        }
        for channel in 0..3 {
            self.directed[channel] = (self.directed[channel] - self.baked_sun[channel]).max(0.0);
            self.sun_directed[channel] = self.baked_sun[channel] * gain[channel];
        }
        self.sun_direction = toward_sun;
    }

    /// A relit sky on what is left of the map's light, as on its lightmaps: `ambient` is the gain, `sun` what a side
    /// facing the relit sun has more of it. `share` is how much of the light follows the sky; None: as much of it
    /// as came from the map's sun.
    pub fn apply_sky_gain(&mut self, ambient: [f32; 3], sun: [f32; 3], share: Option<f32>) {
        let baked = light_luminance(self.baked_sun);
        let share = share.unwrap_or_else(|| {
            let all = light_luminance(self.ambient) + light_luminance(self.directed) + baked;
            (2.0 * baked / all.max(1e-4)).clamp(0.0, 1.0)
        });
        for c in 0..3 {
            self.sun_directed[c] += self.ambient[c] * sun[c] * share;
            let gain = 1.0 + (ambient[c] - 1.0) * share;
            self.ambient[c] *= gain;
            self.directed[c] *= gain;
        }
    }

    /// `r_snowWeatherLight` for entities, matching the BSP `weather_light_tint` (weather_light.slang):
    /// every term keeps its luminance but takes the sky hue (luminance-normalized), and
    /// the map's sun loses `map_sun_cut` of itself to the falling snow or sand. None: the
    /// sun is relighting's own, on top of the weather light, dimmed already; it stays as it is.
    /// `share` 0..1 is how much of it applies (0 under a roof).
    pub fn apply_weather_light(&mut self, sky_hue: [f32; 3], share: f32, map_sun_cut: Option<f32>) {
        if share <= 0.0 { return; }
        let relit_sun = map_sun_cut.is_none().then_some(self.sun_directed);
        if relit_sun.is_some() { self.sun_directed = [0.0; 3]; }
        let authored = *self;
        // The BSP path recolors the displayed lightmap value. Vertex lighting
        // clamps each channel at 255 afterwards, so a saturated probe would hide
        // both the dimming and the hue: first bring the brightest facing sum
        // down to the 255 the vertex would have shown.
        let peak = (0..3)
            .map(|c| self.ambient[c] + self.directed[c] + self.sun_directed[c])
            .fold(0.0_f32, f32::max);
        if peak > 255.0 {
            let scale = 255.0 / peak;
            for term in [&mut self.ambient, &mut self.directed, &mut self.sun_directed, &mut self.baked_sun] {
                *term = term.map(|c| c * scale);
            }
        }
        let cut = map_sun_cut.unwrap_or(0.0).clamp(0.0, 1.0);
        if light_luminance(self.sun_directed) > 1e-4 {
            self.sun_directed = self.sun_directed.map(|c| c * (1.0 - cut));
        } else {
            for channel in 0..3 {
                self.directed[channel] = (self.directed[channel] - cut * self.baked_sun[channel]).max(0.0);
            }
            self.baked_sun = self.baked_sun.map(|c| c * (1.0 - cut));
        }
        let tint = |rgb: [f32; 3]| {
            let y = light_luminance(rgb);
            sky_hue.map(|h| y * h)
        };
        self.ambient = tint(self.ambient);
        self.directed = tint(self.directed);
        self.sun_directed = tint(self.sun_directed);
        self.baked_sun = tint(self.baked_sun);
        let mix = |from: [f32; 3], to: [f32; 3]| std::array::from_fn(|c| from[c] + (to[c] - from[c]) * share.min(1.0));
        self.ambient = mix(authored.ambient, self.ambient);
        self.directed = mix(authored.directed, self.directed);
        self.sun_directed = mix(authored.sun_directed, self.sun_directed);
        self.baked_sun = mix(authored.baked_sun, self.baked_sun);
        if let Some(sun) = relit_sun { self.sun_directed = sun; }
    }
}
