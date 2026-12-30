// Ported from WGSL; edit this file.
// DJK_ROW_MAJOR
#include "full_compat.slang"
#include "djk_shared/reef_receiver.slang"

struct Frame {
    float4x4 view_proj;
    float4 eye_time;
    float4 sun;
    float4 sun_color;
    float4 wind; // render height in pixels, 1 = 8-bit scene target
};

struct Out {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 data : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float fade : TEXCOORD3;
    // reef_tw::StillLight
    [[vk::location(4)]] float4 lightAt : TEXCOORD4;
    [[vk::location(5)]] float4 lightDirect : TEXCOORD5;
    [[vk::location(6)]] float3 lightAmbient : TEXCOORD6;
};

struct OutR {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] float3 normal : TEXCOORD1;
    [[vk::location(2)]] float4 data : TEXCOORD2;
    [[vk::location(3)]] float4 trueClip : TEXCOORD3;
};

struct OutI {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 world : TEXCOORD0;
    [[vk::location(1)]] nointerpolation float4 origin_scale : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float4 q : TEXCOORD2;
    [[vk::location(3)]] nointerpolation float4 bounds : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float4 stretch : TEXCOORD4;
    [[vk::location(5)]] float2 quad : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float3 eyeO : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float4 tiles : TEXCOORD7;
    [[vk::location(8)]] nointerpolation float4 blend : TEXCOORD8;
    [[vk::location(9)]] nointerpolation float3 n0 : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float3 n1 : TEXCOORD10;
    [[vk::location(11)]] nointerpolation float3 n2 : TEXCOORD11;
    // reef_tw::StillLight
    [[vk::location(12)]] float4 lightAt : TEXCOORD12;
    [[vk::location(13)]] float4 lightDirect : TEXCOORD13;
    [[vk::location(14)]] float3 lightAmbient : TEXCOORD14;
};

reef_tw::StillLight djk_make_light(float4 at, float4 direct, float3 ambient) { reef_tw::StillLight r; r.at = at; r.direct = direct; r.ambient = ambient; return r; }

struct ImpCard {
    float4 lo;
    float4 hi;
    bool square;
};

struct ImpHit {
    float2 at;
    bool inside;
};

ImpCard djk_make_ImpCard(float4 v_lo, float4 v_hi, bool v_square) { ImpCard r = (ImpCard)0; r.lo = v_lo; r.hi = v_hi; r.square = v_square; return r; }

[[vk::binding(0, 0)]] ConstantBuffer<Frame> frame : register(b0, space0);

[[vk::binding(1, 0)]] SamplerState smpCoral : register(s1, space0);

[[vk::binding(2, 0)]] Texture2DArray<float4> coralAlbedo : register(t2, space0);

[[vk::binding(3, 0)]] Texture2DArray<float4> coralNormal : register(t3, space0);

[[vk::binding(4, 0)]] Texture2DArray<float4> coralMaterial : register(t4, space0);

static const float PI = 3.141592653589793;

[[vk::binding(0, 2)]] Texture2D<float> opaqueDepth : register(t0, space2);

[[vk::binding(5, 0)]] Texture2DArray<float4> impAlbedo : register(t5, space0);

[[vk::binding(6, 0)]] Texture2DArray<float4> impNormal : register(t6, space0);

static const float IMP_GRID = 8.0;

static const float IMP_PAD = 1.04;

static const float IMP_TILE = 32.0;

static const float IMP_ALBEDO_TILE = 64.0;

static const uint IMP_MIPS = 4u;

static const uint IMP_STRIDE = 9u;

[[vk::binding(7, 0)]] StructuredBuffer<float4> impOutline : register(t7, space0);

uint djk_length_impOutline() { uint n, stride; impOutline.GetDimensions(n,stride); return n; }

float pow2(float x);

float pow4(float x);

float pow5(float x);

float3 rotateQ(float4 q, float3 v);

bool fadedOut(float2 pixel, float fade);

Out place(float3 pos, float3 normal, float4 data, float4 origin_scale, float4 q, float4 stretch_flex);

float3 reefRolloff(float3 c);

float4 lit(float3 c, float3 N, float3 thin, float ao, float3 world, float3 direct, float3 ambient);

