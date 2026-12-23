// WP04 source candidate, offline assembled before translation.
// 
#include "../translated/wp04_compat.slang"
static const float RIVER_SPRAY_ALPHA_LUT[108] = {0.0,0.024570561945438385,0.09175187349319458,0.19174835085868835,0.3147644102573395,0.4510045349597931,0.59067302942276,0.7239746451377869,0.8411132097244263,0.9322937726974487,0.9877204298973083,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,1.0,0.994965136051178,0.9750226140022278,0.9454430937767029,0.9073152542114258,0.8617271780967712,0.8097676634788513,0.7525249719619751,0.691087007522583,0.6265429258346558,0.5599803924560547,0.4924885630607605,0.4251554608345032,0.35906916856765747,0.2953186631202698,0.23499184846878052,0.1791776418685913,0.12896400690078735,0.08543926477432251,0.04969233274459839,0.02281099557876587,0.005884230136871338,5.960464477539063e-08};
static const uint RIVER_SPRAY_ALPHA_COUNT = 108u;
static const float RIVER_SPRAY_SIZE_LUT[98] = {0.0,0.04432586953043938,0.09070748835802078,0.13848356902599335,0.18699286878108978,0.23557406663894653,0.2835659086704254,0.33030709624290466,0.3751363754272461,0.4173924922943115,0.4564140737056732,0.4916512370109558,0.5247067809104919,0.5563344359397888,0.5865646600723267,0.6154276728630066,0.6429539918899536,0.6691738367080688,0.6941177248954773,0.7178159356117249,0.740298867225647,0.7615969181060791,0.7817404866218567,0.8007599115371704,0.8186854124069214,0.8355475664138794,0.8513767719268799,0.8662033081054688,0.8800574541091919,0.8929696679115295,0.9049705266952515,0.9160900115966797,0.9263587594032288,0.9358070492744446,0.9444653391838074,0.9523639678955078,0.9595332145690918,0.9660035371780396,0.9718053340911865,0.9769689440727234,0.9815247058868408,0.9855029582977295,0.9889342784881592,0.9918488264083862,0.9942770004272461,0.9962493181228638,0.9977959394454956,0.9989473819732666,0.9997339248657227,1.0001236200332642,0.9997587203979492,0.9985748529434204,0.996568500995636,0.9937363862991333,0.9900749921798706,0.9855810403823853,0.9802510738372803,0.9740816950798035,0.9670695066452026,0.9592111110687256,0.9505031108856201,0.9409421682357788,0.9305248260498047,0.9192476868629456,0.9071073532104492,0.8941004276275635,0.8802235722541809,0.8654733300209045,0.849846363067627,0.8333390951156616,0.8159483671188354,0.7976707220077515,0.7785026431083679,0.7584407925605774,0.7374818921089172,0.7156223654747009,0.6928589344024658,0.6691881418228149,0.6446065902709961,0.6191109418869019,0.5926977396011353,0.5653636455535889,0.5371052026748657,0.5079190731048584,0.47780174016952515,0.4467499256134033,0.4147602319717407,0.3818292021751404,0.34795355796813965,0.3131297826766968,0.27735447883605957,0.2406243085861206,0.20293575525283813,0.1642855405807495,0.12467032670974731,0.08408653736114502,0.04253119230270386,3.5762786865234375e-07};
static const uint RIVER_SPRAY_SIZE_COUNT = 98u;
static const float RIVER_SPRAY_LIFETIME = 0.5;
static const float RIVER_SPRAY_REFERENCE_FOV = 1.4281480067421144;
static const float2 RIVER_SPRAY_SIZE_RANGE = float2(30.0,75.0);
static const float2 RIVER_SPRAY_ROTATION_RANGE = float2(0.0,360.0);
static const float2 RIVER_SPRAY_ROTATION_RATE = float2(-180.0,180.0);
static const float2 RIVER_SPRAY_NEAR_FAR = float2(500.0,10000.0);
static const float3 RIVER_SPRAY_GRAVITY = float3(0.0,0.0,-980.0);
static const float3 RIVER_SPRAY_BUOYANCY = float3(0.0,0.0,100.0);
static const float2 RIVER_SPRAY_SPEED_GATE = float2(50.0,200.0);
static const float3 RIVER_SPRAY_BASE_COLOR = float3(0.608430027961731,0.6782609820365906,0.6444460153579712);
static const int RIVER_SPRAY_HIDDEN = -999;
static const int RIVER_SPRAY_REJECTION_SAMPLES = 1;
static const int RIVER_SPRAY_SEED_FLOAT = 83030449;
static const int RIVER_SPRAY_SEED_VECTOR2 = 83030450;
static const int RIVER_SPRAY_SEED_RECYCLER = 83030451;
static const float4 RIVER_SPRAY_CRITERIA[4] = {float4(1.0,3.0,0.0,0.0),float4(0.0,0.0,0.0,0.0),float4(0.001,0.05,5.0,0.0),float4(0.0,0.0,0.0,0.0)};
static const float4 RIVER_SPRAY_EMISSION = float4(1.0,1.0,0.1,0.0);
static const float3 RIVER_SPRAY_SPAWN_VELOCITY = float3(100.0,1.0,1.0);
static const float4 RIVER_SPRAY_MATERIAL = float4(0.25,0.5,1.0,0.7);
static const float4 RIVER_SPRAY_MASK = float4(0.3,0.5,1.25,-5.0);




