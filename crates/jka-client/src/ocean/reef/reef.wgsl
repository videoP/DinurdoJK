// Authored coral reef (dinurdo-assets.pk4, import_corals.py): one instanced draw per mesh LOD. Surface 24 is the
// opaque sets, 25 the alpha-masked ones (leaf, fan and card shapes, drawn two-sided with a cutout).
// Lighting is the shared Tidewater receiver (reef_receiver.slang in the Slang port).
// lamp_*: r_tidewaterDiveLamp (renderer/dive_lamp.rs), reef metres: position + range (0 off),
// beam direction + outer cone cosine, torch RGB + inner cone cosine.
// sun_color.w: r_pbr (the PBR companion maps: normal, roughness, metallic, emissive). wind is unused.
struct Frame { view_proj: mat4x4f, eye_time: vec4f, sun: vec4f, sun_color: vec4f, wind: vec4f,
 lamp_pos: vec4f, lamp_dir: vec4f, lamp_color: vec4f };
@group(0) @binding(0) var<uniform> frame: Frame;
// The texture arrays, one layer per texture set (a vertex's data.x). Albedo: BC3 sRGB (alpha is the
// cutout on masked sets, the authored metallic on opaque ones); normal: BC5 tangent-space xy, glTF
// convention (+Y up the image, v runs down); material: BC3 sRGB, rgb = the authored emissive map,
// a = authored roughness. No occlusion or height is authored.
@group(0) @binding(1) var smpCoral: sampler;
@group(0) @binding(2) var coralAlbedo: texture_2d_array<f32>;
@group(0) @binding(3) var coralNormal: texture_2d_array<f32>;
@group(0) @binding(4) var coralMaterial: texture_2d_array<f32>;
struct Out {
 @builtin(position) clip: vec4f,
 @location(0) world: vec3f, @location(1) normal: vec3f, @location(2) data: vec4f,
 @location(3) @interpolate(flat) fade: f32,
};

const PI: f32 = 3.141592653589793;

fn sat( x: f32 ) -> f32 { return clamp( x, 0.0, 1.0 ); }
fn pow2( x: f32 ) -> f32 { return x * x; }
fn pow4( x: f32 ) -> f32 { let y = x * x; return y * y; }
fn pow5( x: f32 ) -> f32 { let y = x * x; return y * y * x; }
fn rotateQ( q: vec4f, v: vec3f ) -> vec3f { return v + cross( q.xyz, cross( q.xyz, v ) + v * q.w ) * 2.0; }
// End-of-range fade (reef.rs FADE_BAND, instance stretch_flex.w: 0 drawn .. 1 gone) as a screen-space dither
// (interleaved gradient noise), so a coral thins out instead of vanishing at a line.
fn fadedOut( pixel: vec2f, fade: f32 ) -> bool {
 return fade > 0.0 && fract( 52.9829189 * fract( dot( pixel, vec2f( 0.06711056, 0.00583715 ) ) ) ) < fade;
}

// colors_info.x: the colony's water level (reef metres), for the over-water glow's refraction.
@vertex fn vs(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) data: vec4f,
 @location(3) origin_scale: vec4f, @location(4) q: vec4f, @location(5) colors_info: vec4f,
 @location(6) stretch_flex: vec4f) -> Out {
 return place( pos, normal, data, origin_scale, q, stretch_flex );
}
fn place(pos: vec3f, normal: vec3f, data: vec4f, origin_scale: vec4f, q: vec4f, stretch_flex: vec4f) -> Out {
 var o: Out;
 let scale=stretch_flex.xyz * origin_scale.w;
 let p=pos*scale;
 o.data=data; o.fade=stretch_flex.w;
 o.normal=normalize(rotateQ(q, normal/scale));
 let world=rotateQ(q,p)+origin_scale.xyz;
 o.world=world; o.clip=frame.view_proj*vec4f(world*40.0,1.0); return o;
}
// Diagnostic geometry overlay; use the exact same vertex deformation as the color pass.
@fragment fn fs_wireframe()->@location(0) vec4f {
    return vec4f(1.0, 0.75, 0.12, 1.0);
}
// GLSL Studies example-ribbed-wreck.glsl shade(): the dive lamp's torch term,
// vec3(2.35,1.81,1.36) * beam * max(dot(n, L), 0), added to the fill light. Upstream's beam is
// exp(-0.29 d^2) about a fixed target; here it rides with the camera, so the Gaussian runs over
// the lamp distance (5% at the range) and a broad cone replaces the fixed aim.
fn diveLamp(P: vec3f, N: vec3f)->vec3f {
 if (frame.lamp_pos.w <= 0.0) { return vec3f(0.0); }
 let d=frame.lamp_pos.xyz-P; let dist=max(length(d),1e-4); let L=d/dist;
 let x=dist/frame.lamp_pos.w;
 let cone=smoothstep(frame.lamp_dir.w,frame.lamp_color.w,dot(-L,frame.lamp_dir.xyz));
 return frame.lamp_color.rgb*(max(dot(N,L),0.0)*cone*exp(-3.0*x*x));
}
fn lit(c: vec3f,N: vec3f,thin: vec3f,ao: f32,world: vec3f)->vec4f {
 let diffuse=max(dot(N,frame.sun.xyz),0.0);
 let lamp=c*diveLamp(world,N);
 return vec4f(max(c*(0.28+0.22*ao)+ (c*diffuse+thin)*frame.sun_color.rgb*frame.sun.w+lamp,vec3f(0.0)),1.0);
}

