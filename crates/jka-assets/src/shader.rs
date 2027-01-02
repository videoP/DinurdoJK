//! Native interpretation of common JKA/Q3 shader material declarations.
use std::collections::BTreeMap;

/// JaPro RB_BeginSurface: subtract the remap offset before applying clampTime.
/// A zero limit disables clamping in the reference renderer.
pub fn shader_time(seconds: f32, time_offset: f32, clamp_time: Option<f32>) -> f32 {
    let time = seconds - time_offset;
    match clamp_time.filter(|limit| limit.is_finite() && *limit > 0.0) {
        Some(limit) => time.min(limit),
        None => time,
    }
}

/// Periodic function of a `rgbGen wave` / `alphaGen wave` (id Tech 3's
/// GF_SIN .. GF_NOISE).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveFunc {
    Sin,
    Triangle,
    Square,
    Sawtooth,
    InverseSawtooth,
    Noise,
}

impl WaveFunc {
    /// Stable id shared with the world shaders' `wave_value`.
    pub fn id(self) -> u32 {
        match self {
            Self::Sin => 0,
            Self::Triangle => 1,
            Self::Square => 2,
            Self::Sawtooth => 3,
            Self::InverseSawtooth => 4,
            Self::Noise => 5,
        }
    }
}

/// `func base amplitude phase frequency`: the value is
/// `base + func((phase + time * frequency)) * amplitude`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    pub func: WaveFunc,
    pub base: f32,
    pub amplitude: f32,
    pub phase: f32,
    pub frequency: f32,
}

fn push_deform(shader: &mut Shader, deform: VertexDeform, args: &[String]) {
    if !shader.deforms.push(deform) {
        shader.unsupported.push(format!("deformvertexes {} (more than {})", args.join(" "), VertexDeforms::MAX));
    }
}

