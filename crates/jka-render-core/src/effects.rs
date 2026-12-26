//! Shared effect inputs for simulation, scene preparation and rendering.
/// Origin class for RE_AddLightToScene-style transient lights.  This is
/// diagnostic metadata only; it must not affect authored light behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FxLightKind {
    /// Authored `Light {}` primitive from an .efx file.
    #[default]
    AuthoredEffect,
    /// Inferred from an emissive legacy EFX that had no authored Light{} stage.
    PromotedEffect,
    /// TaystJK CG_Missile's registered weaponInfo_t missileDlight.
    Missile,
    /// TaystJK CG_EntityEffects packed entityState_t.constantLight.
    EntityConstant,
    /// CG_PlayerPowerups flag-carrier / quad light.
    PlayerPowerup,
    /// CG_DoSaber / CG_DoSaberLight blade light.
    Saber,
    /// DinurdoJK enhanced saber-mark heat light.
    SaberMark,
}

/// RE_AddLightToScene from an FX light primitive.
#[derive(Clone, Debug, PartialEq)]
pub struct FxLight {
    pub kind: FxLightKind,
    pub origin: [f32; 3],
    /// Illumination/falloff radius, matching RE_AddLightToScene semantics.
    pub radius: f32,
    /// Physical emitter radius used only by finite-emitter RT shadow sampling.
    /// Zero preserves the authored/JKA mathematical point-light behavior.
    pub source_radius: f32,
    pub rgb: [f32; 3],
    /// Optional projected/spot-light cone in JKA space. Point and segment
    /// lights leave this unset.
    pub spot: Option<FxSpotLight>,
    /// Optional rendered blade endpoints in JKA space. Legacy modes use origin.
    pub segment: Option<[[f32; 3]; 2]>,
    pub blade_segments: Option<std::sync::Arc<[FxLightSegment]>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxSpotLight {
    pub direction: [f32; 3],
    pub inner_cone_cos: f32,
    pub outer_cone_cos: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FxLightSegment {
    pub endpoints: [[f32; 3]; 2],
    pub rgb: [f32; 3],
    pub weight: f32,
}

/// WGPU storage layout: exactly seven 16-byte columns per spark. One 112-byte
/// spawn upload replaces hundreds of 64-byte *per-frame* sprite uploads.
/// Render coordinates are used throughout; the shader has no JKA axis conversion.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuSparkGpuState {
    pub origin_birth: [f32; 4],
    pub velocity_death: [f32; 4],
    pub acceleration_rotation: [f32; 4],
    pub rotation_alpha: [f32; 4],
    pub size_rgb_parm: [f32; 4],
    pub rgb_start_flags: [f32; 4],
    pub rgb_end_class: [f32; 4],
}

/// Q_flrand/Q_irand stand-in. FX randomness only has to be plausible, not
/// bit-identical to OpenJK's generator.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }
    fn next_u32(&mut self) -> u32 {
        // xorshift64*
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    pub fn flrand(&mut self, min: f32, max: f32) -> f32 {
        min + (self.next_u32() as f32 / u32::MAX as f32) * (max - min)
    }
    pub fn irand(&mut self, min: i32, max: i32) -> i32 {
        if max <= min {
            return min;
        }
        min + (self.next_u32() % (max - min + 1) as u32) as i32
    }
}
