//! Native Slang pipeline loader, plus the model and effect shader recipes. Keep the existing PSO descriptors, layouts,
//! scheduling and WGSL compatibility route; only substitute compiled stages.
use crate::renderer::shader_input::{prepare_capsule_stage, slang_bridge_enabled, record_compiler, log_slang_failure};
use crate::slang_runtime::Stage;
use std::collections::BTreeMap;
use wgpu::hal::djk_shader_progress::{self as progress, Origin};

pub const MD3: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/md3.slang"));
pub const SKIN: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/ghoul2_skin.slang"));
const SPEED: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/ghoul2_speed.slang"));
const PROTECT_MD3: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/md3_protect.slang"));
const PROTECT_SKIN: &str = include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/ghoul2_protect.slang"));
const CAMERA: &[u32] = &[0,1,2,3,4];
/// Group 1: the per-texture material. Shared model lighting is group 4.
const MATERIAL: &[u32] = &[0,1,2,3,4];
/// Group 4: shared model lighting (model_lighting_resources.slang, tidewater_receiver.slang).
const LIGHTING: &[u32] = &[4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,32];
/// A group the pipeline layout leaves empty so the lighting group keeps index 4.
const NONE: &[u32] = &[];
const BONES: &[u32] = &[0,1];
const GLASS: &[u32] = &[0,1,2,3,4,5,6,7];
const GORE: &[u32] = &[0,1,2,3,10,11];
const MOTION: &[u32] = &[16,17];

#[derive(Clone, Copy)]
pub enum Variant { Ordinary, Encoded, Glass, Gore, Motion, OrdinaryTidewater, EncodedTidewater, GlassTidewater }
impl Variant {
    pub fn tidewater(self) -> bool { matches!(self, Self::OrdinaryTidewater | Self::EncodedTidewater | Self::GlassTidewater) }
    pub fn with_tidewater(self, enabled: bool) -> Self { if !enabled { return self; } match self { Self::Ordinary => Self::OrdinaryTidewater, Self::Encoded => Self::EncodedTidewater, Self::Glass => Self::GlassTidewater, _ => self } }
}

#[derive(Clone, Copy)]
pub struct Recipe<'a> {
    pub vertex: &'a str,
    pub fragment: &'a str,
    pub groups: &'a [&'a [u32]],
    pub tidewater: bool,
}

pub fn model(skin: bool, variant: Variant) -> Recipe<'static> {
    use Variant::*;
    let tidewater = variant.tidewater();
    let variant = match variant { OrdinaryTidewater => Ordinary, EncodedTidewater => Encoded, GlassTidewater => Glass, v => v };
    let mut recipe = match (skin, variant) {
        (false, Ordinary | Motion) => Recipe { tidewater: false, vertex: MD3, fragment: MD3, groups: &[CAMERA,MATERIAL,NONE,NONE,LIGHTING] },
        (true, Ordinary) => Recipe { tidewater: false, vertex: SKIN, fragment: SKIN, groups: &[CAMERA,MATERIAL,BONES,NONE,LIGHTING] },
        (false, Glass) => Recipe { tidewater: false, vertex: MD3, fragment: include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/md3_glass.slang")), groups: &[CAMERA,MATERIAL,GLASS,NONE,LIGHTING] },
        (true, Glass) => Recipe { tidewater: false, vertex: SKIN, fragment: include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/ghoul2_skin_glass.slang")), groups: &[CAMERA,MATERIAL,BONES,GLASS,LIGHTING] },
        (false, Encoded) => Recipe { tidewater: false, vertex: MD3, fragment: include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/md3_encoded.slang")), groups: &[CAMERA,MATERIAL,NONE,NONE,LIGHTING] },
        (true, Encoded) => Recipe { tidewater: false, vertex: SKIN, fragment: include_str!(concat!(env!("OUT_DIR"), "/djk_slang/models/ghoul2_skin_encoded.slang")), groups: &[CAMERA,MATERIAL,BONES,NONE,LIGHTING] },
        (true, Gore) => Recipe { tidewater: false, vertex:SKIN, fragment:SKIN, groups:&[CAMERA,MATERIAL,BONES,GORE,LIGHTING] },
        (true, Motion) => Recipe { tidewater: false, vertex:SKIN, fragment:SKIN, groups:&[CAMERA,MATERIAL,BONES,MOTION,LIGHTING] },
        (false, Gore) => unreachable!("SkinGore only uses Ghoul2"),
        _ => unreachable!("normalized variant"),
    };
    recipe.tidewater = tidewater;
    recipe
}

/// `cg_speedTrail 2` smear, or with `prepass` the r_motionBlur object prepass.
pub fn speed(prepass: bool) -> Recipe<'static> {
    if prepass { return Recipe { fragment: SPEED, ..model(true, Variant::Motion) }; }
    Recipe { vertex: SPEED, fragment: SPEED, ..model(true, Variant::Ordinary) }
}

/// Both stages of the modern Protect (Web and Plasma) and Absorb shells.
pub fn force_protect(skin: bool) -> Recipe<'static> {
    let source = if skin { PROTECT_SKIN } else { PROTECT_MD3 };
    Recipe { vertex: source, fragment: source, ..model(skin, Variant::Ordinary) }
}