fn parse_wave(args: &[String]) -> Option<Wave> {
    let func = match args.first()?.to_ascii_lowercase().as_str() {
        "sin" => WaveFunc::Sin,
        "triangle" => WaveFunc::Triangle,
        "square" => WaveFunc::Square,
        "sawtooth" => WaveFunc::Sawtooth,
        "inversesawtooth" => WaveFunc::InverseSawtooth,
        "noise" => WaveFunc::Noise,
        _ => return None,
    };
    let values = numbers(&args[1..]).ok()?;
    if values.len() != 4 || values.iter().any(|value| !value.is_finite()) {
        return None;
    }
    Some(Wave {
        func,
        base: values[0],
        amplitude: values[1],
        phase: values[2],
        frequency: values[3],
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum RgbGen {
    #[default]
    Identity,
    /// `rgbGen identityLighting`: renderer identity-light factor (1 with
    /// overbright disabled). Do not confuse this with diffuse lighting.
    IdentityLighting,
    /// `rgbGen lightingDiffuse`: OpenJK/TaystJK CGEN_LIGHTING_DIFFUSE.
    /// Uses the current refEntity's ambient/directed light and vertex normal,
    /// not baked BSP vertex RGB. World entity's light fields are zero.
    LightingDiffuse,
    /// `rgbGen lightingDiffuseEntity`: diffuse lighting modulated by shaderRGBA.
    LightingDiffuseEntity,
    Vertex,
    ExactVertex,
    OneMinusVertex,
    Const,
    /// `rgbGen wave`: all three colour channels take the (clamped) wave value.
    Wave(Wave),
}

impl RgbGen {
    pub fn uses_vertex_color(self) -> bool {
        matches!(self, Self::Vertex | Self::ExactVertex | Self::OneMinusVertex)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum AlphaGen {
    #[default]
    Identity,
    Const,
    Vertex,
    OneMinusVertex,
    /// `alphaGen wave`: alpha takes the (clamped) wave value.
    Wave(Wave),
    /// `alphaGen lightingSpecular`: per-vertex specular highlight of the entity
    /// light. Near zero away from a highlight, so a `GL_SRC_ALPHA GL_ONE` stage
    /// using it only adds a glint. BSP world uses the legacy fixed light position.
    LightingSpecular,
    /// TaystJK AGEN_PORTAL: vertex alpha is the distance to the view origin
    /// divided by the authored portal range (default 256 world units).
    Portal(f32),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum TcGen {
    #[default]
    Base,
    Lightmap,
    Vector([f32; 3], [f32; 3]),
    Environment,
    /// Never authored in a shader script. Sky shaders have no per-vertex
    /// texture coordinates: the engine projects the view direction onto a
    /// cloud layer at the `skyParms` height and uses that as the stage's base
    /// coordinates (before its tcMods). The renderer marks a sky shader's
    /// stages with this generator, carrying the cloud height.
    SkyCloud(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TcMod {
    Scroll(f32, f32),
    Scale(f32, f32),
    Rotate(f32),
    Transform([f32; 6]),
    Stretch(Wave),
    Turb {
        base: f32,
        amplitude: f32,
        phase: f32,
        frequency: f32,
    },
}

/// `deformVertexes bulge <width> <height> <speed>`. JKA's `RB_CalcBulgeVertexes`
/// special-cases `width == 0.0 && speed == 0.0` (as the Rage shell shaders
/// `gfx/misc/electric`/`fullbodyelectric2` use) into a constant per-vertex
/// offset along the normal, rather than the time/UV-varying sine wave the
/// stock id Tech 3 formula would give it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bulge {
    pub width: f32,
    pub height: f32,
    pub speed: f32,
}

impl Bulge {
    /// `width == 0.0 && speed == 0.0`: a constant outward offset.
    pub fn is_static(&self) -> bool {
        self.width == 0.0 && self.speed == 0.0
    }
}

/// `deformVertexes wave <div> <wave>`: id Tech 3's `RB_CalcDeformVertexes`
/// offsets each vertex along its normal by `wave`, phase-shifted per vertex by
/// `(x + y + z) / div`. `div` near zero is a divide-by-zero in the original
/// engine (clamped there to a tiny value); callers that only need a per-draw
/// approximation (ignoring the per-vertex phase spread) can evaluate `wave`
/// alone, same as a `deformVertexes bulge` push along the normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VertexWave {
    pub div: f32,
    pub wave: Wave,
}

/// TaystJK `deformVertexes move x y z <wave>`: translate the entire tessellation
/// by `vector * EvalWaveForm(wave)` in JKA map space. Unlike wave/bulge the
/// displacement is identical for every vertex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveDeform {
    pub vector: [f32; 3],
    pub wave: Wave,
}

impl MoveDeform {
    /// Exact conservative extent for all bounded legacy waveforms. Noise is
    /// also bounded within [-1,1]; this is deliberately a culling bound,
    /// not a guess at a specific animation frame.
    pub fn bounds(self) -> ([f32; 3], [f32; 3]) {
        let low = self.wave.base - self.wave.amplitude.abs();
        let high = self.wave.base + self.wave.amplitude.abs();
        let v = [self.vector[0], self.vector[2], -self.vector[1]];
        (v.map(|x| (x * low).min(x * high)), v.map(|x| (x * low).max(x * high)))
    }
}

/// One geometry step of a shader's `deformVertexes` list.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VertexDeform {
    Wave(VertexWave),
    Bulge(Bulge),
    /// `deformVertexes normal <amplitude> <frequency>`: wiggles the normal only.
    Normal { amplitude: f32, frequency: f32 },
    Move(MoveDeform),
}

impl VertexDeform {
    /// Authored but without any visible effect, e.g. the `move 0 0 0` of the stock fog shaders.
    fn is_inert(self) -> bool {
        let flat = |wave: Wave| wave.base == 0.0 && wave.amplitude == 0.0;
        match self {
            Self::Wave(wave) => flat(wave.wave),
            Self::Bulge(bulge) => bulge.height == 0.0,
            Self::Normal { amplitude, .. } => amplitude == 0.0,
            Self::Move(moving) => moving.vector == [0.0; 3] || flat(moving.wave),
        }
    }

    /// Largest distance this step can push a vertex with a unit normal.
    fn radius(self) -> f32 {
        let peak = |wave: Wave| wave.base.abs() + wave.amplitude.abs();
        match self {
            Self::Wave(wave) => peak(wave.wave),
            Self::Bulge(bulge) => bulge.height.abs(),
            Self::Normal { .. } => 0.0,
            Self::Move(moving) => {
                let [x, y, z] = moving.vector;
                x.hypot(y).hypot(z) * peak(moving.wave)
            }
        }
    }

    /// `[xyz, code]` and `[base, amplitude, phase, frequency]` for the world vertex shader
    /// (`moved_shader_input`), vectors in render coordinates. code = kind + 8 * waveform id.
    /// Kind 1 pushes along the normal; its xyz holds the phase added per unit of x+y+z and per
    /// unit of texture s. Kind 2 wiggles the normal, kind 3 translates along xyz.
    fn gpu_op(self) -> [[f32; 4]; 2] {
        let code = |kind: u32, func: WaveFunc| (kind + 8 * func.id()) as f32;
        let lanes = |w: Wave| [w.base, w.amplitude, w.phase, w.frequency];
        match self {
            Self::Wave(VertexWave { div, wave }) => {
                // RB_CalcDeformVertexes ignores the spread of a wave that does not run.
                let spread = if wave.frequency == 0.0 { 0.0 } else { 1.0 / div };
                [[spread, 0.0, 0.0, code(1, wave.func)], lanes(wave)]
            }
            Self::Bulge(bulge) if bulge.is_static() =>
                [[0.0, 0.0, 0.0, code(1, WaveFunc::Sin)], [bulge.height, 0.0, 0.0, 0.0]],
            // sin(s * width + time * speed), in radians.
            Self::Bulge(bulge) => {
                let turn = std::f32::consts::TAU;
                [[0.0, bulge.width / turn, 0.0, code(1, WaveFunc::Sin)],
                    [0.0, bulge.height, 0.0, bulge.speed / turn]]
            }
            Self::Normal { amplitude, frequency } =>
                [[amplitude, frequency, 0.0, code(2, WaveFunc::Sin)], [0.0; 4]],
            Self::Move(MoveDeform { vector: [x, y, z], wave }) =>
                [[x, z, -y, code(3, wave.func)], lanes(wave)],
        }
    }
}

/// The geometry steps of a shader in authored order (TaystJK `MAX_SHADER_DEFORMS`).
/// `autoSprite`/`autoSprite2` rebuild whole quads and are kept as separate flags.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct VertexDeforms([Option<VertexDeform>; Self::MAX]);

impl VertexDeforms {
    pub const MAX: usize = 3;

    /// Appends a step; `false` when the list is full. Steps without effect are dropped.
    pub fn push(&mut self, deform: VertexDeform) -> bool {
        if deform.is_inert() { return true; }
        let Some(slot) = self.0.iter_mut().find(|slot| slot.is_none()) else { return false };
        *slot = Some(deform);
        true
    }

    pub fn iter(&self) -> impl Iterator<Item = VertexDeform> + '_ {
        self.0.iter().filter_map(|deform| *deform)
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }

    /// Carries the surface away from its authored place instead of rippling around it.
    pub fn translates(&self) -> bool {
        self.iter().any(|deform| matches!(deform, VertexDeform::Move(_)))
    }

    /// Conservative distance any vertex can travel, in any direction.
    pub fn radius(&self) -> f32 {
        self.iter().map(VertexDeform::radius).sum()
    }

    /// Culling margin (low, high) in render coordinates.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let (mut low, mut high) = ([0.0; 3], [0.0; 3]);
        for deform in self.iter() {
            let (lo, hi) = match deform {
                VertexDeform::Move(moving) => moving.bounds(),
                other => ([-other.radius(); 3], [other.radius(); 3]),
            };
            for axis in 0..3 {
                low[axis] += lo[axis];
                high[axis] += hi[axis];
            }
        }
        (low, high)
    }

    /// `gpu_ops` with the clock already folded in, for draws whose uniforms are packed every frame:
    /// the wave lanes hold the current phase (noise keeps its frequency as a factor on it) and the
    /// normal wiggle holds `frequency * seconds`.
    pub fn gpu_ops_at(&self, seconds: f32) -> [[f32; 4]; 2 * Self::MAX] {
        let mut ops = self.gpu_ops();
        for (index, deform) in self.iter().enumerate() {
            let func = match deform {
                VertexDeform::Normal { frequency, .. } => {
                    ops[2 * index][1] = frequency * seconds;
                    continue;
                }
                VertexDeform::Wave(wave) => wave.wave.func,
                VertexDeform::Move(moving) => moving.wave.func,
                VertexDeform::Bulge(_) => WaveFunc::Sin,
            };
            let [_, _, phase, frequency] = &mut ops[2 * index + 1];
            *phase = if func == WaveFunc::Noise { *phase + seconds }
                else { (*phase + seconds * *frequency).rem_euclid(1.0) };
        }
        ops
    }

    /// See `VertexDeform::gpu_op`. Unused steps have code 0.
    pub fn gpu_ops(&self) -> [[f32; 4]; 2 * Self::MAX] {
        let mut ops = [[0.0; 4]; 2 * Self::MAX];
        for (index, deform) in self.iter().enumerate() {
            let [shape, wave] = deform.gpu_op();
            ops[2 * index] = shape;
            ops[2 * index + 1] = wave;
        }
        ops
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SurfaceSpriteType {
    #[default]
    Vertical,
    Oriented,
    Effect,
    Flattened,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SurfaceSpriteFacing {
    #[default]
    Normal,
    HangDown,
    AnyAngle,
    FaceUp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceSprite {
    pub kind: SurfaceSpriteType,
    pub width: f32,
    pub height: f32,
    pub density: f32,
    pub fade_dist: f32,
    pub fade_max: f32,
    pub fade_scale: f32,
    pub variance: [f32; 2],
    pub wind: f32,
    pub wind_idle: f32,
    pub vert_skew: f32,
    /// JKA effect-sprite lifetime in milliseconds.
    pub fx_duration: f32,
    /// Fractional width/height growth applied over one effect lifetime.
    pub fx_grow: [f32; 2],
    pub fx_alpha_start: f32,
    pub fx_alpha_end: f32,
    pub facing: SurfaceSpriteFacing,
}

impl SurfaceSprite {
    fn new(kind: SurfaceSpriteType, width: f32, height: f32, density: f32, fade_dist: f32) -> Self {
        Self {
            kind,
            width,
            height,
            density,
            fade_dist,
            fade_max: fade_dist * 1.33,
            fade_scale: 0.0,
            variance: [0.0; 2],
            wind: 0.0,
            wind_idle: 0.0,
            vert_skew: 0.0,
            fx_duration: 1000.0,
            fx_grow: [0.0; 2],
            fx_alpha_start: 1.0,
            fx_alpha_end: 0.0,
            facing: SurfaceSpriteFacing::Normal,
        }
    }
}

/// Authored id Tech 3 texture animation. A frame is selected from shader time;
/// this is independent of deformVertexes autoSprite/autosprite2 geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageAnimation {
    pub fps: f32,
    pub frames: Vec<String>,
    pub one_shot: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Stage {
    pub image: String,
    pub animation: Option<ImageAnimation>,
    pub clamp: bool,
    /// `videoMap`: `image` names a looping RoQ cinematic (optionally promoted
    /// to a same-stem H.264 MP4 by the modern client) instead of a texture.
    pub video: bool,
    /// Rend2 material companion maps authored directly on this diffuse stage.
    pub normal_map: Option<String>,
    pub normal_height_map: Option<String>,
    /// Optional Rend2 normalScale X/Y authored on this stage.
    pub normal_scale: Option<[f32; 2]>,
    pub rmo_map: Option<String>,
    /// rmosMap uses the RMO alpha channel as a per-pixel specular scale.
    pub rmo_specular_alpha: bool,
    pub specular_map: Option<String>,
    /// Fixed Rend2 roughness, including the inverse of an authored `gloss`.
    pub roughness: Option<f32>,
    /// Fixed linear-space dielectric reflectance from specularReflectance/specularScale.
    pub specular_reflectance: Option<[f32; 3]>,
    pub parallax_depth: Option<f32>,
    pub blend: String,
    pub alpha_test: String,
    pub alpha: Option<f32>,
    pub color: Option<[f32; 3]>,
    pub rgb_gen: RgbGen,
    pub alpha_gen: AlphaGen,
    /// `rgbGen vertex` inherits vertex alpha only if no alphaGen was authored
    /// earlier. Preserve the authored/default distinction for both defaults.
    pub rgb_gen_explicit: bool,
    pub alpha_gen_explicit: bool,
    /// Portal alpha (distance / portalRange) applies to this shader stage.
    pub alpha_portal: bool,
    pub tc_gen: TcGen,
    pub tc_mods: Vec<TcMod>,
    pub depth_write: bool,
    pub depth_equal: bool,
    /// `depthFunc disable`: GL disables depth testing *and* depth writes.
    pub depth_test_disabled: bool,
    /// OpenJK/Rend2 stage marker used by the glow/bloom path.
    pub glow: bool,
    /// Classic id Tech 3 `detail` marker. Jedi Academy content rarely uses it,
    /// but retaining it lets modern fallback detail avoid double-applying to a
    /// material that already authored its own close-range detail pass.
    pub detail: bool,
    /// `rgbGen lightingDiffuseEntity` / `rgbGen entity`: the stage is modulated by
    /// the refEntity's `shaderRGBA` (a player's `char_color_*` tint). `rgb_gen`
    /// stays `Identity` so world materials keep their existing behaviour.
    pub entity_rgb: bool,
    /// Jedi Academy `surfaceSprites` metadata. This describes a procedural
    /// surface effect; it is not an ordinary material pass.
    pub surface_sprite: Option<SurfaceSprite>,
    pub unsupported: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Shader {
    /// Canonical, human-readable form of the authored shader block. This is
    /// retained for developer tooling (for example `/trace`) so diagnostics
    /// can show the material as shader script instead of only flattened parsed
    /// fields. Comments/spacing are normalized, but directive order and stage
    /// braces are preserved.
    pub definition_text: Option<String>,
    /// Explicit `material` / `q3map_material` name, also used by model shaders
    /// that have no compiled BSP surface flags.
    pub material_name: Option<String>,
    /// `q3map_dinurdoSnowDepth <units>`: how high the snow lies on this snow material.
    /// The `q3map` prefix keeps stock renderers and map compilers reading the shader.
    pub snow_depth: Option<f32>,
    /// `q3map_dinurdoWater salt|fresh`: what kind of water this is, over what the map's shape says.
    pub water_kind: Option<WaterKind>,
    pub cull: String,
    /// Classic id Tech 3 portal/mirror surface. The renderer can use this as
    /// an authored planar-reflection mask instead of guessing from gloss.
    pub portal: bool,
    /// Explicit id Tech 3 shader sort rank; None uses renderer-derived ordering.
    /// TaystJK ParseSort maps `additive` to SS_BLEND1 (15).
    pub sort: Option<f32>,
    /// TaystJK alphaGen portal range, also used by RB_RenderFlare as sprite radius.
    pub portal_range: Option<f32>,
    pub sky: bool,
    /// A `skyParms` directive selects the runtime sky pass independently of `surfaceparm sky`.
    pub sky_parms: bool,
    pub sky_box: Option<String>,
    /// `skyParms <outerbox> <cloudheight> <innerbox>`: height of the cloud layer
    /// that the shader's own stages are projected onto. Zero means the shader
    /// authored no cloud height, so its stages are not drawn as clouds. As in
    /// the engine, an authored height of 0 becomes 512.
    pub sky_cloud_height: f32,
    pub nodraw: bool,
    pub translucent: bool,
    /// q3map2 alpha-shadow metadata; retained separately from visible blending.
    pub alpha_shadow: bool,
    /// q3map2 light-filter metadata for transmissive lighting materials.
    pub light_filter: bool,
    /// q3map2 compile-time exclusion from fog volumes/global fog. The BSP
    /// normally bakes this into dsurface.fogNum; retaining the directive lets
    /// the runtime safely repair malformed/legacy global-fog assignments.
    pub no_fog: bool,
    /// Runtime fog exemption (`noglfog`), distinct from q3map_nofog.
    pub no_gl_fog: bool,
    /// Authored image loading controls; runtime support depends on the rendering path.
    pub no_mipmaps: bool,
    pub no_picmip: bool,
    pub no_tc: bool,
    pub entity_mergable: bool,
    /// Maximum shader time in seconds, or None for an unbounded clock.
    pub clamp_time: Option<f32>,
    /// Authored `surfaceparm water`; retained separately from generic translucency.
    pub water: bool,
    /// q3map gameplay/content metadata needed when previewing an uncompiled .map.
    /// These are deliberately separate from visible translucency: `trans` alone
    /// does not make a brush non-solid.
    pub nonsolid: bool,
    pub player_clip: bool,
    pub monster_clip: bool,
    pub bot_clip: bool,
    pub shot_clip: bool,
    pub trigger: bool,
    pub lava: bool,
    pub slime: bool,
    pub fog: bool,
    pub ladder: bool,
    pub slick: bool,
    /// q3map2/Jedi Academy content/surfaceparm deltas used by direct `.map`
    /// collision. A source face begins with JA's default SOLID|OPAQUE and these
    /// masks reproduce the compiler's surfaceParm table without relying on the
    /// shader name.
    pub collision_contents_add: u32,
    pub collision_contents_clear: u32,
    pub collision_surface_flags_add: u32,
    pub collision_surface_flags_clear: u32,
    pub polygon_offset: bool,
    pub fogparms: Option<FogParameters>,
    /// q3map/q3map2 authored area-emitter intensity. Zero means this shader
    /// is not a surface light.
    pub surface_light: f32,
    /// Q3Map2 hemispherical light (intensity, iteration count).
    pub sky_light: Option<(f32, u32)>,
    /// Explicit compiler light chromaticity (peak normalized at use).
    pub light_rgb: Option<[f32; 3]>,
    /// Optional image used by q3map to derive the emitter chromaticity.
    pub light_image: Option<String>,
    /// Optional q3map area-light subdivision size in map units.
    pub light_subdivide: Option<f32>,
    /// Directional suns authored by q3map/q3map2 sky shaders. `sun` is the
    /// legacy JKA alias for `q3map_sun`; q3map_sunExt carries the same first
    /// six parameters plus penumbra controls.
    pub suns: Vec<Sun>,
    /// `deformVertexes bulge`. JKA model shaders author at most one.
    pub bulge: Option<Bulge>,
    /// `deformVertexes wave`. JKA model shaders author at most one.
    pub vertex_wave: Option<VertexWave>,
    /// Every `wave`, `bulge`, `normal` and `move` in authored order, evaluated in the vertex shader.
    pub deforms: VertexDeforms,
    /// `deformVertexes autoSprite`: independent quads face the view on both axes.
    pub auto_sprite: bool,
    /// `deformVertexes autoSprite2`: billboard rectangular quads about their long axis.
    pub auto_sprite2: bool,
    /// DinurdoJK `q3map_dinurdoPromoted <system> [<shader>|none]`. While the
    /// named promotion system is active, world surfaces using this shader draw
    /// `target` instead, or nothing when `target` is None. Stock renderers and
    /// q3map2 skip any `q3map*` line, so the directive is compatible.
    pub promotion_overrides: Vec<PromotionOverride>,
    pub stages: Vec<Stage>,
    pub unsupported: Vec<String>,
}

/// Sea water, or that of rivers, lakes and ponds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WaterKind { Salt, Fresh }

/// One `q3map_dinurdoPromoted` line. `system` is lowercase; `target` is the
/// authored replacement shader name, or None to hide the surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionOverride {
    pub system: String,
    pub target: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogParameters {
    pub color: [f32; 3],
    pub depth_for_opaque: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sun {
    /// q3map normalizes the RGB vector before applying intensity.
    pub color: [f32; 3],
    pub intensity: f32,
    /// Map-space azimuth in degrees: 0 east, 90 north.
    pub azimuth: f32,
    /// Degrees above the map-space horizon: 0 horizon, 90 overhead.
    pub elevation: f32,
    /// q3map_sunExt penumbra width in degrees. Zero for legacy sun directives.
    pub deviance: f32,
    /// q3map_sunExt jitter sample count. Zero for legacy sun directives.
    pub samples: u32,
}

// Jedi Academy inherits the SOF2/RBSP q3map2 surfaceParm table. Keep the
// compiler semantics here because a custom shader name can carry gameplay
// contents which cannot be recovered from filename heuristics alone.
fn apply_ja_collision_surfaceparm(shader: &mut Shader, parm: &str) {
    const SOLID: u32 = 0x0000_0001;
    const LAVA: u32 = 0x0000_0002;
    const WATER: u32 = 0x0000_0004;
    const FOG: u32 = 0x0000_0008;
    const PLAYERCLIP: u32 = 0x0000_0010;
    const MONSTERCLIP: u32 = 0x0000_0020;
    const BOTCLIP: u32 = 0x0000_0040;
    const SHOTCLIP: u32 = 0x0000_0080;
    const TRIGGER: u32 = 0x0000_0400;
    const NODROP: u32 = 0x0000_0800;
    const TERRAIN: u32 = 0x0000_1000;
    const LADDER: u32 = 0x0000_2000;
    const ABSEIL: u32 = 0x0000_4000;
    const OPAQUE: u32 = 0x0000_8000;
    const OUTSIDE: u32 = 0x0001_0000;
    const SLIME: u32 = 0x0002_0000;
    const DETAIL: u32 = 0x0800_0000;
    const INSIDE: u32 = 0x1000_0000;
    const TRANSLUCENT: u32 = 0x8000_0000;

    const SURF_SKY: u32 = 0x0000_2000;
    const SURF_METALSTEPS: u32 = 0x0000_8000;
    const SURF_FORCEFIELD: u32 = 0x0001_0000;
    const SURF_NODAMAGE: u32 = 0x0004_0000;
    const SURF_NOIMPACT: u32 = 0x0008_0000;
    const SURF_NOMARKS: u32 = 0x0010_0000;
    const SURF_NODRAW: u32 = 0x0020_0000;
    const SURF_NOSTEPS: u32 = 0x0040_0000;
    const SURF_NODLIGHT: u32 = 0x0080_0000;
    const SURF_NOMISCENTS: u32 = 0x0100_0000;
    const SURF_FORCESIGHT: u32 = 0x0200_0000;

    let mut add_contents = 0u32;
    let mut clear_contents = 0u32;
    let mut add_surface = 0u32;
    let clear_surface = 0u32;
    match parm {
        "origin" => clear_contents |= SOLID,
        "areaportal" => {
            add_contents |= TRANSLUCENT;
            clear_contents |= SOLID | OPAQUE;
        }
        "trans" => add_contents |= TRANSLUCENT,
        "detail" => add_contents |= DETAIL,
        "nodraw" => add_surface |= SURF_NODRAW,
        "nonsolid" => clear_contents |= SOLID,
        "nonopaque" => clear_contents |= OPAQUE,
        "trigger" => {
            add_contents |= TRIGGER;
            clear_contents |= SOLID | OPAQUE;
        }
        "water" => {
            add_contents |= WATER;
            clear_contents |= SOLID;
        }
        "slime" => {
            add_contents |= SLIME;
            clear_contents |= SOLID;
        }
        "lava" => {
            add_contents |= LAVA;
            clear_contents |= SOLID;
        }
        "shotclip" | "weaponclip" => {
            add_contents |= SHOTCLIP;
            clear_contents |= SOLID | OPAQUE;
        }
        "playerclip" => {
            add_contents |= PLAYERCLIP;
            clear_contents |= SOLID | OPAQUE;
        }
        "monsterclip" => {
            add_contents |= MONSTERCLIP;
            clear_contents |= SOLID | OPAQUE;
        }
        "botclip" => {
            add_contents |= BOTCLIP;
            clear_contents |= SOLID | OPAQUE;
        }
        "nodrop" => {
            add_contents |= NODROP;
            clear_contents |= SOLID | OPAQUE;
        }
        "terrain" => {
            add_contents |= TERRAIN;
            clear_contents |= SOLID | OPAQUE;
        }
        "ladder" => {
            add_contents |= LADDER;
            clear_contents |= SOLID | OPAQUE;
        }
        "abseil" => {
            add_contents |= ABSEIL;
            clear_contents |= SOLID | OPAQUE;
        }
        "outside" => {
            add_contents |= OUTSIDE;
            clear_contents |= SOLID | OPAQUE;
        }
        "fog" => {
            add_contents |= FOG;
            clear_contents |= SOLID | OPAQUE;
        }
        "inside" => add_contents |= INSIDE,
        "sky" => add_surface |= SURF_SKY,
        "slick" => add_surface |= crate::bsp::SURF_SLICK,
        "metalsteps" => add_surface |= SURF_METALSTEPS,
        "forcefield" => add_surface |= SURF_FORCEFIELD,
        "nodamage" => add_surface |= SURF_NODAMAGE,
        "noimpact" => add_surface |= SURF_NOIMPACT,
        "nomarks" => add_surface |= SURF_NOMARKS,
        "nosteps" => add_surface |= SURF_NOSTEPS,
        "nodlight" => add_surface |= SURF_NODLIGHT,
        "nomiscents" => add_surface |= SURF_NOMISCENTS,
        "forcesight" => add_surface |= SURF_FORCESIGHT,
        _ => {}
    }
    shader.collision_contents_add |= add_contents;
    shader.collision_contents_clear |= clear_contents;
    shader.collision_surface_flags_add |= add_surface;
    shader.collision_surface_flags_clear |= clear_surface;
}

impl Shader {
    pub fn is_glass(&self) -> bool {
        self.material_name.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("glass"))
    }

    pub fn primary(&self) -> Option<&Stage> {
        self.stages
            .iter()
            .find(|s| {
                !s.image.is_empty() && (!s.image.starts_with('$') || s.image == "$whiteimage")
            })
            .or_else(|| self.stages.iter().find(|s| s.image == "$lightmap"))
    }
}

/// Find a shader by the name a `.skin`/model refers to it by. `R_FindShader`
/// strips the file extension first, so a skin entry such as
/// `models/players/jedi_zf/torso_04_clothes.tga` selects the shader
/// `models/players/jedi_zf/torso_04_clothes`; without that the lookup misses and
/// the surface falls back to a texture that does not exist.
pub fn find_shader<'a>(shaders: &'a BTreeMap<String, Shader>, name: &str) -> Option<&'a Shader> {
    let key = name.replace('\\', "/").to_ascii_lowercase();
    if let Some(shader) = shaders.get(&key) {
        return Some(shader);
    }
    let file_start = key.rfind('/').map_or(0, |slash| slash + 1);
    let dot = key[file_start..].rfind('.')?;
    shaders.get(&key[..file_start + dot])
}

fn numbers(args: &[String]) -> Result<Vec<f32>, String> {
    args.iter()
        .flat_map(|a| a.split(['(', ')', ',']))
        .filter(|a| !a.is_empty())
        .map(|a| {
            a.parse::<f32>()
                .ok()
                .or_else(|| atof_prefix(a))
                .ok_or_else(|| format!("invalid shader number {a}"))
        })
        .collect()
}

/// The engine reads shader numbers with `atof`, which stops at the first
/// character that cannot continue a number (TinkerBell's `tcMod scroll -0.03
/// 0.01ce` still loads as 0.01). Needs at least one digit.
fn atof_prefix(text: &str) -> Option<f32> {
    let bytes = text.as_bytes();
    let mut end = 0;
    let mut seen_digit = false;
    let mut seen_dot = false;
    for (i, &byte) in bytes.iter().enumerate() {
        match byte {
            b'+' | b'-' if i == 0 => {}
            b'0'..=b'9' => seen_digit = true,
            b'.' if !seen_dot => seen_dot = true,
            _ => break,
        }
        end = i + 1;
    }
    if !seen_digit {
        return None;
    }
    text[..end].parse().ok().filter(|value: &f32| value.is_finite())
}

fn vec3(args: &[String]) -> Result<[f32; 3], String> {
    let v = numbers(args)?;
    if v.len() != 3 || v.iter().any(|n| !n.is_finite()) {
        return Err("expected finite vec3".into());
    }
    Ok([v[0], v[1], v[2]])
}

fn parse_sun(args: &[String], extended: bool) -> Result<Sun, String> {
    let values = numbers(args)?;
    let required = if extended { 8 } else { 6 };
    if values.len() < required || values.iter().any(|value| !value.is_finite()) {
        return Err(if extended {
            "q3map_sunExt expects RGB intensity azimuth elevation deviance samples".into()
        } else {
            "sun/q3map_sun expects RGB intensity azimuth elevation".into()
        });
    }
    let length = (values[0] * values[0] + values[1] * values[1] + values[2] * values[2]).sqrt();
    if length <= 1e-6 {
        return Err("sun color must be non-zero".into());
    }
    Ok(Sun {
        color: [values[0] / length, values[1] / length, values[2] / length],
        intensity: values[3].max(0.0),
        azimuth: values[4],
        elevation: values[5],
        deviance: if extended { values[6].max(0.0) } else { 0.0 },
        samples: if extended {
            values[7].max(0.0).round() as u32
        } else {
            0
        },
    })
}

fn parse_surface_sprite(args: &[String]) -> Result<SurfaceSprite, String> {
    if args.len() < 5 {
        return Err("surfaceSprites expects type width height density fadedist".into());
    }
    let kind = match args[0].to_ascii_lowercase().as_str() {
        "vertical" => SurfaceSpriteType::Vertical,
        "oriented" => SurfaceSpriteType::Oriented,
        "effect" => SurfaceSpriteType::Effect,
        // Raven's later shader sets and community content also use flattened.
        "flattened" => SurfaceSpriteType::Flattened,
        value => return Err(format!("unsupported surfaceSprites type {value}")),
    };
    let values = numbers(&args[1..5])?;
    let [width, height, density, fade_dist]: [f32; 4] = values
        .try_into()
        .map_err(|_| "surfaceSprites expects four numeric parameters".to_string())?;
    if ![width, height, density, fade_dist]
        .iter()
        .all(|value| value.is_finite())
        || width <= 0.0
        || height <= 0.0
        || density <= 0.0
        || fade_dist < 32.0
    {
        return Err("invalid surfaceSprites dimensions/density/fadedist".into());
    }
    Ok(SurfaceSprite::new(kind, width, height, density, fade_dist))
}

fn surface_sprite_value(args: &[String], name: &str) -> Result<f32, String> {
    let raw = args
        .first()
        .ok_or_else(|| format!("{name} expects one numeric parameter"))?;
    // TaystJK's ParseSurfaceSpritesOptional calls C atof(), so trailing
    // nonnumeric text is ignored: Chocobo v3 uses `ssWind 0.3s` (= 0.3).
    // Reuse our existing legacy-shader numeric-prefix parser.
    raw.parse::<f32>()
        .ok()
        .or_else(|| atof_prefix(raw))
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("invalid {name} value"))
}

/// TaystJK ParseStage: only source ONE or SRC_ALPHA selects identityLighting
/// for an unspecified rgbGen. `blendFunc add|blend` are shorthand for these.
fn default_rgb_identity_lighting(blend: &str) -> bool {
    let mut parts = blend.split_whitespace();
    matches!(parts.next(), Some("add" | "blend" | "gl_one" | "one" | "gl_src_alpha" | "src_alpha"))
}

/// Quake shader statements are line-oriented; braces delimit shaders and stages.
pub fn parse(text: &str) -> Result<BTreeMap<String, Shader>, String> {
    parse_tokens_strict(&tokenize(text)?)
}

/// Legacy community shader packs use lines of hashes as section dividers.
/// These are not shader names, and are deliberately ignored only between
/// shader definitions (never inside a stage or an authored quoted token).
fn is_shader_section_divider(token: &str) -> bool {
    token.len() >= 3 && token.bytes().all(|byte| byte == b'#')
}

/// Parse independent shader blocks, retaining valid definitions when a different
/// block contains invalid syntax. A single broken community shader must not
/// suppress every subsequent shader in the same PK3.
///
/// Warnings identify dropped definitions; neither images nor rendering stages
/// are guessed or synthesized by this recovery path.
pub fn parse_recovering(
    text: &str,
) -> Result<(BTreeMap<String, Shader>, Vec<String>), String> {
    let tokens = tokenize(text)?;
    let mut shaders = BTreeMap::new();
    let mut warnings = Vec::new();
    let mut cursor = 0;
    while cursor < tokens.len() {
        if tokens[cursor] == "\n" || is_shader_section_divider(&tokens[cursor]) {
            cursor += 1;
            continue;
        }

        let start = cursor;
        let name = tokens[cursor].to_ascii_lowercase();
        cursor += 1;
        while tokens.get(cursor).is_some_and(|t| t == "\n") {
            cursor += 1;
        }
        if tokens.get(cursor).is_none_or(|t| t != "{") {
            warnings.push(format!("expected shader block after {name}"));
            continue;
        }

        // Locate the complete definition by balanced braces before parsing its
        // contents. Thus one bad stage cannot discard unrelated shaders.
        let mut depth = 0usize;
        while cursor < tokens.len() {
            match tokens[cursor].as_str() {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        cursor += 1;
                        break;
                    }
                }
                _ => {}
            }
            cursor += 1;
        }
        if depth != 0 {
            warnings.push(format!("unterminated shader {name}"));
            break;
        }

        match parse_tokens_strict(&tokens[start..cursor]) {
            Ok(parsed) => {
                // The first definition in a file wins, as with strict parsing.
                for (name, shader) in parsed {
                    shaders.entry(name).or_insert(shader);
                }
            }
            Err(error) => warnings.push(format!("shader {name}: {error}")),
        }
    }
    Ok((shaders, warnings))
}

fn parse_tokens_strict(tokens: &[String]) -> Result<BTreeMap<String, Shader>, String> {
    let mut cursor = 0;
    let mut result = BTreeMap::new();
    while cursor < tokens.len() {
        if tokens[cursor] == "\n" || is_shader_section_divider(&tokens[cursor]) {
            cursor += 1;
            continue;
        }
        let definition_start = cursor;
        let name = tokens[cursor].to_ascii_lowercase();
        cursor += 1;
        while tokens.get(cursor).is_some_and(|t| t == "\n") {
            cursor += 1;
        }
        if tokens.get(cursor).is_none_or(|t| t != "{") {
            return Err(format!("expected shader block after {name}"));
        }
        cursor += 1;
        let mut shader = Shader::default();
        let mut stage: Option<Stage> = None;
        let mut closed = false;
        while cursor < tokens.len() {
            match tokens[cursor].as_str() {
                "\n" => {
                    cursor += 1;
                    continue;
                }
                "{" => {
                    if stage.is_some() {
                        return Err("nested shader stage".into());
                    }
                    stage = Some(Stage::default());
                    cursor += 1;
                    continue;
                }
                "}" => {
                    cursor += 1;
                    if let Some(mut stage) = stage.take() {
                        // TaystJK ParseStage defaults an unspecified rgbGen to
                        // identityLighting when the source blend factor is ONE
                        // or SRC_ALPHA, otherwise identity. This applies *after*
                        // every authored directive; alphaGen remains independent.
                        if !stage.rgb_gen_explicit && default_rgb_identity_lighting(&stage.blend) {
                            stage.rgb_gen = RgbGen::IdentityLighting;
                        }
                        shader.stages.push(stage);
                        continue;
                    }
                    closed = true;
                    break;
                }
                _ => (),
            }
            let key = tokens[cursor].to_ascii_lowercase();
            cursor += 1;
            let start = cursor;
            while cursor < tokens.len() && !["\n", "{", "}"].contains(&tokens[cursor].as_str()) {
                cursor += 1;
            }
            let args = &tokens[start..cursor];
            let first = args
                .first()
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if let Some(stage) = &mut stage {
                parse_stage_directive(&mut shader, stage, key, first, args)?;
            } else {
                parse_shader_directive(&mut shader, key, first, args)?;
            }
        }
        if !closed {
            return Err(format!("unterminated shader {name}"));
        }
        if !shader.deforms.is_empty() && (shader.auto_sprite || shader.auto_sprite2) {
            // The billboard vertex entries rebuild the quad and apply nothing else.
            shader.unsupported.push("deformvertexes combined with autosprite".into());
        }
        shader.definition_text = Some(format_definition_tokens(
            &tokens[definition_start..cursor],
        ));
        result.entry(name).or_insert(shader);
    }
    Ok(result)
}

// alphaGen portal updates both the stage and its owning shader.
fn parse_stage_directive(
    shader: &mut Shader,
    stage: &mut Stage,
    key: String,
    first: String,
    args: &[String],
) -> Result<(), String> {
    // Do not treat a misspelled/unsupported generator as authored.
    // This also preserves alphaGen identity authored before rgbGen vertex.
    if key == "alphagen" && matches!(first.as_str(),
        "const" | "identity" | "entity" | "oneminusentity" | "vertex" |
        "oneminusvertex" | "wave" | "portal" | "lightingspecular" | "dot" | "oneminusdot")
    { stage.alpha_gen_explicit = true; }
    if key == "rgbgen" && matches!(first.as_str(),
        "const" | "identity" | "identitylighting" | "vertex" | "vertexlit" |
        "exactvertex" | "exactvertexlit" | "oneminusvertex" | "entity" |
        "oneminusentity" | "wave" | "lightingdiffuse" | "lightingdiffuseentity")
    { stage.rgb_gen_explicit = true; }
    match key.as_str() {
        "map" | "clampmap" => {
            stage.image = first;
            stage.clamp = key == "clampmap";
        }
        "videomap" => {
            stage.image = first;
            stage.video = true;
        }
        "animmap" | "oneshotanimmap" | "clampanimmap" => {
            // TaystJK tr_shader.cpp: at most 32 images, sampled in
            // authored order; the number preceding them is frames/sec.
            stage.clamp = key == "clampanimmap";
            if let Some(fps) = args.first().and_then(|s| s.parse::<f32>().ok()) {
                let frames = args.iter().skip(1).take(32).cloned().collect::<Vec<_>>();
                if fps.is_finite() && fps > 0.0 && !frames.is_empty() {
                    stage.image = frames[0].clone();
                    stage.animation = Some(ImageAnimation {
                        fps,
                        frames,
                        one_shot: key == "oneshotanimmap",
                    });
                } else {
                    stage.unsupported.push(format!("{key} (invalid animation)"));
                }
            } else {
                stage.unsupported.push(format!("{key} (missing frequency)"));
            }
        }
        "normalmap" => stage.normal_map = args.first().cloned(),
        "normalheightmap" => stage.normal_height_map = args.first().cloned(),
        "normalscale" => {
            let values = numbers(args)?;
            if let Some(&x) = values.first() {
                let y = values.get(1).copied().unwrap_or(x);
                if x.is_finite() && y.is_finite() {
                    stage.normal_scale = Some([x, y]);
                }
                // Rend2 allows a third normalScale component to set
                // parallax height. Because parsing is ordered, a later
                // parallaxDepth still correctly overrides it.
                if let Some(&height) = values.get(2) {
                    if height.is_finite() {
                        stage.parallax_depth = Some(height.max(0.0));
                    }
                }
            }
        }
        "rmomap" | "rmosmap" => {
            stage.rmo_map = args.first().cloned();
            stage.rmo_specular_alpha = key == "rmosmap";
        }
        "specmap" | "specularmap" => stage.specular_map = args.first().cloned(),
        "gloss" => {
            stage.roughness = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .map(|value| 1.0 - value.clamp(0.0, 1.0));
        }
        "roughness" => {
            stage.roughness = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .map(|value| value.clamp(0.0, 1.0));
        }
        "specularreflectance" => {
            stage.specular_reflectance = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .map(|value| [value.clamp(0.0, 1.0); 3]);
        }
        "specularscale" => {
            let values = numbers(args)?;
            match values.as_slice() {
                [r, g, b] if r.is_finite() && g.is_finite() && b.is_finite() => {
                    stage.specular_reflectance = Some([
                        r.clamp(0.0, 1.0),
                        g.clamp(0.0, 1.0),
                        b.clamp(0.0, 1.0),
                    ]);
                }
                [r, g, b, gloss]
                    if r.is_finite() && g.is_finite() && b.is_finite() && gloss.is_finite() =>
                {
                    stage.specular_reflectance = Some([
                        r.clamp(0.0, 1.0),
                        g.clamp(0.0, 1.0),
                        b.clamp(0.0, 1.0),
                    ]);
                    stage.roughness = Some(1.0 - gloss.clamp(0.0, 1.0));
                }
                _ => stage.unsupported.push("specularScale (invalid arguments)".into()),
            }
        }
        "parallaxdepth" => {
            stage.parallax_depth = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .map(|value| value.max(0.0));
        }
        "blendfunc" => stage.blend = args.join(" ").to_ascii_lowercase(),
        "alphafunc" => stage.alpha_test = first,
        "alphagen" if first == "const" => {
            stage.alpha = args
                .get(1)
                .and_then(|a| a.parse::<f32>().ok())
                .filter(|a| a.is_finite())
                .map(|a| a.clamp(0.0, 1.0));
            if stage.alpha.is_some() {
                stage.alpha_gen = AlphaGen::Const;
            } else {
                stage
                    .unsupported
                    .push("alphagen const (invalid argument)".into());
            }
        }
        "alphagen" if first == "vertex" => stage.alpha_gen = AlphaGen::Vertex,
        "alphagen" if first == "oneminusvertex" => {
            stage.alpha_gen = AlphaGen::OneMinusVertex
        }
        "alphagen" if first == "portal" => {
            // tr_shader.cpp: alphaGen portal <range> sets shader.portalRange.
            shader.portal_range = Some(args.get(1).and_then(|s| s.parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0).unwrap_or(256.0));
            stage.alpha_portal = true;
            stage.alpha_gen = AlphaGen::Portal(shader.portal_range.unwrap_or(256.0));
        }
        "alphagen" if first == "identity" => stage.alpha_gen = AlphaGen::Identity,
        "alphagen" if first == "lightingspecular" => {
            stage.alpha_gen = AlphaGen::LightingSpecular
        }
        "alphagen" if first == "wave" => match parse_wave(&args[1..]) {
            Some(wave) => stage.alpha_gen = AlphaGen::Wave(wave),
            None => stage
                .unsupported
                .push(format!("alphagen {}", args.join(" "))),
        },
        "alphagen" => stage
            .unsupported
            .push(format!("alphagen {}", args.join(" "))),
        "rgbgen" if first == "vertex" || first == "vertexlit" => {
            // TaystJK only inherits vertex alpha when alphaGen has
            // not already been explicitly specified.
            stage.rgb_gen = RgbGen::Vertex;
            if !stage.alpha_gen_explicit { stage.alpha_gen = AlphaGen::Vertex; }
        }
        "rgbgen" if first == "exactvertex" || first == "exactvertexlit" => {
            // exactVertexLit is the Rend2 counterpart of exactVertex.
            stage.rgb_gen = RgbGen::ExactVertex
        }
        "rgbgen" if first == "oneminusvertex" => {
            stage.rgb_gen = RgbGen::OneMinusVertex
        }
        "rgbgen" if first == "wave" => match parse_wave(&args[1..]) {
            Some(wave) => stage.rgb_gen = RgbGen::Wave(wave),
            None => stage
                .unsupported
                .push(format!("rgbgen {}", args.join(" "))),
        },
        "rgbgen" if first == "const" => {
            let v = vec3(&args[1..])?;
            stage.color = Some(v.map(|n| n.clamp(0.0, 1.0)));
            stage.rgb_gen = RgbGen::Const;
        }
        "rgbgen" if first == "lightingdiffuseentity" => {
            stage.entity_rgb = true;
            stage.rgb_gen = RgbGen::LightingDiffuseEntity;
        }
        "rgbgen" if first == "entity" => {
            stage.entity_rgb = true;
            stage.rgb_gen = RgbGen::Identity;
        }
        "rgbgen" if first == "lightingdiffuse" => {
            stage.rgb_gen = RgbGen::LightingDiffuse;
        }
        "rgbgen" if first == "identitylighting" => {
            stage.rgb_gen = RgbGen::IdentityLighting;
        }
        "rgbgen" if first == "identity" => {
            stage.rgb_gen = RgbGen::Identity;
        }
        "rgbgen" => stage
            .unsupported
            .push(format!("rgbgen {}", args.join(" "))),
        "tcgen" | "texgen" => match first.as_str() {
            "base" | "texture" => stage.tc_gen = TcGen::Base,
            "lightmap" => stage.tc_gen = TcGen::Lightmap,
            "environment" | "environmentmapped" => stage.tc_gen = TcGen::Environment,
            "vector" => {
                let v = numbers(&args[1..])?;
                if v.len() != 6 || v.iter().any(|n| !n.is_finite()) {
                    return Err("invalid tcGen vector".into());
                }
                stage.tc_gen = TcGen::Vector([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
            }
            _ => stage.unsupported.push(format!("tcgen {first}")),
        },
        "tcmod" => {
            let modifier = match first.as_str() {
                "scroll" => {
                    let v = numbers(&args[1..])?;
                    (v.len() == 2).then(|| TcMod::Scroll(v[0], v[1]))
                }
                "scale" => {
                    let v = numbers(&args[1..])?;
                    (v.len() == 2).then(|| TcMod::Scale(v[0], v[1]))
                }
                "rotate" => {
                    let v = numbers(&args[1..])?;
                    (v.len() == 1).then(|| TcMod::Rotate(v[0]))
                }
                "transform" => {
                    let v = numbers(&args[1..])?;
                    (v.len() == 6)
                        .then(|| TcMod::Transform([v[0], v[1], v[2], v[3], v[4], v[5]]))
                }
                "stretch" => parse_wave(&args[1..]).map(TcMod::Stretch),
                "turb" => {
                    let v = numbers(&args[1..])?;
                    (v.len() == 4).then(|| TcMod::Turb {
                        base: v[0],
                        amplitude: v[1],
                        phase: v[2],
                        frequency: v[3],
                    })
                }
                _ => None,
            };
            if let Some(modifier) = modifier {
                stage.tc_mods.push(modifier);
            } else {
                stage.unsupported.push(format!("tcmod {}", args.join(" ")));
            }
        }
        "surfacesprites" => {
            stage.surface_sprite = Some(parse_surface_sprite(args)?);
        }
        "ssfademax" => {
            let value = surface_sprite_value(args, "ssFadeMax")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                if value > sprite.fade_dist {
                    sprite.fade_max = value;
                } else {
                    stage.unsupported.push(format!(
                        "ssFadeMax {value} (must exceed fadeDist {})",
                        sprite.fade_dist
                    ));
                }
            } else {
                stage
                    .unsupported
                    .push("ssFadeMax before surfaceSprites".into());
            }
        }
        "ssfadescale" => {
            let value = surface_sprite_value(args, "ssFadeScale")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.fade_scale = value.max(0.0);
            }
        }
        "ssvariance" => {
            let values = numbers(args)?;
            if values.len() == 2 && values.iter().all(|value| value.is_finite()) {
                if let Some(sprite) = &mut stage.surface_sprite {
                    sprite.variance = [values[0].max(0.0), values[1].max(0.0)];
                }
            } else {
                stage
                    .unsupported
                    .push(format!("ssVariance {}", args.join(" ")));
            }
        }
        "sswind" => {
            let value = surface_sprite_value(args, "ssWind")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.wind = value.max(0.0);
                // TaystJK copies ssWind to ssWindIdle unless the
                // latter has already been set to a positive value.
                if sprite.wind_idle <= 0.0 {
                    sprite.wind_idle = sprite.wind;
                }
            }
        }
        "sswindidle" => {
            let value = surface_sprite_value(args, "ssWindIdle")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.wind_idle = value.max(0.0);
            }
        }
        "ssvertskew" => {
            let value = surface_sprite_value(args, "ssVertSkew")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.vert_skew = value;
            }
        }
        "ssfxduration" => {
            let value = surface_sprite_value(args, "ssFXDuration")?;
            if let Some(sprite) = &mut stage.surface_sprite {
                if value > 0.0 {
                    sprite.fx_duration = value;
                } else {
                    stage
                        .unsupported
                        .push(format!("ssFXDuration {value} (must be > 0)"));
                }
            } else {
                stage
                    .unsupported
                    .push("ssFXDuration before surfaceSprites".into());
            }
        }
        "ssfxgrow" => {
            let values = numbers(args)?;
            if values.len() == 2 && values.iter().all(|value| value.is_finite() && *value >= 0.0) {
                if let Some(sprite) = &mut stage.surface_sprite {
                    sprite.fx_grow = [values[0], values[1]];
                }
            } else {
                stage.unsupported.push(format!("ssFXGrow {}", args.join(" ")));
            }
        }
        "ssfxalpharange" => {
            let values = numbers(args)?;
            if values.len() == 2
                && values.iter().all(|value| value.is_finite() && (0.0..=1.0).contains(value))
            {
                if let Some(sprite) = &mut stage.surface_sprite {
                    sprite.fx_alpha_start = values[0];
                    sprite.fx_alpha_end = values[1];
                }
            } else {
                stage
                    .unsupported
                    .push(format!("ssFXAlphaRange {}", args.join(" ")));
            }
        }
        "sshangdown" => {
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.facing = SurfaceSpriteFacing::HangDown;
            }
        }
        "ssanyangle" => {
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.facing = SurfaceSpriteFacing::AnyAngle;
            }
        }
        "ssfaceup" => {
            if let Some(sprite) = &mut stage.surface_sprite {
                sprite.facing = SurfaceSpriteFacing::FaceUp;
            }
        }
        "depthwrite" => stage.depth_write = true,
        "glow" => stage.glow = true,
        "depthfunc" if first == "equal" => {
            stage.depth_equal = true;
            stage.depth_test_disabled = false;
        },
        // The ordinary LEQUAL comparison is already the WGPU default.
        "depthfunc" if first == "lequal" => {
            stage.depth_equal = false;
            stage.depth_test_disabled = false;
        },
        "depthfunc" if first == "disable" => {
            stage.depth_equal = false;
            stage.depth_test_disabled = true;
        },
        "depthfunc" => stage.unsupported.push(format!("depthfunc {first}")),
        "detail" => stage.detail = true,
        _ => stage.unsupported.push(key),
    }
    Ok(())
}

