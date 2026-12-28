#ifndef TW_FISH_SHADOW
#define TW_FISH_SHADOW
// Fish and coral shadows (ocean/tidewater/fish_shadow.rs): maps along the refracted sun, for the surfaces under
// water and the light shafts. DinurdoJK's own: Tidewater's fish cast none.
// map: x = coverage, y = coverage * caster height, with mips.
// at: window centre (x, z), its height, 1 / width (0 = no map). slope: sideways metres per metre up the ray.
static const float TW_FISH_SHADOW_TEXELS = 1024.0;
static const float TW_FISH_SHADOW_BASE = 32.0; // added to the stored heights to keep them positive

float2 twFishShadowUv(float4 at, float4 slope, float3 P) {
	return ( P.xz - slope.xy * ( P.y - at.z ) - at.xy ) * at.w + 0.5;
}
// 0 lit .. 1 in full shadow
float twFishShadow(Texture2D<float4> map, float4 at, float4 slope, float3 P) {
	if ( at.w <= 0.0 ) { return 0.0; }
	let uv = twFishShadowUv( at, slope, P );
	let edge = max( abs( uv.x - 0.5 ), abs( uv.y - 0.5 ) ) * 2.0;
	if ( edge >= 1.0 ) { return 0.0; }
	// one coarse lookup finds the casters round this point and their height; most points end here
	let casters = map.SampleLevel( smpLinearClamp, uv, 4.0 ).xy;
	if ( casters.x < 0.002 ) { return 0.0; }
	let gap = casters.y / casters.x - TW_FISH_SHADOW_BASE - ( P.y - at.z );
	if ( gap <= 0.03 ) { return 0.0; }
	// the sun's disc and the water's forward scattering soften the edge with distance
	let blur = ( 0.03 + gap * 0.035 ) * at.w;
	let level = clamp( log2( max( blur * TW_FISH_SHADOW_TEXELS, 1.0 ) ) - 0.5, 0.0, 6.0 );
	let o = blur * 0.5;
	let covered = map.SampleLevel( smpLinearClamp, uv + float2( o, o * 0.4 ), level ).x
		+ map.SampleLevel( smpLinearClamp, uv + float2( - o * 0.4, o ), level ).x
		+ map.SampleLevel( smpLinearClamp, uv + float2( - o, - o * 0.4 ), level ).x
		+ map.SampleLevel( smpLinearClamp, uv + float2( o * 0.4, - o ), level ).x;
	return covered * 0.25 * smoothstep( 0.03, 0.2, gap ) * ( 1.0 - smoothstep( 0.8, 1.0, edge ) );
}

// The corals' map: the same layout, but redrawn only when the corals, the sun or the window change. They stand
// close together and shade themselves, so each lookup compares its own caster height.
static const float TW_CORAL_SHADOW_TEXELS = 2048.0;
static const float TW_CORAL_SHADOW_BASE = 16.0; // reef_generated.slang vs_shadow
float _twCoralTap(Texture2D<float4> map, float2 uv, float level, float height, float bias) {
	let c = map.SampleLevel( smpLinearClamp, uv, level ).xy;
	let gap = c.y / max( c.x, 1e-4 ) - height;
	// the map holds one height per ray: far below its caster (another floor) the shadow ends
	return c.x * smoothstep( bias, bias * 2.0 + 0.05, gap ) * ( 1.0 - smoothstep( 8.0, 14.0, gap ) );
}
// bias: metres a caster must rise over P. 0 lit .. 1 in full shadow
float twCoralShadow(Texture2D<float4> map, float4 at, float4 slope, float3 P, float bias) {
	if ( at.w <= 0.0 ) { return 0.0; }
	let uv = twFishShadowUv( at, slope, P );
	let edge = max( abs( uv.x - 0.5 ), abs( uv.y - 0.5 ) ) * 2.0;
	if ( edge >= 1.0 ) { return 0.0; }
	let casters = map.SampleLevel( smpLinearClamp, uv, 4.0 ).xy;
	if ( casters.x < 0.002 ) { return 0.0; }
	let height = P.y - at.z + TW_CORAL_SHADOW_BASE;
	let blur = ( 0.03 + clamp( casters.y / casters.x - height, 0.0, 14.0 ) * 0.035 ) * at.w;
	let level = clamp( log2( max( blur * TW_CORAL_SHADOW_TEXELS, 1.0 ) ) - 0.5, 0.0, 6.0 );
	let o = blur * 0.5;
	let covered = _twCoralTap( map, uv + float2( o, o * 0.4 ), level, height, bias )
		+ _twCoralTap( map, uv + float2( - o * 0.4, o ), level, height, bias )
		+ _twCoralTap( map, uv + float2( - o, - o * 0.4 ), level, height, bias )
		+ _twCoralTap( map, uv + float2( o * 0.4, - o ), level, height, bias );
	return covered * 0.25 * ( 1.0 - smoothstep( 0.8, 1.0, edge ) );
}
// One soft lookup, for the light shafts.
float twCoralShadowCoarse(Texture2D<float4> map, float4 at, float4 slope, float3 P) {
	if ( at.w <= 0.0 ) { return 0.0; }
	let uv = twFishShadowUv( at, slope, P );
	let edge = max( abs( uv.x - 0.5 ), abs( uv.y - 0.5 ) ) * 2.0;
	if ( edge >= 1.0 ) { return 0.0; }
	return _twCoralTap( map, uv, 3.0, P.y - at.z + TW_CORAL_SHADOW_BASE, 0.1 ) * ( 1.0 - smoothstep( 0.8, 1.0, edge ) );
}
#endif
