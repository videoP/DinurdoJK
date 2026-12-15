// Three.js r187 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputType {
	@location( 0 ) m0 : vec4<f32>,
	@location( 1 ) m1 : vec4<f32>,
	@location( 2 ) m2 : vec4<f32>,
	
};
var<private> output : OutputType;

// uniforms
@binding( 1 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform5_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform5 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform15_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform15 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform17_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform17 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform22_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform22 : texture_2d<f32>;
@binding( 13 ) @group( 1 ) var nodeUniform43_sampler : sampler;
@binding( 14 ) @group( 1 ) var nodeUniform43 : texture_2d<f32>;
@binding( 15 ) @group( 1 ) var nodeUniform44_sampler : sampler;
@binding( 16 ) @group( 1 ) var nodeUniform44 : texture_2d<f32>;
@binding( 17 ) @group( 1 ) var nodeUniform48 : texture_2d<f32>;
@binding( 19 ) @group( 1 ) var nodeUniform72_sampler : sampler;
@binding( 20 ) @group( 1 ) var nodeUniform72 : texture_3d<f32>;
@binding( 21 ) @group( 1 ) var nodeUniform79_sampler : sampler;
@binding( 22 ) @group( 1 ) var nodeUniform79 : texture_2d<f32>;
@binding( 23 ) @group( 1 ) var nodeUniform98_sampler : sampler;
@binding( 24 ) @group( 1 ) var nodeUniform98 : texture_2d<f32>;
@binding( 25 ) @group( 1 ) var nodeUniform100_sampler : sampler;
@binding( 26 ) @group( 1 ) var nodeUniform100 : texture_2d<f32>;
@binding( 27 ) @group( 1 ) var nodeUniform111 : texture_2d<f32>;

struct nodeUniform39Struct {
	value : array< u32 >
};
@binding( 11 ) @group( 1 )
var<storage, read> nodeUniform39 : nodeUniform39Struct;

struct nodeUniform40Struct {
	value : array< vec4<f32> >
};
@binding( 12 ) @group( 1 )
var<storage, read> nodeUniform40 : nodeUniform40Struct;

struct cloudColumnTopReadStruct {
	value : array< vec4<f32> >
};
@binding( 18 ) @group( 1 )
var<storage, read> cloudColumnTopRead : cloudColumnTopReadStruct;

struct renderStruct {
	nodeUniform110 : vec2<f32>,
	nodeUniform107 : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>,
	nodeUniform109 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform18 : vec2<f32>,
	nodeUniform19 : vec2<f32>,
	nodeUniform20 : vec2<f32>,
	nodeUniform21 : f32,
	nodeUniform23 : vec2<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : vec2<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : vec4<f32>,
	nodeUniform31 : vec3<f32>,
	nodeUniform32 : vec4<f32>,
	nodeUniform33 : vec3<f32>,
	nodeUniform34 : vec4<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform36 : vec4<f32>,
	nodeUniform37 : f32,
	nodeUniform38 : mat3x3<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	nodeUniform45 : vec3<f32>,
	nodeUniform46 : vec3<f32>,
	nodeUniform47 : f32,
	nodeUniform49 : mat3x3<f32>,
	nodeUniform50 : f32,
	nodeUniform51 : vec3<f32>,
	nodeUniform53 : f32,
	nodeUniform54 : f32,
	nodeUniform55 : f32,
	nodeUniform56 : f32,
	nodeUniform57 : f32,
	nodeUniform58 : f32,
	nodeUniform59 : f32,
	nodeUniform60 : f32,
	nodeUniform61 : f32,
	nodeUniform62 : f32,
	nodeUniform63 : f32,
	nodeUniform64 : f32,
	nodeUniform65 : mat4x4<f32>,
	nodeUniform66 : mat4x4<f32>,
	nodeUniform67 : vec3<f32>,
	nodeUniform68 : f32,
	nodeUniform69 : vec4<f32>,
	nodeUniform70 : vec3<f32>,
	nodeUniform71 : vec4<f32>,
	nodeUniform73 : f32,
	nodeUniform74 : vec3<f32>,
	nodeUniform75 : vec3<f32>,
	nodeUniform76 : vec3<f32>,
	nodeUniform77 : f32,
	nodeUniform78 : f32,
	nodeUniform80 : f32,
	nodeUniform81 : f32,
	nodeUniform82 : f32,
	nodeUniform83 : f32,
	nodeUniform84 : f32,
	nodeUniform85 : f32,
	nodeUniform86 : f32,
	nodeUniform87 : vec3<f32>,
	nodeUniform88 : f32,
	nodeUniform89 : f32,
	nodeUniform90 : f32,
	nodeUniform91 : vec3<f32>,
	nodeUniform92 : f32,
	nodeUniform93 : f32,
	nodeUniform94 : f32,
	nodeUniform95 : f32,
	nodeUniform96 : vec3<f32>,
	nodeUniform97 : vec3<f32>,
	nodeUniform99 : f32,
	nodeUniform101 : vec3<f32>,
	nodeUniform102 : vec3<f32>,
	nodeUniform103 : f32,
	nodeUniform104 : f32,
	nodeUniform105 : f32,
	nodeUniform106 : f32,
	nodeUniform108 : mat4x4<f32>,
	nodeUniform112 : mat3x3<f32>,
	engineSkyControls : vec4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> DiffuseColor : vec4<f32>;
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : bool;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : vec3<f32>;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : vec3<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : i32;
var<private> nodeVar45 : i32;
var<private> nodeVar46 : i32;
var<private> nodeVar47 : i32;
var<private> nodeVar48 : i32;
var<private> nodeVar49 : i32;
var<private> nodeVar50 : i32;
var<private> nodeVar51 : i32;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : vec3<f32>;
var<private> nodeVar54 : vec3<f32>;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec2<f32>;
var<private> nodeVar62 : vec2<f32>;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : vec2<f32>;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : u32;
var<private> nodeVar68 : i32;
var<private> nodeVar69 : i32;
var<private> nodeVar70 : i32;
var<private> nodeVar71 : vec4<f32>;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : vec3<f32>;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : vec3<f32>;
var<private> nodeVar79 : f32;
var<private> nodeVar80 : vec3<f32>;
var<private> nodeVar81 : vec3<f32>;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : vec2<f32>;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : vec2<f32>;
var<private> nodeVar93 : vec2<f32>;
var<private> nodeVar94 : vec2<f32>;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : f32;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : vec3<f32>;
var<private> nodeVar99 : f32;
var<private> nodeVar100 : vec3<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : vec3<f32>;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : vec3<f32>;
var<private> nodeVar107 : vec3<f32>;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : vec2<f32>;
var<private> nodeVar115 : vec2<f32>;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : f32;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : vec2<f32>;
var<private> nodeVar120 : vec2<f32>;
var<private> nodeVar121 : vec2<f32>;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : f32;
var<private> nodeVar124 : vec3<f32>;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : vec3<f32>;
var<private> nodeVar127 : f32;
var<private> nodeVar128 : f32;
var<private> nodeVar129 : vec3<f32>;
var<private> nodeVar130 : f32;
var<private> nodeVar131 : f32;
var<private> nodeVar132 : vec3<f32>;
var<private> nodeVar133 : vec3<f32>;
var<private> nodeVar134 : f32;
var<private> nodeVar135 : f32;
var<private> nodeVar136 : vec4<f32>;
var<private> nodeVar137 : vec4<f32>;
var<private> nodeVar138 : vec4<f32>;
var<private> nodeVar139 : vec2<f32>;
var<private> nodeVar140 : vec2<f32>;
var<private> nodeVar141 : vec2<f32>;
var<private> nodeVar142 : f32;
var<private> nodeVar143 : vec3<f32>;
var<private> nodeVar144 : vec3<f32>;
var<private> nodeVar145 : f32;
var<private> nodeVar146 : f32;
var<private> nodeVar147 : vec4<f32>;
var<private> nodeVar148 : vec4<f32>;
var<private> nodeVar149 : vec4<f32>;
var<private> nodeVar150 : vec2<f32>;
var<private> nodeVar151 : vec2<f32>;
var<private> nodeVar152 : vec2<f32>;
var<private> nodeVar153 : f32;
var<private> nodeVar154 : f32;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : vec4<f32>;
var<private> nodeVar157 : f32;
var<private> nodeVar158 : vec3<f32>;
var<private> nodeVar159 : vec3<f32>;
var<private> nodeVar160 : vec3<f32>;
var<private> nodeVar161 : vec3<f32>;
var<private> nodeVar162 : vec4<f32>;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : f32;
var<private> nodeVar165 : bool;
var<private> nodeVar166 : f32;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : f32;
var<private> nodeVar169 : f32;
var<private> nodeVar170 : vec3<f32>;
var<private> nodeVar171 : vec3<f32>;
var<private> nodeVar172 : vec3<f32>;
var<private> nodeVar173 : vec3<f32>;
var<private> nodeVar174 : vec3<f32>;
var<private> nodeVar175 : vec3<f32>;
var<private> nodeVar176 : vec3<f32>;
var<private> nodeVar177 : vec4<f32>;
var<private> nodeVar178 : vec4<f32>;
var<private> nodeVar179 : vec4<f32>;
var<private> nodeVar180 : vec4<f32>;
var<private> nodeVar181 : vec4<f32>;
var<private> nodeVar182 : vec4<f32>;
var<private> nodeVar183 : vec4<f32>;
var<private> nodeVar184 : vec4<f32>;
var<private> nodeVar185 : vec4<f32>;
var<private> nodeVar186 : vec4<f32>;
var<private> nodeVar187 : vec4<f32>;
var<private> nodeVar188 : vec3<f32>;
var<private> nodeVar189 : vec3<f32>;
var<private> nodeVar190 : vec3<f32>;
var<private> nodeVar191 : vec3<f32>;
var<private> nodeVar192 : vec3<f32>;
var<private> nodeVar193 : vec3<f32>;
var<private> nodeVar194 : vec3<f32>;
var<private> nodeVar195 : f32;
var<private> nodeVar196 : f32;
var<private> nodeVar197 : f32;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : f32;
var<private> nodeVar200 : f32;
var<private> nodeVar201 : f32;
var<private> nodeVar202 : f32;
var<private> nodeVar203 : vec2<f32>;
var<private> nodeVar204 : vec4<f32>;
var<private> nodeVar205 : vec4<f32>;
var<private> nodeVar206 : f32;
var<private> nodeVar207 : f32;
var<private> nodeVar208 : vec3<f32>;
var<private> nodeVar209 : vec4<f32>;
var<private> nodeVar210 : f32;
var<private> nodeVar211 : f32;
var<private> nodeVar212 : bool;
var<private> nodeVar213 : f32;
var<private> nodeVar214 : f32;
var<private> nodeVar215 : f32;
var<private> nodeVar216 : f32;
var<private> nodeVar217 : vec3<f32>;
var<private> nodeVar218 : vec3<f32>;
var<private> nodeVar219 : vec3<f32>;
var<private> nodeVar220 : vec3<f32>;
var<private> nodeVar221 : vec3<f32>;
var<private> nodeVar222 : vec3<f32>;
var<private> nodeVar223 : vec3<f32>;
var<private> nodeVar224 : vec4<f32>;
var<private> nodeVar225 : vec4<f32>;
var<private> nodeVar226 : vec4<f32>;
var<private> nodeVar227 : vec4<f32>;
var<private> nodeVar228 : vec4<f32>;
var<private> nodeVar229 : vec4<f32>;
var<private> nodeVar230 : vec4<f32>;
var<private> nodeVar231 : vec4<f32>;
var<private> nodeVar232 : vec4<f32>;
var<private> nodeVar233 : vec4<f32>;
var<private> nodeVar234 : vec4<f32>;
var<private> nodeVar235 : vec3<f32>;
var<private> nodeVar236 : vec3<f32>;
var<private> nodeVar237 : vec3<f32>;
var<private> nodeVar238 : vec3<f32>;
var<private> nodeVar239 : vec3<f32>;
var<private> nodeVar240 : vec3<f32>;
var<private> nodeVar241 : vec3<f32>;
var<private> nodeVar242 : vec3<f32>;
var<private> nodeVar243 : vec3<f32>;
var<private> nodeVar244 : vec3<f32>;
var<private> nodeVar245 : vec3<f32>;
var<private> nodeVar246 : vec3<f32>;
var<private> nodeVar247 : vec3<f32>;
var<private> nodeVar248 : f32;
var<private> nodeVar249 : f32;
var<private> nodeVar250 : vec3<f32>;
var<private> nodeVar251 : vec3<f32>;
var<private> nodeVar252 : vec3<f32>;
var<private> nodeVar253 : vec3<f32>;
var<private> nodeVar254 : vec3<f32>;
var<private> nodeVar255 : vec2<f32>;
var<private> nodeVar256 : f32;
var<private> nodeVar257 : vec2<f32>;
var<private> nodeVar258 : vec2<f32>;
var<private> nodeVar259 : vec3<f32>;
var<private> nodeVar260 : vec3<f32>;
var<private> nodeVar261 : vec3<f32>;
var<private> nodeVar262 : vec3<f32>;
var<private> nodeVar263 : vec3<f32>;
var<private> nodeVar264 : f32;
var<private> nodeVar265 : vec4<f32>;
var<private> nodeVar266 : vec4<f32>;
var<private> nodeVar267 : vec4<f32>;
var<private> nodeVar268 : vec4<f32>;
var<private> nodeVar269 : vec3<f32>;
var<private> nodeVar270 : vec3<f32>;
var<private> nodeVar271 : vec3<f32>;
var<private> nodeVar272 : vec4<f32>;
var<private> nodeVar273 : vec3<f32>;
var<private> nodeVar274 : vec3<f32>;
var<private> nodeVar275 : f32;
var<private> nodeVar276 : f32;
var<private> nodeVar277 : f32;
var<private> nodeVar278 : f32;
var<private> nodeVar279 : f32;
var<private> nodeVar280 : vec3<f32>;
var<private> nodeVar281 : vec3<f32>;
var<private> nodeVar282 : vec3<f32>;
var<private> nodeVar283 : vec3<f32>;
var<private> nodeVar284 : vec3<f32>;
var<private> Output : vec4<f32>;
var<private> nodeVar285 : vec2<f32>;
var<private> nodeVar286 : vec4<f32>;

// codes
fn ponlaiNightHash3 ( p : vec3<f32> ) -> f32 {

	


	return fract( ( sin( dot( p, vec3<f32>( 127.1, 311.7, 74.7 ) ) ) * 43758.5453 ) );

}


fn ponlaiNightNoise3 ( p : vec3<f32> ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;

	nodeVar0 = floor( p );
	nodeVar1 = fract( p );
	nodeVar2 = ( ( nodeVar1 * nodeVar1 ) * ( vec3<f32>( 3.0 ) - ( nodeVar1 * vec3<f32>( 2.0 ) ) ) );

	return mix( mix( mix( ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 0.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 0.0 ) ) ), nodeVar2.x ), mix( ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 0.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 0.0 ) ) ), nodeVar2.x ), nodeVar2.y ), mix( mix( ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 1.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 1.0 ) ) ), nodeVar2.x ), mix( ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 1.0 ) ) ), ponlaiNightHash3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y ), nodeVar2.z );

}