fn parse_shader_directive(
    shader: &mut Shader,
    key: String,
    first: String,
    args: &[String],
) -> Result<(), String> {
    match key.as_str() {
        "cull" => shader.cull = first,
        "material" | "q3map_material" if !first.is_empty() => {
            shader.material_name = Some(first);
        }
        // tr_shader.cpp: `portal` sets shader.sort = SS_PORTAL (a later
        // `sort` keyword still overrides it).
        "portal" => {
            shader.portal = true;
            shader.sort = Some(1.0);
        }
        "sun" | "q3map_sun" => shader.suns.push(parse_sun(args, false)?),
        "sunext" | "q3map_sunext" => shader.suns.push(parse_sun(args, true)?),
        "surfaceparm" => {
            apply_ja_collision_surfaceparm(shader, first.as_str());
            match first.as_str() {
            "sky" => shader.sky = true,
            "nodraw" => shader.nodraw = true,
            "nonsolid" => shader.nonsolid = true,
            "playerclip" => { shader.player_clip = true; shader.nonsolid = true; },
            "monsterclip" => { shader.monster_clip = true; shader.nonsolid = true; },
            "botclip" => { shader.bot_clip = true; shader.nonsolid = true; },
            "shotclip" | "weaponclip" => { shader.shot_clip = true; shader.nonsolid = true; },
            "trigger" => { shader.trigger = true; shader.nonsolid = true; },
            "water" => {
                shader.translucent = true;
                shader.water = true;
                shader.nonsolid = true;
            }
            "lava" => {
                shader.translucent = true;
                shader.lava = true;
                shader.nonsolid = true;
            }
            "slime" => {
                shader.translucent = true;
                shader.slime = true;
                shader.nonsolid = true;
            }
            "fog" => { shader.fog = true; shader.nonsolid = true; },
            "ladder" => shader.ladder = true,
            "slick" => shader.slick = true,
            "trans" | "nonopaque" => shader.translucent = true,
            "alphashadow" => shader.alpha_shadow = true,
            "lightfilter" => {
                shader.light_filter = true;
                shader.translucent = true;
            }
            _ => (),
            }
        },
        "skyparms" => {
            shader.sky = true;
            shader.sky_parms = true;
            if first != "-" {
                shader.sky_box = Some(first);
            }
            // R_InitSkyTexCoords is only reached when the cloud
            // height token is present.
            if let Some(token) = args.get(1) {
                let height = token.parse::<f32>().unwrap_or(0.0);
                shader.sky_cloud_height = if height.is_finite() && height != 0.0 {
                    height
                } else {
                    512.0
                };
            }
        }
        "fogparms" => {
            let values = numbers(args)?;
            if values.len() != 4 || values.iter().any(|value| !value.is_finite()) {
                return Err("expected fogparms (r g b) depth-to-opaque".into());
            }
            shader.fogparms = Some(FogParameters {
                color: [values[0], values[1], values[2]],
                depth_for_opaque: values[3].max(0.001),
            });
        }
        "polygonoffset" => shader.polygon_offset = true,
        "q3map_surfacelight" => {
            shader.surface_light = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite())
                .unwrap_or(0.0)
                .max(0.0);
        }
        "q3map_skylight" => {
            let v = numbers(args)?;
            if v.len() < 2 || v.iter().any(|x| !x.is_finite()) {
                return Err("expected q3map_skylight intensity iterations".into());
            }
            // q3map2 ParseShaderFile: value_maximize(value, 0), value_maximize(iterations, 2).
            shader.sky_light = Some((v[0].max(0.0), v[1].max(2.0) as u32));
        }
        "q3map_lightrgb" => {
            let v = numbers(args)?;
            if v.len() != 3 || v.iter().any(|x| !x.is_finite()) {
                return Err("expected q3map_lightRGB r g b".into());
            }
            shader.light_rgb = Some([v[0].max(0.0), v[1].max(0.0), v[2].max(0.0)]);
        }
        "q3map_lightimage" => shader.light_image = args.first().cloned(),
        "q3map_lightsubdivide" => {
            shader.light_subdivide = args
                .first()
                .and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite() && *value > 0.0);
        }
        "q3map_nofog" => shader.no_fog = true,
        "q3map_dinurdosnowdepth" => {
            shader.snow_depth = args.first().and_then(|value| value.parse::<f32>().ok())
                .filter(|value| value.is_finite() && *value > 0.0);
        }
        "q3map_dinurdowater" => {
            shader.water_kind = match first.to_ascii_lowercase().as_str() {
                "salt" => Some(WaterKind::Salt),
                "fresh" => Some(WaterKind::Fresh),
                _ => return Err("expected q3map_dinurdoWater salt|fresh".into()),
            };
        }
        "q3map_dinurdopromoted" if !first.is_empty() => {
            // A second token other than `none`/`-` is the
            // replacement shader; keep its authored spelling.
            let target = args.get(1).filter(|name| {
                !name.eq_ignore_ascii_case("none") && name.as_str() != "-"
            }).cloned();
            shader.promotion_overrides.push(PromotionOverride { system: first, target });
        }
        "noglfog" => shader.no_gl_fog = true,
        "nomipmaps" => { shader.no_mipmaps = true; shader.no_picmip = true; },
        "nopicmip" => shader.no_picmip = true,
        "notc" => shader.no_tc = true,
        "entitymergable" => shader.entity_mergable = true,
        "clamptime" => {
            shader.clamp_time = args.first().and_then(|arg| arg.parse::<f32>().ok())
                .filter(|value| value.is_finite() && *value > 0.0);
        },
        "sort" => {
            // The `portal` keyword is only shorthand for `sort portal`
            // in the original renderer. Accept both authoring styles
            // so mirror shaders from stock/custom JKA content are
            // recognized consistently.
            let rank = match first.as_str() {
                "portal" => Some(1.0),
                "sky" => Some(2.0),
                "opaque" => Some(3.0),
                "decal" => Some(4.0),
                "seethrough" => Some(5.0),
                "banner" => Some(6.0),
                "inside" => Some(7.0),
                "mid_inside" => Some(8.0),
                "middle" => Some(9.0),
                "mid_outside" => Some(10.0),
                "outside" => Some(11.0),
                "underwater" => Some(13.0),
                "additive" => Some(15.0), // TaystJK SS_BLEND1
                "nearest" => Some(21.0),
                // TaystJK also accepts numeric sort values.
                _ => first.parse::<f32>().ok().filter(|v| v.is_finite()),
            };
            if let Some(rank) = rank {
                shader.sort = Some(rank);
                if rank == 1.0 { shader.portal = true; }
            } else {
                shader.unsupported.push(format!("sort {first}"));
            }
        }
        "deformvertexes" | "deform" if first == "bulge" => {
            let values = numbers(&args[1..])?;
            if values.len() == 3 && values.iter().all(|value| value.is_finite()) {
                let bulge = Bulge { width: values[0], height: values[1], speed: values[2] };
                shader.bulge = Some(bulge);
                push_deform(shader, VertexDeform::Bulge(bulge), args);
            } else {
                shader.unsupported.push(format!("deformvertexes bulge {}", args[1..].join(" ")));
            }
        }
        "deformvertexes" | "deform" if first == "wave" => {
            let div = args.get(1).and_then(|value| value.parse::<f32>().ok());
            let wave = args.get(2..).and_then(parse_wave);
            match (div, wave) {
                (Some(div), Some(wave)) if div.is_finite() => {
                    // ParseDeform replaces a zero div by a spread of 100.
                    let wave = VertexWave { div: if div == 0.0 { 0.01 } else { div }, wave };
                    shader.vertex_wave = Some(wave);
                    push_deform(shader, VertexDeform::Wave(wave), args);
                }
                _ => shader.unsupported.push(format!("deformvertexes wave {}", args[1..].join(" "))),
            }
        }
        "deformvertexes" | "deform" if first == "normal" => {
            match numbers(&args[1..]).as_deref() {
                Ok(&[amplitude, frequency]) if amplitude.is_finite() && frequency.is_finite() =>
                    push_deform(shader, VertexDeform::Normal { amplitude, frequency }, args),
                _ => shader.unsupported.push(format!("deformvertexes normal {}", args[1..].join(" "))),
            }
        }
        "deformvertexes" | "deform" if first == "move" => {
            // TaystJK ParseDeform reads exactly three vector values
            // followed by the usual five-token waveform.
            if args.len() == 9 {
                let vector = args[1..4].iter().map(|s| s.parse::<f32>()).collect::<Result<Vec<_>, _>>();
                let wave = parse_wave(&args[4..]);
                match (vector, wave) {
                    (Ok(v), Some(wave)) if v.iter().all(|n| n.is_finite()) => {
                        let moving = MoveDeform { vector: [v[0], v[1], v[2]], wave };
                        push_deform(shader, VertexDeform::Move(moving), args);
                    }
                    _ => shader.unsupported.push(format!("deformvertexes move {}", args[1..].join(" "))),
                }
            } else {
                shader.unsupported.push(format!("deformvertexes move {}", args[1..].join(" ")));
            }
        }
        "deformvertexes" | "deform" if first == "autosprite" && args.len() == 1 => {
            shader.auto_sprite = true;
        }
        "deformvertexes" | "deform" if first == "autosprite2" && args.len() == 1 => {
            shader.auto_sprite2 = true;
        }
        "deformvertexes" | "deform" => shader.unsupported.push(format!("deformvertexes {}", args.join(" "))),
        _ => (),
    }
    Ok(())
}