float3 coralShade(float4 s0, float4 D, float3 N, float3 world, float2 uvDx, float2 uvDy, float3 dPx, float3 dPy, bool front, bool masked, float3 direct, float3 ambient);

float3 coralGlow(float4 D, float2 uvDx, float2 uvDy);

float3 refractedImage(float3 P, float level);

bool hiddenByOpaque(float4 clip, float4 trueClip);

uint impCardMip(float D, float R);

float2 impOctCorner(float h[8], uint i);

void impCardView(inout ImpCard card, float2 tile, float3 n, uint layer, uint mip, float3 cO, float RO, float4 origin_scale, float4 q, float3 scale, float3 eye, float3 centre, float3 back, float3 right, float3 up, float R, float D);

float2 impCardCorner(ImpCard card, uint vi);

float3 rotateQInv(float4 q, float3 v);

float3 impWeights(float2 f);

float3 impViewNormal(float2 tile);

ImpHit impHit(float2 tile, float3 n, float3 eyeO, float3 rayO, float3 centre, float R, int layer, float2 gx, float2 gy);

float4 impAlbedoAt(ImpHit h, int layer, float2 gx, float2 gy);

float3 impNormalAt(ImpHit h, int layer, float2 gx, float2 gy);


float pow2(float x) {
return x * x;
}


float pow4(float x) {
let y = x * x; return y * y;
}


float pow5(float x) {
let y = x * x; return y * y * x;
}


float3 rotateQ(float4 q, float3 v) {
return v + cross( q.xyz, cross( q.xyz, v ) + v * q.w ) * 2.0;
}


bool fadedOut(float2 pixel, float fade) {
return fade > 0.0 && frac( 52.9829189 * frac( dot( pixel, float2( 0.06711056, 0.00583715 ) ) ) ) < fade;
}


[shader("vertex")]
Out vs([[vk::location(0)]] float3 pos : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float4 data : TEXCOORD2, [[vk::location(3)]] float4 origin_scale : TEXCOORD3, [[vk::location(4)]] float4 q : TEXCOORD4, [[vk::location(5)]] float4 colors_info : TEXCOORD5, [[vk::location(6)]] float4 stretch_flex : TEXCOORD6, [[vk::location(7)]] float4 map_ambient : TEXCOORD7) {
Out o = place( pos, normal, data, origin_scale, q, stretch_flex );
 let light = reef_tw::stillLight( o.world * 40.0 );
 o.lightAt = light.at; o.lightDirect = light.direct; o.lightAmbient = light.ambient * map_ambient.rgb;
 return o;
}


Out place(float3 pos, float3 normal, float4 data, float4 origin_scale, float4 q, float4 stretch_flex) {
Out o = (Out)0;
 let scale=stretch_flex.xyz * origin_scale.w;
 let p=pos*scale;
 o.data=data; o.fade=stretch_flex.w;
 o.normal=normalize(rotateQ(q, normal/scale));
 let world=rotateQ(q,p)+origin_scale.xyz;
 o.world=world; o.clip=mul(float4(world*40.0,1.0), frame.view_proj); return o;
}


[shader("fragment")]
float4 fs_wireframe() : SV_Target0 {
return float4(1.0, 0.75, 0.12, 1.0);
}


float3 reefRolloff(float3 c) {
if (frame.wind.y > 0.5) { return reef_tw::twHighlightRolloff(c); }
 return c;
}


// ambient: the map's light where the coral stands, dimmed by the water and by what shades the point.
float4 lit(float3 c, float3 N, float3 thin, float ao, float3 world, float3 direct, float3 ambient) {
let diffuse=max(dot(N,frame.sun.xyz),0.0);
 let lamp=c*reef_tw::lamp(world*40.0,N);
 return float4(max(c*(0.56+0.44*ao)*ambient+ (c*diffuse+thin)*frame.sun_color.rgb*frame.sun.w*direct+lamp,float3(0.0)),1.0);
}