/// `r_aoDebug 3` over models: the ordinary Source-material vertex shader and `fs_ao_debug`.
/// Group 3 is the scene depth.
pub fn ao_debug(fragment: &str) -> Recipe<'_> {
    Recipe { tidewater: false, vertex: SKIN, fragment, groups: &[CAMERA,MATERIAL,BONES,&[20],LIGHTING] }
}

pub const FLAT_ENTRY: &str = "fs_flat";
/// Writes 1.0. A draw picks its colour with the blend constant, so flat colours
/// share one fragment shader, and it does not parse the whole model source.
const FLAT: &str = "[shader(\"fragment\")]\nfloat4 fs_flat() : SV_Target0 { return float4(1.0); }\n";

/// The ordinary model vertex shader with `FLAT_ENTRY`.
pub fn flat_model(skin: bool) -> Recipe<'static> {
    Recipe { fragment: FLAT, ..model(skin, Variant::Ordinary) }
}

// Normalize overrides against the defaults in WP02. In particular the
// ordinary vs_main and capsule redraw must have exactly the same source,
// entry and defines (false Source-material is the source default).
fn defines(constants: &[(&str, f64)]) -> Result<BTreeMap<String,String>, String> {
    let mut result=BTreeMap::new();
    for &(name,value) in constants {
        // post.wgsl's feature mask, the one non-model specialization.
        if name=="POST_FEATURES" { result.insert("DJK_POST_FEATURES".into(),format!("{}u",value as u32)); continue; }
        let default=match name {
            "ENABLE_MODEL_WET" => 1.0,
            "ENABLE_LEGACY_FOG" | "ENABLE_GRASS_BURN" | "GRID_GRAY" | "FORCE_FOG_BLACK" | "CAPTURE_OPAQUE_ALPHA" | "ENABLE_SOURCE_MATERIAL" | "SPEC_ERASE_DEPTH_TOLERANCE" => 0.0,
            _ => return Err(format!("unported model specialization {name}")),
        };
        if value == default { continue; }
        let literal=if name=="SPEC_ERASE_DEPTH_TOLERANCE" { format!("{value:.8}") } else if value==0.0 { "false".into() } else if value==1.0 { "true".into() } else { return Err(format!("invalid model boolean override {name}={value}")); };
        result.insert(format!("DJK_{name}"),literal);
    }
    Ok(result)
}