/// Formats one tokenized shader definition in the conventional id Tech 3
/// brace/stage layout. Tokenization already strips comments, so this deliberately
/// represents the authored directives rather than pretending to be byte-for-byte
/// source text.
fn format_definition_tokens(tokens: &[String]) -> String {
    fn push_line(out: &mut String, indent: usize, words: &mut Vec<String>) {
        if words.is_empty() {
            return;
        }
        out.push_str(&"    ".repeat(indent));
        for (index, word) in words.drain(..).enumerate() {
            if index != 0 {
                out.push(' ');
            }
            if word.chars().any(char::is_whitespace) {
                out.push('"');
                out.push_str(&word);
                out.push('"');
            } else {
                out.push_str(&word);
            }
        }
        out.push('\n');
    }

    let mut out = String::new();
    let mut words = Vec::new();
    let mut indent = 0usize;
    for token in tokens {
        match token.as_str() {
            "\n" => push_line(&mut out, indent, &mut words),
            "{" => {
                push_line(&mut out, indent, &mut words);
                out.push_str(&"    ".repeat(indent));
                out.push_str("{\n");
                indent += 1;
            }
            "}" => {
                push_line(&mut out, indent, &mut words);
                indent = indent.saturating_sub(1);
                out.push_str(&"    ".repeat(indent));
                out.push_str("}\n");
            }
            _ => words.push(token.clone()),
        }
    }
    push_line(&mut out, indent, &mut words);
    out.trim_end().to_owned()
}