// s0: the albedo map at D
float3 coralShade(float4 s0, float4 D, float3 N, float3 world, float2 uvDx, float2 uvDy, float3 dPx, float3 dPy, bool front, bool masked, float3 direct, float3 ambient) {
let layer = int( D.x + 0.5 );
 let pbr = frame.sun_color.w > 0.5;
 let metal = djk_select( s0.a, 0.0, masked );
 if (( !pbr )) {
  return reefRolloff( lit( s0.rgb * lerp( 0.6, 1.0, D.y ), N, float3( 0.0 ), D.y, world, direct, ambient ).rgb );
 }
 let nxy = textureSampleGrad( coralNormal, smpCoral, D.zw, layer, uvDx, uvDy ).xy * 2.0 - 1.0;
 let mtl = textureSampleGrad( coralMaterial, smpCoral, D.zw, layer, uvDx, uvDy );
 let r1 = cross( dPy, N ); let r2 = cross( N, dPx );
 let det = dot( dPx, r1 );
 let invDet = djk_select( 0.0, 1.0 / det, abs( det ) > 1e-24 );
 let gu = ( r1 * uvDx.x + r2 * uvDy.x ) * invDet;
 let gv = ( r1 * uvDx.y + r2 * uvDy.y ) * invDet;
 let Tn = gu * rsqrt( max( dot( gu, gu ), 1e-30 ) );
 let Bn = -gv * rsqrt( max( dot( gv, gv ), 1e-30 ) );
 let n = normalize( ( Tn * nxy.x + Bn * nxy.y ) * djk_select( -1.0, 1.0, front ) + N * sqrt( max( 1.0 - dot( nxy, nxy ), 0.0 ) ) );
 let occ = D.y;
 let c = lit( s0.rgb * lerp( 0.6, 1.0, occ ), n, float3( 0.0 ), occ, world, direct, ambient );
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
 
 let f0 = lerp( float3( 0.04 ), s0.rgb, metal );
 let fres = f0 + ( float3( 1.0 ) - f0 ) * pow5( 1.0 - clamp( dot( H, V ), 0.0, 1.0 ) );
 
 let spec = ggx * vis * fres * ndl * PI * frame.sun_color.rgb * frame.sun.w * direct;
 return reefRolloff( c.rgb + spec + mtl.rgb );
}


float3 coralGlow(float4 D, float2 uvDx, float2 uvDy) {
return textureSampleGrad( coralMaterial, smpCoral, D.zw, int( D.x + 0.5 ), uvDx, uvDy ).rgb;
}


[shader("fragment")]
float4 fs_glow_hard(Out input) : SV_Target0 {
return float4( coralGlow( input.data, ddx( input.data.zw ), ddy( input.data.zw ) ), 1.0 );
}


[shader("fragment")]
float4 fs_glow_soft(Out input) : SV_Target0 {
if (( fadedOut( input.clip.xy, input.fade ) )) { discard; }
 let uvDx = ddx( input.data.zw ); let uvDy = ddy( input.data.zw );
 let glow = coralGlow( input.data, uvDx, uvDy );
 if (( textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, int( input.data.x + 0.5 ), uvDx, uvDy ).a < 0.5 )) { discard; }
 return float4( glow, 1.0 );
}


float3 refractedImage(float3 P, float level) {
let E = frame.eye_time.xyz;
 let a = E.y - level; let b = level - P.y;
 let dxz = P.xz - E.xz; let D = length( dxz );
 if (( a <= 0.0 || b <= 0.0 || D < 1e-4 )) { return P; }
 var lo = 0.0; var hi = D;
 for ( var i = 0; i < 14; i++ ) {
  let x = 0.5 * ( lo + hi );
  let f = x * rsqrt( x * x + a * a ) - 1.333 * ( D - x ) * rsqrt( ( D - x ) * ( D - x ) + b * b );
  if (( f > 0.0 )) { hi = x; } else { lo = x; }
 }
 let x = 0.5 * ( lo + hi ) / D;
 return float3( E.x + dxz.x * x, level, E.z + dxz.y * x );
}


