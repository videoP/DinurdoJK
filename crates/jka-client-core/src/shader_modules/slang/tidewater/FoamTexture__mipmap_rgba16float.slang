// DJK_ROW_MAJOR
// WP2: translated from WP1 composed WGSL; see DEVIATIONS.md.
#include "djk_shared/tw_wgsl_compat.slang"
// Source: src/engine/gpu/Mipmaps.js:10-36; entry points: vs, fs; stage: render.
// FoamTexture; render; entries: vs, fs; upstream label: mipmap rgba16float

		struct VSOut { float4 pos : SV_Position; [[vk::location(0)]] float2 uv : TEXCOORD0;};
		[shader("vertex")] VSOut vs( uint i : SV_VulkanVertexID ) {
			let p = float2( float( ( i << 1u ) & 2u ), float( i & 2u ) );
			VSOut o = {};
			o.pos = float4( p * 2.0 - 1.0, 0.0, 1.0 );
			o.uv = float2( p.x, 1.0 - p.y );
			return o;
		}
		[[vk::binding(0, 0)]] Texture2D<float4> src;
		[[vk::binding(1, 0)]] SamplerState smp;
		[shader("fragment")] float4 fs( VSOut twIn ) : SV_Target0 {
			return src.SampleLevel( smp, twIn.uv, 0.0 );
		}
	