fn tokenize(text: &str) -> Result<Vec<String>, String> {
    if text.len() > 8 * 1024 * 1024 {
        return Err("shader text exceeds limit".into());
    }
    let bytes = text.as_bytes();
    let mut result = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                result.push("\n".into());
                i += 1;
            }
            b if b.is_ascii_whitespace() => i += 1,
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && &bytes[i..i + 2] != b"*/" {
                    if bytes[i] == b'\n' {
                        result.push("\n".into());
                    }
                    i += 1;
                }
                if i + 1 >= bytes.len() {
                    return Err("unterminated shader comment".into());
                }
                i += 2;
            }
            b'{' | b'}' => {
                result.push(char::from(bytes[i]).to_string());
                i += 1;
            }
            b'"' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += 1;
                }
                if i == bytes.len() {
                    return Err("unterminated shader string".into());
                }
                result.push(String::from_utf8_lossy(&bytes[start..i]).into_owned());
                i += 1;
            }
            _ => {
                let start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !b"{}".contains(&bytes[i])
                {
                    i += 1;
                }
                result.push(String::from_utf8_lossy(&bytes[start..i]).into_owned());
            }
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_general_texture_coordinate_pipeline() {
        let shaders = parse("textures/test/tcmods {\n{\nmap textures/x\ntcGen vector ( 1 0 0 ) ( 0 1 0 )\ntcMod scale 2 3\ntcMod scroll .1 .2\ntcMod rotate 45\n}\n}\n").unwrap();
        let stage = shaders["textures/test/tcmods"].primary().unwrap();
        assert!(matches!(stage.tc_gen, TcGen::Vector(_, _)));
        assert_eq!(stage.tc_mods.len(), 3);
    }

    #[test]
    fn parses_move_deform_and_bounds_in_render_coordinates() {
        let scripts = parse("textures/mover {\ndeformVertexes move 10 20 30 sin 0.5 0.25 0 1\n}\n").unwrap();
        let shader = &scripts["textures/mover"];
        assert!(shader.unsupported.is_empty());
        let Some(VertexDeform::Move(mover)) = shader.deforms.iter().next() else { panic!("move") };
        assert_eq!(mover.vector, [10.0, 20.0, 30.0]);
        assert_eq!(mover.wave.func, WaveFunc::Sin);
        assert_eq!(mover.wave.frequency, 1.0);
        let (lower, upper) = mover.bounds();
        assert_eq!(lower, [2.5, 7.5, -15.0]);
        assert_eq!(upper, [7.5, 22.5, -5.0]);
        assert_eq!(shader.deforms.bounds(), (lower, upper));
        assert!(shader.deforms.translates());
    }

    #[test]
    fn keeps_deformations_in_authored_order_and_drops_inert_ones() {
        let scripts = parse("textures/jello {\ndeformVertexes normal 0.1 1.85\ndeformVertexes move 0 0 0 sin 0 1 0 1\ndeformVertexes wave 128 sin 0.1 -0.2 0.1 2\n}\n").unwrap();
        let shader = &scripts["textures/jello"];
        assert!(shader.unsupported.is_empty());
        let deforms: Vec<_> = shader.deforms.iter().collect();
        assert!(matches!(deforms[..], [VertexDeform::Normal { amplitude: 0.1, frequency: 1.85 }, VertexDeform::Wave(_)]));
        assert!(!shader.deforms.translates());
        assert!((shader.deforms.radius() - 0.3).abs() < 1.0e-6);
        let ops = shader.deforms.gpu_ops();
        assert_eq!(ops[0], [0.1, 1.85, 0.0, 2.0]);
        assert_eq!(ops[2], [1.0 / 128.0, 0.0, 0.0, 1.0]);
        assert_eq!(ops[3], [0.1, -0.2, 0.1, 2.0]);
        assert_eq!(ops[4], [0.0; 4]);
    }

    #[test]
    fn deform_ops_encode_bulge_and_a_wave_that_does_not_run() {
        let scripts = parse("a {\ndeformVertexes bulge 0 2 0\ndeformVertexes bulge 3 4 5\ndeformVertexes wave 100 square 1 2 0 0\n}\n").unwrap();
        let ops = scripts["a"].deforms.gpu_ops();
        assert_eq!((ops[0], ops[1]), ([0.0, 0.0, 0.0, 1.0], [2.0, 0.0, 0.0, 0.0]));
        let turn = std::f32::consts::TAU;
        assert_eq!((ops[2], ops[3]), ([0.0, 3.0 / turn, 0.0, 1.0], [0.0, 4.0, 0.0, 5.0 / turn]));
        assert_eq!(ops[4], [0.0, 0.0, 0.0, 17.0]);
    }

    #[test]
    fn reports_deformations_past_the_limit() {
        let step = "deformVertexes move 1 0 0 sin 0 1 0 1\n";
        let scripts = parse(&format!("textures/mover {{\n{}}}\n", step.repeat(4))).unwrap();
        let shader = &scripts["textures/mover"];
        assert_eq!(shader.deforms.iter().count(), VertexDeforms::MAX);
        assert_eq!(shader.unsupported.len(), 1);
    }

    #[test]
    fn parses_deform_vertexes_bulge() {
        let shaders = parse(
            "gfx/misc/electric {\nqer_editorimage gfx/misc/lightning3\ncull twosided\ndeformvertexes bulge 0 2 0\n{\nmap gfx/misc/lightning3\nblendFunc GL_ONE GL_ONE\n}\n}\n",
        )
        .unwrap();
        let bulge = shaders["gfx/misc/electric"].bulge.unwrap();
        assert_eq!(bulge, Bulge { width: 0.0, height: 2.0, speed: 0.0 });
        assert!(bulge.is_static());
        assert!(shaders["gfx/misc/electric"].unsupported.is_empty());
    }

    #[test]
    fn non_static_bulge_is_not_static() {
        let shaders = parse("textures/test/bulge {\ndeformvertexes bulge 100 4 2\n}\n").unwrap();
        let bulge = shaders["textures/test/bulge"].bulge.unwrap();
        assert!(!bulge.is_static());
    }

    #[test]
    fn parses_deform_vertexes_wave() {
        let shaders = parse(
            "powerups/ysalimarishell {\ndeformvertexes wave 100 sin 0 1 0 1\n{\nmap gfx/mp/ysalshell\nblendFunc GL_ONE GL_ONE\n}\n}\n",
        )
        .unwrap();
        let wave = shaders["powerups/ysalimarishell"].vertex_wave.unwrap();
        assert_eq!(wave.div, 100.0);
        assert_eq!(wave.wave, Wave { func: WaveFunc::Sin, base: 0.0, amplitude: 1.0, phase: 0.0, frequency: 1.0 });
        assert!(shaders["powerups/ysalimarishell"].unsupported.is_empty());
    }

    #[test]
    fn taystjk_vertex_alpha_default_preserves_explicit_alpha() {
        let definitions = parse(concat!(
            "textures/test/implicit {\n{\nmap textures/a\nrgbGen vertex\n}\n}\n",
            "textures/test/before {\n{\nmap textures/a\nalphaGen identity\nrgbGen vertex\n}\n}\n",
            "textures/test/after {\n{\nmap textures/a\nrgbGen vertex\nalphaGen identity\n}\n}\n",
        )).unwrap();
        assert_eq!(definitions["textures/test/implicit"].stages[0].alpha_gen, AlphaGen::Vertex);
        assert_eq!(definitions["textures/test/before"].stages[0].alpha_gen, AlphaGen::Identity);
        assert_eq!(definitions["textures/test/after"].stages[0].alpha_gen, AlphaGen::Identity);
    }

    #[test]
    fn taystjk_default_rgb_from_blend_source() {
        let definitions = parse(concat!(
            "textures/test/add {\n{\nmap textures/a\nblendFunc GL_ONE GL_ONE\n}\n}\n",
            "textures/test/alpha {\n{\nmap textures/a\nblendFunc blend\n}\n}\n",
            "textures/test/filter {\n{\nmap textures/a\nblendFunc filter\n}\n}\n",
            "textures/test/explicit {\n{\nmap textures/a\nblendFunc add\nrgbGen identity\n}\n}\n",
        )).unwrap();
        assert_eq!(definitions["textures/test/add"].stages[0].rgb_gen, RgbGen::IdentityLighting);
        assert_eq!(definitions["textures/test/alpha"].stages[0].rgb_gen, RgbGen::IdentityLighting);
        assert_eq!(definitions["textures/test/filter"].stages[0].rgb_gen, RgbGen::Identity);
        assert_eq!(definitions["textures/test/explicit"].stages[0].rgb_gen, RgbGen::Identity);
    }

    #[test]
    fn taystjk_depthfunc_disable_is_render_state() {
        let shaders = parse("textures/test/overlay {\n{\nmap textures/a\ndepthFunc disable\n}\n}\n").unwrap();
        assert!(shaders["textures/test/overlay"].stages[0].depth_test_disabled);
        assert!(!shaders["textures/test/overlay"].stages[0].depth_equal);
    }

    #[test]
    fn parses_autosprite2_deform() {
        let shaders = parse("textures/test/tree {\ndeformVertexes autoSprite2\n}\n").unwrap();
        assert!(shaders["textures/test/tree"].auto_sprite2);
        assert!(shaders["textures/test/tree"].unsupported.is_empty());
    }

    #[test]
    fn parses_autosprite_deform() {
        let shaders = parse("textures/test/flare {\ndeformVertexes autoSprite\n}\n").unwrap();
        assert!(shaders["textures/test/flare"].auto_sprite);
        assert!(!shaders["textures/test/flare"].auto_sprite2);
        assert!(shaders["textures/test/flare"].unsupported.is_empty());
    }

    #[test]
    fn unrecognized_deform_is_recorded_unsupported() {
        let shaders = parse("textures/test/wave {\ndeformvertexes text0\n}\n").unwrap();
        assert_eq!(shaders["textures/test/wave"].unsupported, ["deformvertexes text0"]);
    }

    #[test]
    fn parses_map_fog_parameters_as_depth_to_opaque() {
        let shaders = parse("textures/test/fog {\nfogparms ( .2 .3 .4 ) 640\n}\n").unwrap();
        let fog = shaders["textures/test/fog"].fogparms.unwrap();
        assert_eq!(fog.color, [0.2, 0.3, 0.4]);
        assert_eq!(fog.depth_for_opaque, 640.0);
    }

    #[test]
    fn parses_q3map_nofog_metadata() {
        let shaders = parse(
            "textures/test/nofog\n{\n q3map_nofog\n { map textures/test/base }\n}\n",
        )
        .unwrap();
        assert!(shaders["textures/test/nofog"].no_fog);
    }

    #[test]
    fn glass_material_survives_shader_parsing() {
        let shaders = parse("textures/common/env_glass {\nqer_editorimage textures/common/etest4\nqer_trans 0.6\nsurfaceparm nonopaque\nsurfaceparm forcefield\nsurfaceparm trans\nq3map_material Glass\nsurfaceparm nolightmap\n{\nmap textures/common/etest4\nblendFunc GL_ONE GL_ONE\ntcGen environment\n}\n}").unwrap();
        let glass = &shaders["textures/common/env_glass"];
        assert!(glass.is_glass());
        assert!(glass.translucent);
        assert_eq!(glass.stages.len(), 1);
        assert_eq!(glass.stages[0].tc_gen, TcGen::Environment);
        assert_eq!(glass.material_name.as_deref(), Some("glass"));
    }

    #[test]
    fn shader_numbers_read_like_atof() {
        assert_eq!(numbers(&["0.01ce".to_owned()]).unwrap(), [0.01]);
        assert_eq!(numbers(&["-0.5".to_owned(), "1E".to_owned()]).unwrap(), [-0.5, 1.0]);
        assert!(numbers(&["sin".to_owned()]).is_err());
        assert!(numbers(&["-".to_owned()]).is_err());
    }

    #[test]
    fn parses_rgb_and_alpha_wave_generation() {
        let shaders = parse(
            "textures/test/caustics {
             {
             map textures/test/water.tga
             blendFunc GL_SRC_ALPHA GL_ONE
             alphaGen wave triangle 0.5 0.25 0.1 2
             rgbGen wave sin 0.2 0.03 0.5 0.04
             }
             {
             map textures/test/water.tga
             rgbGen wave bogus 1 2 3 4
             }
             }
",
        )
        .unwrap();
        let stages = &shaders["textures/test/caustics"].stages;
        assert_eq!(
            stages[0].rgb_gen,
            RgbGen::Wave(Wave {
                func: WaveFunc::Sin,
                base: 0.2,
                amplitude: 0.03,
                phase: 0.5,
                frequency: 0.04,
            })
        );
        assert_eq!(
            stages[0].alpha_gen,
            AlphaGen::Wave(Wave {
                func: WaveFunc::Triangle,
                base: 0.5,
                amplitude: 0.25,
                phase: 0.1,
                frequency: 2.0,
            })
        );
        assert!(stages[0].unsupported.is_empty());
        // An unknown waveform stays flagged instead of silently becoming identity.
        assert_eq!(stages[1].rgb_gen, RgbGen::Identity);
        assert_eq!(stages[1].unsupported.len(), 1);
    }

    #[test]
    fn parses_sky_cloud_height() {
        let shaders = parse(
            "textures/test/sky {\n\
             skyparms textures/skies/env/sky 2048 -\n\
             {\n\
             map textures/test/clouds.tga\n\
             tcMod transform 0.25 0 0 0.25 0.1 0.2\n\
             }\n\
             }\n\
             textures/test/sky_default {\n\
             skyparms - 0 -\n\
             }\n\
             textures/test/sky_no_height {\n\
             skyparms textures/skies/env/sky\n\
             }\n",
        )
        .unwrap();
        let sky = &shaders["textures/test/sky"];
        assert!(sky.sky);
        assert_eq!(sky.sky_box.as_deref(), Some("textures/skies/env/sky"));
        assert_eq!(sky.sky_cloud_height, 2048.0);
        assert_eq!(sky.stages.len(), 1);
        assert_eq!(
            sky.stages[0].tc_mods,
            vec![TcMod::Transform([0.25, 0.0, 0.0, 0.25, 0.1, 0.2])]
        );
        let defaulted = &shaders["textures/test/sky_default"];
        assert!(defaulted.sky_box.is_none());
        assert_eq!(defaulted.sky_cloud_height, 512.0);
        assert_eq!(shaders["textures/test/sky_no_height"].sky_cloud_height, 0.0);
    }

    #[test]
    fn parses_q3map_surface_light_metadata() {
        let shaders = parse(
            "textures/test/lamp {\n\
             q3map_lightimage textures/test/lamp_glow.tga\n\
             q3map_surfacelight 850\n\
             q3map_lightsubdivide 96\n\
             { map textures/test/lamp.tga }\n\
             }\n",
        )
        .unwrap();
        let shader = &shaders["textures/test/lamp"];
        assert_eq!(shader.surface_light, 850.0);
        assert_eq!(
            shader.light_image.as_deref(),
            Some("textures/test/lamp_glow.tga")
        );
        assert_eq!(shader.light_subdivide, Some(96.0));
    }

    #[test]
    fn parses_jka_collision_surfaceparm_masks() {
        let shaders = parse(
            "textures/test/playerclip_custom {\n\
             surfaceparm playerclip\n\
             surfaceparm inside\n\
             surfaceparm slick\n\
             surfaceparm metalsteps\n\
             surfaceparm forcesight\n\
             }\n\
             textures/test/water_custom {\n\
             surfaceparm water\n\
             surfaceparm nonopaque\n\
             }\n",
        )
        .unwrap();

        let clip = &shaders["textures/test/playerclip_custom"];
        assert_eq!(clip.collision_contents_add & 0x1000_0010, 0x1000_0010);
        assert_eq!(clip.collision_contents_clear & 0x0000_8001, 0x0000_8001);
        assert_eq!(clip.collision_surface_flags_add & 0x0200_c000, 0x0200_c000);

        let water = &shaders["textures/test/water_custom"];
        assert_eq!(water.collision_contents_add & 0x0000_0004, 0x0000_0004);
        assert_eq!(water.collision_contents_clear & 0x0000_8001, 0x0000_8001);
    }

    #[test]
    fn parses_authored_portal_and_sort_portal() {
        let shaders = parse(
            "textures/test/mirror_a {\nportal\n{ map textures/test/mirror }\n}\n\
             textures/test/mirror_b {\nsort portal\n{ map textures/test/mirror }\n}\n",
        )
        .unwrap();
        assert!(shaders["textures/test/mirror_a"].portal);
        assert!(shaders["textures/test/mirror_b"].portal);
        // Both forms sort at SS_PORTAL, before opaque surfaces.
        assert_eq!(shaders["textures/test/mirror_a"].sort, Some(1.0));
        assert_eq!(shaders["textures/test/mirror_b"].sort, Some(1.0));
    }

    #[test]
    fn parses_jka_sun_and_q3map_sunext() {
        let shaders = parse(
            "textures/skies/test {\n\
             sun 255 128 64 250 90 45\n\
             q3map_sunExt 1 1 1 100 180 30 2 16\n\
             surfaceparm sky\n\
             }\n",
        )
        .unwrap();
        let shader = &shaders["textures/skies/test"];
        assert_eq!(shader.suns.len(), 2);
        assert_eq!(shader.suns[0].intensity, 250.0);
        assert_eq!(shader.suns[0].azimuth, 90.0);
        assert_eq!(shader.suns[0].elevation, 45.0);
        assert_eq!(shader.suns[1].deviance, 2.0);
        assert_eq!(shader.suns[1].samples, 16);
        let color = shader.suns[0].color;
        let length = (color[0] * color[0] + color[1] * color[1] + color[2] * color[2]).sqrt();
        assert!((length - 1.0).abs() < 1e-5);
    }
    #[test]
    fn parses_rend2_material_companions() {
        let shaders = parse(
            "textures/test/pbr {\n{\nmap textures/test/wall\nnormalHeightMap textures/test/wall_nh\nrmoMap textures/test/wall_rmo\nparallaxDepth 0.02\n}\n}\n",
        )
        .unwrap();
        let stage = shaders["textures/test/pbr"].primary().unwrap();
        assert_eq!(
            stage.normal_height_map.as_deref(),
            Some("textures/test/wall_nh")
        );
        assert_eq!(stage.rmo_map.as_deref(), Some("textures/test/wall_rmo"));
        assert_eq!(stage.parallax_depth, Some(0.02));
    }
    #[test]
    fn parses_rend2_material_controls() {
        let shaders = parse(
            "textures/test/pbr_controls {\n{\nmap textures/test/wall\nnormalScale 1.5 0.75 0.03\nrmosMap textures/test/wall_rmos\ngloss 0.8\nspecularScale 0.12 0.34 0.56 0.9\nparallaxDepth 0.02\n}\n}\n",
        )
        .unwrap();
        let stage = shaders["textures/test/pbr_controls"].primary().unwrap();
        assert_eq!(stage.normal_scale, Some([1.5, 0.75]));
        assert_eq!(stage.rmo_map.as_deref(), Some("textures/test/wall_rmos"));
        assert!(stage.rmo_specular_alpha);
        assert_eq!(stage.specular_reflectance, Some([0.12, 0.34, 0.56]));
        assert!((stage.roughness.unwrap() - 0.1).abs() < 1e-6);
        // Explicit parallaxDepth appears later and therefore wins over normalScale.z.
        assert_eq!(stage.parallax_depth, Some(0.02));
    }

    #[test]
    fn clamp_anim_map_keeps_its_frames_and_clamping() {
        let shaders = parse(
            "textures/test/anim {
{
clampanimmap 2 textures/test/a1 textures/test/a2
}
}
",
        )
        .unwrap();
        let stage = &shaders["textures/test/anim"].stages[0];
        assert_eq!(stage.image, "textures/test/a1");
        assert!(stage.clamp);
        let animation = stage.animation.as_ref().unwrap();
        assert_eq!(animation.fps, 2.0);
        assert_eq!(animation.frames, ["textures/test/a1", "textures/test/a2"]);
        assert!(!animation.one_shot);
    }

    #[test]
    fn anim_map_and_one_shot_parse_all_frames() {
        let shaders = parse("textures/test/coin { { animMap 10 a b c d } }\ntextures/test/once { { oneshotAnimMap 3 a b c } }").unwrap();
        let looping = shaders["textures/test/coin"].stages[0].animation.as_ref().unwrap();
        assert_eq!(looping.fps, 10.0);
        assert_eq!(looping.frames, ["a", "b", "c", "d"]);
        assert!(!looping.one_shot);
        assert!(shaders["textures/test/once"].stages[0].animation.as_ref().unwrap().one_shot);
    }

    #[test]
    fn video_map_marks_its_stages_as_video() {
        let shaders = parse(
            "textures/DF2_lvl1/MC
{
	qer_editorimage	textures/DF2_lvl1/MC
	q3map_nolightmap
	{
		videoMap textures/DF2_lvl1/MC
	}
	{
		videoMap textures/DF2_lvl1/MC
		alphagen const 0.25
		blendFunc GL_SRC_ALPHA GL_ONE
		glow
	}
}
",
        )
        .unwrap();
        let stages = &shaders["textures/df2_lvl1/mc"].stages;
        assert_eq!(stages.len(), 2);
        for stage in stages {
            assert!(stage.video);
            assert_eq!(stage.image, "textures/df2_lvl1/mc");
            assert!(stage.unsupported.is_empty());
        }
        assert!(stages[1].glow);
    }

    #[test]
    fn parses_jka_saber_glow_stage() {
        let shaders = parse(
            "gfx/effects/sabers/red_glow {\ncull twosided\n{\nmap gfx/effects/sabers/red_glow2\nblendFunc GL_ONE GL_ONE\nglow\nrgbGen vertex\n}\n}\n",
        )
        .unwrap();
        let shader = &shaders["gfx/effects/sabers/red_glow"];
        let stage = shader.primary().unwrap();
        assert_eq!(shader.cull, "twosided");
        assert_eq!(stage.image, "gfx/effects/sabers/red_glow2");
        assert_eq!(stage.blend, "gl_one gl_one");
        assert!(stage.glow);
        assert_eq!(stage.rgb_gen, RgbGen::Vertex);
        assert!(stage.unsupported.is_empty());
    }

    #[test]
    fn parses_jka_surface_sprite_metadata() {
        let shaders = parse(
            "textures/test/grass {\n{\nmap textures/test/ground\n}\n{\nmap gfx/sprites/y_grass_tall\nsurfaceSprites vertical 32 36 42 500\nssFadeMax 1500\nssFadeScale 1\nssVariance 1 2\nssWind 0.5\nalphaFunc GE192\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\ndepthWrite\nrgbGen vertex\n}\n}\n",
        )
        .unwrap();
        let stage = &shaders["textures/test/grass"].stages[1];
        let sprite = stage.surface_sprite.expect("surface sprite");
        assert_eq!(sprite.kind, SurfaceSpriteType::Vertical);
        assert_eq!(sprite.width, 32.0);
        assert_eq!(sprite.height, 36.0);
        assert_eq!(sprite.density, 42.0);
        assert_eq!(sprite.fade_dist, 500.0);
        assert_eq!(sprite.fade_max, 1500.0);
        assert_eq!(sprite.fade_scale, 1.0);
        assert_eq!(sprite.variance, [1.0, 2.0]);
        assert_eq!(sprite.wind, 0.5);
        assert_eq!(sprite.wind_idle, 0.5); // TaystJK ssWind default
    }

    #[test]
    fn chocobo_swampsprite_keeps_both_stages_and_native_sprites() {
        // The map's authored `ssWind 0.3s` must be parsed like TaystJK's atof.
        let src = r#"
textures/test/before { { map textures/test/a } }
textures/chocobo_v3/chocobov3_swampsprite
{
    qer_trans 0.5
    qer_editorimage textures/chocobo_v3/chocobov3_swampsprite
    surfaceparm nomarks
    surfaceparm trans
    surfaceparm nonsolid
    q3map_material ShortGrass
    q3map_nolightmap
    polygonOffset
    {
        map textures/chocobo_v3/chocobov3_void
        blendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA
        alphaFunc LT128
    }
    {
        map textures/chocobo_v3/chocobov3_swampgrass
        surfaceSprites vertical 32 40 65 600
        ssFademax 8000
        ssFadescale 1
        ssVariance 1 2
        ssWind 0.3s
        alphaFunc GE128
        blendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA
        depthWrite
        rgbGen vertex
    }
}
textures/test/after { { map textures/test/b } }
"#;
        let (shaders, warnings) = parse_recovering(src).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(shaders.contains_key("textures/test/before"));
        assert!(shaders.contains_key("textures/test/after"));
        let material = &shaders["textures/chocobo_v3/chocobov3_swampsprite"];
        assert!(material.polygon_offset);
        assert_eq!(material.stages.len(), 2);
        assert_eq!(material.stages[0].image, "textures/chocobo_v3/chocobov3_void");
        assert_eq!(material.stages[0].alpha_test, "lt128");
        assert_eq!(material.stages[1].image, "textures/chocobo_v3/chocobov3_swampgrass");
        assert_eq!(material.stages[1].alpha_test, "ge128");
        assert!(material.stages[1].depth_write);
        assert_eq!(material.stages[1].rgb_gen, RgbGen::Vertex);
        let sprite = material.stages[1].surface_sprite.expect("native grass emitter");
        assert_eq!(sprite.kind, SurfaceSpriteType::Vertical);
        assert_eq!((sprite.width, sprite.height, sprite.density), (32.0, 40.0, 65.0));
        assert_eq!((sprite.fade_dist, sprite.fade_max, sprite.fade_scale), (600.0, 8000.0, 1.0));
        assert_eq!(sprite.variance, [1.0, 2.0]);
        assert_eq!((sprite.wind, sprite.wind_idle), (0.3, 0.3));
    }

    #[test]
    fn surface_sprite_numbers_use_taystjk_numeric_prefixes() {
        let value = |v: &str| surface_sprite_value(&[v.to_owned()], "ssWind");
        assert_eq!(value("0.3s"), Ok(0.3));
        assert_eq!(value("-.5seconds"), Ok(-0.5));
        assert_eq!(value("1E"), Ok(1.0));
        assert!(value("not-a-number").is_err());
        assert!(value(".").is_err());

        let shaders = parse("textures/test/wind {\n{\nsurfaceSprites vertical 32 40 65 600\nssWindIdle 0.6\nssWind 0.3\n}\n}\n").unwrap();
        let sprite = shaders["textures/test/wind"].stages[0].surface_sprite.unwrap();
        assert_eq!((sprite.wind, sprite.wind_idle), (0.3, 0.6));
    }

    #[test]
    fn parses_jka_effect_surface_sprite_controls() {
        let shaders = parse(
            "textures/test/rain {\n{\nclampmap textures/test/splash\nsurfaceSprites effect 1.5 1.5 64 512\nssVariance 1 0.75\nssFXDuration 135\nssFXGrow 6 6\nssFXAlphaRange 0.30 0\nssFadeMax 768\nssFadeScale 0.5\nblendFunc GL_ONE GL_ONE\n}\n}\n",
        )
        .unwrap();
        let stage = shaders["textures/test/rain"].primary().unwrap();
        let sprite = stage.surface_sprite.expect("effect surface sprite");
        assert_eq!(sprite.kind, SurfaceSpriteType::Effect);
        assert_eq!(sprite.fx_duration, 135.0);
        assert_eq!(sprite.fx_grow, [6.0, 6.0]);
        assert_eq!(sprite.fx_alpha_start, 0.30);
        assert_eq!(sprite.fx_alpha_end, 0.0);
        assert_eq!(sprite.fade_max, 768.0);
        assert_eq!(sprite.fade_scale, 0.5);
        assert!(stage.unsupported.is_empty());
    }

    #[test]
    fn parses_vertex_rgb_and_alpha_generation_independently() {
        let shaders = parse(
            "textures/test/blend {\n{\nmap textures/test/a\nrgbGen exactVertex\nalphaGen vertex\n}\n{\nmap textures/test/b\nrgbGen vertex\nalphaGen oneMinusVertex\n}\n}\n",
        )
        .unwrap();
        let stages = &shaders["textures/test/blend"].stages;
        assert_eq!(stages[0].rgb_gen, RgbGen::ExactVertex);
        assert_eq!(stages[0].alpha_gen, AlphaGen::Vertex);
        assert_eq!(stages[1].rgb_gen, RgbGen::Vertex);
        assert_eq!(stages[1].alpha_gen, AlphaGen::OneMinusVertex);
        assert!(stages[0].unsupported.is_empty());
        assert!(stages[1].unsupported.is_empty());
    }

    #[test]
    fn parses_rend2_vertex_lit_rgb_generation() {
        let shaders = parse(
            "textures/test/rend2 {\n{\nmap textures/test/a\nrgbGen vertexLit\n}\n{\nmap textures/test/b\nrgbGen exactVertexLit\n}\n}\n",
        )
        .unwrap();
        let stages = &shaders["textures/test/rend2"].stages;
        assert_eq!(stages[0].rgb_gen, RgbGen::Vertex);
        assert_eq!(stages[1].rgb_gen, RgbGen::ExactVertex);
        assert!(stages[0].unsupported.is_empty());
        assert!(stages[1].unsupported.is_empty());
    }

    #[test]
    fn parses_entity_tinted_player_stage() {
        let shaders = parse(
            "models/players/test/torso {
{
map models/players/test/torso
blendFunc GL_ONE GL_ZERO
rgbGen lightingDiffuseEntity
}
{
map models/players/test/torso
blendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA
detail
rgbGen lightingDiffuse
}
}
",
        )
        .unwrap();
        let stages = &shaders["models/players/test/torso"].stages;
        assert!(stages[0].entity_rgb);
        assert!(!stages[1].entity_rgb);
        assert!(stages[1].detail);
        assert!(stages[0].unsupported.is_empty());
        assert_eq!(stages[0].rgb_gen, RgbGen::LightingDiffuseEntity);
        assert_eq!(stages[1].rgb_gen, RgbGen::LightingDiffuse);
    }

    #[test]
    fn parses_trickarena_glass_and_identity_lighting_distinctly() {
        let shaders = parse(
            "textures/trickarena/glass_cpm {\nq3map_nolightmap\ncull twosided\n{\nmap textures/trickarena/newglass\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\nrgbGen lightingDiffuse\n}\n{\nmap textures/trickarena/glass_reflect_cpm\nblendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA\ndetail\nalphaGen const 0.05\ntcGen environment\ntcMod scale 1.5 1.5\n}\n}\ntextures/test/idlight {\n{\nmap $whiteimage\nrgbGen identityLighting\n}\n}",
        ).unwrap();
        let stages = &shaders["textures/trickarena/glass_cpm"].stages;
        assert_eq!(stages.len(), 2);
        assert_eq!(stages[0].rgb_gen, RgbGen::LightingDiffuse);
        assert_eq!(stages[0].alpha_gen, AlphaGen::Identity);
        // An unspecified rgbGen with source SRC_ALPHA defaults to identityLighting.
        assert_eq!(stages[1].rgb_gen, RgbGen::IdentityLighting);
        assert_eq!(stages[1].alpha_gen, AlphaGen::Const);
        assert_eq!(stages[1].alpha, Some(0.05));
        assert_eq!(stages[1].tc_gen, TcGen::Environment);
        assert!(stages.iter().all(|stage| stage.unsupported.is_empty()));
        assert_eq!(shaders["textures/test/idlight"].stages[0].rgb_gen, RgbGen::IdentityLighting);
    }

    #[test]
    fn find_shader_strips_the_skin_extension() {
        let shaders = parse("models/players/test/torso_04_clothes {
{
map models/players/test/torso_04
}
}
").unwrap();
        for name in [
            "models/players/test/torso_04_clothes",
            "models/players/test/torso_04_clothes.tga",
            "Models\\Players\\Test\\Torso_04_Clothes.TGA",
        ] {
            assert!(find_shader(&shaders, name).is_some(), "{name}");
        }
        assert!(find_shader(&shaders, "models/players/test/other.tga").is_none());
        assert!(find_shader(&shaders, "models/players.dir/test").is_none());
    }

    #[test]
    fn retains_canonical_shader_definition_text_for_trace() {
        let shaders = parse(
            "textures/byss/byss_basic1_piller_light\n{\n    {\n        map $lightmap\n    }\n    {\n        map textures/byss/byss_basic1_piller_light\n        blendFunc GL_DST_COLOR GL_ZERO\n    }\n    {\n        map textures/byss/byss_piller_glow\n        blendFunc GL_ONE GL_ONE\n        glow\n    }\n}\n",
        )
        .unwrap();
        assert_eq!(
            shaders["textures/byss/byss_basic1_piller_light"]
                .definition_text
                .as_deref(),
            Some(
                "textures/byss/byss_basic1_piller_light\n{\n    {\n        map $lightmap\n    }\n    {\n        map textures/byss/byss_basic1_piller_light\n        blendFunc GL_DST_COLOR GL_ZERO\n    }\n    {\n        map textures/byss/byss_piller_glow\n        blendFunc GL_ONE GL_ONE\n        glow\n    }\n}"
            )
        );
    }

    #[test]
    fn parses_additive_and_numeric_sort_with_taystjk_order() {
        let shaders = parse("textures/test/water {\nsort additive\n{\nmap textures/test/water\nblendFunc GL_SRC_ALPHA GL_ONE\n}\n}\ntextures/test/other {\nsort 9.5\n{\nmap $whiteimage\n}\n}").unwrap();
        let water = &shaders["textures/test/water"];
        assert_eq!(water.sort, Some(15.0));
        assert!(water.unsupported.is_empty());
        assert_eq!(shaders["textures/test/other"].sort, Some(9.5));
    }

    #[test]
    fn world_flare_alpha_portal_keeps_authored_stage_and_radius() {
        let shaders = parse("textures/test/flare {\n {\n map textures/test/flare\n alphaGen portal 72\n blendFunc GL_SRC_ALPHA GL_ONE\n }\n }\n").unwrap();
        let shader = &shaders["textures/test/flare"];
        assert_eq!(shader.portal_range, Some(72.0));
        assert!(shader.stages[0].alpha_portal);
        assert!(shader.stages[0].unsupported.is_empty());
        let fallback = parse("textures/test/flare {\n { alphaGen portal\n }\n }\n");
        // The basic marker remains a valid parsed directive with fallback range.
        assert!(fallback.is_ok());
    }

    #[test]
    fn community_section_banners_do_not_hide_authored_grates() {
        let src = r#"
###################
////// Skies //////
###################
textures/skies/chocoboranchv3
{
    surfaceparm sky
}
##########################
////// Transparency //////
##########################
textures/chocobo_v3/chocobov3_grate2
{
    cull twosided
    {
        map textures/imperial/grate02
        alphaFunc GE128
        blendFunc GL_SRC_ALPHA GL_ONE_MINUS_SRC_ALPHA
        depthWrite
    }
    {
        map $lightmap
        rgbGen identity
        blendFunc GL_DST_COLOR GL_ZERO
        depthFunc equal
    }
}
"#;
        let strict = parse(src).unwrap();
        let grate = &strict["textures/chocobo_v3/chocobov3_grate2"];
        assert_eq!(grate.stages.len(), 2);
        assert_eq!(grate.stages[0].image, "textures/imperial/grate02");
        assert_eq!(grate.stages[0].alpha_test, "ge128");
        assert_eq!(grate.stages[1].image, "$lightmap");
        let (recovered, warnings) = parse_recovering(src).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(recovered.len(), strict.len());
    }

    #[test]
    fn malformed_definition_does_not_erase_its_neighbors() {
        let src = r#"
textures/test/before { { map textures/test/a } }
textures/test/bad { { tcMod scale sin 2 } }
textures/test/after { { map textures/test/b } }
"#;
        assert!(parse(src).is_err());
        let (shaders, warnings) = parse_recovering(src).unwrap();
        assert!(shaders.contains_key("textures/test/before"));
        assert!(!shaders.contains_key("textures/test/bad"));
        assert!(shaders.contains_key("textures/test/after"));
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("textures/test/bad"));
    }

    #[test]
    fn malformed_top_level_name_does_not_hide_next_definition() {
        let src = "not_a_shader\ntextures/test/recovered { { map textures/test/a } }\n";
        let (shaders, warnings) = parse_recovering(src).unwrap();
        assert!(shaders.contains_key("textures/test/recovered"));
        assert_eq!(warnings.len(), 1);
    }

}

