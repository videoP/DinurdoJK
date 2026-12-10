// Native Slang translation of the V5 capsule X-ray debug draw.
struct CameraData { column_major float4x4 inv_view_proj; float4 eye; column_major float4x4 view_proj; uint4 tile; };
struct Capsule { float4 a; float4 b; };
[[vk::binding(0,0)]] ConstantBuffer<CameraData> camera;
[[vk::binding(2,0)]] StructuredBuffer<Capsule> capsules;
static const float PI = 3.141592653589793;
[shader("vertex")]
float4 vs_main(uint vertex : SV_VulkanVertexID, uint instance : SV_VulkanInstanceID) : SV_Position {
    let c=capsules[instance]; let a=c.a.xyz; let b=c.b.xyz; let r=c.a.w;
    let ab=b-a; let len=length(ab);
    var axis=float3(0,1,0);
    if (len>1e-6) { axis=ab/len; }
    let ref_axis=(abs(axis.y)>0.9 ? float3(1,0,0) : float3(0,1,0));
    let u=normalize(cross(axis,ref_axis)); let v=cross(axis,u);
    let line=vertex/2u; let end=vertex%2u;
    float3 pos;
    if (line<32u) {
        // Two equator rings, 16 segments each.
        let center=(line>=16u ? b : a);
        let angle=2.0*PI*float(line%16u+end)/16.0;
        pos=center+r*(cos(angle)*u+sin(angle)*v);
    } else if (line<36u) {
        // Four axial lines connecting the equators.
        let angle=0.5*PI*float(line-32u);
        pos=(end==1u ? b : a)+r*(cos(angle)*u+sin(angle)*v);
    } else {
        // Two meridian semicircles per cap, eight segments each.
        let cap=(line-36u)/8u;
        let angle=PI*float((line-36u)%8u+end)/8.0;
        let center=(cap>=2u ? b : a);
        let pole=(cap>=2u ? axis : -axis);
        let lateral=(cap%2u==1u ? v : u);
        pos=center+r*(cos(angle)*lateral+sin(angle)*pole);
    }
    return mul(camera.view_proj,float4(pos,1.0));
}
[shader("fragment")]
float4 fs_main() : SV_Target0 { return float4(0.1,1.0,0.35,1.0); }