fn ponlaiNightHash ( p : vec2<f32> ) -> f32 {

	


	return fract( ( sin( dot( p, vec2<f32>( 153.71, 61.39 ) ) ) * 39241.173 ) );

}


fn hazeExpShare ( x : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( x < 0.001 ) ) {

		nodeVar0 = ( ( 1.0 - ( x * 0.5 ) ) + ( ( x * x ) / 6.0 ) );

	} else {

		nodeVar0 = ( ( 1.0 - exp( ( - x ) ) ) / max( x, 1e-30 ) );

	}


	return nodeVar0;

}


fn dirToEquirect ( d : vec3<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( d.y, -1.0, 1.0 ) ) / 3.141592653589793 ) + 0.5 ) );

}


fn cloudDirectionToDome ( d : vec3<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), sqrt( max( ( asin( clamp( d.y, 0.0, 1.0 ) ) * 0.6366197723675814 ), 0.0 ) ) );

}


fn cloudLayerDistance ( h : f32, mu : f32, a : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = ( h + 6360000.0 );
	nodeVar1 = ( nodeVar0 * mu );
	nodeVar2 = ( ( a - h ) * ( ( h + a ) + 12720000.0 ) );
	nodeVar3 = sqrt( max( ( ( nodeVar1 * nodeVar1 ) + nodeVar2 ), 0.0 ) );

	if ( ( nodeVar1 > 0.0 ) ) {

		nodeVar4 = ( nodeVar2 / ( nodeVar3 + nodeVar1 ) );

	} else {

		nodeVar4 = ( nodeVar3 - nodeVar1 );

	}


	return nodeVar4;

}


fn ponlaiMilkyWay ( c : vec3<f32>, mask : f32, fine : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( pow( ( max( ( ( mask * mask ) - 0.03 ), 0.0 ) / 0.97 ), 0.75 ) * 2.2 );

	if ( ( ( nodeVar0 > 0.01 ) && ( fine > 0.5 ) ) ) {

		nodeVar0 = ( nodeVar0 * ( ( ( ( ponlaiNightNoise3( ( ( c * vec3<f32>( 61.0 ) ) + vec3<f32>( 7.7 ) ) ) - 0.5 ) * 0.2 ) + 1.0 ) * ( ( ( ( ponlaiNightNoise3( ( ( c * vec3<f32>( 170.0 ) ) + vec3<f32>( 4.4 ) ) ) * 0.55 ) + ( ponlaiNightNoise3( ( ( c * vec3<f32>( 390.0 ) ) + vec3<f32>( 8.8 ) ) ) * 0.45 ) ) * 0.5 ) + 0.75 ) ) );
		

	}


	return nodeVar0;

}


fn ponlaiNightNoise ( p : vec2<f32> ) -> f32 {

	var nodeVar0 : vec2<f32>;
	var nodeVar1 : vec2<f32>;
	var nodeVar2 : vec2<f32>;

	nodeVar0 = floor( p );
	nodeVar1 = fract( p );
	nodeVar2 = ( ( nodeVar1 * nodeVar1 ) * ( vec2<f32>( 3.0 ) - ( nodeVar1 * vec2<f32>( 2.0 ) ) ) );

	return mix( mix( ponlaiNightHash( nodeVar0 ), ponlaiNightHash( ( nodeVar0 + vec2<f32>( 1.0, 0.0 ) ) ), nodeVar2.x ), mix( ponlaiNightHash( ( nodeVar0 + vec2<f32>( 0.0, 1.0 ) ) ), ponlaiNightHash( ( nodeVar0 + vec2<f32>( 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y );

}


fn atmoMuTexel ( mu : f32, r : f32, n : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( r * r ) ) ), 0.0 ) ) );
	nodeVar1 = ( n * 0.5 );
	let nodeConst0 = ( mu > nodeVar0 );

	if ( nodeConst0 ) {

		nodeVar2 = ( ( nodeVar1 + 0.5 ) + ( sqrt( ( max( ( mu - nodeVar0 ), 0.0 ) / ( 1.0 - nodeVar0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	} else {

		nodeVar2 = ( ( nodeVar1 - 0.5 ) - ( sqrt( ( max( ( nodeVar0 - mu ), 0.0 ) / ( nodeVar0 + 1.0 ) ) ) * ( nodeVar1 - 1.0 ) ) );

	}


	if ( nodeConst0 ) {

		nodeVar3 = ( nodeVar1 + 0.5 );

	} else {

		nodeVar3 = 0.5;

	}


	if ( nodeConst0 ) {

		nodeVar4 = ( n - 0.5 );

	} else {

		nodeVar4 = ( nodeVar1 - 0.5 );

	}


	return vec3<f32>( nodeVar2, nodeVar3, nodeVar4 );

}


fn atmoBsplineTaps ( c : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	nodeVar0 = ( c - 0.5 );
	nodeVar1 = floor( nodeVar0 );
	nodeVar2 = ( nodeVar0 - nodeVar1 );
	let nodeConst0 = ( nodeVar2 * nodeVar2 );
	let nodeConst1 = ( nodeConst0 * nodeVar2 );
	let nodeConst2 = ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 );
	nodeVar3 = ( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( nodeVar2 * 3.0 ) ) + 1.0 ) / 6.0 ) + nodeConst2 );

	return vec3<f32>( ( ( nodeVar1 - 0.5 ) + ( nodeConst2 / nodeVar3 ) ), ( ( nodeVar1 + 1.5 ) + ( ( nodeConst1 / 6.0 ) / max( ( 1.0 - nodeVar3 ), 0.000001 ) ) ), nodeVar3 );

}


