// Ported from ShoreBreak (c) 2026 Christopher Canavan, MIT.
// See release-licenses/ShoreBreak-MIT.txt. Source lengths and times are metres and seconds.
#include "tw_breaker.slang"
[[vk::binding(2,0)]] SamplerState smpLinearClamp;
[[vk::binding(0,1)]] ConstantBuffer<BreakParams> control;
[[vk::binding(1,1)]] StructuredBuffer<float4> cells;
[[vk::binding(2,1)]] StructuredBuffer<BreakSlice> slices;
[[vk::binding(3,1)]] Texture2D<float4> flow;

int2 ghost(int2 p) { return clamp(p,0,int(control.grid.w)-1); }
float4 cellAt(int2 p) { p=ghost(p); return cells[p.y*int(control.grid.w)+p.x]; }
float bed(int2 p) { return clamp(cellAt(p).x,-1.55,2.); }
#include "tw_sb_sample.slang"