#[cfg(test)]
mod additional_shader_compatibility_tests {
    use super::*;

    #[test]
    fn clamp_time_follows_the_remap_clock_and_zero_disables_it() {
        assert_eq!(shader_time(10.0, 9.0, Some(2.0)), 1.0);
        assert_eq!(shader_time(10.0, 3.0, Some(2.0)), 2.0);
        assert_eq!(shader_time(1.0, 3.0, Some(2.0)), -2.0);
        assert_eq!(shader_time(10.0, 3.0, Some(0.0)), 7.0);
        assert_eq!(shader_time(10.0, 3.0, None), 7.0);
        let shaders = parse("test {\nclampTime 0\n}\n").unwrap();
        assert_eq!(shaders["test"].clamp_time, None);
    }

    #[test]
    fn parses_stretch_wave_with_authored_phase() {
        let shaders = parse("textures/test/stretcher {\n{\nmap textures/test/a\ntcMod stretch sin 1 0.5 0.25 2\n}\n}\n").unwrap();
        let stage = shaders["textures/test/stretcher"].primary().unwrap();
        assert!(stage.unsupported.is_empty());
        assert_eq!(stage.tc_mods, vec![TcMod::Stretch(Wave {
            func: WaveFunc::Sin, base: 1.0, amplitude: 0.5,
            phase: 0.25, frequency: 2.0,
        })]);
    }