// Authored corals (surfaces 24 opaque, 25 cut-out; import_corals.py): the shape's baked albedo and normal
// map. The tangent frame is the screen-space cotangent frame of the atlas coordinates (no tangents are
// stored); on a back face the relief is mirrored. Alpha is the cutout on the masked sets and the authored
// metallic on the opaque ones. With r_pbr off (frame.sun_color.w = 0) the companion maps are off like on
// every other material: vertex normal, no specular, no emissive. With it on: the normal map, GGX specular
// of the game sun (F0 0.04, or the albedo where metallic is authored; roughness clamped to 0.02 like the
// BSP materials) and the emissive map added unattenuated (as the BSP's emissive companions).
// direct / ambient: the Tidewater underwater light (1 in this WGSL).
fn coralShade(D: vec4f, N: vec3f, world: vec3f, uvDx: vec2f, uvDy: vec2f, dPx: vec3f, dPy: vec3f, front: bool, masked: bool, direct: vec3f, ambient: vec3f)->vec4f {
 let layer = i32( D.x + 0.5 );
 let s0 = textureSampleGrad( coralAlbedo, smpCoral, D.zw, layer, uvDx, uvDy );
 let pbr = frame.sun_color.w > 0.5;
 // alpha: the cutout of the masked sets, the authored metallic of the opaque ones
 let cut = select( 1.0, s0.a, masked );
 let metal = select( s0.a, 0.0, masked );
 if ( !pbr ) {
  let c = lit( s0.rgb * mix( 0.6, 1.0, D.y ), N, vec3f( 0.0 ), D.y, world );
  return vec4f( c.rgb, cut );
 }
 let nxy = textureSampleGrad( coralNormal, smpCoral, D.zw, layer, uvDx, uvDy ).xy * 2.0 - 1.0;
 let mtl = textureSampleGrad( coralMaterial, smpCoral, D.zw, layer, uvDx, uvDy );
 let r1 = cross( dPy, N ); let r2 = cross( N, dPx );
 let det = dot( dPx, r1 );
 let invDet = select( 0.0, 1.0 / det, abs( det ) > 1e-24 );
 let gu = ( r1 * uvDx.x + r2 * uvDy.x ) * invDet;
 let gv = ( r1 * uvDx.y + r2 * uvDy.y ) * invDet;
 let Tn = gu * inverseSqrt( max( dot( gu, gu ), 1e-30 ) );
 let Bn = -gv * inverseSqrt( max( dot( gv, gv ), 1e-30 ) );
 let n = normalize( ( Tn * nxy.x + Bn * nxy.y ) * select( -1.0, 1.0, front ) + N * sqrt( max( 1.0 - dot( nxy, nxy ), 0.0 ) ) );
 let occ = D.y;
 let c = lit( s0.rgb * mix( 0.6, 1.0, occ ), n, vec3f( 0.0 ), occ, world );
 let V = normalize( frame.eye_time.xyz - world );
 let L = frame.sun.xyz;
 let H = normalize( L + V );
 let rough = clamp( mtl.a, 0.02, 1.0 );
 let ndl = max( dot( n, L ), 0.0 );
 let ndv = max( dot( n, V ), 1e-4 );
 let a2 = pow4( rough );
 let nh = max( dot( n, H ), 0.0 );
 let dd = nh * nh * ( a2 - 1.0 ) + 1.0;
 let ggx = a2 / max( PI * dd * dd, 1e-5 );
 let k = pow2( rough + 1.0 ) / 8.0;
 let vis = 0.25 / ( ( ndv * ( 1.0 - k ) + k ) * ( ndl * ( 1.0 - k ) + k ) );
 // dielectric F0 0.04; where the asset authors metal, F0 takes the albedo tint
 let f0 = mix( vec3f( 0.04 ), s0.rgb, metal );
 let fres = f0 + ( vec3f( 1.0 ) - f0 ) * pow5( 1.0 - clamp( dot( H, V ), 0.0, 1.0 ) );
 // the reef's diffuse is albedo * sun (no 1/pi), so the radiance here is pi * sun
 let spec = ggx * vis * fres * ndl * PI * frame.sun_color.rgb * frame.sun.w * direct;
 return vec4f( c.rgb + spec + mtl.rgb, cut );
}
// JKA authored-glow replay of the authored corals (r_pbr on, like their emissive): the emissive map alone into the glow
// source, depth tested against the finished scene; the bloom takes it from there.
fn coralGlow(D: vec4f, uvDx: vec2f, uvDy: vec2f)->vec3f {
 return textureSampleGrad( coralMaterial, smpCoral, D.zw, i32( D.x + 0.5 ), uvDx, uvDy ).rgb;
}
@fragment fn fs_glow_hard(input:Out)->@location(0) vec4f {
 return vec4f( coralGlow( input.data, dpdx( input.data.zw ), dpdy( input.data.zw ) ), 1.0 );
}
@fragment fn fs_glow_soft(input:Out)->@location(0) vec4f {
 if ( fadedOut( input.clip.xy, input.fade ) ) { discard; }
 let uvDx = dpdx( input.data.zw ); let uvDy = dpdy( input.data.zw );
 let glow = coralGlow( input.data, uvDx, uvDy );
 if ( textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, i32( input.data.x + 0.5 ), uvDx, uvDy ).a < 0.5 ) { discard; }
 return vec4f( glow, 1.0 );
}
// Above the water the scene depth holds the water surface, which hides every submerged coral's glow. There the glow
// tests against the ocean's opaque depth copy taken before the surface (single-sample, reversed Z, same projection)
// instead, with no hardware depth test.
@group(2) @binding(0) var opaqueDepth: texture_depth_2d;
// The Tidewater surface shows a submerged point refracted (n = 1.333), so the over-water glow is drawn where the eye
// sees it through flat water at the colony's level: the water-plane point S whose refracted ray reaches it (Snell,
// bisection; S lies on the vertical plane of the eye and the point). Waves are not followed. trueClip keeps the
// unrefracted position for the occlusion test.
struct OutR {
 @builtin(position) clip: vec4f,
 @location(0) world: vec3f, @location(1) normal: vec3f, @location(2) data: vec4f, @location(3) trueClip: vec4f,
};
fn refractedImage(P: vec3f, level: f32)->vec3f {
 let E = frame.eye_time.xyz;
 let a = E.y - level; let b = level - P.y;
 let dxz = P.xz - E.xz; let D = length( dxz );
 if ( a <= 0.0 || b <= 0.0 || D < 1e-4 ) { return P; }
 var lo = 0.0; var hi = D;
 for ( var i = 0; i < 14; i++ ) {
  let x = 0.5 * ( lo + hi );
  let f = x * inverseSqrt( x * x + a * a ) - 1.333 * ( D - x ) * inverseSqrt( ( D - x ) * ( D - x ) + b * b );
  if ( f > 0.0 ) { hi = x; } else { lo = x; }
 }
 let x = 0.5 * ( lo + hi ) / D;
 return vec3f( E.x + dxz.x * x, level, E.z + dxz.y * x );
}
@vertex fn vs_refracted(@location(0) pos: vec3f, @location(1) normal: vec3f, @location(2) data: vec4f,
 @location(3) origin_scale: vec4f, @location(4) q: vec4f, @location(5) colors_info: vec4f,
 @location(6) stretch_flex: vec4f) -> OutR {
 let o = place( pos, normal, data, origin_scale, q, stretch_flex );
 var r: OutR;
 r.world = o.world; r.normal = o.normal; r.data = o.data; r.trueClip = o.clip;
 r.clip = frame.view_proj * vec4f( refractedImage( o.world, colors_info.x ) * 40.0, 1.0 );
 return r;
}
// Hidden: the coral is behind opaque geometry at its true pixel (it is in the copy itself, so one pixel's depth
// slope is allowed), or something opaque stands in front of the water where its glow lands.
fn hiddenByOpaque(clip: vec4f, trueClip: vec4f)->bool {
 let dims = vec2f( textureDimensions( opaqueDepth ) );
 let ndc = trueClip.xyz / trueClip.w;
 let px = clamp( vec2i( ( ndc.xy * vec2f( 0.5, -0.5 ) + 0.5 ) * dims ), vec2i( 0 ), vec2i( dims ) - 1 );
 let d = textureLoad( opaqueDepth, px, 0 );
 let behind = ndc.z + max( fwidth( ndc.z ), d * 1e-4 ) < d;
 let s = textureLoad( opaqueDepth, vec2i( clip.xy ), 0 );
 let blocked = s > clip.z + max( fwidth( clip.z ), clip.z * 1e-4 );
 return behind || blocked;
}
@fragment fn fs_glow_hard_copy(input:OutR)->@location(0) vec4f {
 let hidden = hiddenByOpaque( input.clip, input.trueClip );
 let glow = coralGlow( input.data, dpdx( input.data.zw ), dpdy( input.data.zw ) );
 if ( hidden ) { discard; }
 return vec4f( glow, 1.0 );
}
@fragment fn fs_glow_soft_copy(input:OutR)->@location(0) vec4f {
 let hidden = hiddenByOpaque( input.clip, input.trueClip );
 let uvDx = dpdx( input.data.zw ); let uvDy = dpdy( input.data.zw );
 let glow = coralGlow( input.data, uvDx, uvDy );
 if ( hidden || textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, i32( input.data.x + 0.5 ), uvDx, uvDy ).a < 0.5 ) { discard; }
 return vec4f( glow, 1.0 );
}
// Octahedral impostors, the corals' last LOD (baked at runtime by renderer/world/reef_impostor.rs into the
// impostor cache; renderer/world/reef.rs picks them past IMPOSTOR_LOD). A port of boimp (github.com/robtfm/boimp, MIT/Apache-2.0) for its hemispherical grid:
// vertex.wgsl (a camera-facing quad over the bounding sphere, pushed to the sphere's front plane along the eye
// ray), bindings.wgsl (sample_positions_from_camera_dir, oct_sample_positions, oct_sample_weights,
// oct_mode_normal_from_uv, sample_uvs_unbounded and sample_tile_material's depth step) and shared.wgsl
// (weighted_props). Differences: the maps are BC arrays read with the filtered coral sampler (boimp point-loads
// packed texels), the eye ray is taken into the coral's object space through the instance's rotation and stretch
// (boimp undoes the rotation only), the cut is coverage 0.5 (boimp discards below 0.01) and the material is the
// reef's own lit() of the albedo and the baked normal (no specular or emissive: the r_pbr path of the meshes).
// impAlbedo: rgb albedo, a coverage. impNormal: rgb object-space normal, a depth along the view axis (-R..+R).
@group(0) @binding(5) var impAlbedo: texture_2d_array<f32>;
@group(0) @binding(6) var impNormal: texture_2d_array<f32>;
const IMP_GRID: f32 = 8.0;
// capture radius / bounding radius, and the normal atlas' texels per view (bake_coral_impostors.py PAD, TILE / 2)
const IMP_PAD: f32 = 1.04;
const IMP_TILE: f32 = 32.0;
// Instance (reef.rs): origin_scale and q as the meshes; bounds = (centre height, bounding radius in mesh units,
// water level, atlas layer); stretch.xyz as the meshes, stretch.w the end-of-range fade.
struct OutI {
 @builtin(position) clip: vec4f,
 @location(0) world: vec3f,
 @location(1) @interpolate(flat) origin_scale: vec4f,
 @location(2) @interpolate(flat) q: vec4f,
 @location(3) @interpolate(flat) bounds: vec4f,
 @location(4) @interpolate(flat) stretch: vec4f,
 @location(5) quad: vec2f,
};
@vertex fn vs_impostor(@builtin(vertex_index) vi: u32, @location(3) origin_scale: vec4f, @location(4) q: vec4f,
 @location(5) bounds: vec4f, @location(6) stretch: vec4f) -> OutI {
 var o: OutI;
 let corner = vec2f( f32( ( 0x16u >> vi ) & 1u ), f32( ( 0x34u >> vi ) & 1u ) ) * 2.0 - 1.0;
 let scale = stretch.xyz * origin_scale.w;
 let centre = origin_scale.xyz + rotateQ( q, vec3f( 0.0, bounds.x, 0.0 ) * scale );
 let R = bounds.y * IMP_PAD * max( scale.x, max( scale.y, scale.z ) );
 let eye = frame.eye_time.xyz;
 let back = normalize( eye - centre );
 let side = select( vec3f( 0.0, 1.0, 0.0 ), vec3f( 0.0, 0.0, 1.0 ), abs( back.y ) > 0.99 );
 let right = normalize( cross( side, back ) );
 let up = cross( back, right );
 let p = centre + ( right * corner.x + up * corner.y ) * R;
 let ray = normalize( eye - p );
 // boimp keeps the point in front of the camera's near plane; here a fifth of a metre short of the eye
 let t = min( dot( centre + back * R - p, back ) / dot( ray, back ), max( length( eye - p ) - 0.2, 0.0 ) );
 let front = p + ray * t;
 o.world = front; o.clip = frame.view_proj * vec4f( front * 40.0, 1.0 );
 o.origin_scale = origin_scale; o.q = q; o.bounds = bounds; o.stretch = stretch;
 o.quad = corner * 0.5;
 return o;
}
fn rotateQInv( q: vec4f, v: vec3f ) -> vec3f { return rotateQ( vec4f( -q.xyz, q.w ), v ); }
fn impWeights( f: vec2f ) -> vec3f {
 let r = vec3f( 1.0 - max( f.x, f.y ), abs( f.x - f.y ), min( f.x, f.y ) );
 return r / ( r.x + r.y + r.z );
}
struct ImpSample { albedo: vec4f, normal: vec3f };
// One view: where the eye ray crosses the view's plane through the centre, moved by the baked depth toward the
// plane at +R; uv outside the view is empty (boimp's tile bounds). tile: grid cell; gx, gy: atlas gradients.
fn impTile( tile: vec2f, eyeO: vec3f, rayO: vec3f, centre: vec3f, R: f32, layer: i32, gx: vec2f, gy: vec2f ) -> ImpSample {
 let g = tile / ( IMP_GRID - 1.0 );
 let x = g.x - g.y; let z = -1.0 + g.x + g.y;
 let n = normalize( vec3f( x, 1.0 - abs( x ) - abs( z ), z ) );
 let upHint = select( vec3f( 0.0, 1.0, 0.0 ), vec3f( 0.0, 0.0, 1.0 ), abs( n.y ) > 0.99 );
 let r = normalize( cross( n, -upHint ) );
 let u = normalize( cross( r, n ) );
 let along = dot( rayO, n );
 let hit = eyeO + rayO * ( dot( centre - eyeO, n ) / along ) - centre;
 let hitF = eyeO + rayO * ( dot( centre + n * R - eyeO, n ) / along ) - centre - n * R;
 let uv = vec2f( dot( hit, r ), dot( hit, u ) ) / ( 2.0 * R ) + 0.5;
 let uvF = vec2f( dot( hitF, r ), dot( hitF, u ) ) / ( 2.0 * R ) + 0.5;
 let edge = 0.5 / IMP_TILE;
 let depth = textureSampleGrad( impNormal, smpCoral, ( tile + clamp( uv, vec2f( edge ), vec2f( 1.0 - edge ) ) ) / IMP_GRID, layer, gx, gy ).a * 2.0 - 1.0;
 let uv2 = uv + depth * ( uvF - uv );
 let at = ( tile + clamp( uv2, vec2f( edge ), vec2f( 1.0 - edge ) ) ) / IMP_GRID;
 let inside = all( uv2 >= vec2f( 0.0 ) ) && all( uv2 <= vec2f( 1.0 ) ) && along < 0.0;
 var s: ImpSample;
 s.albedo = select( vec4f( 0.0 ), textureSampleGrad( impAlbedo, smpCoral, at, layer, gx, gy ), inside );
 s.normal = select( vec3f( 0.0, 1.0, 0.0 ), textureSampleGrad( impNormal, smpCoral, at, layer, gx, gy ).rgb * 2.0 - 1.0, inside );
 return s;
}
// boimp weighted_props: colour and normal weighted by coverage, coverage by the view weight.
fn impBlend( a: ImpSample, b: ImpSample, wa: f32 ) -> ImpSample {
 var o: ImpSample;
 let ra = a.albedo.a * wa; let rb = b.albedo.a * ( 1.0 - wa );
 let total = ra + rb;
 if ( total <= 0.0 ) { return o; }
 let ka = ra / total; let kb = rb / total;
 o.albedo = vec4f( a.albedo.rgb * ka + b.albedo.rgb * kb, a.albedo.a * wa + b.albedo.a * ( 1.0 - wa ) );
 let n = a.normal * ka + b.normal * kb;
 o.normal = n * inverseSqrt( max( dot( n, n ), 1e-10 ) );
 return o;
}
@fragment fn fs_impostor(input:OutI)->@location(0) vec4f {
 let scale = input.stretch.xyz * input.origin_scale.w;
 let R = input.bounds.y * IMP_PAD;
 let centre = vec3f( 0.0, input.bounds.x, 0.0 );
 let eyeO = rotateQInv( input.q, frame.eye_time.xyz - input.origin_scale.xyz ) / scale;
 let rayO = rotateQInv( input.q, input.world - input.origin_scale.xyz ) / scale - eyeO;
 // the three views around the eye direction (hemispherical: below the horizon clamps to it)
 let dir = normalize( max( normalize( eyeO - centre ), vec3f( -1.0, 0.0, -1.0 ) ) );
 let oct = dir / ( abs( dir.x ) + abs( dir.y ) + abs( dir.z ) );
 let grid = ( vec2f( oct.x + oct.z, oct.z - oct.x ) + 1.0 ) * 0.5 * ( IMP_GRID - 1.0 );
 let t0 = clamp( floor( grid ), vec2f( 0.0 ), vec2f( IMP_GRID - 2.0 ) );
 let f = clamp( grid - t0, vec2f( 0.0 ), vec2f( 1.0 ) );
 let w = impWeights( f );
 let t1 = t0 + select( vec2f( 0.0, 1.0 ), vec2f( 1.0, 0.0 ), f.x >= f.y );
 let t2 = t0 + vec2f( 1.0, 1.0 );
 let layer = i32( input.bounds.w + 0.5 );
 // the quad spans one view per 2R like the tiles, so its gradients pick the mip (continuous across view changes)
 let gx = dpdx( input.quad ) / IMP_GRID; let gy = dpdy( input.quad ) / IMP_GRID;
 let a = impTile( t0, eyeO, rayO, centre, R, layer, gx, gy );
 let b = impTile( t1, eyeO, rayO, centre, R, layer, gx, gy );
 let c = impTile( t2, eyeO, rayO, centre, R, layer, gx, gy );
 let s = impBlend( impBlend( a, b, w.x / max( w.x + w.y, 1e-4 ) ), c, ( w.x + w.y ) / ( w.x + w.y + w.z ) );
 if ( s.albedo.a < 0.5 || fadedOut( input.clip.xy, input.stretch.w ) ) { discard; }
 let N = normalize( rotateQ( input.q, s.normal / scale ) );
 return lit( s.albedo.rgb, N, vec3f( 0.0 ), 1.0, input.world );
}
@fragment fn fs_hard(input:Out,@builtin(front_facing) front:bool)->@location(0) vec4f {
 let N=normalize(input.normal);
 let uvDx=dpdx(input.data.zw); let uvDy=dpdy(input.data.zw);
 let dPx=dpdx(input.world); let dPy=dpdy(input.world);
 return coralShade( input.data, N, input.world, uvDx, uvDy, dPx, dPy, front, false, vec3f( 1.0 ), vec3f( 1.0 ) );
}
@fragment fn fs_soft(input:Out,@builtin(front_facing) front:bool)->@location(0) vec4f {
 let N=normalize(input.normal)*select(-1.0,1.0,front);
 let uvDx=dpdx(input.data.zw); let uvDy=dpdy(input.data.zw);
 let dPx=dpdx(input.world); let dPy=dpdy(input.world);
 let cs = coralShade( input.data, N, input.world, uvDx, uvDy, dPx, dPy, front, true, vec3f( 1.0 ), vec3f( 1.0 ) );
 if ( cs.a < 0.5 || fadedOut( input.clip.xy, input.fade ) ) { discard; }
 return vec4f( cs.rgb, 1.0 );
}