[shader("vertex")]
OutR vs_refracted([[vk::location(0)]] float3 pos : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float4 data : TEXCOORD2, [[vk::location(3)]] float4 origin_scale : TEXCOORD3, [[vk::location(4)]] float4 q : TEXCOORD4, [[vk::location(5)]] float4 colors_info : TEXCOORD5, [[vk::location(6)]] float4 stretch_flex : TEXCOORD6) {
let o = place( pos, normal, data, origin_scale, q, stretch_flex );
 OutR r = (OutR)0;
 r.world = o.world; r.normal = o.normal; r.data = o.data; r.trueClip = o.clip;
 r.clip = mul(float4( refractedImage( o.world, colors_info.x ) * 40.0, 1.0 ), frame.view_proj);
 return r;
}


bool hiddenByOpaque(float4 clip, float4 trueClip) {
let dims = float2( textureDimensions( opaqueDepth ) );
 let ndc = trueClip.xyz / trueClip.w;
 let px = clamp( int2( ( ndc.xy * float2( 0.5, -0.5 ) + 0.5 ) * dims ), int2( 0 ), int2( dims ) - 1 );
 let d = textureLoad( opaqueDepth, px, 0 );
 let behind = ndc.z + max( fwidth( ndc.z ), d * 1e-4 ) < d;
 let s = textureLoad( opaqueDepth, int2( clip.xy ), 0 );
 let blocked = s > clip.z + max( fwidth( clip.z ), clip.z * 1e-4 );
 return behind || blocked;
}


[shader("fragment")]
float4 fs_glow_hard_copy(OutR input) : SV_Target0 {
let hidden = hiddenByOpaque( input.clip, input.trueClip );
 let glow = coralGlow( input.data, ddx( input.data.zw ), ddy( input.data.zw ) );
 if (( hidden )) { discard; }
 return float4( glow, 1.0 );
}


[shader("fragment")]
float4 fs_glow_soft_copy(OutR input) : SV_Target0 {
let hidden = hiddenByOpaque( input.clip, input.trueClip );
 let uvDx = ddx( input.data.zw ); let uvDy = ddy( input.data.zw );
 let glow = coralGlow( input.data, uvDx, uvDy );
 if (( hidden || textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, int( input.data.x + 0.5 ), uvDx, uvDy ).a < 0.5 )) { discard; }
 return float4( glow, 1.0 );
}


