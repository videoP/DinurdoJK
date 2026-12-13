// Three.js r187 - Node System

// global
diagnostic( off, derivative_uniformity );


// directives


// structs

struct OutputStruct {
	@location( 0 ) color: vec4<f32>
};
var<private> output : OutputStruct;

// uniforms
@binding( 0 ) @group( 1 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 1 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform18 : texture_2d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform52_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform52 : texture_2d<f32>;
@binding( 11 ) @group( 1 ) var nodeUniform57_sampler : sampler;
@binding( 12 ) @group( 1 ) var nodeUniform57 : texture_2d<f32>;
@binding( 13 ) @group( 1 ) var nodeUniform58_sampler : sampler;
@binding( 14 ) @group( 1 ) var nodeUniform58 : texture_2d<f32>;

struct cloudColumnTopReadStruct {
	value : array< vec4<f32> >
};
@binding( 8 ) @group( 1 )
var<storage, read> cloudColumnTopRead : cloudColumnTopReadStruct;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform19 : mat3x3<f32>,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : vec3<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : f32,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform32 : f32,
	nodeUniform33 : f32,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform36 : f32,
	nodeUniform37 : f32,
	nodeUniform38 : f32,
	nodeUniform39 : vec3<f32>,
	nodeUniform40 : vec3<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	nodeUniform43 : vec3<f32>,
	nodeUniform44 : vec3<f32>,
	nodeUniform45 : vec3<f32>,
	nodeUniform46 : f32,
	nodeUniform47 : f32,
	nodeUniform48 : vec4<f32>,
	nodeUniform49 : f32,
	nodeUniform50 : f32,
	nodeUniform51 : vec3<f32>,
	nodeUniform53 : vec2<f32>,
	nodeUniform54 : vec4<f32>,
	nodeUniform55 : vec3<f32>,
	nodeUniform56 : f32,
	nodeUniform59 : f32,
	nodeUniform60 : vec3<f32>,
	nodeUniform61 : vec3<f32>,
	nodeUniform62 : vec3<f32>,
	nodeUniform63 : f32,
	nodeUniform64 : f32,
	nodeUniform65 : vec3<f32>,
	nodeUniform66 : vec2<f32>,
	nodeUniform67 : vec3<f32>,
	nodeUniform68 : vec3<f32>,
	nodeUniform69 : vec3<f32>,
	nodeUniform70 : vec3<f32>,
	nodeUniform71 : f32,
	nodeUniform72 : vec3<f32>,
	nodeUniform73 : vec3<f32>,
	nodeUniform74 : f32,
	nodeUniform75 : f32,
	nodeUniform76 : f32,
	nodeUniform77 : vec4<f32>,
	nodeUniform78 : f32,
	nodeUniform79 : vec4<f32>,
	nodeUniform80 : f32,
	nodeUniform81 : vec3<f32>,
	nodeUniform82 : f32,
	nodeUniform83 : f32,
	nodeUniform84 : vec3<f32>,
	nodeUniform85 : f32,
	nodeUniform86 : f32,
	nodeUniform89 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec3<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec3<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec3<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : vec3<f32>;
var<private> nodeVar44 : vec3<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec3<f32>;
var<private> nodeVar54 : vec3<f32>;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : vec3<f32>;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : vec3<f32>;
var<private> nodeVar64 : vec3<f32>;
var<private> nodeVar65 : vec3<f32>;
var<private> nodeVar66 : vec3<f32>;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : vec2<f32>;
var<private> nodeVar71 : vec2<f32>;
var<private> nodeVar72 : vec2<f32>;
var<private> nodeVar73 : vec2<f32>;
var<private> nodeVar74 : vec2<f32>;
var<private> nodeVar75 : vec2<f32>;
var<private> nodeVar76 : vec2<f32>;
var<private> nodeVar77 : vec3<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec4<f32>;
var<private> nodeVar80 : vec4<f32>;
var<private> nodeVar81 : vec4<f32>;
var<private> nodeVar82 : vec4<f32>;
var<private> nodeVar83 : vec2<f32>;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : vec3<f32>;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : vec3<f32>;
var<private> nodeVar89 : vec3<f32>;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : vec3<f32>;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : f32;
var<private> nodeVar95 : vec4<f32>;
var<private> nodeVar96 : vec4<f32>;
var<private> nodeVar97 : vec4<f32>;
var<private> nodeVar98 : vec4<f32>;
var<private> nodeVar99 : vec4<f32>;
var<private> nodeVar100 : vec2<f32>;
var<private> nodeVar101 : vec2<f32>;
var<private> nodeVar102 : vec2<f32>;
var<private> nodeVar103 : vec2<f32>;
var<private> nodeVar104 : vec2<f32>;
var<private> nodeVar105 : vec3<f32>;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : vec3<f32>;
var<private> nodeVar108 : vec3<f32>;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : vec3<f32>;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : vec4<f32>;
var<private> nodeVar115 : vec4<f32>;
var<private> nodeVar116 : vec4<f32>;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : vec2<f32>;
var<private> nodeVar120 : vec2<f32>;
var<private> nodeVar121 : vec2<f32>;
var<private> nodeVar122 : vec2<f32>;
var<private> nodeVar123 : vec2<f32>;
var<private> nodeVar124 : vec3<f32>;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : vec3<f32>;
var<private> nodeVar127 : f32;
var<private> nodeVar128 : f32;
var<private> nodeVar129 : vec3<f32>;
var<private> nodeVar130 : vec3<f32>;
var<private> nodeVar131 : vec3<f32>;
var<private> nodeVar132 : vec2<f32>;
var<private> nodeVar133 : vec2<f32>;
var<private> nodeVar134 : vec2<f32>;
var<private> nodeVar135 : vec2<f32>;
var<private> nodeVar136 : vec2<f32>;
var<private> nodeVar137 : vec2<f32>;
var<private> nodeVar138 : vec2<f32>;
var<private> nodeVar139 : vec3<f32>;
var<private> nodeVar140 : vec4<f32>;
var<private> nodeVar141 : vec4<f32>;
var<private> nodeVar142 : vec4<f32>;
var<private> nodeVar143 : vec4<f32>;
var<private> nodeVar144 : vec4<f32>;
var<private> nodeVar145 : vec2<f32>;
var<private> nodeVar146 : f32;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : vec3<f32>;
var<private> nodeVar149 : f32;
var<private> nodeVar150 : vec3<f32>;
var<private> nodeVar151 : vec3<f32>;
var<private> nodeVar152 : f32;
var<private> nodeVar153 : f32;
var<private> nodeVar154 : vec3<f32>;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : f32;
var<private> nodeVar157 : vec4<f32>;
var<private> nodeVar158 : vec4<f32>;
var<private> nodeVar159 : vec4<f32>;
var<private> nodeVar160 : vec4<f32>;
var<private> nodeVar161 : vec4<f32>;
var<private> nodeVar162 : vec2<f32>;
var<private> nodeVar163 : vec2<f32>;
var<private> nodeVar164 : vec2<f32>;
var<private> nodeVar165 : vec2<f32>;
var<private> nodeVar166 : vec2<f32>;
var<private> nodeVar167 : vec3<f32>;
var<private> nodeVar168 : f32;
var<private> nodeVar169 : vec3<f32>;
var<private> nodeVar170 : vec3<f32>;
var<private> nodeVar171 : f32;
var<private> nodeVar172 : f32;
var<private> nodeVar173 : vec3<f32>;
var<private> nodeVar174 : f32;
var<private> nodeVar175 : f32;
var<private> nodeVar176 : vec4<f32>;
var<private> nodeVar177 : vec4<f32>;
var<private> nodeVar178 : vec4<f32>;
var<private> nodeVar179 : vec4<f32>;
var<private> nodeVar180 : vec4<f32>;
var<private> nodeVar181 : vec2<f32>;
var<private> nodeVar182 : vec2<f32>;
var<private> nodeVar183 : vec2<f32>;
var<private> nodeVar184 : vec2<f32>;
var<private> nodeVar185 : vec2<f32>;
var<private> nodeVar186 : vec3<f32>;
var<private> nodeVar187 : f32;
var<private> nodeVar188 : vec3<f32>;
var<private> nodeVar189 : vec3<f32>;
var<private> nodeVar190 : f32;
var<private> nodeVar191 : f32;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : f32;
var<private> nodeVar194 : f32;
var<private> nodeVar195 : f32;
var<private> nodeVar196 : f32;
var<private> nodeVar197 : f32;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : f32;
var<private> nodeVar200 : vec2<f32>;
var<private> nodeVar201 : vec2<f32>;
var<private> nodeVar202 : vec3<f32>;
var<private> nodeVar203 : vec3<f32>;
var<private> nodeVar204 : f32;
var<private> nodeVar205 : f32;
var<private> nodeVar206 : f32;
var<private> nodeVar207 : f32;
var<private> nodeVar208 : f32;
var<private> nodeVar209 : f32;
var<private> nodeVar210 : vec2<f32>;
var<private> nodeVar211 : vec2<f32>;
var<private> nodeVar212 : vec3<f32>;
var<private> nodeVar213 : vec3<f32>;
var<private> nodeVar214 : f32;
var<private> nodeVar215 : f32;
var<private> nodeVar216 : f32;
var<private> nodeVar217 : f32;
var<private> nodeVar218 : vec3<f32>;
var<private> nodeVar219 : f32;
var<private> nodeVar220 : f32;
var<private> nodeVar221 : f32;
var<private> nodeVar222 : vec3<f32>;
var<private> nodeVar223 : vec3<f32>;
var<private> nodeVar224 : vec3<f32>;
var<private> nodeVar225 : vec3<f32>;
var<private> nodeVar226 : f32;
var<private> nodeVar227 : f32;
var<private> nodeVar228 : f32;
var<private> nodeVar229 : vec2<f32>;
var<private> nodeVar230 : vec2<f32>;
var<private> nodeVar231 : vec2<f32>;
var<private> nodeVar232 : vec2<f32>;
var<private> nodeVar233 : vec2<f32>;
var<private> nodeVar234 : vec2<f32>;
var<private> nodeVar235 : vec2<f32>;
var<private> nodeVar236 : vec3<f32>;
var<private> nodeVar237 : vec4<f32>;
var<private> nodeVar238 : vec4<f32>;
var<private> nodeVar239 : vec4<f32>;
var<private> nodeVar240 : vec4<f32>;
var<private> nodeVar241 : vec4<f32>;
var<private> nodeVar242 : vec2<f32>;
var<private> nodeVar243 : f32;
var<private> nodeVar244 : f32;
var<private> nodeVar245 : vec3<f32>;
var<private> nodeVar246 : f32;
var<private> nodeVar247 : vec3<f32>;
var<private> nodeVar248 : vec3<f32>;
var<private> nodeVar249 : f32;
var<private> nodeVar250 : f32;
var<private> nodeVar251 : vec3<f32>;
var<private> nodeVar252 : f32;
var<private> nodeVar253 : f32;
var<private> nodeVar254 : vec4<f32>;
var<private> nodeVar255 : vec4<f32>;
var<private> nodeVar256 : vec4<f32>;
var<private> nodeVar257 : vec4<f32>;
var<private> nodeVar258 : vec4<f32>;
var<private> nodeVar259 : vec2<f32>;
var<private> nodeVar260 : vec2<f32>;
var<private> nodeVar261 : vec2<f32>;
var<private> nodeVar262 : vec2<f32>;
var<private> nodeVar263 : vec2<f32>;
var<private> nodeVar264 : vec3<f32>;
var<private> nodeVar265 : f32;
var<private> nodeVar266 : vec3<f32>;
var<private> nodeVar267 : vec3<f32>;
var<private> nodeVar268 : f32;
var<private> nodeVar269 : f32;
var<private> nodeVar270 : vec3<f32>;
var<private> nodeVar271 : f32;
var<private> nodeVar272 : f32;
var<private> nodeVar273 : vec4<f32>;
var<private> nodeVar274 : vec4<f32>;
var<private> nodeVar275 : vec4<f32>;
var<private> nodeVar276 : vec4<f32>;
var<private> nodeVar277 : vec4<f32>;
var<private> nodeVar278 : vec2<f32>;
var<private> nodeVar279 : vec2<f32>;
var<private> nodeVar280 : vec2<f32>;
var<private> nodeVar281 : vec2<f32>;
var<private> nodeVar282 : vec2<f32>;
var<private> nodeVar283 : vec3<f32>;
var<private> nodeVar284 : f32;
var<private> nodeVar285 : vec3<f32>;
var<private> nodeVar286 : f32;
var<private> nodeVar287 : f32;
var<private> nodeVar288 : vec3<f32>;
var<private> nodeVar289 : vec3<f32>;
var<private> nodeVar290 : vec3<f32>;
var<private> nodeVar291 : vec2<f32>;
var<private> nodeVar292 : vec2<f32>;
var<private> nodeVar293 : vec2<f32>;
var<private> nodeVar294 : vec2<f32>;
var<private> nodeVar295 : vec2<f32>;
var<private> nodeVar296 : vec2<f32>;
var<private> nodeVar297 : vec2<f32>;
var<private> nodeVar298 : vec3<f32>;
var<private> nodeVar299 : vec4<f32>;
var<private> nodeVar300 : vec4<f32>;
var<private> nodeVar301 : vec4<f32>;
var<private> nodeVar302 : vec4<f32>;
var<private> nodeVar303 : vec4<f32>;
var<private> nodeVar304 : vec2<f32>;
var<private> nodeVar305 : f32;
var<private> nodeVar306 : f32;
var<private> nodeVar307 : vec3<f32>;
var<private> nodeVar308 : f32;
var<private> nodeVar309 : vec3<f32>;
var<private> nodeVar310 : vec3<f32>;
var<private> nodeVar311 : f32;
var<private> nodeVar312 : f32;
var<private> nodeVar313 : vec3<f32>;
var<private> nodeVar314 : f32;
var<private> nodeVar315 : f32;
var<private> nodeVar316 : vec4<f32>;
var<private> nodeVar317 : vec4<f32>;
var<private> nodeVar318 : vec4<f32>;
var<private> nodeVar319 : vec4<f32>;
var<private> nodeVar320 : vec4<f32>;
var<private> nodeVar321 : vec2<f32>;
var<private> nodeVar322 : vec2<f32>;
var<private> nodeVar323 : vec2<f32>;
var<private> nodeVar324 : vec2<f32>;
var<private> nodeVar325 : vec2<f32>;
var<private> nodeVar326 : vec3<f32>;
var<private> nodeVar327 : f32;
var<private> nodeVar328 : vec3<f32>;
var<private> nodeVar329 : vec3<f32>;
var<private> nodeVar330 : f32;
var<private> nodeVar331 : f32;
var<private> nodeVar332 : vec3<f32>;
var<private> nodeVar333 : f32;
var<private> nodeVar334 : f32;
var<private> nodeVar335 : vec4<f32>;
var<private> nodeVar336 : vec4<f32>;
var<private> nodeVar337 : vec4<f32>;
var<private> nodeVar338 : vec4<f32>;
var<private> nodeVar339 : vec4<f32>;
var<private> nodeVar340 : vec2<f32>;
var<private> nodeVar341 : vec2<f32>;
var<private> nodeVar342 : vec2<f32>;
var<private> nodeVar343 : vec2<f32>;
var<private> nodeVar344 : vec2<f32>;
var<private> nodeVar345 : vec3<f32>;
var<private> nodeVar346 : f32;
var<private> nodeVar347 : vec3<f32>;
var<private> nodeVar348 : vec3<f32>;
var<private> nodeVar349 : vec3<f32>;
var<private> nodeVar350 : vec3<f32>;
var<private> nodeVar351 : vec3<f32>;
var<private> nodeVar352 : vec3<f32>;
var<private> nodeVar353 : vec3<f32>;
var<private> nodeVar354 : vec3<f32>;

// codes
fn equirectToDir ( q : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return vec3<f32>( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );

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


fn hazeExpShare ( x : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( x < 0.001 ) ) {

		nodeVar0 = ( ( 1.0 - ( x * 0.5 ) ) + ( ( x * x ) / 6.0 ) );

	} else {

		nodeVar0 = ( ( 1.0 - exp( ( - x ) ) ) / max( x, 1e-30 ) );

	}


	return nodeVar0;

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


fn hazeFormKeep ( depth : f32, g : f32 ) -> f32 {

	


	return ( hazeExpShare( ( ( 2.0 - g ) * depth ) ) / max( hazeExpShare( depth ), 1e-30 ) );

}


fn hazeDropletPhase ( nu : f32, tau : f32, lobes : vec3<f32>, octaves : vec3<f32> ) -> f32 {

	

	let nodeConst0 = ( lobes.x * 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = ( lobes.y * 1.0 );
	let nodeConst3 = ( nodeConst2 * nodeConst2 );
	let nodeConst4 = ( 1.0 * octaves.x );
	let nodeConst5 = ( 1.0 * octaves.z );
	let nodeConst6 = ( lobes.x * nodeConst5 );
	let nodeConst7 = ( nodeConst6 * nodeConst6 );
	let nodeConst8 = ( lobes.y * nodeConst5 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	let nodeConst10 = ( 1.0 * octaves.y );
	let nodeConst11 = ( nodeConst4 * octaves.x );
	let nodeConst12 = ( nodeConst5 * octaves.z );
	let nodeConst13 = ( lobes.x * nodeConst12 );
	let nodeConst14 = ( nodeConst13 * nodeConst13 );
	let nodeConst15 = ( lobes.y * nodeConst12 );
	let nodeConst16 = ( nodeConst15 * nodeConst15 );
	let nodeConst17 = ( nodeConst10 * octaves.y );
	let nodeConst18 = ( nodeConst12 * octaves.z );
	let nodeConst19 = ( lobes.x * nodeConst18 );
	let nodeConst20 = ( nodeConst19 * nodeConst19 );
	let nodeConst21 = ( lobes.y * nodeConst18 );
	let nodeConst22 = ( nodeConst21 * nodeConst21 );

	return ( ( ( ( 0.0 + ( ( 1.0 * mix( ( ( 1.0 - nodeConst1 ) / ( pow( max( ( ( 1.0 + nodeConst1 ) - ( ( nodeConst0 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst3 ) / ( pow( max( ( ( 1.0 + nodeConst3 ) - ( ( nodeConst2 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * 1.0 ) ) ) ) ) + ( ( nodeConst4 * mix( ( ( 1.0 - nodeConst7 ) / ( pow( max( ( ( 1.0 + nodeConst7 ) - ( ( nodeConst6 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst9 ) / ( pow( max( ( ( 1.0 + nodeConst9 ) - ( ( nodeConst8 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst10 ) ) ) ) ) + ( ( nodeConst11 * mix( ( ( 1.0 - nodeConst14 ) / ( pow( max( ( ( 1.0 + nodeConst14 ) - ( ( nodeConst13 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst16 ) / ( pow( max( ( ( 1.0 + nodeConst16 ) - ( ( nodeConst15 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst17 ) ) ) ) ) + ( ( ( nodeConst11 * octaves.x ) * mix( ( ( 1.0 - nodeConst20 ) / ( pow( max( ( ( 1.0 + nodeConst20 ) - ( ( nodeConst19 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst22 ) / ( pow( max( ( ( 1.0 + nodeConst22 ) - ( ( nodeConst21 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * ( nodeConst17 * octaves.y ) ) ) ) ) );

}


fn bandToDisplay ( t : vec3<f32>, s : f32 ) -> vec3<f32> {

	


	return clamp( ( ( t * vec3<f32>( ( s + 1.0 ) ) ) - vec3<f32>( ( dot( t, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

}


fn lendLand ( light : vec3<f32>, tint : vec4<f32>, gain : f32 ) -> vec3<f32> {

	


	return ( mix( light, ( tint.xyz * vec3<f32>( dot( light, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), tint.w ) * vec3<f32>( gain ) );

}


fn skySeaPanorama ( d : vec3<f32>, clearSky : vec3<f32>, sea : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;

	nodeVar0 = clamp( abs( d.y ), 0.0, 1.0 );
	nodeVar1 = sqrt( ( ( nodeVar0 * nodeVar0 ) + 0.7768889999999999 ) );

	if ( ( d.y >= 0.0 ) ) {

		nodeVar2 = 1.0;

	} else {

		let nodeConst0 = ( ( nodeVar1 - nodeVar0 ) / ( nodeVar1 + nodeVar0 ) );
		let nodeConst1 = ( ( ( nodeVar0 * ( nodeVar1 + nodeVar0 ) ) - 1.0 ) / ( ( nodeVar0 * ( nodeVar1 - nodeVar0 ) ) + 1.0 ) );
		nodeVar2 = ( ( ( nodeConst0 * nodeConst0 ) * ( ( nodeConst1 * nodeConst1 ) + 1.0 ) ) * 0.5 );

	}


	return mix( sea, clearSky, nodeVar2 );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = equirectToDir( nodeVarying4 );
	nodeVar1 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, vec2<f32>( nodeVarying4.x, ( abs( ( nodeVarying4.y - 0.5 ) ) * 2.0 ) ), 0.0 );
	nodeVar2 = nodeVar1;
	nodeVar3 = vec4<f32>( ( nodeVar2.xyz * vec3<f32>( object.nodeUniform1 ) ), nodeVar2.w );
	let nodeConst0 = vec3<f32>( nodeVar0.x, abs( nodeVar0.y ), nodeVar0.z );
	nodeVar4 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar5 = atmoBsplineTaps( nodeVar4.x );
	nodeVar6 = ( clamp( nodeVar5.x, nodeVar4.y, nodeVar4.z ) / 512.0 );
	nodeVar7 = ( clamp( nodeVar5.y, nodeVar4.y, nodeVar4.z ) / 512.0 );
	let nodeConst1 = vec2<f32>( nodeVar7, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 );
	let nodeConst2 = vec2<f32>( nodeVar6, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 );
	nodeVar10 = mix( nodeVar8, nodeVar9, nodeVar5.z );
	let nodeConst3 = vec2<f32>( nodeVar7, 0.25 );
	nodeVar11 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = vec2<f32>( nodeVar6, 0.25 );
	nodeVar12 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst4, 0.0 ).xy;
	nodeVar13 = mix( nodeVar11, nodeVar12, nodeVar5.z );
	nodeVar14 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar15 = atmoMuTexel( nodeConst0.y, object.nodeUniform2, 512.0 );
	nodeVar16 = atmoBsplineTaps( nodeVar15.x );
	nodeVar17 = ( clamp( nodeVar16.x, nodeVar15.y, nodeVar15.z ) / 512.0 );
	nodeVar18 = ( clamp( nodeVar16.y, nodeVar15.y, nodeVar15.z ) / 512.0 );
	let nodeConst5 = vec2<f32>( nodeVar18, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 );
	let nodeConst6 = vec2<f32>( nodeVar17, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 );
	nodeVar21 = mix( nodeVar19, nodeVar20, nodeVar16.z );
	let nodeConst7 = vec2<f32>( nodeVar18, 0.75 );
	nodeVar22 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = vec2<f32>( nodeVar17, 0.75 );
	nodeVar23 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst8, 0.0 ).xy;
	nodeVar24 = mix( nodeVar22, nodeVar23, nodeVar16.z );
	nodeVar25 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar26 = ( ( ( ( ( ( nodeVar10.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar14, object.nodeUniform7 ) * atmoPolariser( nodeVar14, object.nodeUniform8 ) ) ) ) + ( vec3<f32>( nodeVar10.w, nodeVar13.x, nodeVar13.y ) * vec3<f32>( atmoCornetteShanks( nodeVar14, object.nodeUniform9 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform12 ) * vec3<f32>( object.nodeUniform13 ) ) + ( ( ( ( ( ( nodeVar21.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar25, object.nodeUniform7 ) * atmoPolariser( nodeVar25, object.nodeUniform8 ) ) ) ) + ( ( vec3<f32>( nodeVar21.w, nodeVar24.x, nodeVar24.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar25, object.nodeUniform9 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform16 ) * vec3<f32>( object.nodeUniform17 ) ) );
	nodeVar27 = textureLoad( nodeUniform18, vec2<i32>( ( object.nodeUniform19 * vec3<f32>( vec2<f32>( vec2<i32>( 0, 0 ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar28 = ( nodeVar27.xyz / vec3<f32>( max( object.nodeUniform20, 0.000001 ) ) );
	nodeVar29 = deckPattern( nodeConst0, nodeVar3.xyz, nodeVar28, object.nodeUniform21 );
	nodeVar30 = ( nodeVar3.xyz + ( ( ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, vec4<f32>( cloudColumnTopRead.value[ 2u ].x, 1.0, object.nodeUniform24, 0.0 ), vec4<f32>( object.nodeUniform25, object.nodeUniform26, 0.0, 0.0 ), nodeVar29 ) * vec3<f32>( object.nodeUniform27 ) ) * vec3<f32>( ( 1.0 - object.nodeUniform28 ) ) ) + ( deckGlow( nodeConst0, nodeVar28, ( 1.0 - nodeVar3.w ), object.nodeUniform5, object.nodeUniform6, object.nodeUniform22, vec4<f32>( cloudColumnTopRead.value[ 2u ].x, cloudColumnTopRead.value[ 2u ].y, object.nodeUniform24, mix( object.nodeUniform29, mix( object.nodeUniform29, object.nodeUniform30, smoothstep( object.nodeUniform31, object.nodeUniform32, ( acos( clamp( dot( nodeConst0, object.nodeUniform5 ), -1.0, 1.0 ) ) * 57.29577951308232 ) ) ), ( object.nodeUniform33 * object.nodeUniform27 ) ) ), ( ( vec4<f32>( 0.85, 0.45, 0.3, 0.48 ) * vec4<f32>( ( 1.0 - object.nodeUniform27 ) ) ) + ( vec4<f32>( object.nodeUniform34, object.nodeUniform35, object.nodeUniform36, object.nodeUniform37 ) * vec4<f32>( object.nodeUniform27 ) ) ), nodeVar29 ) * vec3<f32>( object.nodeUniform28 ) ) ) );
	nodeVar31 = ( ( nodeVar26 * vec3<f32>( nodeVar3.w ) ) + nodeVar30 );
	nodeVar32 = ( 0.0 + 6360000.0 );

	if ( ( nodeConst0.y < 0.0 ) ) {

		nodeVar33 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar33 = ( ( - ( nodeVar32 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar32 * nodeVar32 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar32 ) * ( nodeVar32 + 6460000.0 ) ) ) ) );

	}

	nodeVar34 = nodeVar33;
	nodeVar35 = min( nodeVar34, object.nodeUniform38 );
	nodeVar36 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar37 = cloudColumnTopRead.value[ 0u ].w;
	nodeVar38 = cloudColumnTopRead.value[ 1u ].w;
	let nodeConst9 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst10 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar36 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar39 = mix( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst9 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar38 ) + ( nodeConst10 * nodeVar37 ) ), mix( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar35 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar35 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar40 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar41 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar42 = ( ( nodeVar41 / vec2<f32>( max( length( nodeVar41 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar43 = vec3<f32>( nodeVar42.x, 0.29237170472273677, nodeVar42.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar44 = nodeVar43;

	} else {

		nodeVar44 = nodeConst0;

	}

	nodeVar45 = atmoSkyShadow( nodeVar44, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar46 = mix( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar38 ) + ( nodeConst10 * nodeVar37 ) ), object.nodeUniform46 );
	nodeVar47 = ( 1.0 - object.nodeUniform42 );
	nodeVar48 = atmoCornetteShanks( nodeVar40, object.nodeUniform40.y );
	nodeVar49 = atmoSkyRayleighPhase( nodeVar40, object.nodeUniform7 );
	nodeVar50 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar51 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar52 = ( ( nodeVar51 / vec2<f32>( max( length( nodeVar51 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar53 = vec3<f32>( nodeVar52.x, 0.29237170472273677, nodeVar52.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar54 = nodeVar53;

	} else {

		nodeVar54 = nodeConst0;

	}

	nodeVar55 = atmoSkyShadow( nodeVar54, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar56 = ( 1.0 - object.nodeUniform42 );
	nodeVar57 = atmoCornetteShanks( nodeVar50, object.nodeUniform47 );
	nodeVar58 = atmoSkyRayleighPhase( nodeVar50, object.nodeUniform7 );
	nodeVar59 = ( ( nodeVar27.xyz * vec3<f32>( ( ( nodeVar39 + 0.066 ) * 0.5 ) ) ) * vec3<f32>( object.nodeUniform42 ) );
	nodeVar60 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar61 = max( object.nodeUniform5.y, 0.05 );
	nodeVar62 = ( object.nodeUniform45.y + ( object.nodeUniform45.z * 20.0 ) );
	nodeVar63 = ( nodeVar27.xyz * vec3<f32>( 0.533 ) );
	nodeVar64 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar65 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar66 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar67 = min( object.nodeUniform48.x, nodeVar35 );
	nodeVar68 = ( 0.0 + ( nodeConst0.y * nodeVar67 ) );
	nodeVar69 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst11 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( nodeVar67 * 0.5 ) ) ) );
	nodeVar70 = ( ( ( nodeConst11.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst11.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
	nodeVar71 = ( ( nodeVar70 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
	nodeVar72 = floor( nodeVar71 );
	nodeVar73 = ( nodeVar71 - nodeVar72 );
	let nodeConst12 = ( nodeVar73 * nodeVar73 );
	let nodeConst13 = ( nodeConst12 * nodeVar73 );
	let nodeConst14 = ( ( ( ( nodeConst13 * vec2<f32>( 3.0 ) ) - ( nodeConst12 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
	nodeVar74 = ( ( ( ( ( ( - nodeConst13 ) + ( nodeConst12 * vec2<f32>( 3.0 ) ) ) - ( nodeVar73 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst14 );
	nodeVar75 = ( ( ( nodeVar72 - vec2<f32>( 0.5 ) ) + ( nodeConst14 / nodeVar74 ) ) / vec2<f32>( 256.0 ) );
	let nodeConst15 = ( nodeConst13 / vec2<f32>( 6.0 ) );
	nodeVar76 = ( ( ( nodeVar72 + vec2<f32>( 1.5 ) ) + ( nodeConst15 / ( ( ( ( ( ( nodeConst13 * vec2<f32>( -3.0 ) ) + ( nodeConst12 * vec2<f32>( 3.0 ) ) ) + ( nodeVar73 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst15 ) ) ) / vec2<f32>( 256.0 ) );
	nodeVar77 = ( nodeConst11 - object.nodeUniform51 );
	nodeVar78 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar70, 0.0 );
	let nodeConst16 = vec2<f32>( nodeVar76.x, nodeVar76.y );
	nodeVar79 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst16, 0.0 );
	let nodeConst17 = vec2<f32>( nodeVar75.x, nodeVar76.y );
	nodeVar80 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst17, 0.0 );
	let nodeConst18 = vec2<f32>( nodeVar76.x, nodeVar75.y );
	nodeVar81 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst18, 0.0 );
	let nodeConst19 = vec2<f32>( nodeVar75.x, nodeVar75.y );
	nodeVar82 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst19, 0.0 );
	let nodeConst20 = abs( ( nodeVar70 - vec2<f32>( 0.5 ) ) );
	let nodeConst21 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst22 = ( ( nodeVar77 / vec3<f32>( max( length( nodeVar77 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar83 = mix( vec2<f32>( nodeVar78.y, mix( mix( nodeVar79.y, nodeVar80.y, nodeVar74.x ), mix( nodeVar81.y, nodeVar82.y, nodeVar74.x ), nodeVar74.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst20.x, nodeConst20.y ) ), max( clamp( ( ( dot( nodeConst21, nodeConst21 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst22, nodeConst22 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar84 = ( ( 0.0 + nodeVar68 ) * 0.5 );
	nodeVar85 = ( max( nodeVar84, 0.0 ) / 1000.0 );
	nodeVar86 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar87 = ( max( nodeVar85, 0.002 ) + 6360.0 );
	nodeVar88 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar87 * nodeVar87 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar87, 128.0 );
	nodeVar89 = atmoBsplineTaps( nodeVar88.x );
	nodeVar90 = ( clamp( nodeVar89.x, nodeVar88.y, nodeVar88.z ) / 128.0 );
	nodeVar91 = ( clamp( nodeVar89.y, nodeVar88.y, nodeVar88.z ) / 128.0 );
	nodeVar92 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar85 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar93 = ( ( clamp( nodeVar92.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar94 = ( ( clamp( nodeVar92.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst23 = vec2<f32>( nodeVar91, nodeVar94 );
	nodeVar95 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst23, 0.0 );
	let nodeConst24 = vec2<f32>( nodeVar90, nodeVar94 );
	nodeVar96 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst24, 0.0 );
	let nodeConst25 = vec2<f32>( nodeVar91, nodeVar93 );
	nodeVar97 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst25, 0.0 );
	let nodeConst26 = vec2<f32>( nodeVar90, nodeVar93 );
	nodeVar98 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst26, 0.0 );
	nodeVar99 = mix( mix( nodeVar95, nodeVar96, nodeVar89.z ), mix( nodeVar97, nodeVar98, nodeVar89.z ), nodeVar92.z );
	let nodeConst27 = vec2<f32>( nodeVar91, nodeVar94 );
	nodeVar100 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst27, 0.0 ).xy;
	let nodeConst28 = vec2<f32>( nodeVar90, nodeVar94 );
	nodeVar101 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst28, 0.0 ).xy;
	let nodeConst29 = vec2<f32>( nodeVar91, nodeVar93 );
	nodeVar102 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst29, 0.0 ).xy;
	let nodeConst30 = vec2<f32>( nodeVar90, nodeVar93 );
	nodeVar103 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst30, 0.0 ).xy;
	nodeVar104 = mix( mix( nodeVar100, nodeVar101, nodeVar89.z ), mix( nodeVar102, nodeVar103, nodeVar89.z ), nodeVar92.z );
	nodeVar105 = ( nodeVar99.xyz * vec3<f32>( nodeVar49 ) );
	let nodeConst31 = clamp( ( nodeVar83.x + ( object.nodeUniform62.x * ( nodeVar83.x - nodeVar83.y ) ) ), 0.0, 1.0 );
	let nodeConst32 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst33 = ( clamp( ( ( ( nodeConst11.y + ( dot( nodeConst32, nodeConst32 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst31 ) );
	let nodeConst34 = max( max( object.nodeUniform62.y, ( ( nodeConst31 + nodeConst33 ) - ( ( nodeConst33 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar69 );
	let nodeConst35 = ( vec3<f32>( nodeVar99.w, nodeVar104.x, nodeVar104.y ) * vec3<f32>( nodeVar48 ) );
	nodeVar86 = ( nodeVar86 + ( ( ( ( mix( nodeVar105, vec3<f32>( dot( nodeVar105, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar46 ) ) * vec3<f32>( nodeVar47 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst34 ) ) ) ) * vec3<f32>( nodeVar45 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst35, vec3<f32>( dot( nodeConst35, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst34 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar106 = ( max( nodeVar85, 0.002 ) + 6360.0 );
	nodeVar107 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar106 * nodeVar106 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar106, 128.0 );
	nodeVar108 = atmoBsplineTaps( nodeVar107.x );
	nodeVar109 = ( clamp( nodeVar108.x, nodeVar107.y, nodeVar107.z ) / 128.0 );
	nodeVar110 = ( clamp( nodeVar108.y, nodeVar107.y, nodeVar107.z ) / 128.0 );
	nodeVar111 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar85 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar112 = ( ( clamp( nodeVar111.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar113 = ( ( clamp( nodeVar111.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst36 = vec2<f32>( nodeVar110, nodeVar113 );
	nodeVar114 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst36, 0.0 );
	let nodeConst37 = vec2<f32>( nodeVar109, nodeVar113 );
	nodeVar115 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst37, 0.0 );
	let nodeConst38 = vec2<f32>( nodeVar110, nodeVar112 );
	nodeVar116 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst38, 0.0 );
	let nodeConst39 = vec2<f32>( nodeVar109, nodeVar112 );
	nodeVar117 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst39, 0.0 );
	nodeVar118 = mix( mix( nodeVar114, nodeVar115, nodeVar108.z ), mix( nodeVar116, nodeVar117, nodeVar108.z ), nodeVar111.z );
	let nodeConst40 = vec2<f32>( nodeVar110, nodeVar113 );
	nodeVar119 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = vec2<f32>( nodeVar109, nodeVar113 );
	nodeVar120 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst41, 0.0 ).xy;
	let nodeConst42 = vec2<f32>( nodeVar110, nodeVar112 );
	nodeVar121 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst42, 0.0 ).xy;
	let nodeConst43 = vec2<f32>( nodeVar109, nodeVar112 );
	nodeVar122 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst43, 0.0 ).xy;
	nodeVar123 = mix( mix( nodeVar119, nodeVar120, nodeVar108.z ), mix( nodeVar121, nodeVar122, nodeVar108.z ), nodeVar111.z );
	nodeVar124 = ( ( nodeVar118.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar58 ) );
	let nodeConst44 = ( ( vec3<f32>( nodeVar118.w, nodeVar123.x, nodeVar123.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar57 ) );
	nodeVar86 = ( nodeVar86 + ( ( ( ( mix( nodeVar124, vec3<f32>( dot( nodeVar124, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar56 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst34 ) ) ) ) * vec3<f32>( nodeVar55 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst44, vec3<f32>( dot( nodeConst44, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst34 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar125 = 0.0;
	let nodeConst45 = ( nodeVar105 * object.nodeUniform60 );
	nodeVar126 = mix( ( ( nodeVar86 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar59, ( mix( ( nodeConst45 / vec3<f32>( max( dot( nodeConst45, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar59, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * vec3<f32>( ( nodeConst34 * hazeDropletPhase( nodeVar60, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar62 - vec3<f32>( 0.0, nodeVar84, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( vec3<f32>( 0.0, nodeVar84, 0.0 ).y, nodeVar62, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar61 ) + ( object.nodeUniform43.y * nodeVar125 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar63 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( 0.0, nodeVar68, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( 0.0, nodeVar68, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar127 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( f32( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar35 );
		nodeVar128 = ( 0.0 + ( nodeConst0.y * nodeVar127 ) );
		nodeVar129 = ( object.nodeUniform43 * vec3<f32>( ( ( nodeVar127 - nodeVar67 ) * hazeMeanExtinction( nodeVar68, nodeVar128, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar130 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar65 ) * ( nodeVar129 * vec3<f32>( hazeExpShare( nodeVar129.x ), hazeExpShare( nodeVar129.y ), hazeExpShare( nodeVar129.z ) ) ) );
		nodeVar65 = ( nodeVar65 + nodeVar130 );
		nodeVar131 = bandToDisplay( nodeVar65, object.nodeUniform75 );
		let nodeConst46 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( ( nodeVar67 + nodeVar127 ) * 0.5 ) ) ) );
		nodeVar132 = ( ( ( nodeConst46.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst46.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
		nodeVar133 = ( ( nodeVar132 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
		nodeVar134 = floor( nodeVar133 );
		nodeVar135 = ( nodeVar133 - nodeVar134 );
		let nodeConst47 = ( nodeVar135 * nodeVar135 );
		let nodeConst48 = ( nodeConst47 * nodeVar135 );
		let nodeConst49 = ( ( ( ( nodeConst48 * vec2<f32>( 3.0 ) ) - ( nodeConst47 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
		nodeVar136 = ( ( ( ( ( ( - nodeConst48 ) + ( nodeConst47 * vec2<f32>( 3.0 ) ) ) - ( nodeVar135 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst49 );
		nodeVar137 = ( ( ( nodeVar134 - vec2<f32>( 0.5 ) ) + ( nodeConst49 / nodeVar136 ) ) / vec2<f32>( 256.0 ) );
		let nodeConst50 = ( nodeConst48 / vec2<f32>( 6.0 ) );
		nodeVar138 = ( ( ( nodeVar134 + vec2<f32>( 1.5 ) ) + ( nodeConst50 / ( ( ( ( ( ( nodeConst48 * vec2<f32>( -3.0 ) ) + ( nodeConst47 * vec2<f32>( 3.0 ) ) ) + ( nodeVar135 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst50 ) ) ) / vec2<f32>( 256.0 ) );
		nodeVar139 = ( nodeConst46 - object.nodeUniform51 );
		nodeVar140 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar132, 0.0 );
		let nodeConst51 = vec2<f32>( nodeVar138.x, nodeVar138.y );
		nodeVar141 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst51, 0.0 );
		let nodeConst52 = vec2<f32>( nodeVar137.x, nodeVar138.y );
		nodeVar142 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst52, 0.0 );
		let nodeConst53 = vec2<f32>( nodeVar138.x, nodeVar137.y );
		nodeVar143 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst53, 0.0 );
		let nodeConst54 = vec2<f32>( nodeVar137.x, nodeVar137.y );
		nodeVar144 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst54, 0.0 );
		let nodeConst55 = abs( ( nodeVar132 - vec2<f32>( 0.5 ) ) );
		let nodeConst56 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst57 = ( ( nodeVar139 / vec3<f32>( max( length( nodeVar139 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar145 = mix( vec2<f32>( nodeVar140.y, mix( mix( nodeVar141.y, nodeVar142.y, nodeVar136.x ), mix( nodeVar143.y, nodeVar144.y, nodeVar136.x ), nodeVar136.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst55.x, nodeConst55.y ) ), max( clamp( ( ( dot( nodeConst56, nodeConst56 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst57, nodeConst57 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar146 = ( ( nodeVar68 + nodeVar128 ) * 0.5 );
		nodeVar147 = ( max( nodeVar146, 0.0 ) / 1000.0 );
		nodeVar148 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar149 = ( max( nodeVar147, 0.002 ) + 6360.0 );
		nodeVar150 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar149 * nodeVar149 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar149, 128.0 );
		nodeVar151 = atmoBsplineTaps( nodeVar150.x );
		nodeVar152 = ( clamp( nodeVar151.x, nodeVar150.y, nodeVar150.z ) / 128.0 );
		nodeVar153 = ( clamp( nodeVar151.y, nodeVar150.y, nodeVar150.z ) / 128.0 );
		nodeVar154 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar147 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar155 = ( ( clamp( nodeVar154.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar156 = ( ( clamp( nodeVar154.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst58 = vec2<f32>( nodeVar153, nodeVar156 );
		nodeVar157 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst58, 0.0 );
		let nodeConst59 = vec2<f32>( nodeVar152, nodeVar156 );
		nodeVar158 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst59, 0.0 );
		let nodeConst60 = vec2<f32>( nodeVar153, nodeVar155 );
		nodeVar159 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst60, 0.0 );
		let nodeConst61 = vec2<f32>( nodeVar152, nodeVar155 );
		nodeVar160 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst61, 0.0 );
		nodeVar161 = mix( mix( nodeVar157, nodeVar158, nodeVar151.z ), mix( nodeVar159, nodeVar160, nodeVar151.z ), nodeVar154.z );
		let nodeConst62 = vec2<f32>( nodeVar153, nodeVar156 );
		nodeVar162 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst62, 0.0 ).xy;
		let nodeConst63 = vec2<f32>( nodeVar152, nodeVar156 );
		nodeVar163 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst63, 0.0 ).xy;
		let nodeConst64 = vec2<f32>( nodeVar153, nodeVar155 );
		nodeVar164 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = vec2<f32>( nodeVar152, nodeVar155 );
		nodeVar165 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst65, 0.0 ).xy;
		nodeVar166 = mix( mix( nodeVar162, nodeVar163, nodeVar151.z ), mix( nodeVar164, nodeVar165, nodeVar151.z ), nodeVar154.z );
		nodeVar167 = ( nodeVar161.xyz * vec3<f32>( nodeVar49 ) );
		let nodeConst66 = clamp( ( nodeVar145.x + ( object.nodeUniform62.x * ( nodeVar145.x - nodeVar145.y ) ) ), 0.0, 1.0 );
		let nodeConst67 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst68 = ( clamp( ( ( ( nodeConst46.y + ( dot( nodeConst67, nodeConst67 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst66 ) );
		let nodeConst69 = max( max( object.nodeUniform62.y, ( ( nodeConst66 + nodeConst68 ) - ( ( nodeConst68 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar69 );
		let nodeConst70 = ( vec3<f32>( nodeVar161.w, nodeVar166.x, nodeVar166.y ) * vec3<f32>( nodeVar48 ) );
		nodeVar148 = ( nodeVar148 + ( ( ( ( mix( nodeVar167, vec3<f32>( dot( nodeVar167, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar46 ) ) * vec3<f32>( nodeVar47 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst69 ) ) ) ) * vec3<f32>( nodeVar45 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst70, vec3<f32>( dot( nodeConst70, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst69 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar168 = ( max( nodeVar147, 0.002 ) + 6360.0 );
		nodeVar169 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar168 * nodeVar168 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar168, 128.0 );
		nodeVar170 = atmoBsplineTaps( nodeVar169.x );
		nodeVar171 = ( clamp( nodeVar170.x, nodeVar169.y, nodeVar169.z ) / 128.0 );
		nodeVar172 = ( clamp( nodeVar170.y, nodeVar169.y, nodeVar169.z ) / 128.0 );
		nodeVar173 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar147 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar174 = ( ( clamp( nodeVar173.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar175 = ( ( clamp( nodeVar173.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst71 = vec2<f32>( nodeVar172, nodeVar175 );
		nodeVar176 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst71, 0.0 );
		let nodeConst72 = vec2<f32>( nodeVar171, nodeVar175 );
		nodeVar177 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst72, 0.0 );
		let nodeConst73 = vec2<f32>( nodeVar172, nodeVar174 );
		nodeVar178 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst73, 0.0 );
		let nodeConst74 = vec2<f32>( nodeVar171, nodeVar174 );
		nodeVar179 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst74, 0.0 );
		nodeVar180 = mix( mix( nodeVar176, nodeVar177, nodeVar170.z ), mix( nodeVar178, nodeVar179, nodeVar170.z ), nodeVar173.z );
		let nodeConst75 = vec2<f32>( nodeVar172, nodeVar175 );
		nodeVar181 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst75, 0.0 ).xy;
		let nodeConst76 = vec2<f32>( nodeVar171, nodeVar175 );
		nodeVar182 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst76, 0.0 ).xy;
		let nodeConst77 = vec2<f32>( nodeVar172, nodeVar174 );
		nodeVar183 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = vec2<f32>( nodeVar171, nodeVar174 );
		nodeVar184 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst78, 0.0 ).xy;
		nodeVar185 = mix( mix( nodeVar181, nodeVar182, nodeVar170.z ), mix( nodeVar183, nodeVar184, nodeVar170.z ), nodeVar173.z );
		nodeVar186 = ( ( nodeVar180.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar58 ) );
		let nodeConst79 = ( ( vec3<f32>( nodeVar180.w, nodeVar185.x, nodeVar185.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar57 ) );
		nodeVar148 = ( nodeVar148 + ( ( ( ( mix( nodeVar186, vec3<f32>( dot( nodeVar186, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar56 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst69 ) ) ) ) * vec3<f32>( nodeVar55 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst79, vec3<f32>( dot( nodeConst79, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst69 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar187 = 0.0;
		let nodeConst80 = ( nodeVar167 * object.nodeUniform60 );
		nodeVar64 = ( nodeVar64 + ( mix( ( ( nodeVar148 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar59, ( mix( ( nodeConst80 / vec3<f32>( max( dot( nodeConst80, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar59, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * vec3<f32>( ( nodeConst69 * hazeDropletPhase( nodeVar60, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar62 - vec3<f32>( 0.0, nodeVar146, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( vec3<f32>( 0.0, nodeVar146, 0.0 ).y, nodeVar62, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar61 ) + ( object.nodeUniform43.y * nodeVar187 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar63 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( nodeVar68, nodeVar128, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( nodeVar68, nodeVar128, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) ) * ( nodeVar131 - nodeVar66 ) ) );
		nodeVar66 = nodeVar131;
		nodeVar67 = nodeVar127;
		nodeVar68 = nodeVar128;

	}

	nodeVar188 = ( object.nodeUniform43 * vec3<f32>( ( nodeVar34 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar34 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar189 = bandToDisplay( ( nodeVar188 * vec3<f32>( hazeExpShare( nodeVar188.x ), hazeExpShare( nodeVar188.y ), hazeExpShare( nodeVar188.z ) ) ), object.nodeUniform75 );
	nodeVar190 = mix( ( object.nodeUniform63 + ( object.nodeUniform64 * 0.5 ) ), ( object.nodeUniform63 + 150.0 ), object.nodeUniform76 );
	nodeVar191 = ( 0.0 + 6360000.0 );
	let nodeConst81 = ( nodeVar190 * ( nodeVar190 + 12720000.0 ) );
	let nodeConst82 = ( nodeConst0.y * 6360000.0 );

	if ( ( nodeConst0.y < 0.0 ) ) {

		nodeVar192 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar192 = ( ( - ( nodeVar191 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar191 * nodeVar191 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar191 ) * ( nodeVar191 + 6460000.0 ) ) ) ) );

	}

	nodeVar193 = min( ( nodeConst81 / ( sqrt( ( ( nodeConst82 * nodeConst82 ) + nodeConst81 ) ) + nodeConst82 ) ), nodeVar192 );
	nodeVar194 = min( nodeVar193, object.nodeUniform38 );
	nodeVar195 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar196 = cloudColumnTopRead.value[ 0u ].w;
	nodeVar197 = cloudColumnTopRead.value[ 1u ].w;
	let nodeConst83 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst84 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar195 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar198 = mix( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar197 ) + ( nodeConst84 * nodeVar196 ) ), mix( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar194 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar194 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar199 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar200 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar201 = ( ( nodeVar200 / vec2<f32>( max( length( nodeVar200 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar202 = vec3<f32>( nodeVar201.x, 0.29237170472273677, nodeVar201.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar203 = nodeVar202;

	} else {

		nodeVar203 = nodeConst0;

	}

	nodeVar204 = atmoSkyShadow( nodeVar203, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar205 = mix( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar197 ) + ( nodeConst84 * nodeVar196 ) ), object.nodeUniform46 );
	nodeVar206 = ( 1.0 - object.nodeUniform42 );
	nodeVar207 = atmoCornetteShanks( nodeVar199, object.nodeUniform40.y );
	nodeVar208 = atmoSkyRayleighPhase( nodeVar199, object.nodeUniform7 );
	nodeVar209 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar210 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar211 = ( ( nodeVar210 / vec2<f32>( max( length( nodeVar210 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar212 = vec3<f32>( nodeVar211.x, 0.29237170472273677, nodeVar211.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar213 = nodeVar212;

	} else {

		nodeVar213 = nodeConst0;

	}

	nodeVar214 = atmoSkyShadow( nodeVar213, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar215 = ( 1.0 - object.nodeUniform42 );
	nodeVar216 = atmoCornetteShanks( nodeVar209, object.nodeUniform47 );
	nodeVar217 = atmoSkyRayleighPhase( nodeVar209, object.nodeUniform7 );
	nodeVar218 = ( ( nodeVar27.xyz * vec3<f32>( ( ( nodeVar198 + 0.066 ) * 0.5 ) ) ) * vec3<f32>( object.nodeUniform42 ) );
	nodeVar219 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar220 = max( object.nodeUniform5.y, 0.05 );
	nodeVar221 = ( object.nodeUniform45.y + ( object.nodeUniform45.z * 20.0 ) );
	nodeVar222 = ( nodeVar27.xyz * vec3<f32>( 0.533 ) );
	nodeVar223 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar224 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar225 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar226 = min( object.nodeUniform48.x, nodeVar194 );
	nodeVar227 = ( 0.0 + ( nodeConst0.y * nodeVar226 ) );
	nodeVar228 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst85 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( nodeVar226 * 0.5 ) ) ) );
	nodeVar229 = ( ( ( nodeConst85.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst85.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
	nodeVar230 = ( ( nodeVar229 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
	nodeVar231 = floor( nodeVar230 );
	nodeVar232 = ( nodeVar230 - nodeVar231 );
	let nodeConst86 = ( nodeVar232 * nodeVar232 );
	let nodeConst87 = ( nodeConst86 * nodeVar232 );
	let nodeConst88 = ( ( ( ( nodeConst87 * vec2<f32>( 3.0 ) ) - ( nodeConst86 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
	nodeVar233 = ( ( ( ( ( ( - nodeConst87 ) + ( nodeConst86 * vec2<f32>( 3.0 ) ) ) - ( nodeVar232 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst88 );
	nodeVar234 = ( ( ( nodeVar231 - vec2<f32>( 0.5 ) ) + ( nodeConst88 / nodeVar233 ) ) / vec2<f32>( 256.0 ) );
	let nodeConst89 = ( nodeConst87 / vec2<f32>( 6.0 ) );
	nodeVar235 = ( ( ( nodeVar231 + vec2<f32>( 1.5 ) ) + ( nodeConst89 / ( ( ( ( ( ( nodeConst87 * vec2<f32>( -3.0 ) ) + ( nodeConst86 * vec2<f32>( 3.0 ) ) ) + ( nodeVar232 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst89 ) ) ) / vec2<f32>( 256.0 ) );
	nodeVar236 = ( nodeConst85 - object.nodeUniform51 );
	nodeVar237 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar229, 0.0 );
	let nodeConst90 = vec2<f32>( nodeVar235.x, nodeVar235.y );
	nodeVar238 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst90, 0.0 );
	let nodeConst91 = vec2<f32>( nodeVar234.x, nodeVar235.y );
	nodeVar239 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst91, 0.0 );
	let nodeConst92 = vec2<f32>( nodeVar235.x, nodeVar234.y );
	nodeVar240 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst92, 0.0 );
	let nodeConst93 = vec2<f32>( nodeVar234.x, nodeVar234.y );
	nodeVar241 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst93, 0.0 );
	let nodeConst94 = abs( ( nodeVar229 - vec2<f32>( 0.5 ) ) );
	let nodeConst95 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst96 = ( ( nodeVar236 / vec3<f32>( max( length( nodeVar236 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar242 = mix( vec2<f32>( nodeVar237.y, mix( mix( nodeVar238.y, nodeVar239.y, nodeVar233.x ), mix( nodeVar240.y, nodeVar241.y, nodeVar233.x ), nodeVar233.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst94.x, nodeConst94.y ) ), max( clamp( ( ( dot( nodeConst95, nodeConst95 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst96, nodeConst96 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar243 = ( ( 0.0 + nodeVar227 ) * 0.5 );
	nodeVar244 = ( max( nodeVar243, 0.0 ) / 1000.0 );
	nodeVar245 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar246 = ( max( nodeVar244, 0.002 ) + 6360.0 );
	nodeVar247 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar246 * nodeVar246 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar246, 128.0 );
	nodeVar248 = atmoBsplineTaps( nodeVar247.x );
	nodeVar249 = ( clamp( nodeVar248.x, nodeVar247.y, nodeVar247.z ) / 128.0 );
	nodeVar250 = ( clamp( nodeVar248.y, nodeVar247.y, nodeVar247.z ) / 128.0 );
	nodeVar251 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar244 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar252 = ( ( clamp( nodeVar251.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar253 = ( ( clamp( nodeVar251.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst97 = vec2<f32>( nodeVar250, nodeVar253 );
	nodeVar254 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst97, 0.0 );
	let nodeConst98 = vec2<f32>( nodeVar249, nodeVar253 );
	nodeVar255 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst98, 0.0 );
	let nodeConst99 = vec2<f32>( nodeVar250, nodeVar252 );
	nodeVar256 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst99, 0.0 );
	let nodeConst100 = vec2<f32>( nodeVar249, nodeVar252 );
	nodeVar257 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst100, 0.0 );
	nodeVar258 = mix( mix( nodeVar254, nodeVar255, nodeVar248.z ), mix( nodeVar256, nodeVar257, nodeVar248.z ), nodeVar251.z );
	let nodeConst101 = vec2<f32>( nodeVar250, nodeVar253 );
	nodeVar259 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = vec2<f32>( nodeVar249, nodeVar253 );
	nodeVar260 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst102, 0.0 ).xy;
	let nodeConst103 = vec2<f32>( nodeVar250, nodeVar252 );
	nodeVar261 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = vec2<f32>( nodeVar249, nodeVar252 );
	nodeVar262 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst104, 0.0 ).xy;
	nodeVar263 = mix( mix( nodeVar259, nodeVar260, nodeVar248.z ), mix( nodeVar261, nodeVar262, nodeVar248.z ), nodeVar251.z );
	nodeVar264 = ( nodeVar258.xyz * vec3<f32>( nodeVar208 ) );
	let nodeConst105 = clamp( ( nodeVar242.x + ( object.nodeUniform62.x * ( nodeVar242.x - nodeVar242.y ) ) ), 0.0, 1.0 );
	let nodeConst106 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst107 = ( clamp( ( ( ( nodeConst85.y + ( dot( nodeConst106, nodeConst106 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst105 ) );
	let nodeConst108 = max( max( object.nodeUniform62.y, ( ( nodeConst105 + nodeConst107 ) - ( ( nodeConst107 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar228 );
	let nodeConst109 = ( vec3<f32>( nodeVar258.w, nodeVar263.x, nodeVar263.y ) * vec3<f32>( nodeVar207 ) );
	nodeVar245 = ( nodeVar245 + ( ( ( ( mix( nodeVar264, vec3<f32>( dot( nodeVar264, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar205 ) ) * vec3<f32>( nodeVar206 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst108 ) ) ) ) * vec3<f32>( nodeVar204 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst109, vec3<f32>( dot( nodeConst109, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst108 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar265 = ( max( nodeVar244, 0.002 ) + 6360.0 );
	nodeVar266 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar265 * nodeVar265 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar265, 128.0 );
	nodeVar267 = atmoBsplineTaps( nodeVar266.x );
	nodeVar268 = ( clamp( nodeVar267.x, nodeVar266.y, nodeVar266.z ) / 128.0 );
	nodeVar269 = ( clamp( nodeVar267.y, nodeVar266.y, nodeVar266.z ) / 128.0 );
	nodeVar270 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar244 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar271 = ( ( clamp( nodeVar270.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar272 = ( ( clamp( nodeVar270.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst110 = vec2<f32>( nodeVar269, nodeVar272 );
	nodeVar273 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst110, 0.0 );
	let nodeConst111 = vec2<f32>( nodeVar268, nodeVar272 );
	nodeVar274 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst111, 0.0 );
	let nodeConst112 = vec2<f32>( nodeVar269, nodeVar271 );
	nodeVar275 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst112, 0.0 );
	let nodeConst113 = vec2<f32>( nodeVar268, nodeVar271 );
	nodeVar276 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst113, 0.0 );
	nodeVar277 = mix( mix( nodeVar273, nodeVar274, nodeVar267.z ), mix( nodeVar275, nodeVar276, nodeVar267.z ), nodeVar270.z );
	let nodeConst114 = vec2<f32>( nodeVar269, nodeVar272 );
	nodeVar278 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst114, 0.0 ).xy;
	let nodeConst115 = vec2<f32>( nodeVar268, nodeVar272 );
	nodeVar279 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst115, 0.0 ).xy;
	let nodeConst116 = vec2<f32>( nodeVar269, nodeVar271 );
	nodeVar280 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst116, 0.0 ).xy;
	let nodeConst117 = vec2<f32>( nodeVar268, nodeVar271 );
	nodeVar281 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst117, 0.0 ).xy;
	nodeVar282 = mix( mix( nodeVar278, nodeVar279, nodeVar267.z ), mix( nodeVar280, nodeVar281, nodeVar267.z ), nodeVar270.z );
	nodeVar283 = ( ( nodeVar277.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar217 ) );
	let nodeConst118 = ( ( vec3<f32>( nodeVar277.w, nodeVar282.x, nodeVar282.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar216 ) );
	nodeVar245 = ( nodeVar245 + ( ( ( ( mix( nodeVar283, vec3<f32>( dot( nodeVar283, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar215 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst108 ) ) ) ) * vec3<f32>( nodeVar214 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst118, vec3<f32>( dot( nodeConst118, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst108 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar284 = 0.0;
	let nodeConst119 = ( nodeVar264 * object.nodeUniform60 );
	nodeVar285 = mix( ( ( nodeVar245 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar218, ( mix( ( nodeConst119 / vec3<f32>( max( dot( nodeConst119, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar218, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * vec3<f32>( ( nodeConst108 * hazeDropletPhase( nodeVar219, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar221 - vec3<f32>( 0.0, nodeVar243, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( vec3<f32>( 0.0, nodeVar243, 0.0 ).y, nodeVar221, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar220 ) + ( object.nodeUniform43.y * nodeVar284 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar222 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( 0.0, nodeVar227, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( 0.0, nodeVar227, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar286 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( f32( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar194 );
		nodeVar287 = ( 0.0 + ( nodeConst0.y * nodeVar286 ) );
		nodeVar288 = ( object.nodeUniform43 * vec3<f32>( ( ( nodeVar286 - nodeVar226 ) * hazeMeanExtinction( nodeVar227, nodeVar287, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar289 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar224 ) * ( nodeVar288 * vec3<f32>( hazeExpShare( nodeVar288.x ), hazeExpShare( nodeVar288.y ), hazeExpShare( nodeVar288.z ) ) ) );
		nodeVar224 = ( nodeVar224 + nodeVar289 );
		nodeVar290 = bandToDisplay( nodeVar224, object.nodeUniform75 );
		let nodeConst120 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( ( nodeVar226 + nodeVar286 ) * 0.5 ) ) ) );
		nodeVar291 = ( ( ( nodeConst120.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst120.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
		nodeVar292 = ( ( nodeVar291 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
		nodeVar293 = floor( nodeVar292 );
		nodeVar294 = ( nodeVar292 - nodeVar293 );
		let nodeConst121 = ( nodeVar294 * nodeVar294 );
		let nodeConst122 = ( nodeConst121 * nodeVar294 );
		let nodeConst123 = ( ( ( ( nodeConst122 * vec2<f32>( 3.0 ) ) - ( nodeConst121 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
		nodeVar295 = ( ( ( ( ( ( - nodeConst122 ) + ( nodeConst121 * vec2<f32>( 3.0 ) ) ) - ( nodeVar294 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst123 );
		nodeVar296 = ( ( ( nodeVar293 - vec2<f32>( 0.5 ) ) + ( nodeConst123 / nodeVar295 ) ) / vec2<f32>( 256.0 ) );
		let nodeConst124 = ( nodeConst122 / vec2<f32>( 6.0 ) );
		nodeVar297 = ( ( ( nodeVar293 + vec2<f32>( 1.5 ) ) + ( nodeConst124 / ( ( ( ( ( ( nodeConst122 * vec2<f32>( -3.0 ) ) + ( nodeConst121 * vec2<f32>( 3.0 ) ) ) + ( nodeVar294 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst124 ) ) ) / vec2<f32>( 256.0 ) );
		nodeVar298 = ( nodeConst120 - object.nodeUniform51 );
		nodeVar299 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar291, 0.0 );
		let nodeConst125 = vec2<f32>( nodeVar297.x, nodeVar297.y );
		nodeVar300 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst125, 0.0 );
		let nodeConst126 = vec2<f32>( nodeVar296.x, nodeVar297.y );
		nodeVar301 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst126, 0.0 );
		let nodeConst127 = vec2<f32>( nodeVar297.x, nodeVar296.y );
		nodeVar302 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst127, 0.0 );
		let nodeConst128 = vec2<f32>( nodeVar296.x, nodeVar296.y );
		nodeVar303 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst128, 0.0 );
		let nodeConst129 = abs( ( nodeVar291 - vec2<f32>( 0.5 ) ) );
		let nodeConst130 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst131 = ( ( nodeVar298 / vec3<f32>( max( length( nodeVar298 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar304 = mix( vec2<f32>( nodeVar299.y, mix( mix( nodeVar300.y, nodeVar301.y, nodeVar295.x ), mix( nodeVar302.y, nodeVar303.y, nodeVar295.x ), nodeVar295.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst129.x, nodeConst129.y ) ), max( clamp( ( ( dot( nodeConst130, nodeConst130 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst131, nodeConst131 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar305 = ( ( nodeVar227 + nodeVar287 ) * 0.5 );
		nodeVar306 = ( max( nodeVar305, 0.0 ) / 1000.0 );
		nodeVar307 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar308 = ( max( nodeVar306, 0.002 ) + 6360.0 );
		nodeVar309 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar308 * nodeVar308 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar308, 128.0 );
		nodeVar310 = atmoBsplineTaps( nodeVar309.x );
		nodeVar311 = ( clamp( nodeVar310.x, nodeVar309.y, nodeVar309.z ) / 128.0 );
		nodeVar312 = ( clamp( nodeVar310.y, nodeVar309.y, nodeVar309.z ) / 128.0 );
		nodeVar313 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar306 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar314 = ( ( clamp( nodeVar313.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar315 = ( ( clamp( nodeVar313.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst132 = vec2<f32>( nodeVar312, nodeVar315 );
		nodeVar316 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst132, 0.0 );
		let nodeConst133 = vec2<f32>( nodeVar311, nodeVar315 );
		nodeVar317 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst133, 0.0 );
		let nodeConst134 = vec2<f32>( nodeVar312, nodeVar314 );
		nodeVar318 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst134, 0.0 );
		let nodeConst135 = vec2<f32>( nodeVar311, nodeVar314 );
		nodeVar319 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst135, 0.0 );
		nodeVar320 = mix( mix( nodeVar316, nodeVar317, nodeVar310.z ), mix( nodeVar318, nodeVar319, nodeVar310.z ), nodeVar313.z );
		let nodeConst136 = vec2<f32>( nodeVar312, nodeVar315 );
		nodeVar321 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = vec2<f32>( nodeVar311, nodeVar315 );
		nodeVar322 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = vec2<f32>( nodeVar312, nodeVar314 );
		nodeVar323 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst138, 0.0 ).xy;
		let nodeConst139 = vec2<f32>( nodeVar311, nodeVar314 );
		nodeVar324 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst139, 0.0 ).xy;
		nodeVar325 = mix( mix( nodeVar321, nodeVar322, nodeVar310.z ), mix( nodeVar323, nodeVar324, nodeVar310.z ), nodeVar313.z );
		nodeVar326 = ( nodeVar320.xyz * vec3<f32>( nodeVar208 ) );
		let nodeConst140 = clamp( ( nodeVar304.x + ( object.nodeUniform62.x * ( nodeVar304.x - nodeVar304.y ) ) ), 0.0, 1.0 );
		let nodeConst141 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst142 = ( clamp( ( ( ( nodeConst120.y + ( dot( nodeConst141, nodeConst141 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst140 ) );
		let nodeConst143 = max( max( object.nodeUniform62.y, ( ( nodeConst140 + nodeConst142 ) - ( ( nodeConst142 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar228 );
		let nodeConst144 = ( vec3<f32>( nodeVar320.w, nodeVar325.x, nodeVar325.y ) * vec3<f32>( nodeVar207 ) );
		nodeVar307 = ( nodeVar307 + ( ( ( ( mix( nodeVar326, vec3<f32>( dot( nodeVar326, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar205 ) ) * vec3<f32>( nodeVar206 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst143 ) ) ) ) * vec3<f32>( nodeVar204 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst144, vec3<f32>( dot( nodeConst144, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst143 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar327 = ( max( nodeVar306, 0.002 ) + 6360.0 );
		nodeVar328 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar327 * nodeVar327 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar327, 128.0 );
		nodeVar329 = atmoBsplineTaps( nodeVar328.x );
		nodeVar330 = ( clamp( nodeVar329.x, nodeVar328.y, nodeVar328.z ) / 128.0 );
		nodeVar331 = ( clamp( nodeVar329.y, nodeVar328.y, nodeVar328.z ) / 128.0 );
		nodeVar332 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar306 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar333 = ( ( clamp( nodeVar332.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar334 = ( ( clamp( nodeVar332.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst145 = vec2<f32>( nodeVar331, nodeVar334 );
		nodeVar335 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst145, 0.0 );
		let nodeConst146 = vec2<f32>( nodeVar330, nodeVar334 );
		nodeVar336 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst146, 0.0 );
		let nodeConst147 = vec2<f32>( nodeVar331, nodeVar333 );
		nodeVar337 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst147, 0.0 );
		let nodeConst148 = vec2<f32>( nodeVar330, nodeVar333 );
		nodeVar338 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst148, 0.0 );
		nodeVar339 = mix( mix( nodeVar335, nodeVar336, nodeVar329.z ), mix( nodeVar337, nodeVar338, nodeVar329.z ), nodeVar332.z );
		let nodeConst149 = vec2<f32>( nodeVar331, nodeVar334 );
		nodeVar340 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst149, 0.0 ).xy;
		let nodeConst150 = vec2<f32>( nodeVar330, nodeVar334 );
		nodeVar341 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = vec2<f32>( nodeVar331, nodeVar333 );
		nodeVar342 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst151, 0.0 ).xy;
		let nodeConst152 = vec2<f32>( nodeVar330, nodeVar333 );
		nodeVar343 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst152, 0.0 ).xy;
		nodeVar344 = mix( mix( nodeVar340, nodeVar341, nodeVar329.z ), mix( nodeVar342, nodeVar343, nodeVar329.z ), nodeVar332.z );
		nodeVar345 = ( ( nodeVar339.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar217 ) );
		let nodeConst153 = ( ( vec3<f32>( nodeVar339.w, nodeVar344.x, nodeVar344.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar216 ) );
		nodeVar307 = ( nodeVar307 + ( ( ( ( mix( nodeVar345, vec3<f32>( dot( nodeVar345, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar215 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst143 ) ) ) ) * vec3<f32>( nodeVar214 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst153, vec3<f32>( dot( nodeConst153, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst143 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar346 = 0.0;
		let nodeConst154 = ( nodeVar326 * object.nodeUniform60 );
		nodeVar223 = ( nodeVar223 + ( mix( ( ( nodeVar307 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar218, ( mix( ( nodeConst154 / vec3<f32>( max( dot( nodeConst154, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar218, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ), ( ( ( object.nodeUniform67 * vec3<f32>( ( nodeConst143 * hazeDropletPhase( nodeVar219, max( ( ( ( ( object.nodeUniform43.y * max( ( nodeVar221 - vec3<f32>( 0.0, nodeVar305, 0.0 ).y ), 1.0 ) ) * hazeMeanExtinction( vec3<f32>( 0.0, nodeVar305, 0.0 ).y, nodeVar221, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) ) / nodeVar220 ) + ( object.nodeUniform43.y * nodeVar346 ) ), 0.0 ), object.nodeUniform72, object.nodeUniform73 ) ) ) ) + ( nodeVar222 * vec3<f32>( 1.0 ) ) ) * vec3<f32>( object.nodeUniform40.x ) ), ( object.nodeUniform74 * clamp( ( hazeMeanExtinction( nodeVar227, nodeVar287, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform45 ) / max( hazeMeanExtinction( nodeVar227, nodeVar287, object.nodeUniform44, object.nodeUniform45 ), 1e-30 ) ), 0.0, 1.0 ) ) ) * ( nodeVar290 - nodeVar225 ) ) );
		nodeVar225 = nodeVar290;
		nodeVar226 = nodeVar286;
		nodeVar227 = nodeVar287;

	}

	nodeVar347 = ( object.nodeUniform43 * vec3<f32>( ( nodeVar193 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar193 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar348 = bandToDisplay( ( nodeVar347 * vec3<f32>( hazeExpShare( nodeVar347.x ), hazeExpShare( nodeVar347.y ), hazeExpShare( nodeVar347.z ) ) ), object.nodeUniform75 );
	let nodeConst155 = ( object.nodeUniform77.x > 0.5 );

	if ( ( nodeVar66.y > 1e-20 ) ) {

		nodeVar350 = ( nodeVar64 / max( nodeVar66, vec3<f32>( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar350 = nodeVar126;

	}


	nodeVar349 = select( vec3<f32>( 0.0, 0.0, 0.0 ), ( nodeVar350 * nodeVar189 ), vec3<bool>( nodeConst155 ) );


	nodeVar351 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar189 ), vec3<bool>( nodeConst155 ) );

	let nodeConst156 = ( object.nodeUniform77.x > 0.5 );

	if ( ( nodeVar225.y > 1e-20 ) ) {

		nodeVar353 = ( nodeVar223 / max( nodeVar225, vec3<f32>( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar353 = nodeVar285;

	}


	nodeVar352 = select( vec3<f32>( 0.0, 0.0, 0.0 ), ( nodeVar353 * nodeVar348 ), vec3<bool>( nodeConst156 ) );


	nodeVar354 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar348 ), vec3<bool>( nodeConst156 ) );


	// result

	output.color = vec4<f32>( min( ( skySeaPanorama( nodeVar0, lendLand( ( mix( nodeVar31, ( ( ( ( nodeVar349 + ( nodeVar351 * nodeVar26 ) ) * vec3<f32>( nodeVar3.w ) ) + ( nodeVar352 * vec3<f32>( ( 1.0 - nodeVar3.w ) ) ) ) + ( nodeVar354 * nodeVar30 ) ), max( object.nodeUniform78, step( 0.0, nodeVar0.y ) ) ) * vec3<f32>( object.nodeUniform20 ) ), object.nodeUniform79, object.nodeUniform80 ), ( ( object.nodeUniform81 * vec3<f32>( min( ( ( dot( nodeVar27.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) + object.nodeUniform82 ) / object.nodeUniform83 ), 1.0 ) ) ) + object.nodeUniform84 ) ) * vec3<f32>( object.nodeUniform85 ) ), vec3<f32>( 32768.0, 32768.0, 32768.0 ) ), mix( nodeVar3.w, nodeVar0.y, object.nodeUniform86 ) );

	return output;

}