struct RiverSprayParticle {
    float4 position_age;
    float4 velocity_lifetime;
    float4 size;
    float4 misc;
    int4 state;
};
static const int RIVER_SPRAY_DO_RECYCLE = 1;
static const int RIVER_SPRAY_DO_REJECTION = 2;



float3 river_spray_rand3(int s1, int s2, int s3, int s4) {
    let packed = s4 | asint(asuint(s3) << 16u);
    var v = asuint(int3(s1, s2, packed)) * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return float3((v >> uint3(8u)) & uint3(0x00ffffffu)) / 16777216.0;
}
float4 river_spray_rand4(int s1, int s2, int s3, int s4) {
    var v = asuint(int4(s4, s1, s2, s3)) * 1664525u + 1013904223u;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    v.x += v.y * v.w; v.y += v.z * v.x; v.z += v.x * v.y; v.w += v.y * v.z;
    return float4((v >> uint4(8u)) & uint4(0x00ffffffu)) / 16777216.0;
}



float river_spray_alpha(float normalized_age) {
    var lut = RIVER_SPRAY_ALPHA_LUT;
    let last = RIVER_SPRAY_ALPHA_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}
float river_spray_size_scale(float normalized_age) {
    var lut = RIVER_SPRAY_SIZE_LUT;
    let last = RIVER_SPRAY_SIZE_COUNT - 1u;
    let t = saturate(normalized_age) * float(last);
    let a = min(uint(floor(t)), last);
    let b = min(a + 1u, last);
    return lerp(lut[a], lut[b], frac(t));
}


bool river_spray_finite3(float3 v) {
    return all((asuint(v) & uint3(0x7f800000u)) != uint3(0x7f800000u));
}





struct RiverSprayView {
    float3 position;
    float3 right;
    float3 up;
    float3 forward;
    float m00;
    float m11;
    float aspect;
};
#include "djk_shared/water__RiverSprayControls_f3dcc59c65a5.slang"
[[vk::binding(1, 0)]] Texture2DArray<float4> water : register(t1, space0); 
[[vk::binding(2, 0)]] Texture2D<float4> normal_grid : register(t2, space0);
#include "djk_shared/helpers__declarations_ef177320a5f0.slang"

static int river_spray_thread = (int)0;
static int river_spray_det = (int)0;
static int river_spray_nondet = (int)0;
#include "djk_shared/water__river_spray_rand_det_b110d26ca79e.slang"

func wp_array_50997ab861(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float, a98: float, a99: float, a100: float, a101: float, a102: float, a103: float, a104: float, a105: float, a106: float, a107: float) -> float[108] { var a: float[108] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97, a98, a99, a100, a101, a102, a103, a104, a105, a106, a107}; return a; }
func wp_array_d7e4a0e0cc(a0: float, a1: float, a2: float, a3: float, a4: float, a5: float, a6: float, a7: float, a8: float, a9: float, a10: float, a11: float, a12: float, a13: float, a14: float, a15: float, a16: float, a17: float, a18: float, a19: float, a20: float, a21: float, a22: float, a23: float, a24: float, a25: float, a26: float, a27: float, a28: float, a29: float, a30: float, a31: float, a32: float, a33: float, a34: float, a35: float, a36: float, a37: float, a38: float, a39: float, a40: float, a41: float, a42: float, a43: float, a44: float, a45: float, a46: float, a47: float, a48: float, a49: float, a50: float, a51: float, a52: float, a53: float, a54: float, a55: float, a56: float, a57: float, a58: float, a59: float, a60: float, a61: float, a62: float, a63: float, a64: float, a65: float, a66: float, a67: float, a68: float, a69: float, a70: float, a71: float, a72: float, a73: float, a74: float, a75: float, a76: float, a77: float, a78: float, a79: float, a80: float, a81: float, a82: float, a83: float, a84: float, a85: float, a86: float, a87: float, a88: float, a89: float, a90: float, a91: float, a92: float, a93: float, a94: float, a95: float, a96: float, a97: float) -> float[98] { var a: float[98] = {a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15, a16, a17, a18, a19, a20, a21, a22, a23, a24, a25, a26, a27, a28, a29, a30, a31, a32, a33, a34, a35, a36, a37, a38, a39, a40, a41, a42, a43, a44, a45, a46, a47, a48, a49, a50, a51, a52, a53, a54, a55, a56, a57, a58, a59, a60, a61, a62, a63, a64, a65, a66, a67, a68, a69, a70, a71, a72, a73, a74, a75, a76, a77, a78, a79, a80, a81, a82, a83, a84, a85, a86, a87, a88, a89, a90, a91, a92, a93, a94, a95, a96, a97}; return a; }
func wp_array_d3c7648f2f(a0: float4, a1: float4, a2: float4, a3: float4) -> float4[4] { var a: float4[4] = {a0, a1, a2, a3}; return a; }