[shader("vertex")]
OutI vs_impostor(uint vi : SV_VulkanVertexID, [[vk::location(3)]] float4 origin_scale : TEXCOORD3, [[vk::location(4)]] float4 q : TEXCOORD4, [[vk::location(5)]] float4 bounds : TEXCOORD5, [[vk::location(6)]] float4 stretch : TEXCOORD6, [[vk::location(7)]] float4 map_ambient : TEXCOORD7) {
OutI o = (OutI)0;
 let scale = stretch.xyz * origin_scale.w;
 let centre = origin_scale.xyz + rotateQ( q, float3( 0.0, bounds.x, 0.0 ) * scale );
 let R = bounds.y * IMP_PAD * max( scale.x, max( scale.y, scale.z ) );
 let eye = frame.eye_time.xyz;
 let back = normalize( eye - centre );
 let side = djk_select( float3( 0.0, 1.0, 0.0 ), float3( 0.0, 0.0, 1.0 ), abs( back.y ) > 0.99 );
 let right = normalize( cross( side, back ) );
 let up = cross( back, right );
 
 let eyeO = rotateQInv( q, eye - origin_scale.xyz ) / scale;
 let dir = normalize( max( normalize( eyeO - float3( 0.0, bounds.x, 0.0 ) ), float3( -1.0, 0.0, -1.0 ) ) );
 let oct = dir / ( abs( dir.x ) + abs( dir.y ) + abs( dir.z ) );
 let grid = ( float2( oct.x + oct.z, oct.z - oct.x ) + 1.0 ) * 0.5 * ( IMP_GRID - 1.0 );
 let t0 = clamp( floor( grid ), float2( 0.0 ), float2( IMP_GRID - 2.0 ) );
 let f = clamp( grid - t0, float2( 0.0 ), float2( 1.0 ) );
 let w = impWeights( f );
 let t1 = t0 + djk_select( float2( 0.0, 1.0 ), float2( 1.0, 0.0 ), f.x >= f.y );
 let t2 = t0 + float2( 1.0, 1.0 );
 let wab = w.x / max( w.x + w.y, 1e-4 ); let s2 = ( w.x + w.y ) / ( w.x + w.y + w.z );
 o.eyeO = eyeO;
 o.tiles = float4( t0, t1 );
 o.blend = float4( t2, wab, s2 );
 o.n0 = impViewNormal( t0 ); o.n1 = impViewNormal( t1 ); o.n2 = impViewNormal( t2 );
 
 var card = djk_make_ImpCard( float4( -1e9 ), float4( -1e9 ), false );
 let layer = uint( bounds.w + 0.5 );
 let D = distance( eye, centre );
 let mip = impCardMip( D, R );
 let cO = float3( 0.0, bounds.x, 0.0 ); let RO = bounds.y * IMP_PAD;
 if (( wab > 0.0 && s2 > 0.0 )) { impCardView( card, t0, o.n0, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 if (( wab < 1.0 && s2 > 0.0 )) { impCardView( card, t1, o.n1, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 if (( s2 < 1.0 )) { impCardView( card, t2, o.n2, layer, mip, cO, RO, origin_scale, q, scale, eye, centre, back, right, up, R, D ); }
 let corner = impCardCorner( card, vi );
 let p = centre + ( right * corner.x + up * corner.y ) * R;
 let ray = normalize( eye - p );
 
 let t = min( dot( centre + back * R - p, back ) / dot( ray, back ), max( length( eye - p ) - 0.2, 0.0 ) );
 let front = p + ray * t;
 o.world = front; o.clip = mul(float4( front * 40.0, 1.0 ), frame.view_proj);
 o.origin_scale = origin_scale; o.q = q; o.bounds = bounds; o.stretch = stretch;
 o.quad = corner * 0.5;
 let light = reef_tw::stillLight( front * 40.0 );
 o.lightAt = light.at; o.lightDirect = light.direct; o.lightAmbient = light.ambient * map_ambient.rgb;
 return o;
}


uint impCardMip(float D, float R) {
let height = frame.wind.x;
 let vp = frame.view_proj;
 let py = length( float3( vp[0].y, vp[1].y, vp[2].y ) ) / max( length( float3( vp[0].w, vp[1].w, vp[2].w ) ), 1e-12 );
 let f = 0.5 * height * py;
 if (( f <= 0.0 )) { return IMP_MIPS - 1u; }
 let lod = log2( IMP_ALBEDO_TILE * ( D * D + 2.0 * R * R ) / max( 2.0 * R * f * D, 1e-12 ) );
 return uint( clamp( ceil( lod + 0.1 ), 0.0, float( IMP_MIPS - 1u ) ) );
}


float2 impOctCorner(float h[8], uint i) {
let a = float( i ) * 0.7853981634; let b = a + 0.7853981634;
 var hv = h;
 let hi = hv[i & 7u]; let hj = hv[( i + 1u ) & 7u];
 return float2( hi * sin( b ) - hj * sin( a ), hj * cos( a ) - hi * cos( b ) ) * 1.4142135624;
}


void impCardView(inout ImpCard card, float2 tile, float3 n, uint layer, uint mip, float3 cO, float RO, float4 origin_scale, float4 q, float3 scale, float3 eye, float3 centre, float3 back, float3 right, float3 up, float R, float D) {
let view = ( layer * uint( IMP_GRID * IMP_GRID ) + uint( tile.y ) * uint( IMP_GRID ) + uint( tile.x ) ) * IMP_STRIDE;
 let s0 = impOutline[view + mip * 2u]; let s1 = impOutline[view + mip * 2u + 1u];
 if (( s0.x + s1.x < 0.0 )) { return; }
 let zr = impOutline[view + IMP_STRIDE - 1u];
 float h[8] = { s0.x, s0.y, s0.z, s0.w, s1.x, s1.y, s1.z, s1.w };
 let upHint = djk_select( float3( 0.0, 1.0, 0.0 ), float3( 0.0, 0.0, 1.0 ), abs( n.y ) > 0.99 );
 let r = normalize( cross( n, -upHint ) );
 let u = normalize( cross( r, n ) );
 for ( var i = 0u; i < 8u; i++ ) {
  let c = impOctCorner( h, i );
  for ( var k = 0u; k < 2u; k++ ) {
   let P = cO + ( r * c.x + u * c.y + n * djk_select( zr.x, zr.y, k == 1u ) ) * RO;
   let Pw = origin_scale.xyz + rotateQ( q, P * scale );
   let along = dot( eye - Pw, back );
   if (( along < 0.05 * D )) { card.square = true; return; }
   let Q = eye + ( Pw - eye ) * ( D / along ) - centre;
   let x = dot( Q, right ) / R; let y = dot( Q, up ) / R;
   let s = float4( x, ( x + y ) * 0.7071067812, y, ( y - x ) * 0.7071067812 );
   card.lo = max( card.lo, s ); card.hi = max( card.hi, -s );
  }
 }
}


float2 impCardCorner(ImpCard card, uint vi) {
var lo = card.lo; var hi = card.hi;
 if (( card.square )) { lo = float4( 1.0, 1.4142135624, 1.0, 1.4142135624 ); hi = lo; }
 
 if (( lo.x + hi.x < 0.0 )) { return float2( 0.0 ); }
 let limit = float4( 1.0, 1.4142135624, 1.0, 1.4142135624 );
 lo = min( lo, limit ); hi = min( hi, limit );
 float h[8] = { lo.x, lo.y, lo.z, lo.w, hi.x, hi.y, hi.z, hi.w };
 
 for ( var it = 0; it < 2; it++ ) {
  for ( var i = 0u; i < 8u; i++ ) { h[i] = min( h[i], ( h[( i + 7u ) & 7u] + h[( i + 1u ) & 7u] ) * 0.7071067812 ); }
 }
 return impOctCorner( h, vi & 7u );
}


float3 rotateQInv(float4 q, float3 v) {
return rotateQ( float4( -q.xyz, q.w ), v );
}


float3 impWeights(float2 f) {
let r = float3( 1.0 - max( f.x, f.y ), abs( f.x - f.y ), min( f.x, f.y ) );
 return r / ( r.x + r.y + r.z );
}


float3 impViewNormal(float2 tile) {
let g = tile / ( IMP_GRID - 1.0 );
 let x = g.x - g.y; let z = -1.0 + g.x + g.y;
 return normalize( float3( x, 1.0 - abs( x ) - abs( z ), z ) );
}


ImpHit impHit(float2 tile, float3 n, float3 eyeO, float3 rayO, float3 centre, float R, int layer, float2 gx, float2 gy) {
let upHint = djk_select( float3( 0.0, 1.0, 0.0 ), float3( 0.0, 0.0, 1.0 ), abs( n.y ) > 0.99 );
 let r = normalize( cross( n, -upHint ) );
 let u = normalize( cross( r, n ) );
 let along = dot( rayO, n );
 let hit = eyeO + rayO * ( dot( centre - eyeO, n ) / along ) - centre;
 let hitF = eyeO + rayO * ( dot( centre + n * R - eyeO, n ) / along ) - centre - n * R;
 let uv = float2( dot( hit, r ), dot( hit, u ) ) / ( 2.0 * R ) + 0.5;
 let uvF = float2( dot( hitF, r ), dot( hitF, u ) ) / ( 2.0 * R ) + 0.5;
 let edge = 0.5 / IMP_TILE;
 let depth = textureSampleGrad( impNormal, smpCoral, ( tile + clamp( uv, float2( edge ), float2( 1.0 - edge ) ) ) / IMP_GRID, layer, gx, gy ).a * 2.0 - 1.0;
 let uv2 = uv + depth * ( uvF - uv );
 let at = ( tile + clamp( uv2, float2( edge ), float2( 1.0 - edge ) ) ) / IMP_GRID;
 ImpHit h = (ImpHit)0;
 h.at = at;
 h.inside = all( uv2 >= float2( 0.0 ) ) && all( uv2 <= float2( 1.0 ) ) && along < 0.0;
 return h;
}


float4 impAlbedoAt(ImpHit h, int layer, float2 gx, float2 gy) {
if (( !h.inside )) { return float4( 0.0 ); }
 return textureSampleGrad( impAlbedo, smpCoral, h.at, layer, gx, gy );
}


float3 impNormalAt(ImpHit h, int layer, float2 gx, float2 gy) {
if (( !h.inside )) { return float3( 0.0, 1.0, 0.0 ); }
 return textureSampleGrad( impNormal, smpCoral, h.at, layer, gx, gy ).rgb * 2.0 - 1.0;
}


[shader("fragment")]
float4 fs_impostor(OutI input) : SV_Target0 {
    reefPrepare(input.world*40.0);
let scale = input.stretch.xyz * input.origin_scale.w;
 let R = input.bounds.y * IMP_PAD;
 let centre = float3( 0.0, input.bounds.x, 0.0 );
 let eyeO = input.eyeO;
 let rayO = rotateQInv( input.q, input.world - input.origin_scale.xyz ) / scale - eyeO;
 let layer = int( input.bounds.w + 0.5 );
 
 let gx = ddx( input.quad ) / IMP_GRID; let gy = ddy( input.quad ) / IMP_GRID;
 
 
 
 let wab = input.blend.z; let s2 = input.blend.w;
 ImpHit ha = (ImpHit)0; ImpHit hb = (ImpHit)0; ImpHit hc = (ImpHit)0;
 var a = float4( 0.0 ); var b = float4( 0.0 ); var c = float4( 0.0 );
 if (( wab > 0.0 && s2 > 0.0 )) { ha = impHit( input.tiles.xy, input.n0, eyeO, rayO, centre, R, layer, gx, gy ); a = impAlbedoAt( ha, layer, gx, gy ); }
 if (( wab < 1.0 && s2 > 0.0 )) { hb = impHit( input.tiles.zw, input.n1, eyeO, rayO, centre, R, layer, gx, gy ); b = impAlbedoAt( hb, layer, gx, gy ); }
 if (( s2 < 1.0 )) { hc = impHit( input.blend.xy, input.n2, eyeO, rayO, centre, R, layer, gx, gy ); c = impAlbedoAt( hc, layer, gx, gy ); }
 let ra = a.a * wab; let rb = b.a * ( 1.0 - wab ); let t1 = ra + rb;
 var ka = 0.0; var kb = 0.0; var ab = float4( 0.0 );
 if (( t1 > 0.0 )) { ka = ra / t1; kb = rb / t1; ab = float4( a.rgb * ka + b.rgb * kb, a.a * wab + b.a * ( 1.0 - wab ) ); }
 let r1 = ab.a * s2; let rc = c.a * ( 1.0 - s2 ); let t2 = r1 + rc;
 if (( t2 <= 0.0 )) { discard; }
 let k1 = r1 / t2; let kc = rc / t2;
 let coverage = ab.a * s2 + c.a * ( 1.0 - s2 );
 if (( coverage < 0.5 || fadedOut( input.clip.xy, input.stretch.w ) )) { discard; }
 let albedo = ab.rgb * k1 + c.rgb * kc;
 var nab = float3( 0.0 );
 if (( t1 > 0.0 )) {
  var n = float3( 0.0 );
  if (( ka > 0.0 )) { n += impNormalAt( ha, layer, gx, gy ) * ka; }
  if (( kb > 0.0 )) { n += impNormalAt( hb, layer, gx, gy ) * kb; }
  nab = n * rsqrt( max( dot( n, n ), 1e-10 ) );
 }
 var n = nab * k1;
 if (( kc > 0.0 )) { n += impNormalAt( hc, layer, gx, gy ) * kc; }
 let normal = n * rsqrt( max( dot( n, n ), 1e-10 ) );
 let N = normalize( rotateQ( input.q, normal / scale ) );
 let light = djk_make_light( input.lightAt, input.lightDirect, input.lightAmbient );
 var shade = 1.0; let direct = reef_tw::stillDirect( light, input.world * 40.0, true, shade );
 return float4( reefRolloff( lit( albedo, N, float3( 0.0 ), 1.0, input.world, direct, light.ambient * shade ).rgb ), 1.0 );
}


[shader("fragment")]
float4 fs_hard(Out input, bool front : SV_IsFrontFace) : SV_Target0 {
    reefPrepare(input.world*40.0);
let N=normalize(input.normal);
 let uvDx=ddx(input.data.zw); let uvDy=ddy(input.data.zw);
 let dPx=ddx(input.world); let dPy=ddy(input.world);
 let s0 = textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, int( input.data.x + 0.5 ), uvDx, uvDy );
 let light = djk_make_light( input.lightAt, input.lightDirect, input.lightAmbient );
 var shade = 1.0; let direct = reef_tw::stillDirect( light, input.world*40.0, false, shade );
 return float4( coralShade( s0, input.data, N, input.world, uvDx, uvDy, dPx, dPy, front, false, direct, light.ambient * shade ), 1.0 );
}


[shader("fragment")]
float4 fs_soft(Out input, bool front : SV_IsFrontFace) : SV_Target0 {
    reefPrepare(input.world*40.0);
let N=normalize(input.normal)*djk_select(-1.0,1.0,front);
 let uvDx=ddx(input.data.zw); let uvDy=ddy(input.data.zw);
 let dPx=ddx(input.world); let dPy=ddy(input.world);
 let s0 = textureSampleGrad( coralAlbedo, smpCoral, input.data.zw, int( input.data.x + 0.5 ), uvDx, uvDy );
 // The cutout before the lighting. The derivatives above are already taken.
 if (( s0.a < 0.5 || fadedOut( input.clip.xy, input.fade ) )) { discard; }
 let light = djk_make_light( input.lightAt, input.lightDirect, input.lightAmbient );
 var shade = 1.0; let direct = reef_tw::stillDirect( light, input.world*40.0, false, shade );
 return float4( coralShade( s0, input.data, N, input.world, uvDx, uvDy, dPx, dPy, front, true, direct, light.ambient * shade ), 1.0 );
}


// The shadow map (tw_fish_shadow.slang twCoralShadow). Here `frame` holds eye_time = window centre (x, z), its
// height, 1 / width in metres; sun = slope (x, z), the water plane in metres. Every coral of the window is drawn,
// so what is stored is the highest one along each ray.
struct ShadowVary {
    float4 clip : SV_Position;
    [[vk::location(0)]] float3 uv : TEXCOORD0;
    // strength, stored height, stored height of the bed (life_shadows.slang; the receivers' map has no room for it)
    [[vk::location(1)]] float3 caster : TEXCOORD1;
};


[shader("vertex")]
ShadowVary vs_shadow([[vk::location(0)]] float3 pos : TEXCOORD0, [[vk::location(1)]] float3 normal : TEXCOORD1, [[vk::location(2)]] float4 data : TEXCOORD2, [[vk::location(3)]] float4 origin_scale : TEXCOORD3, [[vk::location(4)]] float4 q : TEXCOORD4, [[vk::location(5)]] float4 colors_info : TEXCOORD5, [[vk::location(6)]] float4 stretch_flex : TEXCOORD6) {
let world = rotateQ( q, pos * stretch_flex.xyz * origin_scale.w ) + origin_scale.xyz;
 let rise = world.y - frame.sun.z - frame.eye_time.z;
 let at = ( world.xz - frame.sun.xy * rise - frame.eye_time.xy ) * frame.eye_time.w;
 ShadowVary o = (ShadowVary)0;
 o.clip = float4( at.x * 2.0, at.y * -2.0, 0.5, 1.0 );
 o.uv = float3( data.zw, data.x );
 let heights = clamp( float2( rise, origin_scale.y - frame.sun.z - frame.eye_time.z ) + 16.0, float2( 0.0 ), float2( 64.0 ) ); // TW_CORAL_SHADOW_BASE
 o.caster = float3( colors_info.y, heights );
 return o;
}


[shader("fragment")]
float4 fs_shadow_hard(ShadowVary i) : SV_Target0 {
return float4( 1.0, i.caster.yz, 0.0 ) * i.caster.x;
}


// Cut-out corals: a texel wider than a branch keeps the share the branch covers.
[shader("fragment")]
float4 fs_shadow_soft(ShadowVary i) : SV_Target0 {
let coverage = coralAlbedo.Sample( smpCoral, float3( i.uv.xy, float( int( i.uv.z + 0.5 ) ) ) ).a;
 if (( coverage < 0.05 )) { discard; }
 return float4( 1.0, i.caster.yz, 0.0 ) * ( coverage * i.caster.x );
}
