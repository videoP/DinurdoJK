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
	nodeUniform72 : f32,
	nodeUniform73 : f32,
	nodeUniform74 : vec4<f32>,
	nodeUniform75 : f32,
	nodeUniform76 : vec4<f32>,
	nodeUniform77 : f32,
	nodeUniform78 : vec3<f32>,
	nodeUniform79 : f32,
	nodeUniform80 : f32,
	nodeUniform81 : vec3<f32>,
	nodeUniform82 : f32,
	nodeUniform83 : f32,
	nodeUniform86 : mat4x4<f32>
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
var<private> nodeVar60 : vec3<f32>;
var<private> nodeVar61 : vec3<f32>;
var<private> nodeVar62 : vec3<f32>;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : vec2<f32>;
var<private> nodeVar68 : vec2<f32>;
var<private> nodeVar69 : vec2<f32>;
var<private> nodeVar70 : vec2<f32>;
var<private> nodeVar71 : vec2<f32>;
var<private> nodeVar72 : vec2<f32>;
var<private> nodeVar73 : vec3<f32>;
var<private> nodeVar74 : vec4<f32>;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : vec4<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : f32;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : vec3<f32>;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : vec3<f32>;
var<private> nodeVar85 : vec3<f32>;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : vec3<f32>;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : vec4<f32>;
var<private> nodeVar92 : vec4<f32>;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec4<f32>;
var<private> nodeVar95 : vec4<f32>;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : vec2<f32>;
var<private> nodeVar98 : vec2<f32>;
var<private> nodeVar99 : vec2<f32>;
var<private> nodeVar100 : vec2<f32>;
var<private> nodeVar101 : vec3<f32>;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : vec3<f32>;
var<private> nodeVar104 : vec3<f32>;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : vec3<f32>;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : vec4<f32>;
var<private> nodeVar111 : vec4<f32>;
var<private> nodeVar112 : vec4<f32>;
var<private> nodeVar113 : vec4<f32>;
var<private> nodeVar114 : vec4<f32>;
var<private> nodeVar115 : vec2<f32>;
var<private> nodeVar116 : vec2<f32>;
var<private> nodeVar117 : vec2<f32>;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : vec2<f32>;
var<private> nodeVar120 : vec3<f32>;
var<private> nodeVar121 : vec3<f32>;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : f32;
var<private> nodeVar124 : vec3<f32>;
var<private> nodeVar125 : vec3<f32>;
var<private> nodeVar126 : vec3<f32>;
var<private> nodeVar127 : vec2<f32>;
var<private> nodeVar128 : vec2<f32>;
var<private> nodeVar129 : vec2<f32>;
var<private> nodeVar130 : vec2<f32>;
var<private> nodeVar131 : vec2<f32>;
var<private> nodeVar132 : vec2<f32>;
var<private> nodeVar133 : vec2<f32>;
var<private> nodeVar134 : vec3<f32>;
var<private> nodeVar135 : vec4<f32>;
var<private> nodeVar136 : vec4<f32>;
var<private> nodeVar137 : vec4<f32>;
var<private> nodeVar138 : vec4<f32>;
var<private> nodeVar139 : vec4<f32>;
var<private> nodeVar140 : vec2<f32>;
var<private> nodeVar141 : f32;
var<private> nodeVar142 : f32;
var<private> nodeVar143 : vec3<f32>;
var<private> nodeVar144 : f32;
var<private> nodeVar145 : vec3<f32>;
var<private> nodeVar146 : vec3<f32>;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : f32;
var<private> nodeVar149 : vec3<f32>;
var<private> nodeVar150 : f32;
var<private> nodeVar151 : f32;
var<private> nodeVar152 : vec4<f32>;
var<private> nodeVar153 : vec4<f32>;
var<private> nodeVar154 : vec4<f32>;
var<private> nodeVar155 : vec4<f32>;
var<private> nodeVar156 : vec4<f32>;
var<private> nodeVar157 : vec2<f32>;
var<private> nodeVar158 : vec2<f32>;
var<private> nodeVar159 : vec2<f32>;
var<private> nodeVar160 : vec2<f32>;
var<private> nodeVar161 : vec2<f32>;
var<private> nodeVar162 : vec3<f32>;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : vec3<f32>;
var<private> nodeVar165 : vec3<f32>;
var<private> nodeVar166 : f32;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : vec3<f32>;
var<private> nodeVar169 : f32;
var<private> nodeVar170 : f32;
var<private> nodeVar171 : vec4<f32>;
var<private> nodeVar172 : vec4<f32>;
var<private> nodeVar173 : vec4<f32>;
var<private> nodeVar174 : vec4<f32>;
var<private> nodeVar175 : vec4<f32>;
var<private> nodeVar176 : vec2<f32>;
var<private> nodeVar177 : vec2<f32>;
var<private> nodeVar178 : vec2<f32>;
var<private> nodeVar179 : vec2<f32>;
var<private> nodeVar180 : vec2<f32>;
var<private> nodeVar181 : vec3<f32>;
var<private> nodeVar182 : vec3<f32>;
var<private> nodeVar183 : vec3<f32>;
var<private> nodeVar184 : f32;
var<private> nodeVar185 : f32;
var<private> nodeVar186 : f32;
var<private> nodeVar187 : f32;
var<private> nodeVar188 : f32;
var<private> nodeVar189 : f32;
var<private> nodeVar190 : f32;
var<private> nodeVar191 : f32;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : f32;
var<private> nodeVar194 : vec2<f32>;
var<private> nodeVar195 : vec2<f32>;
var<private> nodeVar196 : vec3<f32>;
var<private> nodeVar197 : vec3<f32>;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : f32;
var<private> nodeVar200 : f32;
var<private> nodeVar201 : f32;
var<private> nodeVar202 : f32;
var<private> nodeVar203 : f32;
var<private> nodeVar204 : vec2<f32>;
var<private> nodeVar205 : vec2<f32>;
var<private> nodeVar206 : vec3<f32>;
var<private> nodeVar207 : vec3<f32>;
var<private> nodeVar208 : f32;
var<private> nodeVar209 : f32;
var<private> nodeVar210 : f32;
var<private> nodeVar211 : f32;
var<private> nodeVar212 : vec3<f32>;
var<private> nodeVar213 : vec3<f32>;
var<private> nodeVar214 : vec3<f32>;
var<private> nodeVar215 : vec3<f32>;
var<private> nodeVar216 : f32;
var<private> nodeVar217 : f32;
var<private> nodeVar218 : f32;
var<private> nodeVar219 : vec2<f32>;
var<private> nodeVar220 : vec2<f32>;
var<private> nodeVar221 : vec2<f32>;
var<private> nodeVar222 : vec2<f32>;
var<private> nodeVar223 : vec2<f32>;
var<private> nodeVar224 : vec2<f32>;
var<private> nodeVar225 : vec2<f32>;
var<private> nodeVar226 : vec3<f32>;
var<private> nodeVar227 : vec4<f32>;
var<private> nodeVar228 : vec4<f32>;
var<private> nodeVar229 : vec4<f32>;
var<private> nodeVar230 : vec4<f32>;
var<private> nodeVar231 : vec4<f32>;
var<private> nodeVar232 : vec2<f32>;
var<private> nodeVar233 : f32;
var<private> nodeVar234 : f32;
var<private> nodeVar235 : vec3<f32>;
var<private> nodeVar236 : f32;
var<private> nodeVar237 : vec3<f32>;
var<private> nodeVar238 : vec3<f32>;
var<private> nodeVar239 : f32;
var<private> nodeVar240 : f32;
var<private> nodeVar241 : vec3<f32>;
var<private> nodeVar242 : f32;
var<private> nodeVar243 : f32;
var<private> nodeVar244 : vec4<f32>;
var<private> nodeVar245 : vec4<f32>;
var<private> nodeVar246 : vec4<f32>;
var<private> nodeVar247 : vec4<f32>;
var<private> nodeVar248 : vec4<f32>;
var<private> nodeVar249 : vec2<f32>;
var<private> nodeVar250 : vec2<f32>;
var<private> nodeVar251 : vec2<f32>;
var<private> nodeVar252 : vec2<f32>;
var<private> nodeVar253 : vec2<f32>;
var<private> nodeVar254 : vec3<f32>;
var<private> nodeVar255 : f32;
var<private> nodeVar256 : vec3<f32>;
var<private> nodeVar257 : vec3<f32>;
var<private> nodeVar258 : f32;
var<private> nodeVar259 : f32;
var<private> nodeVar260 : vec3<f32>;
var<private> nodeVar261 : f32;
var<private> nodeVar262 : f32;
var<private> nodeVar263 : vec4<f32>;
var<private> nodeVar264 : vec4<f32>;
var<private> nodeVar265 : vec4<f32>;
var<private> nodeVar266 : vec4<f32>;
var<private> nodeVar267 : vec4<f32>;
var<private> nodeVar268 : vec2<f32>;
var<private> nodeVar269 : vec2<f32>;
var<private> nodeVar270 : vec2<f32>;
var<private> nodeVar271 : vec2<f32>;
var<private> nodeVar272 : vec2<f32>;
var<private> nodeVar273 : vec3<f32>;
var<private> nodeVar274 : vec3<f32>;
var<private> nodeVar275 : f32;
var<private> nodeVar276 : f32;
var<private> nodeVar277 : vec3<f32>;
var<private> nodeVar278 : vec3<f32>;
var<private> nodeVar279 : vec3<f32>;
var<private> nodeVar280 : vec2<f32>;
var<private> nodeVar281 : vec2<f32>;
var<private> nodeVar282 : vec2<f32>;
var<private> nodeVar283 : vec2<f32>;
var<private> nodeVar284 : vec2<f32>;
var<private> nodeVar285 : vec2<f32>;
var<private> nodeVar286 : vec2<f32>;
var<private> nodeVar287 : vec3<f32>;
var<private> nodeVar288 : vec4<f32>;
var<private> nodeVar289 : vec4<f32>;
var<private> nodeVar290 : vec4<f32>;
var<private> nodeVar291 : vec4<f32>;
var<private> nodeVar292 : vec4<f32>;
var<private> nodeVar293 : vec2<f32>;
var<private> nodeVar294 : f32;
var<private> nodeVar295 : f32;
var<private> nodeVar296 : vec3<f32>;
var<private> nodeVar297 : f32;
var<private> nodeVar298 : vec3<f32>;
var<private> nodeVar299 : vec3<f32>;
var<private> nodeVar300 : f32;
var<private> nodeVar301 : f32;
var<private> nodeVar302 : vec3<f32>;
var<private> nodeVar303 : f32;
var<private> nodeVar304 : f32;
var<private> nodeVar305 : vec4<f32>;
var<private> nodeVar306 : vec4<f32>;
var<private> nodeVar307 : vec4<f32>;
var<private> nodeVar308 : vec4<f32>;
var<private> nodeVar309 : vec4<f32>;
var<private> nodeVar310 : vec2<f32>;
var<private> nodeVar311 : vec2<f32>;
var<private> nodeVar312 : vec2<f32>;
var<private> nodeVar313 : vec2<f32>;
var<private> nodeVar314 : vec2<f32>;
var<private> nodeVar315 : vec3<f32>;
var<private> nodeVar316 : f32;
var<private> nodeVar317 : vec3<f32>;
var<private> nodeVar318 : vec3<f32>;
var<private> nodeVar319 : f32;
var<private> nodeVar320 : f32;
var<private> nodeVar321 : vec3<f32>;
var<private> nodeVar322 : f32;
var<private> nodeVar323 : f32;
var<private> nodeVar324 : vec4<f32>;
var<private> nodeVar325 : vec4<f32>;
var<private> nodeVar326 : vec4<f32>;
var<private> nodeVar327 : vec4<f32>;
var<private> nodeVar328 : vec4<f32>;
var<private> nodeVar329 : vec2<f32>;
var<private> nodeVar330 : vec2<f32>;
var<private> nodeVar331 : vec2<f32>;
var<private> nodeVar332 : vec2<f32>;
var<private> nodeVar333 : vec2<f32>;
var<private> nodeVar334 : vec3<f32>;
var<private> nodeVar335 : vec3<f32>;
var<private> nodeVar336 : vec3<f32>;
var<private> nodeVar337 : vec3<f32>;
var<private> nodeVar338 : vec3<f32>;
var<private> nodeVar339 : vec3<f32>;
var<private> nodeVar340 : vec3<f32>;
var<private> nodeVar341 : vec3<f32>;
var<private> nodeVar342 : vec3<f32>;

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
	nodeVar60 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar61 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar62 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar63 = min( object.nodeUniform48.x, nodeVar35 );
	nodeVar64 = ( 0.0 + ( nodeConst0.y * nodeVar63 ) );
	nodeVar65 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst11 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( nodeVar63 * 0.5 ) ) ) );
	nodeVar66 = ( ( ( nodeConst11.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst11.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
	nodeVar67 = ( ( nodeVar66 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
	nodeVar68 = floor( nodeVar67 );
	nodeVar69 = ( nodeVar67 - nodeVar68 );
	let nodeConst12 = ( nodeVar69 * nodeVar69 );
	let nodeConst13 = ( nodeConst12 * nodeVar69 );
	let nodeConst14 = ( ( ( ( nodeConst13 * vec2<f32>( 3.0 ) ) - ( nodeConst12 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
	nodeVar70 = ( ( ( ( ( ( - nodeConst13 ) + ( nodeConst12 * vec2<f32>( 3.0 ) ) ) - ( nodeVar69 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst14 );
	nodeVar71 = ( ( ( nodeVar68 - vec2<f32>( 0.5 ) ) + ( nodeConst14 / nodeVar70 ) ) / vec2<f32>( 256.0 ) );
	let nodeConst15 = ( nodeConst13 / vec2<f32>( 6.0 ) );
	nodeVar72 = ( ( ( nodeVar68 + vec2<f32>( 1.5 ) ) + ( nodeConst15 / ( ( ( ( ( ( nodeConst13 * vec2<f32>( -3.0 ) ) + ( nodeConst12 * vec2<f32>( 3.0 ) ) ) + ( nodeVar69 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst15 ) ) ) / vec2<f32>( 256.0 ) );
	nodeVar73 = ( nodeConst11 - object.nodeUniform51 );
	nodeVar74 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar66, 0.0 );
	let nodeConst16 = vec2<f32>( nodeVar72.x, nodeVar72.y );
	nodeVar75 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst16, 0.0 );
	let nodeConst17 = vec2<f32>( nodeVar71.x, nodeVar72.y );
	nodeVar76 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst17, 0.0 );
	let nodeConst18 = vec2<f32>( nodeVar72.x, nodeVar71.y );
	nodeVar77 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst18, 0.0 );
	let nodeConst19 = vec2<f32>( nodeVar71.x, nodeVar71.y );
	nodeVar78 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst19, 0.0 );
	let nodeConst20 = abs( ( nodeVar66 - vec2<f32>( 0.5 ) ) );
	let nodeConst21 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst22 = ( ( nodeVar73 / vec3<f32>( max( length( nodeVar73 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar79 = mix( vec2<f32>( nodeVar74.y, mix( mix( nodeVar75.y, nodeVar76.y, nodeVar70.x ), mix( nodeVar77.y, nodeVar78.y, nodeVar70.x ), nodeVar70.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst20.x, nodeConst20.y ) ), max( clamp( ( ( dot( nodeConst21, nodeConst21 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst22, nodeConst22 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar80 = ( ( 0.0 + nodeVar64 ) * 0.5 );
	nodeVar81 = ( max( nodeVar80, 0.0 ) / 1000.0 );
	nodeVar82 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar83 = ( max( nodeVar81, 0.002 ) + 6360.0 );
	nodeVar84 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar83 * nodeVar83 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar83, 128.0 );
	nodeVar85 = atmoBsplineTaps( nodeVar84.x );
	nodeVar86 = ( clamp( nodeVar85.x, nodeVar84.y, nodeVar84.z ) / 128.0 );
	nodeVar87 = ( clamp( nodeVar85.y, nodeVar84.y, nodeVar84.z ) / 128.0 );
	nodeVar88 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar81 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar89 = ( ( clamp( nodeVar88.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar90 = ( ( clamp( nodeVar88.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst23 = vec2<f32>( nodeVar87, nodeVar90 );
	nodeVar91 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst23, 0.0 );
	let nodeConst24 = vec2<f32>( nodeVar86, nodeVar90 );
	nodeVar92 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst24, 0.0 );
	let nodeConst25 = vec2<f32>( nodeVar87, nodeVar89 );
	nodeVar93 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst25, 0.0 );
	let nodeConst26 = vec2<f32>( nodeVar86, nodeVar89 );
	nodeVar94 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst26, 0.0 );
	nodeVar95 = mix( mix( nodeVar91, nodeVar92, nodeVar85.z ), mix( nodeVar93, nodeVar94, nodeVar85.z ), nodeVar88.z );
	let nodeConst27 = vec2<f32>( nodeVar87, nodeVar90 );
	nodeVar96 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst27, 0.0 ).xy;
	let nodeConst28 = vec2<f32>( nodeVar86, nodeVar90 );
	nodeVar97 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst28, 0.0 ).xy;
	let nodeConst29 = vec2<f32>( nodeVar87, nodeVar89 );
	nodeVar98 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst29, 0.0 ).xy;
	let nodeConst30 = vec2<f32>( nodeVar86, nodeVar89 );
	nodeVar99 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst30, 0.0 ).xy;
	nodeVar100 = mix( mix( nodeVar96, nodeVar97, nodeVar85.z ), mix( nodeVar98, nodeVar99, nodeVar85.z ), nodeVar88.z );
	nodeVar101 = ( nodeVar95.xyz * vec3<f32>( nodeVar49 ) );
	let nodeConst31 = clamp( ( nodeVar79.x + ( object.nodeUniform62.x * ( nodeVar79.x - nodeVar79.y ) ) ), 0.0, 1.0 );
	let nodeConst32 = ( nodeConst11.xz - object.nodeUniform53 );
	let nodeConst33 = ( clamp( ( ( ( nodeConst11.y + ( dot( nodeConst32, nodeConst32 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst31 ) );
	let nodeConst34 = max( max( object.nodeUniform62.y, ( ( nodeConst31 + nodeConst33 ) - ( ( nodeConst33 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar65 );
	let nodeConst35 = ( vec3<f32>( nodeVar95.w, nodeVar100.x, nodeVar100.y ) * vec3<f32>( nodeVar48 ) );
	nodeVar82 = ( nodeVar82 + ( ( ( ( mix( nodeVar101, vec3<f32>( dot( nodeVar101, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar46 ) ) * vec3<f32>( nodeVar47 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst34 ) ) ) ) * vec3<f32>( nodeVar45 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst35, vec3<f32>( dot( nodeConst35, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst34 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar102 = ( max( nodeVar81, 0.002 ) + 6360.0 );
	nodeVar103 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar102 * nodeVar102 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar102, 128.0 );
	nodeVar104 = atmoBsplineTaps( nodeVar103.x );
	nodeVar105 = ( clamp( nodeVar104.x, nodeVar103.y, nodeVar103.z ) / 128.0 );
	nodeVar106 = ( clamp( nodeVar104.y, nodeVar103.y, nodeVar103.z ) / 128.0 );
	nodeVar107 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar81 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar108 = ( ( clamp( nodeVar107.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar109 = ( ( clamp( nodeVar107.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst36 = vec2<f32>( nodeVar106, nodeVar109 );
	nodeVar110 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst36, 0.0 );
	let nodeConst37 = vec2<f32>( nodeVar105, nodeVar109 );
	nodeVar111 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst37, 0.0 );
	let nodeConst38 = vec2<f32>( nodeVar106, nodeVar108 );
	nodeVar112 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst38, 0.0 );
	let nodeConst39 = vec2<f32>( nodeVar105, nodeVar108 );
	nodeVar113 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst39, 0.0 );
	nodeVar114 = mix( mix( nodeVar110, nodeVar111, nodeVar104.z ), mix( nodeVar112, nodeVar113, nodeVar104.z ), nodeVar107.z );
	let nodeConst40 = vec2<f32>( nodeVar106, nodeVar109 );
	nodeVar115 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst40, 0.0 ).xy;
	let nodeConst41 = vec2<f32>( nodeVar105, nodeVar109 );
	nodeVar116 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst41, 0.0 ).xy;
	let nodeConst42 = vec2<f32>( nodeVar106, nodeVar108 );
	nodeVar117 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst42, 0.0 ).xy;
	let nodeConst43 = vec2<f32>( nodeVar105, nodeVar108 );
	nodeVar118 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst43, 0.0 ).xy;
	nodeVar119 = mix( mix( nodeVar115, nodeVar116, nodeVar104.z ), mix( nodeVar117, nodeVar118, nodeVar104.z ), nodeVar107.z );
	nodeVar120 = ( ( nodeVar114.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar58 ) );
	let nodeConst44 = ( ( vec3<f32>( nodeVar114.w, nodeVar119.x, nodeVar119.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar57 ) );
	nodeVar82 = ( nodeVar82 + ( ( ( ( mix( nodeVar120, vec3<f32>( dot( nodeVar120, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar56 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst34 ) ) ) ) * vec3<f32>( nodeVar55 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst44, vec3<f32>( dot( nodeConst44, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst34 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	let nodeConst45 = ( nodeVar101 * object.nodeUniform60 );
	nodeVar121 = ( ( nodeVar82 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar59, ( mix( ( nodeConst45 / vec3<f32>( max( dot( nodeConst45, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar59, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar122 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( f32( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar35 );
		nodeVar123 = ( 0.0 + ( nodeConst0.y * nodeVar122 ) );
		nodeVar124 = ( object.nodeUniform43 * vec3<f32>( ( ( nodeVar122 - nodeVar63 ) * hazeMeanExtinction( nodeVar64, nodeVar123, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar125 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar61 ) * ( nodeVar124 * vec3<f32>( hazeExpShare( nodeVar124.x ), hazeExpShare( nodeVar124.y ), hazeExpShare( nodeVar124.z ) ) ) );
		nodeVar61 = ( nodeVar61 + nodeVar125 );
		nodeVar126 = bandToDisplay( nodeVar61, object.nodeUniform72 );
		let nodeConst46 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( ( nodeVar63 + nodeVar122 ) * 0.5 ) ) ) );
		nodeVar127 = ( ( ( nodeConst46.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst46.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
		nodeVar128 = ( ( nodeVar127 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
		nodeVar129 = floor( nodeVar128 );
		nodeVar130 = ( nodeVar128 - nodeVar129 );
		let nodeConst47 = ( nodeVar130 * nodeVar130 );
		let nodeConst48 = ( nodeConst47 * nodeVar130 );
		let nodeConst49 = ( ( ( ( nodeConst48 * vec2<f32>( 3.0 ) ) - ( nodeConst47 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
		nodeVar131 = ( ( ( ( ( ( - nodeConst48 ) + ( nodeConst47 * vec2<f32>( 3.0 ) ) ) - ( nodeVar130 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst49 );
		nodeVar132 = ( ( ( nodeVar129 - vec2<f32>( 0.5 ) ) + ( nodeConst49 / nodeVar131 ) ) / vec2<f32>( 256.0 ) );
		let nodeConst50 = ( nodeConst48 / vec2<f32>( 6.0 ) );
		nodeVar133 = ( ( ( nodeVar129 + vec2<f32>( 1.5 ) ) + ( nodeConst50 / ( ( ( ( ( ( nodeConst48 * vec2<f32>( -3.0 ) ) + ( nodeConst47 * vec2<f32>( 3.0 ) ) ) + ( nodeVar130 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst50 ) ) ) / vec2<f32>( 256.0 ) );
		nodeVar134 = ( nodeConst46 - object.nodeUniform51 );
		nodeVar135 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar127, 0.0 );
		let nodeConst51 = vec2<f32>( nodeVar133.x, nodeVar133.y );
		nodeVar136 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst51, 0.0 );
		let nodeConst52 = vec2<f32>( nodeVar132.x, nodeVar133.y );
		nodeVar137 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst52, 0.0 );
		let nodeConst53 = vec2<f32>( nodeVar133.x, nodeVar132.y );
		nodeVar138 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst53, 0.0 );
		let nodeConst54 = vec2<f32>( nodeVar132.x, nodeVar132.y );
		nodeVar139 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst54, 0.0 );
		let nodeConst55 = abs( ( nodeVar127 - vec2<f32>( 0.5 ) ) );
		let nodeConst56 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst57 = ( ( nodeVar134 / vec3<f32>( max( length( nodeVar134 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar140 = mix( vec2<f32>( nodeVar135.y, mix( mix( nodeVar136.y, nodeVar137.y, nodeVar131.x ), mix( nodeVar138.y, nodeVar139.y, nodeVar131.x ), nodeVar131.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst55.x, nodeConst55.y ) ), max( clamp( ( ( dot( nodeConst56, nodeConst56 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst57, nodeConst57 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar141 = ( ( nodeVar64 + nodeVar123 ) * 0.5 );
		nodeVar142 = ( max( nodeVar141, 0.0 ) / 1000.0 );
		nodeVar143 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar144 = ( max( nodeVar142, 0.002 ) + 6360.0 );
		nodeVar145 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar144 * nodeVar144 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar144, 128.0 );
		nodeVar146 = atmoBsplineTaps( nodeVar145.x );
		nodeVar147 = ( clamp( nodeVar146.x, nodeVar145.y, nodeVar145.z ) / 128.0 );
		nodeVar148 = ( clamp( nodeVar146.y, nodeVar145.y, nodeVar145.z ) / 128.0 );
		nodeVar149 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar142 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar150 = ( ( clamp( nodeVar149.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar151 = ( ( clamp( nodeVar149.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst58 = vec2<f32>( nodeVar148, nodeVar151 );
		nodeVar152 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst58, 0.0 );
		let nodeConst59 = vec2<f32>( nodeVar147, nodeVar151 );
		nodeVar153 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst59, 0.0 );
		let nodeConst60 = vec2<f32>( nodeVar148, nodeVar150 );
		nodeVar154 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst60, 0.0 );
		let nodeConst61 = vec2<f32>( nodeVar147, nodeVar150 );
		nodeVar155 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst61, 0.0 );
		nodeVar156 = mix( mix( nodeVar152, nodeVar153, nodeVar146.z ), mix( nodeVar154, nodeVar155, nodeVar146.z ), nodeVar149.z );
		let nodeConst62 = vec2<f32>( nodeVar148, nodeVar151 );
		nodeVar157 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst62, 0.0 ).xy;
		let nodeConst63 = vec2<f32>( nodeVar147, nodeVar151 );
		nodeVar158 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst63, 0.0 ).xy;
		let nodeConst64 = vec2<f32>( nodeVar148, nodeVar150 );
		nodeVar159 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst64, 0.0 ).xy;
		let nodeConst65 = vec2<f32>( nodeVar147, nodeVar150 );
		nodeVar160 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst65, 0.0 ).xy;
		nodeVar161 = mix( mix( nodeVar157, nodeVar158, nodeVar146.z ), mix( nodeVar159, nodeVar160, nodeVar146.z ), nodeVar149.z );
		nodeVar162 = ( nodeVar156.xyz * vec3<f32>( nodeVar49 ) );
		let nodeConst66 = clamp( ( nodeVar140.x + ( object.nodeUniform62.x * ( nodeVar140.x - nodeVar140.y ) ) ), 0.0, 1.0 );
		let nodeConst67 = ( nodeConst46.xz - object.nodeUniform53 );
		let nodeConst68 = ( clamp( ( ( ( nodeConst46.y + ( dot( nodeConst67, nodeConst67 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst66 ) );
		let nodeConst69 = max( max( object.nodeUniform62.y, ( ( nodeConst66 + nodeConst68 ) - ( ( nodeConst68 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar65 );
		let nodeConst70 = ( vec3<f32>( nodeVar156.w, nodeVar161.x, nodeVar161.y ) * vec3<f32>( nodeVar48 ) );
		nodeVar143 = ( nodeVar143 + ( ( ( ( mix( nodeVar162, vec3<f32>( dot( nodeVar162, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar46 ) ) * vec3<f32>( nodeVar47 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst69 ) ) ) ) * vec3<f32>( nodeVar45 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst70, vec3<f32>( dot( nodeConst70, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst69 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar163 = ( max( nodeVar142, 0.002 ) + 6360.0 );
		nodeVar164 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar163 * nodeVar163 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar163, 128.0 );
		nodeVar165 = atmoBsplineTaps( nodeVar164.x );
		nodeVar166 = ( clamp( nodeVar165.x, nodeVar164.y, nodeVar164.z ) / 128.0 );
		nodeVar167 = ( clamp( nodeVar165.y, nodeVar164.y, nodeVar164.z ) / 128.0 );
		nodeVar168 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar142 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar169 = ( ( clamp( nodeVar168.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar170 = ( ( clamp( nodeVar168.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst71 = vec2<f32>( nodeVar167, nodeVar170 );
		nodeVar171 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst71, 0.0 );
		let nodeConst72 = vec2<f32>( nodeVar166, nodeVar170 );
		nodeVar172 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst72, 0.0 );
		let nodeConst73 = vec2<f32>( nodeVar167, nodeVar169 );
		nodeVar173 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst73, 0.0 );
		let nodeConst74 = vec2<f32>( nodeVar166, nodeVar169 );
		nodeVar174 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst74, 0.0 );
		nodeVar175 = mix( mix( nodeVar171, nodeVar172, nodeVar165.z ), mix( nodeVar173, nodeVar174, nodeVar165.z ), nodeVar168.z );
		let nodeConst75 = vec2<f32>( nodeVar167, nodeVar170 );
		nodeVar176 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst75, 0.0 ).xy;
		let nodeConst76 = vec2<f32>( nodeVar166, nodeVar170 );
		nodeVar177 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst76, 0.0 ).xy;
		let nodeConst77 = vec2<f32>( nodeVar167, nodeVar169 );
		nodeVar178 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst77, 0.0 ).xy;
		let nodeConst78 = vec2<f32>( nodeVar166, nodeVar169 );
		nodeVar179 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst78, 0.0 ).xy;
		nodeVar180 = mix( mix( nodeVar176, nodeVar177, nodeVar165.z ), mix( nodeVar178, nodeVar179, nodeVar165.z ), nodeVar168.z );
		nodeVar181 = ( ( nodeVar175.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar58 ) );
		let nodeConst79 = ( ( vec3<f32>( nodeVar175.w, nodeVar180.x, nodeVar180.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar57 ) );
		nodeVar143 = ( nodeVar143 + ( ( ( ( mix( nodeVar181, vec3<f32>( dot( nodeVar181, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar56 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst69 ) ) ) ) * vec3<f32>( nodeVar55 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst79, vec3<f32>( dot( nodeConst79, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst69 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		let nodeConst80 = ( nodeVar162 * object.nodeUniform60 );
		nodeVar60 = ( nodeVar60 + ( ( ( nodeVar143 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar59, ( mix( ( nodeConst80 / vec3<f32>( max( dot( nodeConst80, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar59, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ) * ( nodeVar126 - nodeVar62 ) ) );
		nodeVar62 = nodeVar126;
		nodeVar63 = nodeVar122;
		nodeVar64 = nodeVar123;

	}

	nodeVar182 = ( object.nodeUniform43 * vec3<f32>( ( nodeVar34 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar34 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar183 = bandToDisplay( ( nodeVar182 * vec3<f32>( hazeExpShare( nodeVar182.x ), hazeExpShare( nodeVar182.y ), hazeExpShare( nodeVar182.z ) ) ), object.nodeUniform72 );
	nodeVar184 = mix( ( object.nodeUniform63 + ( object.nodeUniform64 * 0.5 ) ), ( object.nodeUniform63 + 150.0 ), object.nodeUniform73 );
	nodeVar185 = ( 0.0 + 6360000.0 );
	let nodeConst81 = ( nodeVar184 * ( nodeVar184 + 12720000.0 ) );
	let nodeConst82 = ( nodeConst0.y * 6360000.0 );

	if ( ( nodeConst0.y < 0.0 ) ) {

		nodeVar186 = ( 0.0 / max( ( - nodeConst0.y ), 0.000001 ) );

	} else {

		nodeVar186 = ( ( - ( nodeVar185 * nodeConst0.y ) ) + sqrt( ( ( ( nodeVar185 * nodeVar185 ) * ( nodeConst0.y * nodeConst0.y ) ) + ( ( 6460000.0 - nodeVar185 ) * ( nodeVar185 + 6460000.0 ) ) ) ) );

	}

	nodeVar187 = min( ( nodeConst81 / ( sqrt( ( ( nodeConst82 * nodeConst82 ) + nodeConst81 ) ) + nodeConst82 ) ), nodeVar186 );
	nodeVar188 = min( nodeVar187, object.nodeUniform38 );
	nodeVar189 = dot( nodeConst0, object.nodeUniform39 );
	nodeVar190 = cloudColumnTopRead.value[ 0u ].w;
	nodeVar191 = cloudColumnTopRead.value[ 1u ].w;
	let nodeConst83 = clamp( nodeConst0.y, -1.0, 1.0 );
	let nodeConst84 = ( ( 1.0 - ( object.nodeUniform41 * object.nodeUniform41 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform41 * object.nodeUniform41 ) ) - ( ( nodeVar189 * object.nodeUniform41 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
	nodeVar192 = mix( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform40.y * -1.5456 ) + 1.3378 ) * object.nodeUniform40.y ) + -0.3245 ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 0.327 ) + -0.2387 ) * object.nodeUniform40.y ) + 0.0476 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * 1.7246 ) + -1.0249 ) * object.nodeUniform40.y ) + 0.3233 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2483 ) + 0.3896 ) * object.nodeUniform40.y ) + -0.0331 ) ) * nodeConst83 ) + ( ( ( ( object.nodeUniform40.y * -0.2595 ) + -0.0508 ) * object.nodeUniform40.y ) + 0.8457 ) ) * nodeVar191 ) + ( nodeConst84 * nodeVar190 ) ), mix( ( object.nodeUniform42 * hazeFormKeep( ( object.nodeUniform43.y * ( nodeVar188 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar188 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ), object.nodeUniform40.y ) ), object.nodeUniform42, object.nodeUniform46 ) );
	nodeVar193 = dot( nodeConst0, object.nodeUniform5 );
	nodeVar194 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar195 = ( ( nodeVar194 / vec2<f32>( max( length( nodeVar194 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar196 = vec3<f32>( nodeVar195.x, 0.29237170472273677, nodeVar195.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar197 = nodeVar196;

	} else {

		nodeVar197 = nodeConst0;

	}

	nodeVar198 = atmoSkyShadow( nodeVar197, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar199 = mix( 1.0, ( ( ( ( ( max( nodeConst0.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar191 ) + ( nodeConst84 * nodeVar190 ) ), object.nodeUniform46 );
	nodeVar200 = ( 1.0 - object.nodeUniform42 );
	nodeVar201 = atmoCornetteShanks( nodeVar193, object.nodeUniform40.y );
	nodeVar202 = atmoSkyRayleighPhase( nodeVar193, object.nodeUniform7 );
	nodeVar203 = dot( nodeConst0, object.nodeUniform6 );
	nodeVar204 = vec2<f32>( nodeConst0.x, nodeConst0.z );
	nodeVar205 = ( ( nodeVar204 / vec2<f32>( max( length( nodeVar204 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
	nodeVar206 = vec3<f32>( nodeVar205.x, 0.29237170472273677, nodeVar205.y );

	if ( ( nodeConst0.y < 0.29237170472273677 ) ) {

		nodeVar207 = nodeVar206;

	} else {

		nodeVar207 = nodeConst0;

	}

	nodeVar208 = atmoSkyShadow( nodeVar207, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) );
	nodeVar209 = ( 1.0 - object.nodeUniform42 );
	nodeVar210 = atmoCornetteShanks( nodeVar203, object.nodeUniform47 );
	nodeVar211 = atmoSkyRayleighPhase( nodeVar203, object.nodeUniform7 );
	nodeVar212 = ( ( nodeVar27.xyz * vec3<f32>( ( ( nodeVar192 + 0.066 ) * 0.5 ) ) ) * vec3<f32>( object.nodeUniform42 ) );
	nodeVar213 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar214 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar215 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar216 = min( object.nodeUniform48.x, nodeVar188 );
	nodeVar217 = ( 0.0 + ( nodeConst0.y * nodeVar216 ) );
	nodeVar218 = ( object.nodeUniform49 * object.nodeUniform50 );
	let nodeConst85 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( nodeVar216 * 0.5 ) ) ) );
	nodeVar219 = ( ( ( nodeConst85.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst85.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
	nodeVar220 = ( ( nodeVar219 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
	nodeVar221 = floor( nodeVar220 );
	nodeVar222 = ( nodeVar220 - nodeVar221 );
	let nodeConst86 = ( nodeVar222 * nodeVar222 );
	let nodeConst87 = ( nodeConst86 * nodeVar222 );
	let nodeConst88 = ( ( ( ( nodeConst87 * vec2<f32>( 3.0 ) ) - ( nodeConst86 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
	nodeVar223 = ( ( ( ( ( ( - nodeConst87 ) + ( nodeConst86 * vec2<f32>( 3.0 ) ) ) - ( nodeVar222 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst88 );
	nodeVar224 = ( ( ( nodeVar221 - vec2<f32>( 0.5 ) ) + ( nodeConst88 / nodeVar223 ) ) / vec2<f32>( 256.0 ) );
	let nodeConst89 = ( nodeConst87 / vec2<f32>( 6.0 ) );
	nodeVar225 = ( ( ( nodeVar221 + vec2<f32>( 1.5 ) ) + ( nodeConst89 / ( ( ( ( ( ( nodeConst87 * vec2<f32>( -3.0 ) ) + ( nodeConst86 * vec2<f32>( 3.0 ) ) ) + ( nodeVar222 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst89 ) ) ) / vec2<f32>( 256.0 ) );
	nodeVar226 = ( nodeConst85 - object.nodeUniform51 );
	nodeVar227 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar219, 0.0 );
	let nodeConst90 = vec2<f32>( nodeVar225.x, nodeVar225.y );
	nodeVar228 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst90, 0.0 );
	let nodeConst91 = vec2<f32>( nodeVar224.x, nodeVar225.y );
	nodeVar229 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst91, 0.0 );
	let nodeConst92 = vec2<f32>( nodeVar225.x, nodeVar224.y );
	nodeVar230 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst92, 0.0 );
	let nodeConst93 = vec2<f32>( nodeVar224.x, nodeVar224.y );
	nodeVar231 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst93, 0.0 );
	let nodeConst94 = abs( ( nodeVar219 - vec2<f32>( 0.5 ) ) );
	let nodeConst95 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst96 = ( ( nodeVar226 / vec3<f32>( max( length( nodeVar226 ), 0.000001 ) ) ) - object.nodeUniform55 );
	nodeVar232 = mix( vec2<f32>( nodeVar227.y, mix( mix( nodeVar228.y, nodeVar229.y, nodeVar223.x ), mix( nodeVar230.y, nodeVar231.y, nodeVar223.x ), nodeVar223.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst94.x, nodeConst94.y ) ), max( clamp( ( ( dot( nodeConst95, nodeConst95 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst96, nodeConst96 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
	nodeVar233 = ( ( 0.0 + nodeVar217 ) * 0.5 );
	nodeVar234 = ( max( nodeVar233, 0.0 ) / 1000.0 );
	nodeVar235 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar236 = ( max( nodeVar234, 0.002 ) + 6360.0 );
	nodeVar237 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar236 * nodeVar236 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar236, 128.0 );
	nodeVar238 = atmoBsplineTaps( nodeVar237.x );
	nodeVar239 = ( clamp( nodeVar238.x, nodeVar237.y, nodeVar237.z ) / 128.0 );
	nodeVar240 = ( clamp( nodeVar238.y, nodeVar237.y, nodeVar237.z ) / 128.0 );
	nodeVar241 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar234 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar242 = ( ( clamp( nodeVar241.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	nodeVar243 = ( ( clamp( nodeVar241.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
	let nodeConst97 = vec2<f32>( nodeVar240, nodeVar243 );
	nodeVar244 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst97, 0.0 );
	let nodeConst98 = vec2<f32>( nodeVar239, nodeVar243 );
	nodeVar245 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst98, 0.0 );
	let nodeConst99 = vec2<f32>( nodeVar240, nodeVar242 );
	nodeVar246 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst99, 0.0 );
	let nodeConst100 = vec2<f32>( nodeVar239, nodeVar242 );
	nodeVar247 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst100, 0.0 );
	nodeVar248 = mix( mix( nodeVar244, nodeVar245, nodeVar238.z ), mix( nodeVar246, nodeVar247, nodeVar238.z ), nodeVar241.z );
	let nodeConst101 = vec2<f32>( nodeVar240, nodeVar243 );
	nodeVar249 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = vec2<f32>( nodeVar239, nodeVar243 );
	nodeVar250 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst102, 0.0 ).xy;
	let nodeConst103 = vec2<f32>( nodeVar240, nodeVar242 );
	nodeVar251 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = vec2<f32>( nodeVar239, nodeVar242 );
	nodeVar252 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst104, 0.0 ).xy;
	nodeVar253 = mix( mix( nodeVar249, nodeVar250, nodeVar238.z ), mix( nodeVar251, nodeVar252, nodeVar238.z ), nodeVar241.z );
	nodeVar254 = ( nodeVar248.xyz * vec3<f32>( nodeVar202 ) );
	let nodeConst105 = clamp( ( nodeVar232.x + ( object.nodeUniform62.x * ( nodeVar232.x - nodeVar232.y ) ) ), 0.0, 1.0 );
	let nodeConst106 = ( nodeConst85.xz - object.nodeUniform53 );
	let nodeConst107 = ( clamp( ( ( ( nodeConst85.y + ( dot( nodeConst106, nodeConst106 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst105 ) );
	let nodeConst108 = max( max( object.nodeUniform62.y, ( ( nodeConst105 + nodeConst107 ) - ( ( nodeConst107 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar218 );
	let nodeConst109 = ( vec3<f32>( nodeVar248.w, nodeVar253.x, nodeVar253.y ) * vec3<f32>( nodeVar201 ) );
	nodeVar235 = ( nodeVar235 + ( ( ( ( mix( nodeVar254, vec3<f32>( dot( nodeVar254, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar199 ) ) * vec3<f32>( nodeVar200 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst108 ) ) ) ) * vec3<f32>( nodeVar198 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst109, vec3<f32>( dot( nodeConst109, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst108 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	nodeVar255 = ( max( nodeVar234, 0.002 ) + 6360.0 );
	nodeVar256 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar255 * nodeVar255 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar255, 128.0 );
	nodeVar257 = atmoBsplineTaps( nodeVar256.x );
	nodeVar258 = ( clamp( nodeVar257.x, nodeVar256.y, nodeVar256.z ) / 128.0 );
	nodeVar259 = ( clamp( nodeVar257.y, nodeVar256.y, nodeVar256.z ) / 128.0 );
	nodeVar260 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar234 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
	nodeVar261 = ( ( clamp( nodeVar260.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	nodeVar262 = ( ( clamp( nodeVar260.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
	let nodeConst110 = vec2<f32>( nodeVar259, nodeVar262 );
	nodeVar263 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst110, 0.0 );
	let nodeConst111 = vec2<f32>( nodeVar258, nodeVar262 );
	nodeVar264 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst111, 0.0 );
	let nodeConst112 = vec2<f32>( nodeVar259, nodeVar261 );
	nodeVar265 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst112, 0.0 );
	let nodeConst113 = vec2<f32>( nodeVar258, nodeVar261 );
	nodeVar266 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst113, 0.0 );
	nodeVar267 = mix( mix( nodeVar263, nodeVar264, nodeVar257.z ), mix( nodeVar265, nodeVar266, nodeVar257.z ), nodeVar260.z );
	let nodeConst114 = vec2<f32>( nodeVar259, nodeVar262 );
	nodeVar268 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst114, 0.0 ).xy;
	let nodeConst115 = vec2<f32>( nodeVar258, nodeVar262 );
	nodeVar269 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst115, 0.0 ).xy;
	let nodeConst116 = vec2<f32>( nodeVar259, nodeVar261 );
	nodeVar270 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst116, 0.0 ).xy;
	let nodeConst117 = vec2<f32>( nodeVar258, nodeVar261 );
	nodeVar271 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst117, 0.0 ).xy;
	nodeVar272 = mix( mix( nodeVar268, nodeVar269, nodeVar257.z ), mix( nodeVar270, nodeVar271, nodeVar257.z ), nodeVar260.z );
	nodeVar273 = ( ( nodeVar267.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar211 ) );
	let nodeConst118 = ( ( vec3<f32>( nodeVar267.w, nodeVar272.x, nodeVar272.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar210 ) );
	nodeVar235 = ( nodeVar235 + ( ( ( ( mix( nodeVar273, vec3<f32>( dot( nodeVar273, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar209 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst108 ) ) ) ) * vec3<f32>( nodeVar208 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst118, vec3<f32>( dot( nodeConst118, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst108 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
	let nodeConst119 = ( nodeVar254 * object.nodeUniform60 );
	nodeVar274 = ( ( nodeVar235 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar212, ( mix( ( nodeConst119 / vec3<f32>( max( dot( nodeConst119, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar212, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar275 = min( ( object.nodeUniform48.x + ( ( object.nodeUniform48.y * ( exp2( ( ( ( f32( i ) + 1.0 ) * 1.0 ) * object.nodeUniform48.w ) ) - 1.0 ) ) / ( object.nodeUniform48.z - 1.0 ) ) ), nodeVar188 );
		nodeVar276 = ( 0.0 + ( nodeConst0.y * nodeVar275 ) );
		nodeVar277 = ( object.nodeUniform43 * vec3<f32>( ( ( nodeVar275 - nodeVar216 ) * hazeMeanExtinction( nodeVar217, nodeVar276, object.nodeUniform44, object.nodeUniform45 ) ) ) );
		nodeVar278 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar214 ) * ( nodeVar277 * vec3<f32>( hazeExpShare( nodeVar277.x ), hazeExpShare( nodeVar277.y ), hazeExpShare( nodeVar277.z ) ) ) );
		nodeVar214 = ( nodeVar214 + nodeVar278 );
		nodeVar279 = bandToDisplay( nodeVar214, object.nodeUniform72 );
		let nodeConst120 = ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( nodeConst0 * vec3<f32>( ( ( nodeVar216 + nodeVar275 ) * 0.5 ) ) ) );
		nodeVar280 = ( ( ( nodeConst120.xz - ( object.nodeUniform39.xz * vec2<f32>( ( nodeConst120.y / max( object.nodeUniform39.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
		nodeVar281 = ( ( nodeVar280 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
		nodeVar282 = floor( nodeVar281 );
		nodeVar283 = ( nodeVar281 - nodeVar282 );
		let nodeConst121 = ( nodeVar283 * nodeVar283 );
		let nodeConst122 = ( nodeConst121 * nodeVar283 );
		let nodeConst123 = ( ( ( ( nodeConst122 * vec2<f32>( 3.0 ) ) - ( nodeConst121 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
		nodeVar284 = ( ( ( ( ( ( - nodeConst122 ) + ( nodeConst121 * vec2<f32>( 3.0 ) ) ) - ( nodeVar283 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst123 );
		nodeVar285 = ( ( ( nodeVar282 - vec2<f32>( 0.5 ) ) + ( nodeConst123 / nodeVar284 ) ) / vec2<f32>( 256.0 ) );
		let nodeConst124 = ( nodeConst122 / vec2<f32>( 6.0 ) );
		nodeVar286 = ( ( ( nodeVar282 + vec2<f32>( 1.5 ) ) + ( nodeConst124 / ( ( ( ( ( ( nodeConst122 * vec2<f32>( -3.0 ) ) + ( nodeConst121 * vec2<f32>( 3.0 ) ) ) + ( nodeVar283 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst124 ) ) ) / vec2<f32>( 256.0 ) );
		nodeVar287 = ( nodeConst120 - object.nodeUniform51 );
		nodeVar288 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeVar280, 0.0 );
		let nodeConst125 = vec2<f32>( nodeVar286.x, nodeVar286.y );
		nodeVar289 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst125, 0.0 );
		let nodeConst126 = vec2<f32>( nodeVar285.x, nodeVar286.y );
		nodeVar290 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst126, 0.0 );
		let nodeConst127 = vec2<f32>( nodeVar286.x, nodeVar285.y );
		nodeVar291 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst127, 0.0 );
		let nodeConst128 = vec2<f32>( nodeVar285.x, nodeVar285.y );
		nodeVar292 = textureSampleLevel( nodeUniform52, nodeUniform52_sampler, nodeConst128, 0.0 );
		let nodeConst129 = abs( ( nodeVar280 - vec2<f32>( 0.5 ) ) );
		let nodeConst130 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst131 = ( ( nodeVar287 / vec3<f32>( max( length( nodeVar287 ), 0.000001 ) ) ) - object.nodeUniform55 );
		nodeVar293 = mix( vec2<f32>( nodeVar288.y, mix( mix( nodeVar289.y, nodeVar290.y, nodeVar284.x ), mix( nodeVar291.y, nodeVar292.y, nodeVar284.x ), nodeVar284.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst129.x, nodeConst129.y ) ), max( clamp( ( ( dot( nodeConst130, nodeConst130 ) * object.nodeUniform54.x ) + object.nodeUniform54.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst131, nodeConst131 ) * object.nodeUniform54.z ) + object.nodeUniform54.w ), 0.0, 1.0 ) ) ) );
		nodeVar294 = ( ( nodeVar217 + nodeVar276 ) * 0.5 );
		nodeVar295 = ( max( nodeVar294, 0.0 ) / 1000.0 );
		nodeVar296 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar297 = ( max( nodeVar295, 0.002 ) + 6360.0 );
		nodeVar298 = atmoMuTexel( max( mix( nodeConst0.y, 0.5, object.nodeUniform42 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar297 * nodeVar297 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar297, 128.0 );
		nodeVar299 = atmoBsplineTaps( nodeVar298.x );
		nodeVar300 = ( clamp( nodeVar299.x, nodeVar298.y, nodeVar298.z ) / 128.0 );
		nodeVar301 = ( clamp( nodeVar299.y, nodeVar298.y, nodeVar298.z ) / 128.0 );
		nodeVar302 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar295 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar303 = ( ( clamp( nodeVar302.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		nodeVar304 = ( ( clamp( nodeVar302.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
		let nodeConst132 = vec2<f32>( nodeVar301, nodeVar304 );
		nodeVar305 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst132, 0.0 );
		let nodeConst133 = vec2<f32>( nodeVar300, nodeVar304 );
		nodeVar306 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst133, 0.0 );
		let nodeConst134 = vec2<f32>( nodeVar301, nodeVar303 );
		nodeVar307 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst134, 0.0 );
		let nodeConst135 = vec2<f32>( nodeVar300, nodeVar303 );
		nodeVar308 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst135, 0.0 );
		nodeVar309 = mix( mix( nodeVar305, nodeVar306, nodeVar299.z ), mix( nodeVar307, nodeVar308, nodeVar299.z ), nodeVar302.z );
		let nodeConst136 = vec2<f32>( nodeVar301, nodeVar304 );
		nodeVar310 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst136, 0.0 ).xy;
		let nodeConst137 = vec2<f32>( nodeVar300, nodeVar304 );
		nodeVar311 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst137, 0.0 ).xy;
		let nodeConst138 = vec2<f32>( nodeVar301, nodeVar303 );
		nodeVar312 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst138, 0.0 ).xy;
		let nodeConst139 = vec2<f32>( nodeVar300, nodeVar303 );
		nodeVar313 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst139, 0.0 ).xy;
		nodeVar314 = mix( mix( nodeVar310, nodeVar311, nodeVar299.z ), mix( nodeVar312, nodeVar313, nodeVar299.z ), nodeVar302.z );
		nodeVar315 = ( nodeVar309.xyz * vec3<f32>( nodeVar202 ) );
		let nodeConst140 = clamp( ( nodeVar293.x + ( object.nodeUniform62.x * ( nodeVar293.x - nodeVar293.y ) ) ), 0.0, 1.0 );
		let nodeConst141 = ( nodeConst120.xz - object.nodeUniform53 );
		let nodeConst142 = ( clamp( ( ( ( nodeConst120.y + ( dot( nodeConst141, nodeConst141 ) / 12720000.0 ) ) - object.nodeUniform63 ) / object.nodeUniform64 ), 0.0, 1.0 ) * ( 1.0 - nodeConst140 ) );
		let nodeConst143 = max( max( object.nodeUniform62.y, ( ( nodeConst140 + nodeConst142 ) - ( ( nodeConst142 * object.nodeUniform62.z ) * clamp( dot( nodeConst0, object.nodeUniform65 ), 0.0, 1.0 ) ) ) ), nodeVar218 );
		let nodeConst144 = ( vec3<f32>( nodeVar309.w, nodeVar314.x, nodeVar314.y ) * vec3<f32>( nodeVar201 ) );
		nodeVar296 = ( nodeVar296 + ( ( ( ( mix( nodeVar315, vec3<f32>( dot( nodeVar315, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform60 * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar199 ) ) * vec3<f32>( nodeVar200 ) ) + ( object.nodeUniform61 * vec3<f32>( nodeConst143 ) ) ) ) * vec3<f32>( nodeVar198 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst144, vec3<f32>( dot( nodeConst144, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform67 ) * vec3<f32>( nodeConst143 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		nodeVar316 = ( max( nodeVar295, 0.002 ) + 6360.0 );
		nodeVar317 = atmoMuTexel( max( object.nodeUniform6.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar316 * nodeVar316 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar316, 128.0 );
		nodeVar318 = atmoBsplineTaps( nodeVar317.x );
		nodeVar319 = ( clamp( nodeVar318.x, nodeVar317.y, nodeVar317.z ) / 128.0 );
		nodeVar320 = ( clamp( nodeVar318.y, nodeVar317.y, nodeVar317.z ) / 128.0 );
		nodeVar321 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar295 - 0.002 ) / ( object.nodeUniform56 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
		nodeVar322 = ( ( clamp( nodeVar321.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		nodeVar323 = ( ( clamp( nodeVar321.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
		let nodeConst145 = vec2<f32>( nodeVar320, nodeVar323 );
		nodeVar324 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst145, 0.0 );
		let nodeConst146 = vec2<f32>( nodeVar319, nodeVar323 );
		nodeVar325 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst146, 0.0 );
		let nodeConst147 = vec2<f32>( nodeVar320, nodeVar322 );
		nodeVar326 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst147, 0.0 );
		let nodeConst148 = vec2<f32>( nodeVar319, nodeVar322 );
		nodeVar327 = textureSampleLevel( nodeUniform57, nodeUniform57_sampler, nodeConst148, 0.0 );
		nodeVar328 = mix( mix( nodeVar324, nodeVar325, nodeVar318.z ), mix( nodeVar326, nodeVar327, nodeVar318.z ), nodeVar321.z );
		let nodeConst149 = vec2<f32>( nodeVar320, nodeVar323 );
		nodeVar329 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst149, 0.0 ).xy;
		let nodeConst150 = vec2<f32>( nodeVar319, nodeVar323 );
		nodeVar330 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = vec2<f32>( nodeVar320, nodeVar322 );
		nodeVar331 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst151, 0.0 ).xy;
		let nodeConst152 = vec2<f32>( nodeVar319, nodeVar322 );
		nodeVar332 = textureSampleLevel( nodeUniform58, nodeUniform58_sampler, nodeConst152, 0.0 ).xy;
		nodeVar333 = mix( mix( nodeVar329, nodeVar330, nodeVar318.z ), mix( nodeVar331, nodeVar332, nodeVar318.z ), nodeVar321.z );
		nodeVar334 = ( ( nodeVar328.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( nodeVar211 ) );
		let nodeConst153 = ( ( vec3<f32>( nodeVar328.w, nodeVar333.x, nodeVar333.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( nodeVar210 ) );
		nodeVar296 = ( nodeVar296 + ( ( ( ( mix( nodeVar334, vec3<f32>( dot( nodeVar334, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * ( ( ( ( object.nodeUniform68 * vec3<f32>( 1.0 ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar209 ) ) + ( object.nodeUniform69 * vec3<f32>( nodeConst143 ) ) ) ) * vec3<f32>( nodeVar208 ) ) * vec3<f32>( object.nodeUniform66.x ) ) + ( ( ( mix( nodeConst153, vec3<f32>( dot( nodeConst153, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform59 ) * object.nodeUniform70 ) * vec3<f32>( nodeConst143 ) ) * vec3<f32>( object.nodeUniform66.y ) ) ) );
		let nodeConst154 = ( nodeVar315 * object.nodeUniform60 );
		nodeVar213 = ( nodeVar213 + ( ( ( nodeVar296 * vec3<f32>( ( object.nodeUniform40.z * object.nodeUniform40.x ) ) ) + ( ( mix( nodeVar212, ( mix( ( nodeConst154 / vec3<f32>( max( dot( nodeConst154, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform71 ) * vec3<f32>( dot( nodeVar212, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform46 ) * vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform40.x ) ) ) * ( nodeVar279 - nodeVar215 ) ) );
		nodeVar215 = nodeVar279;
		nodeVar216 = nodeVar275;
		nodeVar217 = nodeVar276;

	}

	nodeVar335 = ( object.nodeUniform43 * vec3<f32>( ( nodeVar187 * hazeMeanExtinction( 0.0, ( 0.0 + ( nodeConst0.y * nodeVar187 ) ), object.nodeUniform44, object.nodeUniform45 ) ) ) );
	nodeVar336 = bandToDisplay( ( nodeVar335 * vec3<f32>( hazeExpShare( nodeVar335.x ), hazeExpShare( nodeVar335.y ), hazeExpShare( nodeVar335.z ) ) ), object.nodeUniform72 );
	let nodeConst155 = ( object.nodeUniform74.x > 0.5 );

	if ( ( nodeVar62.y > 1e-20 ) ) {

		nodeVar338 = ( nodeVar60 / max( nodeVar62, vec3<f32>( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar338 = nodeVar121;

	}


	nodeVar337 = select( vec3<f32>( 0.0, 0.0, 0.0 ), ( nodeVar338 * nodeVar183 ), vec3<bool>( nodeConst155 ) );


	nodeVar339 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar183 ), vec3<bool>( nodeConst155 ) );

	let nodeConst156 = ( object.nodeUniform74.x > 0.5 );

	if ( ( nodeVar215.y > 1e-20 ) ) {

		nodeVar341 = ( nodeVar213 / max( nodeVar215, vec3<f32>( 1e-20, 1e-20, 1e-20 ) ) );

	} else {

		nodeVar341 = nodeVar274;

	}


	nodeVar340 = select( vec3<f32>( 0.0, 0.0, 0.0 ), ( nodeVar341 * nodeVar336 ), vec3<bool>( nodeConst156 ) );


	nodeVar342 = select( vec3<f32>( 1.0, 1.0, 1.0 ), ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar336 ), vec3<bool>( nodeConst156 ) );


	// result

	output.color = vec4<f32>( min( ( skySeaPanorama( nodeVar0, lendLand( ( mix( nodeVar31, ( ( ( ( nodeVar337 + ( nodeVar339 * nodeVar26 ) ) * vec3<f32>( nodeVar3.w ) ) + ( nodeVar340 * vec3<f32>( ( 1.0 - nodeVar3.w ) ) ) ) + ( nodeVar342 * nodeVar30 ) ), max( object.nodeUniform75, step( 0.0, nodeVar0.y ) ) ) * vec3<f32>( object.nodeUniform20 ) ), object.nodeUniform76, object.nodeUniform77 ), ( ( object.nodeUniform78 * vec3<f32>( min( ( ( dot( nodeVar27.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) + object.nodeUniform79 ) / object.nodeUniform80 ), 1.0 ) ) ) + object.nodeUniform81 ) ) * vec3<f32>( object.nodeUniform82 ) ), vec3<f32>( 32768.0, 32768.0, 32768.0 ) ), mix( nodeVar3.w, nodeVar0.y, object.nodeUniform83 ) );

	return output;

}
