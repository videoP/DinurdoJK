#ifndef TW_SHARED_0B4DC046558F
#define TW_SHARED_0B4DC046558F
// ---- surface

struct Surface {
	float3 albedo;
	float alpha;
	float3 normal;      // world space, shading normal
	float roughness;
	float3 emissive;
	float metalness;
	float3 translucency; // fraction of the direct light transmitted through thin foliage (x lightColor)
	float ao;
	float3 sheenColor;
	float specularIntensity;
	float clearcoat;
	float clearcoatRoughness;
	float sheenRoughness;
	float ior;
	float3 clearcoatNormal;
	float envIntensity;
};

Surface defaultSurface( float3 N ) {
	Surface s = {};
	s.albedo = (float3)(1.0); s.alpha = 1.0; s.normal = N; s.roughness = 1.0; s.metalness = 0.0;
	s.emissive = (float3)(0.0); s.translucency = (float3)(0.0); s.ao = 1.0; s.sheenColor = (float3)(0.0);
	s.specularIntensity = 1.0; s.clearcoat = 0.0; s.clearcoatRoughness = 0.0; s.sheenRoughness = 1.0;
	s.ior = 1.5; s.clearcoatNormal = N; s.envIntensity = 1.0;
	return s;
}

// screen derivatives of the lit position, taken at the top of shadeSurface (every lane of the quad
// is live there; the sun hooks run in a branch, where derivatives are undefined)
static float3 lightDPdx= (float3)(0.0);
static float3 lightDPdy= (float3)(0.0);

struct LightAccum {
	float3 directDiffuse;
	float3 directSpecular;
	float3 indirectDiffuse;
	float3 indirectSpecular;
};

float3 F_Schlick( float3 f0, float f90, float dotVH ) {
	let fresnel = exp2( ( -5.55473 * dotVH - 6.98316 ) * dotVH );
	return f0 * ( 1.0 - fresnel ) + f90 * fresnel;
}
float V_GGX_SmithCorrelated( float alpha, float dotNL, float dotNV ) {
	let a2 = alpha * alpha;
	let gv = dotNL * sqrt( a2 + ( 1.0 - a2 ) * dotNV * dotNV );
	let gl = dotNV * sqrt( a2 + ( 1.0 - a2 ) * dotNL * dotNL );
	return 0.5 / max( gv + gl, EPS );
}
float D_GGX( float alpha, float dotNH ) {
	let a2 = alpha * alpha;
	let d = dotNH * dotNH * ( a2 - 1.0 ) + 1.0;
	return INV_PI * a2 / ( d * d );
}
float3 BRDF_GGX( float3 L, float3 V, float3 N, float3 f0, float f90, float roughness ) {
	let alpha = roughness * roughness;
	let H = normalize( L + V );
	let dotNL = sat( dot( N, L ) ); let dotNV = sat( dot( N, V ) );
	let dotNH = sat( dot( N, H ) ); let dotVH = sat( dot( V, H ) );
	return F_Schlick( f0, f90, dotVH ) * V_GGX_SmithCorrelated( alpha, dotNL, dotNV ) * D_GGX( alpha, dotNH );
}
// Charlie sheen (Estevez & Kulla)
float D_Charlie( float roughness, float dotNH ) {
	let a = roughness * roughness;
	let invA = 1.0 / a;
	let cos2h = dotNH * dotNH;
	let sin2h = max( 1.0 - cos2h, 0.0078125 );
	return ( 2.0 + invA ) * pow( sin2h, invA * 0.5 ) / ( 2.0 * PI );
}
float V_Neubelt( float dotNV, float dotNL ) { return sat( 1.0 / ( 4.0 * ( dotNL + dotNV - dotNL * dotNV ) ) ); }
float3 BRDF_Sheen( float3 L, float3 V, float3 N, float3 color, float roughness ) {
	let H = normalize( L + V );
	return color * D_Charlie( roughness, sat( dot( N, H ) ) ) * V_Neubelt( sat( dot( N, V ) ), sat( dot( N, L ) ) );
}
// analytical approximation of the split-sum DFG term (Karis)
float2 DFGApprox( float dotNV, float roughness ) {
	let c0 = float4( -1.0, -0.0275, -0.572, 0.022 );
	let c1 = float4( 1.0, 0.0425, 1.04, -0.04 );
	let r = roughness * c0 + c1;
	let a004 = min( r.x * r.x, exp2( -9.28 * dotNV ) ) * r.x + r.y;
	return float2( -1.04, 1.04 ) * a004 + r.zw;
}
// multi-scattering specular energy compensation (Fdez-Aguera), as three's computeMultiscattering
void multiscatter( float3 N, float3 V, float3 specColor, float specF90, float roughness, inout float3 single, inout float3 multi ) {
	let fab = DFGApprox( sat( dot( N, V ) ), roughness );
	let Fr = specColor;
	let FssEss = Fr * fab.x + specF90 * fab.y;
	let Ess = fab.x + fab.y;
	let Ems = 1.0 - Ess;
	let Favg = Fr + ( 1.0 - Fr ) * 0.047619;
	let Fms = FssEss * Favg / ( 1.0 - Ems * Favg );
	single += FssEss;
	multi += Fms * Ems;
}
#endif