    #[test]
    fn additive_ocean_keeps_five_authored_stages_and_vertex_alpha() {
        let mut src = String::from("textures/sephtestmap/oceanwater {\nsort additive\n");
        for frame in 0..5 {
            src.push_str(&format!(
                "{{\nmap textures/sephtestmap/water{frame}\nblendFunc GL_SRC_ALPHA GL_ONE\nalphaGen vertex\nrgbGen identity\ntcMod scroll {} {}\n}}\n",
                frame as f32 * 0.1, frame as f32 * -0.1
            ));
        }
        src.push_str("}\n");
        let shaders = parse(&src).unwrap();
        let water = &shaders["textures/sephtestmap/oceanwater"];
        assert_eq!(water.sort, Some(15.0));
        assert_eq!(water.stages.len(), 5, "no additive layer may be folded or dropped");
        for (idx, stage) in water.stages.iter().enumerate() {
            assert_eq!(stage.alpha_gen, AlphaGen::Vertex);
            assert_eq!(stage.rgb_gen, RgbGen::Identity);
            assert_eq!(stage.blend.to_ascii_lowercase(), "gl_src_alpha gl_one");
            assert_eq!(stage.tc_mods.len(), 1);
            assert_eq!(stage.image, format!("textures/sephtestmap/water{idx}"));
            assert!(stage.unsupported.is_empty());
        }
    }

    #[test]
    fn parses_deform_alias_depth_lequal_and_runtime_shader_flags() {
        let shaders = parse("textures/test/flags {\nnoMipMaps\nnoTC\nentityMergable\nnoglfog\nclampTime 2\ndeform wave 32 sin 0 1 0 2\n{\nmap textures/test/a\ndepthFunc lequal\n}\n}\n").unwrap();
        let shader = &shaders["textures/test/flags"];
        assert!(shader.unsupported.is_empty());
        assert!(shader.no_mipmaps && shader.no_picmip && shader.no_tc);
        assert!(shader.no_gl_fog && shader.entity_mergable);
        assert_eq!(shader.clamp_time, Some(2.0));
        assert!(shader.vertex_wave.is_some());
        assert!(shader.stages[0].unsupported.is_empty());
    }
}
