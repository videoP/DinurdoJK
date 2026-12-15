#ifndef TW_SHARED_CA6467FA5A6A
#define TW_SHARED_CA6467FA5A6A
// ---- depth (reversed-Z: 1 at the near plane, 0 at far / infinity)

// positive view-space distance along the view axis from a depth-buffer value
float viewDepth( float d ) {
	let v = mul( float4( 0.0, 0.0, d, 1.0 ), frame.invProj );
	return - v.z / v.w;
}

// uv (0..1, y down) + depth -> world / view position
float4 ndcFromUv( float2 uv, float d ) { return float4( uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0 ); }
float3 worldFromDepth( float2 uv, float d ) {
	let p = mul( ndcFromUv( uv, d ), frame.invViewProj );
	return p.xyz / p.w;
}
float3 viewFromDepth( float2 uv, float d ) {
	let p = mul( ndcFromUv( uv, d ), frame.invProj );
	return p.xyz / p.w;
}
// world direction of the camera ray through uv
float3 viewRay( float2 uv ) {
	let p = mul( ndcFromUv( uv, 0.5 ), frame.invViewProj );
	return normalize( p.xyz / p.w - frame.cameraPos );
}
// world position -> uv (y down) and depth
float3 projectToUv( float3 P ) {
	let c = mul( float4( P, 1.0 ), frame.viewProjNoJitter );
	let n = c.xyz / c.w;
	return float3( n.x * 0.5 + 0.5, 0.5 - n.y * 0.5, n.z );
}
bool isSky( float d ) { return d <= 0.0; }
#endif