// The caller owns the unchanged WGSL descriptor. Reconstruct only the stage
// states, leaving every fixed-function and pipeline-cache setting identical.
// This is invoked from existing lazy jobs, not from the per-draw hot path.
#[derive(Clone, PartialEq, Eq)]
pub struct VertexStage {
    pub module: wgpu::ShaderModule,
    pub slang: bool,
    pub source_material: bool,
}
pub struct TrackedPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub vertex: VertexStage,
}
pub fn as_given_tracked(device:&wgpu::Device,desc:&wgpu::RenderPipelineDescriptor<'_>)->TrackedPipeline {
    TrackedPipeline { pipeline:device.create_render_pipeline(desc), vertex:VertexStage {module:(*desc.vertex.module).clone(),slang:false,source_material:source_material(desc)} }
}
fn source_material(desc:&wgpu::RenderPipelineDescriptor<'_>)->bool {
    desc.vertex.compilation_options.constants.iter().any(|(key,value)| *key=="ENABLE_SOURCE_MATERIAL" && *value!=0.0)
}
pub fn render(device:&wgpu::Device,recipe:Recipe<'_>,desc:&wgpu::RenderPipelineDescriptor<'_>)->wgpu::RenderPipeline {
    render_tracked(device,recipe,desc).pipeline
}
pub fn render_tracked(device:&wgpu::Device, recipe:Recipe<'_>, desc:&wgpu::RenderPipelineDescriptor<'_>) -> TrackedPipeline {
    let vs_entry=desc.vertex.entry_point.unwrap_or("vs_main");
    let fs_entry=desc.fragment.as_ref().and_then(|fs|fs.entry_point).unwrap_or("");
    let native=(|| -> Result<_,String> {
        let mut vs_defines=defines(desc.vertex.compilation_options.constants)?;
        if recipe.tidewater { vs_defines.insert("DJK_ENABLE_TIDEWATER_LIGHTING".into(), "1".into()); }
        let vs=prepare_capsule_stage(device,recipe.vertex,vs_entry,Stage::Vertex,&vs_defines,recipe.groups,(1,1,1))?;
        let fs=desc.fragment.as_ref().map(|fs| { let mut d=defines(fs.compilation_options.constants)?; if recipe.tidewater { d.insert("DJK_ENABLE_TIDEWATER_LIGHTING".into(),"1".into()); } prepare_capsule_stage(device,recipe.fragment,fs_entry,Stage::Fragment,&d,recipe.groups,(1,1,1)) }).transpose()?;
        let native_desc=wgpu::RenderPipelineDescriptor {
            vertex:wgpu::VertexState {module:&vs,entry_point:desc.vertex.entry_point,compilation_options:Default::default(),buffers:desc.vertex.buffers},
            fragment:desc.fragment.as_ref().zip(fs.as_ref()).map(|(original,module)|wgpu::FragmentState {module,entry_point:original.entry_point,compilation_options:Default::default(),targets:original.targets}),
            label:desc.label,layout:desc.layout,primitive:desc.primitive,depth_stencil:desc.depth_stencil.clone(),multisample:desc.multisample,multiview_mask:desc.multiview_mask,cache:desc.cache
        };
        let pipeline=scoped(device, false, ||device.create_render_pipeline(&native_desc))?;
        Ok(TrackedPipeline {pipeline,vertex:VertexStage {module:vs,slang:true,source_material:source_material(desc)}})
    })();
    match native {
        Ok(pipeline)=> { record_compiler(true,vs_entry,fs_entry,if slang_bridge_enabled(device) { "bridged Slang source (see stage provenance)" } else { "native Slang" }); pipeline },
        Err(error)=> {
            log_slang_failure(&format!("{:?} {vs_entry}/{fs_entry}: {error}",desc.label));
            let fallback=as_given_tracked(device,desc);
            record_compiler(false,vs_entry,fs_entry,"pipeline fallback");
            fallback
        }
    }
}

pub fn compute(device:&wgpu::Device,source:&str,groups:&[&[u32]],workgroup:(u32,u32,u32),desc:&wgpu::ComputePipelineDescriptor<'_>)->wgpu::ComputePipeline {
    let entry=desc.entry_point.expect("explicit compute entry");
    let native=(|| -> Result<_,String> {
        let module=prepare_capsule_stage(device,source,entry,Stage::Compute,&defines(desc.compilation_options.constants)?,groups,workgroup)?;
        scoped(device,true,||device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {module:&module,compilation_options:Default::default(),label:desc.label,layout:desc.layout,entry_point:desc.entry_point,cache:desc.cache}))
    })();
    match native {
        Ok(pipeline)=>{record_compiler(true,"",entry,if slang_bridge_enabled(device) { "bridged Slang compute source (see stage provenance)" } else { "native Slang compute" });pipeline},
        Err(error)=>{log_slang_failure(&format!("compute {:?} {entry}: {error}",desc.label));record_compiler(false,"",entry,"pipeline fallback");device.create_compute_pipeline(desc)}
    }
}

fn scoped<T>(device:&wgpu::Device,compute:bool,build:impl FnOnce()->T)->Result<T,String> {
    let internal=device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation=device.push_error_scope(wgpu::ErrorFilter::Validation);
    let result=if compute {progress::with_native_compute(Some(Origin::Slang),build)} else {progress::with_native_pair(Some((Origin::Slang,Origin::Slang)),build)};
    let validation=futures_lite::future::block_on(validation.pop());
    let internal=futures_lite::future::block_on(internal.pop());
    if let Some(error)=validation.or(internal){Err(error.to_string())}else{Ok(result)}
}
