// Authored coral reef (dinurdo-assets.pk4, import_corals.py): one instanced draw per mesh LOD. Surface 24 is the
// opaque sets, 25 the alpha-masked ones (leaf, fan and card shapes, drawn two-sided with a cutout).
// Lighting is the shared Tidewater receiver (reef_receiver.slang in the Slang port).
// lamp_*: r_tidewaterDiveLamp (renderer/dive_lamp.rs), the viewed player's lamp and the nearest other
// players' (MAX_LAMPS, the ones in use first), reef metres: position + range (0 off),
// beam direction + outer cone cosine, torch RGB + inner cone cosine.
// sun_color.w: r_pbr (the PBR companion maps: normal, roughness, metallic, emissive). wind is unused.
struct Frame { view_proj: mat4x4f, eye_time: vec4f, sun: vec4f, sun_color: vec4f, wind: vec4f,
 lamp_pos: array<vec4f,4>, lamp_dir: array<vec4f,4>, lamp_color: array<vec4f,4> };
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
 var sum=vec3f(0.0);
 for (var i=0u; i<4u; i=i+1u) {
  let at=frame.lamp_pos[i]; let aim=frame.lamp_dir[i]; let torch=frame.lamp_color[i];
  if (at.w <= 0.0) { break; }
  let d=at.xyz-P; let dist=max(length(d),1e-4); let L=d/dist;
  let x=dist/at.w;
  let cone=smoothstep(aim.w,torch.w,dot(-L,aim.xyz));
  sum+=torch.rgb*(max(dot(N,L),0.0)*cone*exp(-3.0*x*x));
 }
 return sum;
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
// The fitted card (crate::impostor outlines, reef_impostor.rs PARAMS): the albedo atlas' texels per view and
// mips, and the float4s per view: two per mip (supports along k * 45 degrees), one for the depth range.
const IMP_ALBEDO_TILE: f32 = 64.0;
const IMP_MIPS: u32 = 4u;
const IMP_STRIDE: u32 = 9u;
@group(0) @binding(7) var<storage, read> impOutline: array<vec4f>;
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
 // Per coral, from vs_impostor (constant over the quad): the eye in mesh space, the three views (grid cells t0,
 // t1 in tiles, t2 in blend.xy), boimp's two blend factors (blend.z = a vs b, blend.w = a+b vs c) and each view's
 // direction.
 @location(6) @interpolate(flat) eyeO: vec3f,
 @location(7) @interpolate(flat) tiles: vec4f,
 @location(8) @interpolate(flat) blend: vec4f,
 @location(9) @interpolate(flat) n0: vec3f,
 @location(10) @interpolate(flat) n1: vec3f,
 @location(11) @interpolate(flat) n2: vec3f,
};
@vertex fn vs_impostor(@builtin(vertex_index) vi: u32, @location(3) origin_scale: vec4f, @location(4) q: vec4f,
 @location(5) bounds: vec4f, @location(6) stretch: vec4f) -> OutI {
 var o: OutI;
 let scale = stretch.xyz * origin_scale.w;
 let centre = origin_scale.xyz + rotateQ( q, vec3f( 0.0, bounds.x, 0.0 ) * scale );
 let R = bounds.y * IMP_PAD * max( scale.x, max( scale.y, scale.z ) );
 let eye = frame.eye_time.xyz;
 let back = normalize( eye - centre );
 let side = select( vec3f( 0.0, 1.0, 0.0 ), vec3f( 0.0, 0.0, 1.0 ), abs( back.y ) > 0.99 );
 let right = normalize( cross( side, back ) );
 let up = cross( back, right );
 // The view selection depends only on the eye direction to the centre: once per coral, not per pixel.
 let eyeO = rotateQInv( q, eye - origin_scale.xyz ) / scale;
 let dir = normalize( max( normalize( eyeO - vec3f( 0.0, bounds.x, 0.0 ) ), vec3f( -1.0, 0.0, -1.0 ) ) );
 let oct = dir / ( abs( dir.x ) + abs( dir.y ) + abs( dir.z ) );
 let grid = ( vec2f( oct.x + oct.z, oct.z - oct.x ) + 1.0 ) * 0.5 * ( IMP_GRID - 1.0 );
 let t0 = clamp( floor( grid ), vec2f( 0.0 ), vec2f( IMP_GRID - 2.0 ) );
 let f = clamp( grid - t0, vec2f( 0.0 ), vec2f( 1.0 ) );
 let w = impWeights( f );
 let t1 = t0 + select( vec2f( 0.0, 1.0 ), vec2f( 1.0, 0.0 ), f.x >= f.y );
 let t2 = t0 + vec2f( 1.0, 1.0 );
 let wab = w.x / max( w.x + w.y, 1e-4 ); let s2 = ( w.x + w.y ) / ( w.x + w.y + w.z );
 o.eyeO = eyeO;
 o.tiles = vec4f( t0, t1 );
 o.blend = vec4f( t2, wab, s2 );
 o.n0 = impViewNormal( t0 ); o.n1 = impViewNormal( t1 ); o.n2 = impViewNormal( t2 );
 // The fitted card: corner vi of the octagon around everything the blended views can show (impCard).
 var card = ImpCard( vec4f( -1e9 ), vec4f( -1e9 ), false );
 let layer = u32( bounds.w + 0.5 );
 let D = distance( eye, centre );
 let mip = impCardMip( D, R );
 let cO = vec3f( 0.0, bounds.x, 0.0 ); let RO = bounds.y * IMP_PAD;
 if ( wab > 0.0 && s2 > 0.0 ) { impCardView( &card, t0, o.n0, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 if ( wab < 1.0 && s2 > 0.0 ) { impCardView( &card, t1, o.n1, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 if ( s2 < 1.0 ) { impCardView( &card, t2, o.n2, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 let corner = impCardCorner( card, vi );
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
// The fitted card (instead of boimp's full square; after the cutout card of Unreal's ImpostorBaker, kept per view
// and mip so it stays exact). A pixel survives fs_impostor only where some blended view's uv2 (the eye ray's point
// at the baked depth, projected along the view) reads coverage, so the eye ray passes through that view's prism:
// its covered outline (impostor::outlines, at the mip the fetches can reach) extruded over its depth range. Each
// prism's 16 corners are projected from the eye onto the card's plane and bounded along eight directions
// (k * 45 degrees in right/up); the octagon of those supports, clipped to boimp's square, is the card. Too close
// to project (a corner near or behind the eye's plane) keeps the square.
struct ImpCard { lo: vec4f, hi: vec4f, square: bool };
// The coarsest mip any of the card's fetches can use: the card's smallest screen scale is at least
// f * D / (D^2 + 2 R^2) (f: pixels per unit at unit depth), the quad spans the albedo tile over 2R; +1 for trilinear.
fn impCardMip( D: f32, R: f32 ) -> u32 {
 let height = frame.wind.x;
 let vp = frame.view_proj;
 let py = length( vec3f( vp[0].y, vp[1].y, vp[2].y ) ) / max( length( vec3f( vp[0].w, vp[1].w, vp[2].w ) ), 1e-12 );
 let f = 0.5 * height * py;
 if ( f <= 0.0 ) { return IMP_MIPS - 1u; }
 let lod = log2( IMP_ALBEDO_TILE * ( D * D + 2.0 * R * R ) / max( 2.0 * R * f * D, 1e-12 ) );
 return u32( clamp( ceil( lod + 0.1 ), 0.0, f32( IMP_MIPS - 1u ) ) );
}
// Corner i of the octagon with supports h (lines i and i + 1, directions i * 45 degrees).
fn impOctCorner( h: array<f32, 8>, i: u32 ) -> vec2f {
 let a = f32( i ) * 0.7853981634; let b = a + 0.7853981634;
 var hv = h;
 let hi = hv[i & 7u]; let hj = hv[( i + 1u ) & 7u];
 return vec2f( hi * sin( b ) - hj * sin( a ), hj * cos( a ) - hi * cos( b ) ) * 1.4142135624;
}
fn impCardView( card: ptr<function, ImpCard>, tile: vec2f, n: vec3f, layer: u32, mip: u32, cO: vec3f, RO: f32,
 origin_scale: vec4f, q: vec4f, scale: vec3f, eye: vec3f, centre: vec3f, back: vec3f, right: vec3f, up: vec3f, R: f32, D: f32 ) {
 let view = ( layer * u32( IMP_GRID * IMP_GRID ) + u32( tile.y ) * u32( IMP_GRID ) + u32( tile.x ) ) * IMP_STRIDE;
 let s0 = impOutline[view + mip * 2u]; let s1 = impOutline[view + mip * 2u + 1u];
 if ( s0.x + s1.x < 0.0 ) { return; }
 let zr = impOutline[view + IMP_STRIDE - 1u];
 let h = array<f32, 8>( s0.x, s0.y, s0.z, s0.w, s1.x, s1.y, s1.z, s1.w );
 let upHint = select( vec3f( 0.0, 1.0, 0.0 ), vec3f( 0.0, 0.0, 1.0 ), abs( n.y ) > 0.99 );
 let r = normalize( cross( n, -upHint ) );
 let u = normalize( cross( r, n ) );
 for ( var i = 0u; i < 8u; i++ ) {
  let c = impOctCorner( h, i );
  for ( var k = 0u; k < 2u; k++ ) {
   let P = cO + ( r * c.x + u * c.y + n * select( zr.x, zr.y, k == 1u ) ) * RO;
   let Pw = origin_scale.xyz + rotateQ( q, P * scale );
   let along = dot( eye - Pw, back );
   if ( along < 0.05 * D ) { (*card).square = true; return; }
   let Q = eye + ( Pw - eye ) * ( D / along ) - centre;
   let x = dot( Q, right ) / R; let y = dot( Q, up ) / R;
   let s = vec4f( x, ( x + y ) * 0.7071067812, y, ( y - x ) * 0.7071067812 );
   (*card).lo = max( (*card).lo, s ); (*card).hi = max( (*card).hi, -s );
  }
 }
}
fn impCardCorner( card: ImpCard, vi: u32 ) -> vec2f {
 var lo = card.lo; var hi = card.hi;
 if ( card.square ) { lo = vec4f( 1.0, 1.4142135624, 1.0, 1.4142135624 ); hi = lo; }
 // Nothing covered in any blended view: a point (fs_impostor would discard every pixel).
 if ( lo.x + hi.x < 0.0 ) { return vec2f( 0.0 ); }
 let limit = vec4f( 1.0, 1.4142135624, 1.0, 1.4142135624 );
 lo = min( lo, limit ); hi = min( hi, limit );
 var h = array<f32, 8>( lo.x, lo.y, lo.z, lo.w, hi.x, hi.y, hi.z, hi.w );
 // No line beyond its neighbours' corner, so consecutive corners outline the octagon.
 for ( var it = 0; it < 2; it++ ) {
  for ( var i = 0u; i < 8u; i++ ) { h[i] = min( h[i], ( h[( i + 7u ) & 7u] + h[( i + 1u ) & 7u] ) * 0.7071067812 ); }
 }
 return impOctCorner( h, vi & 7u );
}
fn rotateQInv( q: vec4f, v: vec3f ) -> vec3f { return rotateQ( vec4f( -q.xyz, q.w ), v ); }
fn impWeights( f: vec2f ) -> vec3f {
 let r = vec3f( 1.0 - max( f.x, f.y ), abs( f.x - f.y ), min( f.x, f.y ) );
 return r / ( r.x + r.y + r.z );
}
// The view direction of grid cell `tile` (hemispherical grid).
fn impViewNormal( tile: vec2f ) -> vec3f {
 let g = tile / ( IMP_GRID - 1.0 );
 let x = g.x - g.y; let z = -1.0 + g.x + g.y;
 return normalize( vec3f( x, 1.0 - abs( x ) - abs( z ), z ) );
}
// One view's hit: its atlas coordinate and whether it lands inside the view.
struct ImpHit { at: vec2f, inside: bool };
// One view: where the eye ray crosses the view's plane through the centre, moved by the baked depth toward the
// plane at +R; uv outside the view is empty (boimp's tile bounds). tile: grid cell, n: its direction; gx, gy:
// atlas gradients. Only the depth is fetched here; albedo and normal by the caller (the normal after the cut).
fn impHit( tile: vec2f, n: vec3f, eyeO: vec3f, rayO: vec3f, centre: vec3f, R: f32, layer: i32, gx: vec2f, gy: vec2f ) -> ImpHit {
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
 var h: ImpHit;
 h.at = at;
 h.inside = all( uv2 >= vec2f( 0.0 ) ) && all( uv2 <= vec2f( 1.0 ) ) && along < 0.0;
 return h;
}
fn impAlbedoAt( h: ImpHit, layer: i32, gx: vec2f, gy: vec2f ) -> vec4f {
 if ( !h.inside ) { return vec4f( 0.0 ); }
 return textureSampleGrad( impAlbedo, smpCoral, h.at, layer, gx, gy );
}
fn impNormalAt( h: ImpHit, layer: i32, gx: vec2f, gy: vec2f ) -> vec3f {
 if ( !h.inside ) { return vec3f( 0.0, 1.0, 0.0 ); }
 return textureSampleGrad( impNormal, smpCoral, h.at, layer, gx, gy ).rgb * 2.0 - 1.0;
}
@fragment fn fs_impostor(input:OutI)->@location(0) vec4f {
 let scale = input.stretch.xyz * input.origin_scale.w;
 let R = input.bounds.y * IMP_PAD;
 let centre = vec3f( 0.0, input.bounds.x, 0.0 );
 let eyeO = input.eyeO;
 let rayO = rotateQInv( input.q, input.world - input.origin_scale.xyz ) / scale - eyeO;
 let layer = i32( input.bounds.w + 0.5 );
 // the quad spans one view per 2R like the tiles, so its gradients pick the mip (continuous across view changes)
 let gx = dpdx( input.quad ) / IMP_GRID; let gy = dpdy( input.quad ) / IMP_GRID;
 // boimp weighted_props over the three views, as two blends: (a, b) by wab, then that and c by s2. A view whose
 // weight in the result is exactly zero is not fetched (its terms are multiplied by zero), and the normals are
 // fetched only after the coverage cut: the same result with fewer fetches.
 let wab = input.blend.z; let s2 = input.blend.w;
 var ha: ImpHit; var hb: ImpHit; var hc: ImpHit;
 var a = vec4f( 0.0 ); var b = vec4f( 0.0 ); var c = vec4f( 0.0 );
 if ( wab > 0.0 && s2 > 0.0 ) { ha = impHit( input.tiles.xy, input.n0, eyeO, rayO, centre, R, layer, gx, gy ); a = impAlbedoAt( ha, layer, gx, gy ); }
 if ( wab < 1.0 && s2 > 0.0 ) { hb = impHit( input.tiles.zw, input.n1, eyeO, rayO, centre, R, layer, gx, gy ); b = impAlbedoAt( hb, layer, gx, gy ); }
 if ( s2 < 1.0 ) { hc = impHit( input.blend.xy, input.n2, eyeO, rayO, centre, R, layer, gx, gy ); c = impAlbedoAt( hc, layer, gx, gy ); }
 let ra = a.a * wab; let rb = b.a * ( 1.0 - wab ); let t1 = ra + rb;
 var ka = 0.0; var kb = 0.0; var ab = vec4f( 0.0 );
 if ( t1 > 0.0 ) { ka = ra / t1; kb = rb / t1; ab = vec4f( a.rgb * ka + b.rgb * kb, a.a * wab + b.a * ( 1.0 - wab ) ); }
 let r1 = ab.a * s2; let rc = c.a * ( 1.0 - s2 ); let t2 = r1 + rc;
 if ( t2 <= 0.0 ) { discard; }
 let k1 = r1 / t2; let kc = rc / t2;
 let coverage = ab.a * s2 + c.a * ( 1.0 - s2 );
 if ( coverage < 0.5 || fadedOut( input.clip.xy, input.stretch.w ) ) { discard; }
 let albedo = ab.rgb * k1 + c.rgb * kc;
 var nab = vec3f( 0.0 );
 if ( t1 > 0.0 ) {
  var n = vec3f( 0.0 );
  if ( ka > 0.0 ) { n += impNormalAt( ha, layer, gx, gy ) * ka; }
  if ( kb > 0.0 ) { n += impNormalAt( hb, layer, gx, gy ) * kb; }
  nab = n * inverseSqrt( max( dot( n, n ), 1e-10 ) );
 }
 var n = nab * k1;
 if ( kc > 0.0 ) { n += impNormalAt( hc, layer, gx, gy ) * kc; }
 let normal = n * inverseSqrt( max( dot( n, n ), 1e-10 ) );
 let N = normalize( rotateQ( input.q, normal / scale ) );
 return lit( albedo, N, vec3f( 0.0 ), 1.0, input.world );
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
