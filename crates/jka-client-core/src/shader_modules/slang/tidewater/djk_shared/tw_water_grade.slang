// Ponlai's display grade on the water's own light, beside its sky's:
// bsp_display.slang `sdr_grade`, the same numbers. Lakes read this file
// too (blue-water-gpu lakes.rs); surface_fog.wgsl holds the Blue Water / Hybrid copy.
// The including shader binds `water_grade` and `water_grade_lut`.
struct DjkWaterGrade {
	float4 mode; // x: 0 off, 1 the target takes display values, 2 linear ones; y: exposure of the water's own light
	float4 g[14]; // Display::water_grade
};
float3 djkGradeColumns( int i, float3 v ) {
	return water_grade.g[i].xyz * v.x + water_grade.g[i + 1].xyz * v.y + water_grade.g[i + 2].xyz * v.z;
}
// own: the share of `color` that is the water's own light. The rest is the ungraded map seen
// through it, so the grade fades out with the water at a shore. map: that map light in `color`,
// already at the scene's brightness: the exposure is not for it.
float3 djkWaterGrade( float3 color, float3 map, float own, SamplerState linearSampler ) {
	if ( water_grade.mode.x < 0.5 || own <= 0.0 ) { return color; }
	float3 luma = float3( 0.2126, 0.7152, 0.0722 );
	float3 rgb = max( map + ( color - map ) * water_grade.mode.y, 0.0 );
	float3 b = djkGradeColumns( 0, rgb );
	float hi = max( max( b.x, b.y ), b.z );
	float cool = smoothstep( water_grade.g[3].z, water_grade.g[3].w, ( b.z - b.x ) / max( hi - min( min( b.x, b.y ), b.z ), 0.000001 ) );
	rgb += ( dot( rgb, luma ) - rgb ) * ( water_grade.g[3].x * lerp( 1.0, cool, water_grade.g[3].y ) );
	float4 shade = water_grade.g[12];
	rgb *= exp2( min( log2( max( dot( rgb, luma ), 0.000001 ) ) - log2( shade.x ), 0.0 ) * shade.y );
	float3 x = max( djkGradeColumns( 4, rgb ), 0.0 );
	float4 n = water_grade.g[10];
	float4 d = water_grade.g[11];
	float3 y = saturate( djkGradeColumns( 7, saturate( ( ( ( x * n.x + n.y ) * x + n.z ) * x ) / ( ( ( x * d.x + d.y ) * x + d.z ) * x + 1.0 ) ) ) );
	float3 t = water_grade_lut.SampleLevel( linearSampler, sqrt( y ) * 0.96875 + 0.015625, 0.0 ).rgb;
	rgb = t * t;
	float l = dot( rgb, luma );
	float4 grey = water_grade.g[13];
	rgb = saturate( lerp( rgb, float3( l, l, l ), grey.x * smoothstep( grey.y, grey.z, l ) * shade.z ) );
	rgb = lerp( rgb * 4.5, pow( max( rgb, 0.018 ), 0.45 ) * 1.099 - 0.099, step( 0.018, rgb ) );
	if ( water_grade.mode.x > 1.5 ) {
		rgb = lerp( rgb / 12.92, pow( ( max( rgb, 0.04045 ) + 0.055 ) / 1.055, 2.4 ), step( 0.04045, rgb ) );
	}
	return lerp( color, rgb, saturate( own ) );
}