fn deckPattern ( d : vec3<f32>, local : vec3<f32>, deck : vec3<f32>, flat : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( ( max( d.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );

	return clamp( ( dot( local, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) / max( ( dot( deck, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * ( nodeVar0 + ( ( 1.0 - nodeVar0 ) * flat ) ) ), 1e-20 ) ), 0.000001, 4.0 );

}


fn deckGlow ( d : vec3<f32>, deck : vec3<f32>, opacity : f32, sunDir : vec3<f32>, moonDir : vec3<f32>, tint : vec3<f32>, shares : vec4<f32>, form : vec4<f32>, pattern : f32 ) -> vec3<f32> {

	

	let nodeConst0 = dot( d, moonDir );
	let nodeConst1 = dot( d, sunDir );

	return ( ( deck * mix( vec3<f32>( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst0 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst0 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ), ( tint * vec3<f32>( ( ( ( ( 1.0 - ( form.x * form.x ) ) / pow( max( ( ( 1.0 + ( form.x * form.x ) ) - ( ( nodeConst1 * form.x ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.y ) + ( ( ( 1.0 - ( form.z * form.z ) ) / pow( max( ( ( 1.0 + ( form.z * form.z ) ) - ( ( nodeConst1 * form.z ) * 2.0 ) ), 0.0001 ), 1.5 ) ) * form.w ) ) ) ), shares.y ) ) * vec3<f32>( ( ( ( shares.x * shares.z ) * opacity ) * pow( pattern, shares.w ) ) ) );

}


fn hazeMeanExtinction ( a0 : f32, b0 : f32, layer : vec3<f32>, ground : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = max( min( a0, b0 ), 0.0 );
	nodeVar1 = max( max( a0, b0 ), 0.0 );
	nodeVar2 = ( nodeVar1 - nodeVar0 );
	let nodeConst0 = min( nodeVar0, layer.z );
	nodeVar3 = ( min( nodeVar1, layer.z ) - nodeConst0 );
	nodeVar4 = ( nodeVar0 - ground.y );
	nodeVar5 = ( nodeVar1 - ground.y );
	let nodeConst1 = ( ground.z * ground.z );

	return ( ( ( select( layer.x, ( layer.x * ( nodeVar3 / max( nodeVar2, 1e-30 ) ) ), ( nodeVar1 > layer.z ) ) * exp( ( - ( nodeConst0 / layer.y ) ) ) ) * hazeExpShare( ( nodeVar3 / layer.y ) ) ) + ( ground.x * ( 1.0 - ( ( nodeVar4 + nodeVar5 ) / max( ( sqrt( ( ( nodeVar4 * nodeVar4 ) + nodeConst1 ) ) + sqrt( ( ( nodeVar5 * nodeVar5 ) + nodeConst1 ) ) ), 0.000001 ) ) ) ) );

}


fn bandToDisplay ( t : vec3<f32>, s : f32 ) -> vec3<f32> {

	


	return clamp( ( ( t * vec3<f32>( ( s + 1.0 ) ) ) - vec3<f32>( ( dot( t, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

}


fn atmoSkyRayleighPhase ( nu : f32, k : f32 ) -> f32 {

	


	return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );

}


fn atmoPolariser ( nu : f32, p : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( nu * nu );

	return ( 1.0 - ( ( p * ( 1.0 - nodeVar0 ) ) / ( nodeVar0 + 1.0 ) ) );

}


fn atmoCornetteShanks ( nu : f32, g : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );

}


fn atmoSkyShadow ( dir : vec3<f32>, light : vec3<f32>, depth : f32, softness : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / vec3<f32>( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );

}


fn atmoChapman ( X : f32, h : f32, cosChi : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = sqrt( ( X + h ) );
	nodeVar1 = ( ( nodeVar0 / ( ( nodeVar0 * cosChi ) + 1.0 ) ) * exp( ( - h ) ) );
	nodeVar2 = ( sqrt( max( ( 1.0 - ( cosChi * cosChi ) ), 0.0 ) ) * ( X + h ) );
	nodeVar3 = ( ( ( sqrt( nodeVar2 ) * 2.0 ) * exp( clamp( ( X - nodeVar2 ), -80.0, 80.0 ) ) ) - ( ( nodeVar0 / max( ( 1.0 - ( nodeVar0 * cosChi ) ), 0.0001 ) ) * exp( ( - h ) ) ) );

	if ( ( cosChi >= 0.0 ) ) {

		nodeVar4 = nodeVar1;

	} else {

		nodeVar4 = nodeVar3;

	}


	return max( nodeVar4, 0.0 );

}


fn ponlaiMoonNormal ( ray : vec3<f32>, center : vec3<f32>, angularRadius : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = ( ( ray * vec3<f32>( dot( center, ray ) ) ) - center );

	return ( ( nodeVar0 - ( ray * vec3<f32>( sqrt( max( ( ( angularRadius * angularRadius ) - dot( nodeVar0, nodeVar0 ) ), 0.0 ) ) ) ) ) / vec3<f32>( angularRadius ) );

}


fn ponlaiMoonOrenNayar ( light : vec3<f32>, view : vec3<f32>, normal : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;

	nodeVar0 = dot( normal, light );
	nodeVar1 = dot( normal, view );
	nodeVar2 = ( dot( light, view ) - ( nodeVar0 * nodeVar1 ) );

	return ( max( nodeVar0, 0.0 ) * ( ( ( nodeVar2 / mix( 1.0, max( max( nodeVar0, nodeVar1 ), 0.1 ), smoothstep( 0.0, 0.1, nodeVar2 ) ) ) * 0.13141233833275762 ) + 0.24653184344795553 ) );

}


fn ponlaiEarthPhaseLaw ( elongation : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = clamp( ( elongation * 0.5 ), 0.001, 1.5697963267948967 );

	return clamp( ( 1.0 - ( ( sin( nodeVar0 ) * tan( nodeVar0 ) ) * log( ( 1.0 / tan( ( nodeVar0 * 0.5 ) ) ) ) ) ), 0.0, 1.0 );

}


fn ponlaiNightMoonGlow ( direction : vec3<f32>, sunDir : vec3<f32>, moonDir : vec3<f32>, moonColor : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;

	nodeVar0 = acos( clamp( dot( direction, moonDir ), -1.0, 1.0 ) );

	return ( ( ( moonColor * vec3<f32>( ( ( exp( ( nodeVar0 / (-0.035 * object.engineSkyControls.z) ) ) * 0.12 ) + ( exp( ( nodeVar0 / (-0.3 * object.engineSkyControls.z) ) ) * 0.015 ) ) ) ) * vec3<f32>( ( ( 1.0 - dot( sunDir, moonDir ) ) * 0.5 ) ) ) * vec3<f32>( smoothstep( -0.05, 0.05, moonDir.y ) ) );

}




@fragment
fn main( @location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) vMotionPrevious : vec4<f32>,
	@builtin( position ) fragCoord : vec4<f32> ) -> OutputType {

	// flow
	// code

	nodeVar0 = normalize( ( v_positionWorld - render.cameraPosition ) );
	nodeVar1 = dot( nodeVar0, object.nodeUniform2 );
	nodeVar2 = ( asin( clamp( ( length( ( nodeVar0 - object.nodeUniform2 ) ) * 0.5 ), 0.0, 1.0 ) ) * (104.17414456924057 / object.engineSkyControls.y) );
	nodeVar3 = ( 1.0 - sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) ) );
	nodeVar4 = ( object.nodeUniform3 - 6360.0 );
	let nodeConst0 = dirToEquirect( nodeVar0 );
	nodeVar5 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst0, 0.0 );
	nodeVar6 = nodeVar5;
	nodeVar7 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst0, 0.0 );
	nodeVar8 = nodeVar7;
	nodeVar9 = vec4<f32>( mix( ( nodeVar6.xyz * vec3<f32>( object.nodeUniform6 ) ), ( nodeVar8.xyz * vec3<f32>( object.nodeUniform7 ) ), object.nodeUniform8 ), mix( nodeVar6.w, nodeVar8.w, object.nodeUniform8 ) );
	nodeVar10 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar11 = dot( nodeVar0, object.nodeUniform9 );
	let nodeConst1 = ( vec2<f32>( dot( nodeVar0, object.nodeUniform10 ), dot( nodeVar0, object.nodeUniform11 ) ) / ( object.nodeUniform12 * vec2<f32>( max( nodeVar11, 0.0001 ) ) ) );
	nodeVar12 = vec2<f32>( ( ( nodeConst1.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst1.y * 0.5 ) ) );

	if ( ( ( ( ( ( ( object.nodeUniform13 > 0.5 ) && ( nodeVar11 > 0.01 ) ) && ( nodeVar12.x >= 0.0 ) ) && ( nodeVar12.x <= 1.0 ) ) && ( nodeVar12.y >= 0.0 ) ) && ( nodeVar12.y <= 1.0 ) ) ) {

		let nodeConst2 = ( nodeVar12 * object.nodeUniform14 );
		nodeVar13 = ( floor( ( nodeConst2 - vec2<f32>( 0.5 ) ) ) + vec2<f32>( 0.5 ) );
		nodeVar14 = ( nodeConst2 - nodeVar13 );
		nodeVar15 = ( nodeVar14 * ( ( nodeVar14 * ( ( nodeVar14 * vec2<f32>( -1.5 ) ) + vec2<f32>( 2.0 ) ) ) + vec2<f32>( 0.5 ) ) );
		nodeVar16 = ( ( ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * vec2<f32>( 1.5 ) ) - vec2<f32>( 2.5 ) ) ) + vec2<f32>( 1.0 ) ) + nodeVar15 );
		nodeVar17 = ( ( nodeVar13 + ( nodeVar15 / nodeVar16 ) ) / object.nodeUniform14 );
		let nodeConst3 = ( ( nodeVar13 - vec2<f32>( 1.0 ) ) / object.nodeUniform14 );
		nodeVar18 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, vec2<f32>( nodeVar17.x, nodeConst3.y ), 0.0 );
		let nodeConst4 = ( nodeVar14 * ( ( nodeVar14 * ( ( nodeVar14 * vec2<f32>( -0.5 ) ) + vec2<f32>( 1.0 ) ) ) - vec2<f32>( 0.5 ) ) );
		let nodeConst5 = ( nodeVar16.x * nodeConst4.y );
		nodeVar19 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, vec2<f32>( nodeConst3.x, nodeVar17.y ), 0.0 );
		let nodeConst6 = ( nodeConst4.x * nodeVar16.y );
		nodeVar20 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, nodeVar17, 0.0 );
		let nodeConst7 = ( nodeVar16.x * nodeVar16.y );
		let nodeConst8 = ( ( nodeVar13 + vec2<f32>( 2.0 ) ) / object.nodeUniform14 );
		nodeVar21 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, vec2<f32>( nodeConst8.x, nodeVar17.y ), 0.0 );
		let nodeConst9 = ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * vec2<f32>( 0.5 ) ) - vec2<f32>( 0.5 ) ) );
		let nodeConst10 = ( nodeConst9.x * nodeVar16.y );
		nodeVar22 = textureSampleLevel( nodeUniform15, nodeUniform15_sampler, vec2<f32>( nodeVar17.x, nodeConst8.y ), 0.0 );
		let nodeConst11 = ( nodeVar16.x * nodeConst9.y );
		let nodeConst12 = max( ( ( ( ( ( ( nodeVar18 * vec4<f32>( nodeConst5 ) ) + ( nodeVar19 * vec4<f32>( nodeConst6 ) ) ) + ( nodeVar20 * vec4<f32>( nodeConst7 ) ) ) + ( nodeVar21 * vec4<f32>( nodeConst10 ) ) ) + ( nodeVar22 * vec4<f32>( nodeConst11 ) ) ) / vec4<f32>( ( ( ( ( nodeConst5 + nodeConst6 ) + nodeConst7 ) + nodeConst10 ) + nodeConst11 ) ) ), vec4<f32>( 0.0, 0.0, 0.0, 0.0 ) );
		nodeVar23 = textureSampleLevel( nodeUniform17, nodeUniform17_sampler, ( ( ( ( ( ( ( nodeVar12 * object.nodeUniform14 ) - object.nodeUniform18 ) - object.nodeUniform19 ) - vec2<f32>( 0.5 ) ) / vec2<f32>( 4.0 ) ) + vec2<f32>( 0.5 ) ) / object.nodeUniform20 ), 0.0 );
		let nodeConst13 = smoothstep( -0.05, -0.03, nodeVar0.y );
		nodeVar10 = vec4<f32>( ( ( ( nodeConst12.xyz * vec3<f32>( object.nodeUniform16 ) ) + ( nodeVar23.xyz * vec3<f32>( object.nodeUniform21 ) ) ) * vec3<f32>( nodeConst13 ) ), mix( 1.0, min( nodeConst12.w, 1.0 ), nodeConst13 ) );
		

	} else {

		nodeVar24 = cloudDirectionToDome( nodeVar0 );
		nodeVar25 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * vec2<f32>( -1.0, -1.0 ) ) ), 0.0 );
		nodeVar26 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * vec2<f32>( 1.0, -1.0 ) ) ), 0.0 );
		nodeVar27 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * vec2<f32>( -1.0, 1.0 ) ) ), 0.0 );
		nodeVar28 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, ( nodeVar24 + ( object.nodeUniform23 * vec2<f32>( 1.0, 1.0 ) ) ), 0.0 );
		nodeVar29 = ( ( ( ( nodeVar25 + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) * vec4<f32>( 0.25 ) );
		let nodeConst14 = smoothstep( -0.04, 0.0, nodeVar0.y );
		nodeVar30 = vec4<f32>( ( ( ( nodeVar29.xyz * vec3<f32>( object.nodeUniform24 ) ) * vec3<f32>( object.nodeUniform25 ) ) * vec3<f32>( nodeConst14 ) ), mix( 1.0, nodeVar29.w, nodeConst14 ) );
		nodeVar31 = vec3<f32>( 0.0, 0.0, 0.0 );

		if ( ( ( object.nodeUniform21 > 0.5 ) && ( nodeVar0.y > 0.0 ) ) ) {

			nodeVar32 = cloudLayerDistance( object.nodeUniform26, nodeVar0.y, ( object.nodeUniform27 + 150.0 ) );
			let nodeConst15 = vec3<f32>( ( nodeVar0.x * nodeVar32 ), ( object.nodeUniform26 + ( nodeVar0.y * nodeVar32 ) ), ( nodeVar0.z * nodeVar32 ) );
			nodeVar33 = vec3<f32>( ( nodeConst15.x + object.nodeUniform28.x ), nodeConst15.y, ( nodeConst15.z + object.nodeUniform28.y ) );
			let nodeConst16 = length( ( nodeVar33 - object.nodeUniform30.xyz ) );
			let nodeConst17 = ( object.nodeUniform30.w * 0.2 );
			let nodeConst18 = length( ( nodeVar33 - object.nodeUniform32.xyz ) );
			let nodeConst19 = ( object.nodeUniform32.w * 0.2 );
			let nodeConst20 = length( ( nodeVar33 - object.nodeUniform34.xyz ) );
			let nodeConst21 = ( object.nodeUniform34.w * 0.2 );
			let nodeConst22 = length( ( nodeVar33 - object.nodeUniform36.xyz ) );
			let nodeConst23 = ( object.nodeUniform36.w * 0.2 );
			nodeVar31 = ( ( ( ( ( ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( object.nodeUniform29 * vec3<f32>( ( exp( ( - ( nodeConst16 / object.nodeUniform30.w ) ) ) / ( ( ( nodeConst16 * nodeConst16 ) / ( nodeConst17 * nodeConst17 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform31 * vec3<f32>( ( exp( ( - ( nodeConst18 / object.nodeUniform32.w ) ) ) / ( ( ( nodeConst18 * nodeConst18 ) / ( nodeConst19 * nodeConst19 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform33 * vec3<f32>( ( exp( ( - ( nodeConst20 / object.nodeUniform34.w ) ) ) / ( ( ( nodeConst20 * nodeConst20 ) / ( nodeConst21 * nodeConst21 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform35 * vec3<f32>( ( exp( ( - ( nodeConst22 / object.nodeUniform36.w ) ) ) / ( ( ( nodeConst22 * nodeConst22 ) / ( nodeConst23 * nodeConst23 ) ) + 1.0 ) ) ) ) ) * vec3<f32>( ( 1.0 - nodeVar30.w ) ) ) * vec3<f32>( smoothstep( 0.0, 0.04, nodeVar0.y ) ) );
			

		}

		nodeVar10 = vec4<f32>( ( nodeVar30.xyz + nodeVar31 ), nodeVar30.w );
		

	}

	nodeVar34 = nodeVar10;
	nodeVar35 = ( nodeVar0.y >= 0.0 );
	nodeVar36 = max( length( fwidth( nodeVar0 ) ), 0.00001 );
	nodeVar37 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar38 = clamp( object.nodeUniform37, 0.0, 1.0 );

	if ( ( nodeVar38 > 0.0 ) ) {

		nodeVar39 = normalize( ( object.nodeUniform38 * nodeVar0 ) );
		nodeVar40 = ( ( fract( ( 0.5 - ( atan2( nodeVar39.y, nodeVar39.x ) / 6.283185307179586 ) ) ) * 1024.0 ) - 0.5 );
		nodeVar41 = ( ( ( acos( clamp( nodeVar39.z, -1.0, 1.0 ) ) / 3.141592653589793 ) * 512.0 ) - 0.5 );
		nodeVar42 = floor( nodeVar40 );
		nodeVar43 = floor( nodeVar41 );
		nodeVar44 = ( i32( nodeVar42 ) & 1023 );
		nodeVar45 = ( ( nodeVar44 + 1 ) & 1023 );
		nodeVar46 = i32( clamp( nodeVar43, 0.0, 511.0 ) );
		nodeVar47 = i32( clamp( ( nodeVar43 + 1.0 ), 0.0, 511.0 ) );
		nodeVar48 = ( ( nodeVar46 * 1024 ) + nodeVar44 );
		nodeVar49 = ( ( nodeVar46 * 1024 ) + nodeVar45 );
		nodeVar50 = ( ( nodeVar47 * 1024 ) + nodeVar44 );
		nodeVar51 = ( ( nodeVar47 * 1024 ) + nodeVar45 );
		let nodeConst24 = ( nodeVar40 - nodeVar42 );
		nodeVar52 = ponlaiMilkyWay( nodeVar39, mix( mix( ( f32( ( ( nodeUniform39.value[ ( ( nodeVar48 >> 2u ) + 24576 ) ] >> u32( ( ( nodeVar48 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( f32( ( ( nodeUniform39.value[ ( ( nodeVar49 >> 2u ) + 24576 ) ] >> u32( ( ( nodeVar49 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst24 ), mix( ( f32( ( ( nodeUniform39.value[ ( ( nodeVar50 >> 2u ) + 24576 ) ] >> u32( ( ( nodeVar50 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), ( f32( ( ( nodeUniform39.value[ ( ( nodeVar51 >> 2u ) + 24576 ) ] >> u32( ( ( nodeVar51 & 3 ) * 8 ) ) ) & 255u ) ) / 255.0 ), nodeConst24 ), ( nodeVar41 - nodeVar43 ) ), 1.0 );
		nodeVar53 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar54 = abs( nodeVar39 );
		let nodeConst25 = ( ( nodeVar54.x >= nodeVar54.y ) && ( nodeVar54.x >= nodeVar54.z ) );

		if ( nodeConst25 ) {


			if ( ( nodeVar39.x > 0.0 ) ) {

				nodeVar56 = 0.0;

			} else {

				nodeVar56 = 1.0;

			}

			nodeVar55 = nodeVar56;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if ( nodeConst26 ) {


				if ( ( nodeVar39.y > 0.0 ) ) {

					nodeVar58 = 2.0;

				} else {

					nodeVar58 = 3.0;

				}

				nodeVar57 = nodeVar58;

			} else {


				if ( ( nodeVar39.z > 0.0 ) ) {

					nodeVar59 = 4.0;

				} else {

					nodeVar59 = 5.0;

				}

				nodeVar57 = nodeVar59;

			}

			nodeVar55 = nodeVar57;

		}

		nodeVar60 = nodeVar55;

		if ( nodeConst25 ) {

			nodeVar61 = nodeVar39.zy;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if ( nodeConst26 ) {

				nodeVar62 = nodeVar39.xz;

			} else {

				nodeVar62 = nodeVar39.xy;

			}

			nodeVar61 = nodeVar62;

		}


		if ( nodeConst25 ) {

			nodeVar63 = nodeVar54.x;

		} else {

			let nodeConst26 = ( nodeVar54.y >= nodeVar54.z );

			if ( nodeConst26 ) {

				nodeVar64 = nodeVar54.y;

			} else {

				nodeVar64 = nodeVar54.z;

			}

			nodeVar63 = nodeVar64;

		}

		nodeVar65 = ( nodeVar61 / vec2<f32>( nodeVar63 ) );
		nodeVar66 = min( floor( ( ( ( nodeVar65 * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) ) * vec2<f32>( 64.0 ) ) ), vec2<f32>( 63.0 ) );
		nodeVar67 = nodeUniform39.value[ ( ( ( ( i32( nodeVar66.y ) * 6 ) + i32( nodeVar60 ) ) * 64 ) + i32( nodeVar66.x ) ) ];
		nodeVar68 = i32( ( nodeVar67 >> 6u ) );
		nodeVar69 = i32( ( nodeVar67 & 63u ) );

		for ( var i : i32 = 0; i < nodeVar69; i ++ ) {

			nodeVar70 = ( ( nodeVar68 + i ) * 2 );
			nodeVar71 = nodeUniform40.value[ nodeVar70 ];
			nodeVar72 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );
			nodeVar73 = ( nodeVar39 - nodeVar71.xyz );
			nodeVar74 = exp( ( ( dot( nodeVar73, nodeVar73 ) / nodeVar72 ) * -0.5 ) );

			if ( ( nodeVar74 > 0.0001 ) ) {

				nodeVar75 = nodeUniform40.value[ ( nodeVar70 + 1 ) ];
				nodeVar53 = ( nodeVar53 + ( ( ( nodeVar75.xyz * vec3<f32>( nodeVar71.w ) ) * vec3<f32>( nodeVar74 ) ) * vec3<f32>( ( ( ( ( ponlaiNightNoise( vec2<f32>( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar75.w * 57.0 ) ), ( nodeVar71.w * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) ) );
				

			}


			if ( ( nodeVar71.w > 0.4 ) ) {

				nodeVar76 = nodeUniform40.value[ ( nodeVar70 + 1 ) ];
				let nodeConst27 = ( nodeVar36 * 4.0 );
				nodeVar77 = ( ( nodeConst27 * nodeConst27 ) * 0.25 );
				nodeVar78 = ( nodeVar39 - nodeVar71.xyz );
				nodeVar79 = exp( ( ( dot( nodeVar78, nodeVar78 ) / nodeVar77 ) * -0.5 ) );
				nodeVar53 = ( nodeVar53 + ( ( pow( ( nodeVar76.xyz / vec3<f32>( max( nodeVar76.xyz.x, max( nodeVar76.xyz.y, nodeVar76.xyz.z ) ) ) ), vec3<f32>( 2.5, 2.5, 2.5 ) ) * vec3<f32>( nodeVar79 ) ) * vec3<f32>( ( smoothstep( 0.4, 1.2000000000000002, nodeVar71.w ) * 0.05 ) ) ) );
				

			}


		}

		nodeVar80 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar81 = abs( nodeVar39 );
		let nodeConst28 = ( ( nodeVar81.x >= nodeVar81.y ) && ( nodeVar81.x >= nodeVar81.z ) );

		if ( nodeConst28 ) {


			if ( ( nodeVar39.x > 0.0 ) ) {

				nodeVar83 = 0.0;

			} else {

				nodeVar83 = 1.0;

			}

			nodeVar82 = nodeVar83;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if ( nodeConst29 ) {


				if ( ( nodeVar39.y > 0.0 ) ) {

					nodeVar85 = 2.0;

				} else {

					nodeVar85 = 3.0;

				}

				nodeVar84 = nodeVar85;

			} else {


				if ( ( nodeVar39.z > 0.0 ) ) {

					nodeVar86 = 4.0;

				} else {

					nodeVar86 = 5.0;

				}

				nodeVar84 = nodeVar86;

			}

			nodeVar82 = nodeVar84;

		}

		nodeVar87 = nodeVar82;

		if ( nodeConst28 ) {

			nodeVar88 = nodeVar39.zy;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if ( nodeConst29 ) {

				nodeVar89 = nodeVar39.xz;

			} else {

				nodeVar89 = nodeVar39.xy;

			}

			nodeVar88 = nodeVar89;

		}


		if ( nodeConst28 ) {

			nodeVar90 = nodeVar81.x;

		} else {

			let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

			if ( nodeConst29 ) {

				nodeVar91 = nodeVar81.y;

			} else {

				nodeVar91 = nodeVar81.z;

			}

			nodeVar90 = nodeVar91;

		}

		nodeVar92 = ( nodeVar88 / vec2<f32>( nodeVar90 ) );
		nodeVar93 = min( floor( ( ( ( nodeVar92 * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) ) * vec2<f32>( 180.0 ) ) ), vec2<f32>( 179.0 ) );
		nodeVar94 = ( nodeVar93 + vec2<f32>( ( ( nodeVar87 * 1031.0 ) + 17.0 ), ( ( nodeVar87 * 557.0 ) - 17.0 ) ) );

		if ( ( ponlaiNightHash( nodeVar94 ) < ( ( nodeVar52 * 0.4 ) + 0.05 ) ) ) {

			nodeVar95 = ( ( ( ( nodeVar93 + ( ( vec2<f32>( ponlaiNightHash( ( nodeVar94 + vec2<f32>( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar94 + vec2<f32>( 83.1, 17.6 ) ) ) ) * vec2<f32>( 0.6 ) ) + vec2<f32>( 0.2 ) ) ) / vec2<f32>( 180.0 ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) );
			nodeVar96 = max( ponlaiNightHash( ( nodeVar94 + vec2<f32>( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar97 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );

			if ( nodeConst28 ) {


				if ( ( nodeVar39.x > 0.0 ) ) {

					nodeVar99 = 1.0;

				} else {

					nodeVar99 = -1.0;

				}

				nodeVar98 = vec3<f32>( nodeVar99, nodeVar95.y, nodeVar95.x );

			} else {

				let nodeConst29 = ( nodeVar81.y >= nodeVar81.z );

				if ( nodeConst29 ) {


					if ( ( nodeVar39.y > 0.0 ) ) {

						nodeVar101 = 1.0;

					} else {

						nodeVar101 = -1.0;

					}

					nodeVar100 = vec3<f32>( nodeVar95.x, nodeVar101, nodeVar95.y );

				} else {


					if ( ( nodeVar39.z > 0.0 ) ) {

						nodeVar102 = 1.0;

					} else {

						nodeVar102 = -1.0;

					}

					nodeVar100 = vec3<f32>( nodeVar95.x, nodeVar95.y, nodeVar102 );

				}

				nodeVar98 = nodeVar100;

			}

			nodeVar103 = ( nodeVar39 - normalize( nodeVar98 ) );
			nodeVar104 = exp( ( ( dot( nodeVar103, nodeVar103 ) / nodeVar97 ) * -0.5 ) );
			nodeVar105 = ponlaiNightHash( ( nodeVar94 + vec2<f32>( 197.1, 7.3 ) ) );
			nodeVar80 = ( ( ( mix( mix( vec3<f32>( 1.0, 0.72, 0.5 ), vec3<f32>( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar105 ) ), vec3<f32>( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar105 ) ) * vec3<f32>( ( min( pow( nodeVar96, -0.9 ), 3.0 ) * 0.004 ) ) ) * vec3<f32>( nodeVar104 ) ) * vec3<f32>( ( ( ( ( ponlaiNightNoise( vec2<f32>( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar105 * 57.0 ) ), ( nodeVar96 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		nodeVar106 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar107 = abs( nodeVar39 );
		let nodeConst30 = ( ( nodeVar107.x >= nodeVar107.y ) && ( nodeVar107.x >= nodeVar107.z ) );

		if ( nodeConst30 ) {


			if ( ( nodeVar39.x > 0.0 ) ) {

				nodeVar109 = 0.0;

			} else {

				nodeVar109 = 1.0;

			}

			nodeVar108 = nodeVar109;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if ( nodeConst31 ) {


				if ( ( nodeVar39.y > 0.0 ) ) {

					nodeVar111 = 2.0;

				} else {

					nodeVar111 = 3.0;

				}

				nodeVar110 = nodeVar111;

			} else {


				if ( ( nodeVar39.z > 0.0 ) ) {

					nodeVar112 = 4.0;

				} else {

					nodeVar112 = 5.0;

				}

				nodeVar110 = nodeVar112;

			}

			nodeVar108 = nodeVar110;

		}

		nodeVar113 = nodeVar108;

		if ( nodeConst30 ) {

			nodeVar114 = nodeVar39.zy;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if ( nodeConst31 ) {

				nodeVar115 = nodeVar39.xz;

			} else {

				nodeVar115 = nodeVar39.xy;

			}

			nodeVar114 = nodeVar115;

		}


		if ( nodeConst30 ) {

			nodeVar116 = nodeVar107.x;

		} else {

			let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

			if ( nodeConst31 ) {

				nodeVar117 = nodeVar107.y;

			} else {

				nodeVar117 = nodeVar107.z;

			}

			nodeVar116 = nodeVar117;

		}

		nodeVar118 = ( nodeVar114 / vec2<f32>( nodeVar116 ) );
		nodeVar119 = min( floor( ( ( ( nodeVar118 * vec2<f32>( 0.5 ) ) + vec2<f32>( 0.5 ) ) * vec2<f32>( 400.0 ) ) ), vec2<f32>( 399.0 ) );
		nodeVar120 = ( nodeVar119 + vec2<f32>( ( ( nodeVar113 * 1031.0 ) + 29.0 ), ( ( nodeVar113 * 557.0 ) - 29.0 ) ) );

		if ( ( ponlaiNightHash( nodeVar120 ) < ( nodeVar52 * 0.6 ) ) ) {

			nodeVar121 = ( ( ( ( nodeVar119 + ( ( vec2<f32>( ponlaiNightHash( ( nodeVar120 + vec2<f32>( 29.3, 71.7 ) ) ), ponlaiNightHash( ( nodeVar120 + vec2<f32>( 83.1, 17.6 ) ) ) ) * vec2<f32>( 0.6 ) ) + vec2<f32>( 0.2 ) ) ) / vec2<f32>( 400.0 ) ) * vec2<f32>( 2.0 ) ) - vec2<f32>( 1.0 ) );
			nodeVar122 = max( ponlaiNightHash( ( nodeVar120 + vec2<f32>( 41.7, 113.9 ) ) ), 0.0001 );
			nodeVar123 = ( ( nodeVar36 * nodeVar36 ) * 0.25 );

			if ( nodeConst30 ) {


				if ( ( nodeVar39.x > 0.0 ) ) {

					nodeVar125 = 1.0;

				} else {

					nodeVar125 = -1.0;

				}

				nodeVar124 = vec3<f32>( nodeVar125, nodeVar121.y, nodeVar121.x );

			} else {

				let nodeConst31 = ( nodeVar107.y >= nodeVar107.z );

				if ( nodeConst31 ) {


					if ( ( nodeVar39.y > 0.0 ) ) {

						nodeVar127 = 1.0;

					} else {

						nodeVar127 = -1.0;

					}

					nodeVar126 = vec3<f32>( nodeVar121.x, nodeVar127, nodeVar121.y );

				} else {


					if ( ( nodeVar39.z > 0.0 ) ) {

						nodeVar128 = 1.0;

					} else {

						nodeVar128 = -1.0;

					}

					nodeVar126 = vec3<f32>( nodeVar121.x, nodeVar121.y, nodeVar128 );

				}

				nodeVar124 = nodeVar126;

			}

			nodeVar129 = ( nodeVar39 - normalize( nodeVar124 ) );
			nodeVar130 = exp( ( ( dot( nodeVar129, nodeVar129 ) / nodeVar123 ) * -0.5 ) );
			nodeVar131 = ponlaiNightHash( ( nodeVar120 + vec2<f32>( 197.1, 7.3 ) ) );
			nodeVar106 = ( ( ( mix( mix( vec3<f32>( 1.0, 0.72, 0.5 ), vec3<f32>( 1.0, 0.95, 0.88 ), smoothstep( 0.0, 0.35, nodeVar131 ) ), vec3<f32>( 0.7, 0.82, 1.0 ), smoothstep( 0.55, 1.0, nodeVar131 ) ) * vec3<f32>( ( min( pow( nodeVar122, -0.9 ), 3.0 ) * 0.004 ) ) ) * vec3<f32>( nodeVar130 ) ) * vec3<f32>( ( ( ( ( ponlaiNightNoise( vec2<f32>( ( ( object.nodeUniform41 * 2.3 ) + ( nodeVar131 * 57.0 ) ), ( nodeVar122 * 91.0 ) ) ) - 0.5 ) * ( 1.0 - smoothstep( 0.02, 0.2, nodeVar0.y ) ) ) * 0.4 ) + 1.0 ) ) );
			

		}

		let nodeConst32 = clamp( object.nodeUniform42, 0.0, 1.0 );
		nodeVar37 = ( ( ( ( ( nodeVar53 + ( ( nodeVar80 + nodeVar106 ) * vec3<f32>( ( 1.0 - ( nodeConst32 * 0.7 ) ) ) ) ) + ( ( ( mix( vec3<f32>( 0.66, 0.75, 1.0 ), vec3<f32>( 1.0, 0.88, 0.74 ), smoothstep( 0.9, 2.0, nodeVar52 ) ) * vec3<f32>( nodeVar52 ) ) * vec3<f32>( 0.03 ) ) * vec3<f32>( ( 1.0 - ( nodeConst32 * 0.88 ) ) ) ) ) * vec3<f32>( nodeVar38 ) ) * vec3<f32>( smoothstep( -0.01, 0.12, nodeVar0.y ) ) ) * vec3<f32>( 0.0625 ) );
		

	}

	let nodeConst33 = vec3<f32>( nodeVar0.x, max( nodeVar0.y, 0.0 ), nodeVar0.z );
	nodeVar132 = atmoMuTexel( nodeConst33.y, object.nodeUniform3, 512.0 );
	nodeVar133 = atmoBsplineTaps( nodeVar132.x );
	nodeVar134 = ( clamp( nodeVar133.x, nodeVar132.y, nodeVar132.z ) / 512.0 );
	nodeVar135 = ( clamp( nodeVar133.y, nodeVar132.y, nodeVar132.z ) / 512.0 );
	let nodeConst34 = vec2<f32>( nodeVar135, 0.25 );
	nodeVar136 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst34, 0.0 );
	let nodeConst35 = vec2<f32>( nodeVar134, 0.25 );
	nodeVar137 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst35, 0.0 );
	nodeVar138 = mix( nodeVar136, nodeVar137, nodeVar133.z );
	let nodeConst36 = vec2<f32>( nodeVar135, 0.25 );
	nodeVar139 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst36, 0.0 ).xy;
	let nodeConst37 = vec2<f32>( nodeVar134, 0.25 );
	nodeVar140 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst37, 0.0 ).xy;
	nodeVar141 = mix( nodeVar139, nodeVar140, nodeVar133.z );
	nodeVar142 = dot( nodeConst33, object.nodeUniform45 );
	nodeVar143 = atmoMuTexel( nodeConst33.y, object.nodeUniform3, 512.0 );
	nodeVar144 = atmoBsplineTaps( nodeVar143.x );
	nodeVar145 = ( clamp( nodeVar144.x, nodeVar143.y, nodeVar143.z ) / 512.0 );
	nodeVar146 = ( clamp( nodeVar144.y, nodeVar143.y, nodeVar143.z ) / 512.0 );
	let nodeConst38 = vec2<f32>( nodeVar146, 0.75 );
	nodeVar147 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst38, 0.0 );
	let nodeConst39 = vec2<f32>( nodeVar145, 0.75 );
	nodeVar148 = textureSampleLevel( nodeUniform43, nodeUniform43_sampler, nodeConst39, 0.0 );
	nodeVar149 = mix( nodeVar147, nodeVar148, nodeVar144.z );
	let nodeConst40 = vec2<f32>( nodeVar146, 0.75 );
	nodeVar150 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = vec2<f32>( nodeVar145, 0.75 );
	nodeVar151 = textureSampleLevel( nodeUniform44, nodeUniform44_sampler, nodeConst41, 0.0 ).xy;
	nodeVar152 = mix( nodeVar150, nodeVar151, nodeVar144.z );
	nodeVar153 = dot( nodeConst33, object.nodeUniform46 );

	if ( nodeVar35 ) {

		nodeVar154 = nodeVar34.w;

	} else {

		nodeVar154 = 1.0;

	}

	nodeVar155 = nodeVar154;
	nodeVar156 = textureLoad( nodeUniform48, vec2<i32>( ( object.nodeUniform49 * vec3<f32>( vec2<f32>( vec2<i32>( 0, 0 ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar157 = deckPattern( nodeVar0, ( nodeVar34.xyz * vec3<f32>( object.nodeUniform47 ) ), nodeVar156.xyz, object.nodeUniform50 );
	nodeVar158 = deckGlow( nodeVar0, nodeVar156.xyz, ( 1.0 - nodeVar34.w ), object.nodeUniform45, object.nodeUniform46, object.nodeUniform51, vec4<f32>( cloudColumnTopRead.value[ 2u ].x, cloudColumnTopRead.value[ 2u ].y, object.nodeUniform53, mix( object.nodeUniform54, mix( object.nodeUniform54, object.nodeUniform55, smoothstep( object.nodeUniform56, object.nodeUniform57, ( acos( clamp( dot( nodeVar0, object.nodeUniform45 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform58 * object.nodeUniform59 ) ) ), ( ( vec4<f32>( 0.85, 0.45, 0.3, 0.48 ) * vec4<f32>( ( 1.0 - object.nodeUniform59 ) ) ) + ( vec4<f32>( object.nodeUniform60, object.nodeUniform61, object.nodeUniform62, object.nodeUniform63 ) * vec4<f32>( object.nodeUniform59 ) ) ), nodeVar157 );

	if ( nodeVar35 ) {

		nodeVar159 = ( ( nodeVar34.xyz * vec3<f32>( object.nodeUniform64 ) ) * vec3<f32>( object.nodeUniform47 ) );

	} else {

		nodeVar159 = vec3<f32>( 0.0, 0.0, 0.0 );

	}

	nodeVar160 = ( nodeVar159 + ( nodeVar158 * vec3<f32>( step( 0.0, nodeVar0.y ) ) ) );
	nodeVar161 = ( object.nodeUniform65 * vec4<f32>( nodeVar0, 0.0 ) ).xyz;
	nodeVar162 = ( object.nodeUniform66 * vec4<f32>( nodeVar161, 1.0 ) );
	nodeVar163 = max( ( - nodeVar161.z ), 0.0001 );
	nodeVar164 = ( object.nodeUniform67.y + 6360000.0 );
	nodeVar165 = ( nodeVar0.y < 0.0 );

	if ( nodeVar165 ) {

		nodeVar166 = ( object.nodeUniform67.y / max( ( - nodeVar0.y ), 0.000001 ) );

	} else {

		nodeVar166 = ( ( - ( nodeVar164 * nodeVar0.y ) ) + sqrt( ( ( ( nodeVar164 * nodeVar164 ) * ( nodeVar0.y * nodeVar0.y ) ) + ( ( 6460000.0 - nodeVar164 ) * ( nodeVar164 + 6460000.0 ) ) ) ) );

	}

	nodeVar167 = nodeVar166;
	nodeVar168 = nodeVar167;
	nodeVar169 = min( ( nodeVar168 * nodeVar163 ), object.nodeUniform68 );
	let nodeConst42 = vec3<f32>( vec2<f32>( ( ( ( nodeVar162.x / nodeVar162.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar162.y / nodeVar162.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar169 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) - 0.5 ) / 64.0 ) );
	nodeVar170 = ( ( nodeConst42 * object.nodeUniform70 ) - vec3<f32>( 0.5 ) );
	nodeVar171 = floor( nodeVar170 );
	nodeVar172 = ( nodeVar170 - nodeVar171 );
	let nodeConst43 = ( nodeVar172 * nodeVar172 );
	let nodeConst44 = ( nodeConst43 * nodeVar172 );
	let nodeConst45 = ( ( ( ( nodeConst44 * vec3<f32>( 3.0 ) ) - ( nodeConst43 * vec3<f32>( 6.0 ) ) ) + vec3<f32>( 4.0 ) ) / vec3<f32>( 6.0 ) );
	nodeVar173 = ( ( ( ( ( ( - nodeConst44 ) + ( nodeConst43 * vec3<f32>( 3.0 ) ) ) - ( nodeVar172 * vec3<f32>( 3.0 ) ) ) + vec3<f32>( 1.0 ) ) / vec3<f32>( 6.0 ) ) + nodeConst45 );
	let nodeConst46 = ( nodeConst44 / vec3<f32>( 6.0 ) );
	nodeVar174 = ( ( ( ( ( ( nodeConst44 * vec3<f32>( -3.0 ) ) + ( nodeConst43 * vec3<f32>( 3.0 ) ) ) + ( nodeVar172 * vec3<f32>( 3.0 ) ) ) + vec3<f32>( 1.0 ) ) / vec3<f32>( 6.0 ) ) + nodeConst46 );
	nodeVar175 = ( ( ( nodeVar171 - vec3<f32>( 0.5 ) ) + ( nodeConst45 / nodeVar173 ) ) / object.nodeUniform70 );
	nodeVar176 = ( ( ( nodeVar171 + vec3<f32>( 1.5 ) ) + ( nodeConst46 / nodeVar174 ) ) / object.nodeUniform70 );

	if ( ( object.nodeUniform71.y > 0.5 ) ) {

		nodeVar178 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar176.x, nodeVar176.y, nodeVar176.z ), 0.0 );
		nodeVar179 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar175.x, nodeVar176.y, nodeVar176.z ), 0.0 );
		nodeVar180 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar176.x, nodeVar175.y, nodeVar176.z ), 0.0 );
		nodeVar181 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar175.x, nodeVar175.y, nodeVar176.z ), 0.0 );
		nodeVar182 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar176.x, nodeVar176.y, nodeVar175.z ), 0.0 );
		nodeVar183 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar175.x, nodeVar176.y, nodeVar175.z ), 0.0 );
		nodeVar184 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar176.x, nodeVar175.y, nodeVar175.z ), 0.0 );
		nodeVar185 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar175.x, nodeVar175.y, nodeVar175.z ), 0.0 );
		nodeVar177 = mix( mix( mix( nodeVar178, nodeVar179, nodeVar173.x ), mix( nodeVar180, nodeVar181, nodeVar173.x ), nodeVar173.y ), mix( mix( nodeVar182, nodeVar183, nodeVar173.x ), mix( nodeVar184, nodeVar185, nodeVar173.x ), nodeVar173.y ), nodeVar173.z );

	} else {

		nodeVar186 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, nodeConst42, 0.0 );
		nodeVar177 = nodeVar186;

	}

	nodeVar187 = nodeVar177;
	nodeVar188 = ( ( nodeVar187.xyz * vec3<f32>( object.nodeUniform73 ) ) * vec3<f32>( object.nodeUniform25 ) );
	let nodeConst47 = ( nodeVar168 * hazeMeanExtinction( object.nodeUniform67.y, ( object.nodeUniform67.y + ( nodeVar0.y * nodeVar168 ) ), object.nodeUniform75, object.nodeUniform76 ) );
	nodeVar189 = ( object.nodeUniform74 * vec3<f32>( nodeConst47 ) );
	nodeVar190 = bandToDisplay( ( nodeVar189 * vec3<f32>( hazeExpShare( nodeVar189.x ), hazeExpShare( nodeVar189.y ), hazeExpShare( nodeVar189.z ) ) ), object.nodeUniform77 );
	nodeVar191 = ( object.nodeUniform74 * vec3<f32>( ( nodeConst47 * ( ( object.nodeUniform69.x + ( ( object.nodeUniform69.y * ( exp2( ( ceil( ( log2( ( ( ( max( ( nodeVar169 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) ) * object.nodeUniform69.w ) ) - 1.0 ) ) / ( object.nodeUniform69.z - 1.0 ) ) ) / max( nodeVar169, 0.000001 ) ) ) ) );
	nodeVar192 = bandToDisplay( ( nodeVar191 * vec3<f32>( hazeExpShare( nodeVar191.x ), hazeExpShare( nodeVar191.y ), hazeExpShare( nodeVar191.z ) ) ), object.nodeUniform77 );

	nodeVar193 = select( nodeVar192, nodeVar190, vec3<bool>( ( object.nodeUniform71.z > 0.5 ) ) );

	nodeVar194 = nodeVar193;
	nodeVar195 = ( object.nodeUniform27 + ( object.nodeUniform78 * 0.5 ) );
	nodeVar196 = ( object.nodeUniform26 + 6360000.0 );
	nodeVar197 = ( nodeVar196 * max( nodeVar0.y, 0.0 ) );
	nodeVar198 = ( ( nodeVar195 - object.nodeUniform26 ) * ( nodeVar196 + ( nodeVar195 + 6360000.0 ) ) );
	nodeVar199 = ( nodeVar198 / ( sqrt( ( ( nodeVar197 * nodeVar197 ) + nodeVar198 ) ) + nodeVar197 ) );
	nodeVar200 = nodeVar199;
	nodeVar201 = 0.0;
	nodeVar202 = dot( nodeVar0, object.nodeUniform9 );
	let nodeConst48 = ( vec2<f32>( dot( nodeVar0, object.nodeUniform10 ), dot( nodeVar0, object.nodeUniform11 ) ) / ( object.nodeUniform12 * vec2<f32>( max( nodeVar202, 0.0001 ) ) ) );
	nodeVar203 = vec2<f32>( ( ( nodeConst48.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst48.y * 0.5 ) ) );

	if ( ( ( ( ( ( ( object.nodeUniform13 > 0.5 ) && ( nodeVar202 > 0.01 ) ) && ( nodeVar203.x >= 0.0 ) ) && ( nodeVar203.x <= 1.0 ) ) && ( nodeVar203.y >= 0.0 ) ) && ( nodeVar203.y <= 1.0 ) ) ) {

		nodeVar204 = textureSampleLevel( nodeUniform79, nodeUniform79_sampler, nodeVar203, 0.0 );
		nodeVar205 = nodeVar204;

		if ( ( nodeVar205.y > 0.001 ) ) {

			nodeVar200 = ( ( nodeVar205.x / nodeVar205.y ) * 1000.0 );
			

		}

		nodeVar201 = nodeVar205.z;
		

	}

	nodeVar206 = mix( nodeVar199, nodeVar200, object.nodeUniform80 );
	nodeVar207 = max( ( ( object.nodeUniform81 - object.nodeUniform26 ) * ( nodeVar196 + ( object.nodeUniform81 + 6360000.0 ) ) ), 0.0 );
	nodeVar208 = ( object.nodeUniform65 * vec4<f32>( nodeVar0, 0.0 ) ).xyz;
	nodeVar209 = ( object.nodeUniform66 * vec4<f32>( nodeVar208, 1.0 ) );
	nodeVar210 = max( ( - nodeVar208.z ), 0.0001 );
	nodeVar211 = ( object.nodeUniform67.y + 6360000.0 );
	nodeVar212 = ( nodeVar0.y < 0.0 );

	if ( nodeVar212 ) {

		nodeVar213 = ( object.nodeUniform67.y / max( ( - nodeVar0.y ), 0.000001 ) );

	} else {

		nodeVar213 = ( ( - ( nodeVar211 * nodeVar0.y ) ) + sqrt( ( ( ( nodeVar211 * nodeVar211 ) * ( nodeVar0.y * nodeVar0.y ) ) + ( ( 6460000.0 - nodeVar211 ) * ( nodeVar211 + 6460000.0 ) ) ) ) );

	}

	nodeVar214 = nodeVar213;
	nodeVar215 = min( mix( nodeVar206, ( nodeVar207 / ( sqrt( ( ( nodeVar197 * nodeVar197 ) + nodeVar207 ) ) + nodeVar197 ) ), clamp( ( nodeVar201 / max( ( 1.0 - nodeVar155 ), 0.0001 ) ), 0.0, 1.0 ) ), nodeVar214 );
	nodeVar216 = min( ( nodeVar215 * nodeVar210 ), object.nodeUniform68 );
	let nodeConst49 = vec3<f32>( vec2<f32>( ( ( ( nodeVar209.x / nodeVar209.w ) * 0.5 ) + 0.5 ), ( 0.5 - ( ( nodeVar209.y / nodeVar209.w ) * 0.5 ) ) ), ( ( ( log2( ( ( ( max( ( nodeVar216 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) - 0.5 ) / 64.0 ) );
	nodeVar217 = ( ( nodeConst49 * object.nodeUniform70 ) - vec3<f32>( 0.5 ) );
	nodeVar218 = floor( nodeVar217 );
	nodeVar219 = ( nodeVar217 - nodeVar218 );
	let nodeConst50 = ( nodeVar219 * nodeVar219 );
	let nodeConst51 = ( nodeConst50 * nodeVar219 );
	let nodeConst52 = ( ( ( ( nodeConst51 * vec3<f32>( 3.0 ) ) - ( nodeConst50 * vec3<f32>( 6.0 ) ) ) + vec3<f32>( 4.0 ) ) / vec3<f32>( 6.0 ) );
	nodeVar220 = ( ( ( ( ( ( - nodeConst51 ) + ( nodeConst50 * vec3<f32>( 3.0 ) ) ) - ( nodeVar219 * vec3<f32>( 3.0 ) ) ) + vec3<f32>( 1.0 ) ) / vec3<f32>( 6.0 ) ) + nodeConst52 );
	let nodeConst53 = ( nodeConst51 / vec3<f32>( 6.0 ) );
	nodeVar221 = ( ( ( ( ( ( nodeConst51 * vec3<f32>( -3.0 ) ) + ( nodeConst50 * vec3<f32>( 3.0 ) ) ) + ( nodeVar219 * vec3<f32>( 3.0 ) ) ) + vec3<f32>( 1.0 ) ) / vec3<f32>( 6.0 ) ) + nodeConst53 );
	nodeVar222 = ( ( ( nodeVar218 - vec3<f32>( 0.5 ) ) + ( nodeConst52 / nodeVar220 ) ) / object.nodeUniform70 );
	nodeVar223 = ( ( ( nodeVar218 + vec3<f32>( 1.5 ) ) + ( nodeConst53 / nodeVar221 ) ) / object.nodeUniform70 );

	if ( ( object.nodeUniform71.y > 0.5 ) ) {

		nodeVar225 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar223.x, nodeVar223.y, nodeVar223.z ), 0.0 );
		nodeVar226 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar222.x, nodeVar223.y, nodeVar223.z ), 0.0 );
		nodeVar227 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar223.x, nodeVar222.y, nodeVar223.z ), 0.0 );
		nodeVar228 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar222.x, nodeVar222.y, nodeVar223.z ), 0.0 );
		nodeVar229 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar223.x, nodeVar223.y, nodeVar222.z ), 0.0 );
		nodeVar230 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar222.x, nodeVar223.y, nodeVar222.z ), 0.0 );
		nodeVar231 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar223.x, nodeVar222.y, nodeVar222.z ), 0.0 );
		nodeVar232 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, vec3<f32>( nodeVar222.x, nodeVar222.y, nodeVar222.z ), 0.0 );
		nodeVar224 = mix( mix( mix( nodeVar225, nodeVar226, nodeVar220.x ), mix( nodeVar227, nodeVar228, nodeVar220.x ), nodeVar220.y ), mix( mix( nodeVar229, nodeVar230, nodeVar220.x ), mix( nodeVar231, nodeVar232, nodeVar220.x ), nodeVar220.y ), nodeVar220.z );

	} else {

		nodeVar233 = textureSampleLevel( nodeUniform72, nodeUniform72_sampler, nodeConst49, 0.0 );
		nodeVar224 = nodeVar233;

	}

	nodeVar234 = nodeVar224;
	nodeVar235 = ( ( nodeVar234.xyz * vec3<f32>( object.nodeUniform73 ) ) * vec3<f32>( object.nodeUniform25 ) );
	let nodeConst54 = ( nodeVar215 * hazeMeanExtinction( object.nodeUniform67.y, ( object.nodeUniform67.y + ( nodeVar0.y * nodeVar215 ) ), object.nodeUniform75, object.nodeUniform76 ) );
	nodeVar236 = ( object.nodeUniform74 * vec3<f32>( nodeConst54 ) );
	nodeVar237 = bandToDisplay( ( nodeVar236 * vec3<f32>( hazeExpShare( nodeVar236.x ), hazeExpShare( nodeVar236.y ), hazeExpShare( nodeVar236.z ) ) ), object.nodeUniform77 );
	nodeVar238 = ( object.nodeUniform74 * vec3<f32>( ( nodeConst54 * ( ( object.nodeUniform69.x + ( ( object.nodeUniform69.y * ( exp2( ( ceil( ( log2( ( ( ( max( ( nodeVar216 - object.nodeUniform69.x ), 0.0 ) * ( object.nodeUniform69.z - 1.0 ) ) / object.nodeUniform69.y ) + 1.0 ) ) / object.nodeUniform69.w ) ) * object.nodeUniform69.w ) ) - 1.0 ) ) / ( object.nodeUniform69.z - 1.0 ) ) ) / max( nodeVar216, 0.000001 ) ) ) ) );
	nodeVar239 = bandToDisplay( ( nodeVar238 * vec3<f32>( hazeExpShare( nodeVar238.x ), hazeExpShare( nodeVar238.y ), hazeExpShare( nodeVar238.z ) ) ), object.nodeUniform77 );

	nodeVar240 = select( nodeVar239, nodeVar237, vec3<bool>( ( object.nodeUniform71.z > 0.5 ) ) );

	nodeVar241 = nodeVar240;
	let nodeConst55 = ( object.nodeUniform71.x > 0.5 );

	nodeVar244 = select( vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 0.0, 0.0, 0.0 ), vec3<bool>( ( object.nodeUniform71.w == 3.0 ) ) );


	nodeVar243 = select( mix( nodeVar244, nodeVar188, nodeVar194 ), nodeVar188, vec3<bool>( ( object.nodeUniform71.w == 1.0 ) ) );


	nodeVar242 = select( vec3<f32>( 0.0, 0.0, 0.0 ), nodeVar243, vec3<bool>( nodeConst55 ) );


	nodeVar245 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar194 ), vec3<bool>( nodeConst55 ) );


	if ( nodeVar35 ) {

		nodeVar246 = ( ( ( ( ( ( ( nodeVar138.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar142, object.nodeUniform82 ) * atmoPolariser( nodeVar142, object.nodeUniform83 ) ) ) ) + ( vec3<f32>( nodeVar138.w, nodeVar141.x, nodeVar141.y ) * vec3<f32>( atmoCornetteShanks( nodeVar142, object.nodeUniform84 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst33, object.nodeUniform45, object.nodeUniform85, ( object.nodeUniform86 * 0.017453292519943295 ) ) ) ) * object.nodeUniform87 ) * vec3<f32>( object.nodeUniform88 ) ) + ( ( ( ( ( ( nodeVar149.xyz * vec3<f32>( object.nodeUniform89 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar153, object.nodeUniform82 ) * atmoPolariser( nodeVar153, object.nodeUniform83 ) ) ) ) + ( ( vec3<f32>( nodeVar149.w, nodeVar152.x, nodeVar152.y ) * vec3<f32>( object.nodeUniform90 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar153, object.nodeUniform84 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst33, object.nodeUniform46, object.nodeUniform85, ( object.nodeUniform86 * 0.017453292519943295 ) ) ) ) * object.nodeUniform91 ) * vec3<f32>( object.nodeUniform92 ) ) ) * vec3<f32>( object.nodeUniform47 ) );

	} else {

		nodeVar246 = nodeVar9.xyz;

	}

	nodeVar247 = ( nodeVar0 - object.nodeUniform97 );
	nodeVar248 = dot( nodeVar247, nodeVar247 );
	nodeVar249 = fwidth( nodeVar248 );

	if ( ( abs( object.nodeUniform97.y ) > 0.98 ) ) {

		nodeVar250 = vec3<f32>( 0.0, 0.0, 1.0 );

	} else {

		nodeVar250 = vec3<f32>( 0.0, 1.0, 0.0 );

	}

	nodeVar251 = normalize( cross( object.nodeUniform97, nodeVar250 ) );
	nodeVar252 = cross( nodeVar251, object.nodeUniform97 );
	nodeVar253 = ponlaiMoonNormal( nodeVar0, object.nodeUniform97, 0.0225 * object.engineSkyControls.z );
	nodeVar254 = vec3<f32>( ( - dot( nodeVar253, object.nodeUniform97 ) ), dot( nodeVar253, nodeVar251 ), dot( nodeVar253, nodeVar252 ) );
	nodeVar255 = vec2<f32>( ( ( atan2( nodeVar254.y, nodeVar254.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( nodeVar254.z, -1.0, 1.0 ) ) * 0.3183098861837907 ) + 0.5 ) );
	nodeVar256 = ( length( fwidth( nodeVar0 ) ) * (42.44131815783876 / object.engineSkyControls.z) );
	let nodeConst56 = dpdx( nodeVar255 );
	nodeVar257 = ( nodeConst56 * vec2<f32>( min( 1.0, ( nodeVar256 / max( length( nodeConst56 ), 1e-9 ) ) ) ) );
	let nodeConst57 = - dpdy( nodeVar255 );
	nodeVar258 = ( nodeConst57 * vec2<f32>( min( 1.0, ( nodeVar256 / max( length( nodeConst57 ), 1e-9 ) ) ) ) );
	nodeVar259 = dpdx( nodeVar254 );
	nodeVar260 = - dpdy( nodeVar254 );
	nodeVar261 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeVar248 < (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z) ) ) {

		nodeVar262 = cross( nodeVar260, nodeVar254 );
		nodeVar263 = cross( nodeVar254, nodeVar259 );
		nodeVar264 = dot( nodeVar259, nodeVar262 );
		let nodeConst58 = ( nodeVar255 + nodeVar257 );
		nodeVar265 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst58, nodeVar257, nodeVar258 );
		let nodeConst59 = ( nodeVar255 + ( - nodeVar257 ) );
		nodeVar266 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst59, nodeVar257, nodeVar258 );
		let nodeConst60 = ( nodeVar255 + nodeVar258 );
		nodeVar267 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst60, nodeVar257, nodeVar258 );
		let nodeConst61 = ( nodeVar255 + ( - nodeVar258 ) );
		nodeVar268 = textureSampleGrad( nodeUniform98, nodeUniform98_sampler, nodeConst61, nodeVar257, nodeVar258 );
		nodeVar269 = ( ( ( ( ( nodeVar262 * vec3<f32>( ( ( ( ( ( nodeVar265.x * 65280.0 ) + ( nodeVar265.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar266.x * 65280.0 ) + ( nodeVar266.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) + ( nodeVar263 * vec3<f32>( ( ( ( ( ( nodeVar267.x * 65280.0 ) + ( nodeVar267.y * 255.0 ) ) * 2.877863474156786e-7 ) - ( ( ( nodeVar268.x * 65280.0 ) + ( nodeVar268.y * 255.0 ) ) * 2.877863474156786e-7 ) ) * 0.5 ) ) ) ) * vec3<f32>( sign( nodeVar264 ) ) ) * vec3<f32>( object.nodeUniform99 ) ) / vec3<f32>( max( abs( nodeVar264 ), 1e-20 ) ) );
		nodeVar270 = mix( nodeVar254, normalize( ( nodeVar254 - ( nodeVar269 * vec3<f32>( min( 1.0, ( 0.4 / max( length( nodeVar269 ), 1e-9 ) ) ) ) ) ) ), smoothstep( 0.0, 0.3, ( - dot( nodeVar253, nodeVar0 ) ) ) );
		nodeVar271 = ( ( ( object.nodeUniform97 * vec3<f32>( ( - nodeVar270.x ) ) ) + ( nodeVar251 * vec3<f32>( nodeVar270.y ) ) ) + ( nodeVar252 * vec3<f32>( nodeVar270.z ) ) );
		nodeVar272 = textureSampleGrad( nodeUniform100, nodeUniform100_sampler, nodeVar255, nodeVar257, nodeVar258 );
		nodeVar273 = nodeVar272.xyz;
		nodeVar274 = ( mix( vec3<f32>( dot( nodeVar273, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), nodeVar273, 0.4 ) * vec3<f32>( 1.81360201511335 ) );
		nodeVar275 = ( - dot( object.nodeUniform101, object.nodeUniform97 ) );
		nodeVar276 = acos( clamp( ( - nodeVar275 ), -1.0, 1.0 ) );

		if ( ( nodeVar275 > 0.0 ) ) {

			nodeVar277 = 1.0;

		} else {

			nodeVar277 = ( sqrt( max( ( 1.0 - ( nodeVar275 * nodeVar275 ) ), 0.0 ) ) * ( ( nodeVar275 * 0.5330440745294618 ) + 1.0 ) );

		}

		nodeVar261 = ( ( ( ( ( object.nodeUniform102 * nodeVar274 ) * vec3<f32>( mix( 1.0, 0.65, smoothstep( 0.0, 0.9, nodeVar275 ) ) ) ) * ( vec3<f32>( ( ( ponlaiMoonOrenNayar( object.nodeUniform101, ( - nodeVar0 ), nodeVar271 ) * ( ( 1.0 / mix( 1.0, max( nodeVar277, 0.05 ), 0.7 ) ) * 4.056271133230326 ) ) * smoothstep( 0.0, 0.0002, ( ( 1.0 - dot( object.nodeUniform101, object.nodeUniform97 ) ) * 0.5 ) ) ) ) + ( vec3<f32>( 0.18, 0.3, 0.55 ) * vec3<f32>( ( ( ( ( ponlaiEarthPhaseLaw( nodeVar276 ) * ( 1.0 - smoothstep( 0.0, 0.1, dot( nodeVar271, object.nodeUniform101 ) ) ) ) * smoothstep( 0.1, 0.35, nodeVar276 ) ) * object.nodeUniform103 ) * 0.0475 ) ) ) ) ) * vec3<f32>( ( 1.0 - smoothstep( ( (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z) - nodeVar249 ), (0.0005062286429384777 * object.engineSkyControls.z * object.engineSkyControls.z), nodeVar248 ) ) ) ) * vec3<f32>( smoothstep( -0.0225 * object.engineSkyControls.z, 0.015 * object.engineSkyControls.z, nodeVar0.y ) ) );
		

	}

	let nodeConst62 = dot( nodeVar0, object.nodeUniform97 );

	if ( ( nodeConst62 > 0.0 ) ) {

		nodeVar278 = smoothstep( 0.98, 1.06, ( length( ( nodeVar0 - ( object.nodeUniform97 * vec3<f32>( nodeConst62 ) ) ) ) / (0.0225 * object.engineSkyControls.z) ) );

	} else {

		nodeVar278 = 1.0;

	}


	if ( nodeVar35 ) {

		nodeVar279 = 1.0;

	} else {

		nodeVar279 = nodeVar9.w;

	}

	let nodeConst63 = ( object.nodeUniform71.x > 0.5 );

	nodeVar282 = select( vec3<f32>( 0.0, 0.0, 0.0 ), vec3<f32>( 0.0, 0.0, 0.0 ), vec3<bool>( ( object.nodeUniform71.w == 3.0 ) ) );


	nodeVar281 = select( mix( nodeVar282, nodeVar235, nodeVar241 ), nodeVar235, vec3<bool>( ( object.nodeUniform71.w == 1.0 ) ) );


	nodeVar280 = select( vec3<f32>( 0.0, 0.0, 0.0 ), nodeVar281, vec3<bool>( nodeConst63 ) );


	nodeVar283 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar241 ), vec3<bool>( nodeConst63 ) );

	// Engine host always enables the approved limb/aureole adjustments.
	// Standalone upstream fixtures retain their original mode.
	let sunMode = u32(object.engineSkyControls.w);
	var sunEdge = clamp( ( ( nodeVar1 - cos(acos(0.9998157121216442) * object.engineSkyControls.y) ) / max( fwidth( nodeVar1 ), 1e-7 ) ), 0.0, 1.0 );
	let sunEdgeWidth = clamp(max(0.055, fwidth(nodeVar2) * 0.8), 0.055, 0.4);
	if ((sunMode & 1u) != 0u) {
		sunEdge = 1.0 - smoothstep(1.0 - sunEdgeWidth, 1.0 + sunEdgeWidth, nodeVar2);
		sunEdge += 0.045 * exp(-max(nodeVar2 - 1.0, 0.0) / 0.22) * (1.0 - smoothstep(2.5, 3.0, nodeVar2));
	}
	// Reduce the washed-out low-sun aureole without touching the solar disc,
	// clouds or stars. Use the dome's own extinction, sampled at the sun.
	if ((sunMode & 2u) != 0u && object.nodeUniform2.y > -0.02 && object.nodeUniform2.y < 0.25 && nodeVar1 > 0.88) {
		let lowSun = (1.0 - smoothstep(0.015, 0.25, object.nodeUniform2.y)) * smoothstep(-0.02, 0.0, object.nodeUniform2.y);
		let aureole = lowSun * smoothstep(0.88, 0.995, nodeVar1);
		let solarAir = bandToDisplay(exp(-(vec3<f32>(0.005802, 0.013558, 0.0331) * object.nodeUniform93 * 8.0 * atmoChapman(795.0, nodeVar4 / 8.0, object.nodeUniform2.y) + vec3<f32>(object.nodeUniform94 * object.nodeUniform95 * 0.005328 * atmoChapman(5300.0, nodeVar4 / 1.2, object.nodeUniform2.y)))), object.nodeUniform77);
		let tint = max(solarAir / max(max(solarAir.r, max(solarAir.g, solarAir.b)), 0.000001), vec3<f32>(0.22));
		nodeVar246 *= mix(vec3<f32>(1.0), mix(vec3<f32>(1.0), tint, 0.65) * 0.48, aureole);
	}
	var solarDiscRadiance = bandToDisplay( exp( ( - ( ( ( ( vec3<f32>( 0.005802, 0.013558, 0.0331 ) * vec3<f32>( object.nodeUniform93 ) ) * vec3<f32>( 8.0 ) ) * vec3<f32>( atmoChapman( 795.0, ( nodeVar4 / 8.0 ), nodeVar0.y ) ) ) + vec3<f32>( ( ( ( object.nodeUniform94 * object.nodeUniform95 ) * 0.005328 ) * atmoChapman( 5300.0, ( nodeVar4 / 1.2 ), nodeVar0.y ) ) ) ) ) ), object.nodeUniform77 ) * object.nodeUniform96;
	// Experimental sunset balance in linear radiance, before tone mapping.
	// Grade the atmosphere/haze terms only: do not tint stars, the moon or
	// the cloud radiance. Keep the existing cloud transmission of the disc.
	if ((sunMode & 4u) != 0u) {
		let sunY = object.nodeUniform2.y;
		let low = (1.0 - smoothstep(0.035, 0.25, sunY)) * smoothstep(-0.045, 0.0, sunY);
		let horizon = (1.0 - smoothstep(0.08, 0.42, nodeVar0.y));
		let forward = smoothstep(0.35, 0.95, nodeVar1);
		let hazeWeight = low * horizon * forward;
		// A soft warm-white disc, still using the native extinction and limb.
		let peak = max(solarDiscRadiance.r, max(solarDiscRadiance.g, solarDiscRadiance.b));
		let discWarm = vec3<f32>(1.0, 0.86, 0.64);
		solarDiscRadiance = mix(solarDiscRadiance, discWarm * peak, low * 0.82) * mix(1.0, 2.8, low);
		// Reduce the forward-scattered veil as well as tinting it. Tint alone
		// cannot recover color once all three channels are display-clipped.
		let air = max((nodeVar242 + nodeVar245 * nodeVar246) * nodeVar155 + nodeVar280 * (1.0 - nodeVar155), vec3<f32>(0.0));
		let airPeak = max(air.r, max(air.g, air.b));
		// Bound the haze relative to the native solar source (in the same
		// radiance units as the original disc, before its angular coverage).
		let sourcePeak = max(object.nodeUniform96.r, max(object.nodeUniform96.g, object.nodeUniform96.b));
		let airLimit = max(0.025, sourcePeak * 0.32);
		let airScale = min(0.28, airLimit / max(airPeak, 0.000001));
		let airGrade = mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.42, 0.095) * airScale, hazeWeight);
		nodeVar246 *= airGrade;
		nodeVar242 *= airGrade;
		nodeVar280 *= airGrade;
	}
	// Engine capture ABI: stationary sky and premultiplied cloud radiance with
	// transmittance. This is the original final dome equation, factored at T.
	let skyPart = ( nodeVar242 + ( nodeVar245 * ( nodeVar246 + ( ( ( ( ( ( ( ( solarDiscRadiance ) * vec3<f32>( sunEdge ) ) * vec3<f32>( ( ( 1.0 - ( nodeVar3 * 0.47 ) ) - ( ( nodeVar3 * nodeVar3 ) * 0.23 ) ) ) ) / vec3<f32>( 0.011135585329767198 ) ) * vec3<f32>( smoothstep( 0.0, 0.001, nodeVar0.y ) ) ) + ( nodeVar261 + ( ponlaiNightMoonGlow( nodeVar0, object.nodeUniform101, object.nodeUniform97, object.nodeUniform102 ) * vec3<f32>( object.nodeUniform104 ) ) ) ) + ( nodeVar37 * vec3<f32>( nodeVar278 ) ) ) * vec3<f32>( nodeVar279 ) ) ) ) );
	let nightFloor = vec3<f32>(0.006, 0.0105, 0.02) * object.engineSkyControls.x;
	let cloudT = clamp(nodeVar155, 0.0, 1.0);
	let cloudPart = nodeVar280 * (1.0 - cloudT) + nodeVar283 * nodeVar160 + nightFloor * (1.0 - cloudT);
	output.m0 = vec4<f32>(clamp((skyPart + nightFloor) * object.nodeUniform106, vec3<f32>(-65504.0), vec3<f32>(65504.0)), 1.0);
	output.m1 = vec4<f32>(clamp(cloudPart * object.nodeUniform106, vec3<f32>(-65504.0), vec3<f32>(65504.0)), cloudT);

	nodeVar286 = textureLoad( nodeUniform111, vec2<i32>( ( object.nodeUniform112 * vec3<f32>( vec2<f32>( vec2<i32>( 0, 0 ) ), 1.0 ) ).xy ), u32( 0u ) );
	let nodeConst67 = min( ( ( exp2( nodeVar286.w ) * 1.0 ) * object.nodeUniform106 ), 65504.0 );
	output.m2 = vec4<f32>( nodeConst67 );

	// result

	return output;

}
