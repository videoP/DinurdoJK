// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform2_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform2 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform21_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform21 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform22_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform22 : texture_2d<f32>;

struct cloudColumnTopStruct {
	value : array< vec4<f32> >
};
@binding( 9 ) @group( 0 )
var<storage, read_write> cloudColumnTop : cloudColumnTopStruct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform15 : vec3<f32>,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : vec3<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : vec2<f32>;
var<private> nodeVar44 : vec2<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec3<f32>;
var<private> nodeVar47 : vec3<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : vec2<f32>;
var<private> nodeVar55 : vec2<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : vec3<f32>;
var<private> nodeVar58 : vec3<f32>;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : vec2<f32>;
var<private> nodeVar66 : vec2<f32>;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : vec3<f32>;
var<private> nodeVar69 : vec3<f32>;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : vec4<f32>;
var<private> nodeVar73 : vec4<f32>;
var<private> nodeVar74 : vec4<f32>;
var<private> nodeVar75 : vec2<f32>;
var<private> nodeVar76 : vec2<f32>;
var<private> nodeVar77 : vec2<f32>;
var<private> nodeVar78 : f32;
var<private> nodeVar79 : vec3<f32>;
var<private> nodeVar80 : vec3<f32>;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : vec4<f32>;
var<private> nodeVar84 : vec4<f32>;
var<private> nodeVar85 : vec4<f32>;
var<private> nodeVar86 : vec2<f32>;
var<private> nodeVar87 : vec2<f32>;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : vec3<f32>;
var<private> nodeVar91 : vec3<f32>;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : vec4<f32>;
var<private> nodeVar95 : vec4<f32>;
var<private> nodeVar96 : vec4<f32>;
var<private> nodeVar97 : vec2<f32>;
var<private> nodeVar98 : vec2<f32>;
var<private> nodeVar99 : vec2<f32>;
var<private> nodeVar100 : f32;
var<private> nodeVar101 : vec3<f32>;
var<private> nodeVar102 : vec3<f32>;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : vec4<f32>;
var<private> nodeVar106 : vec4<f32>;
var<private> nodeVar107 : vec4<f32>;
var<private> nodeVar108 : vec2<f32>;
var<private> nodeVar109 : vec2<f32>;
var<private> nodeVar110 : vec2<f32>;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : vec3<f32>;
var<private> nodeVar113 : vec3<f32>;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : vec4<f32>;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : vec2<f32>;
var<private> nodeVar120 : vec2<f32>;
var<private> nodeVar121 : vec2<f32>;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : vec3<f32>;
var<private> nodeVar124 : vec3<f32>;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : f32;
var<private> nodeVar127 : vec4<f32>;
var<private> nodeVar128 : vec4<f32>;
var<private> nodeVar129 : vec4<f32>;
var<private> nodeVar130 : vec2<f32>;
var<private> nodeVar131 : vec2<f32>;
var<private> nodeVar132 : vec2<f32>;
var<private> nodeVar133 : f32;
var<private> nodeVar134 : vec3<f32>;
var<private> nodeVar135 : vec3<f32>;
var<private> nodeVar136 : f32;
var<private> nodeVar137 : f32;
var<private> nodeVar138 : vec4<f32>;
var<private> nodeVar139 : vec4<f32>;
var<private> nodeVar140 : vec4<f32>;
var<private> nodeVar141 : vec2<f32>;
var<private> nodeVar142 : vec2<f32>;
var<private> nodeVar143 : vec2<f32>;
var<private> nodeVar144 : f32;
var<private> nodeVar145 : vec3<f32>;
var<private> nodeVar146 : vec3<f32>;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : f32;
var<private> nodeVar149 : vec4<f32>;
var<private> nodeVar150 : vec4<f32>;
var<private> nodeVar151 : vec4<f32>;
var<private> nodeVar152 : vec2<f32>;
var<private> nodeVar153 : vec2<f32>;
var<private> nodeVar154 : vec2<f32>;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : vec3<f32>;
var<private> nodeVar157 : vec3<f32>;
var<private> nodeVar158 : f32;
var<private> nodeVar159 : f32;
var<private> nodeVar160 : vec4<f32>;
var<private> nodeVar161 : vec4<f32>;
var<private> nodeVar162 : vec4<f32>;
var<private> nodeVar163 : vec2<f32>;
var<private> nodeVar164 : vec2<f32>;
var<private> nodeVar165 : vec2<f32>;
var<private> nodeVar166 : f32;
var<private> nodeVar167 : vec3<f32>;
var<private> nodeVar168 : vec3<f32>;
var<private> nodeVar169 : f32;
var<private> nodeVar170 : f32;
var<private> nodeVar171 : vec4<f32>;
var<private> nodeVar172 : vec4<f32>;
var<private> nodeVar173 : vec4<f32>;
var<private> nodeVar174 : vec2<f32>;
var<private> nodeVar175 : vec2<f32>;
var<private> nodeVar176 : vec2<f32>;
var<private> nodeVar177 : f32;
var<private> nodeVar178 : f32;
var<private> nodeVar179 : f32;
var<private> nodeVar180 : f32;
var<private> nodeVar181 : vec3<f32>;
var<private> nodeVar182 : vec3<f32>;
var<private> nodeVar183 : vec3<f32>;
var<private> nodeVar184 : f32;
var<private> nodeVar185 : f32;
var<private> nodeVar186 : f32;
var<private> nodeVar187 : f32;
var<private> nodeVar188 : f32;
var<private> nodeVar189 : f32;
var<private> nodeVar190 : vec4<f32>;
var<private> nodeVar191 : vec4<f32>;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : vec4<f32>;
var<private> nodeVar194 : vec4<f32>;
var<private> nodeVar195 : vec4<f32>;
var<private> nodeVar196 : vec4<f32>;
var<private> nodeVar197 : f32;
var<private> nodeVar198 : vec4<f32>;
var<private> nodeVar199 : vec4<f32>;
var<private> nodeVar200 : vec4<f32>;
var<private> nodeVar201 : vec4<f32>;
var<private> nodeVar202 : f32;
var<private> nodeVar203 : vec4<f32>;
var<private> nodeVar204 : vec4<f32>;
var<private> nodeVar205 : vec4<f32>;
var<private> nodeVar206 : vec4<f32>;
var<private> nodeVar207 : f32;
var<private> nodeVar208 : vec4<f32>;
var<private> nodeVar209 : vec4<f32>;
var<private> nodeVar210 : vec4<f32>;
var<private> nodeVar211 : vec4<f32>;
var<private> nodeVar212 : vec4<f32>;
var<private> nodeVar213 : vec3<f32>;
var<private> nodeVar214 : vec3<f32>;
var<private> nodeVar215 : vec3<f32>;
var<private> nodeVar216 : f32;
var<private> nodeVar217 : f32;
var<private> nodeVar218 : f32;
var<private> nodeVar219 : f32;
var<private> nodeVar220 : f32;
var<private> nodeVar221 : f32;
var<private> nodeVar222 : vec4<f32>;
var<private> nodeVar223 : vec4<f32>;
var<private> nodeVar224 : f32;
var<private> nodeVar225 : vec2<f32>;
var<private> nodeVar226 : vec2<f32>;
var<private> nodeVar227 : vec2<f32>;
var<private> nodeVar228 : vec2<f32>;
var<private> nodeVar229 : f32;
var<private> nodeVar230 : vec2<f32>;
var<private> nodeVar231 : vec2<f32>;
var<private> nodeVar232 : vec2<f32>;
var<private> nodeVar233 : vec2<f32>;
var<private> nodeVar234 : f32;
var<private> nodeVar235 : vec2<f32>;
var<private> nodeVar236 : vec2<f32>;
var<private> nodeVar237 : vec2<f32>;
var<private> nodeVar238 : vec2<f32>;
var<private> nodeVar239 : f32;
var<private> nodeVar240 : vec2<f32>;
var<private> nodeVar241 : vec2<f32>;
var<private> nodeVar242 : vec2<f32>;
var<private> nodeVar243 : vec2<f32>;
var<private> nodeVar244 : vec4<f32>;
var<private> nodeVar245 : vec3<f32>;
var<private> nodeVar246 : vec3<f32>;
var<private> nodeVar247 : vec3<f32>;
var<private> nodeVar248 : f32;
var<private> nodeVar249 : f32;
var<private> nodeVar250 : f32;
var<private> nodeVar251 : f32;
var<private> nodeVar252 : f32;
var<private> nodeVar253 : f32;
var<private> nodeVar254 : vec4<f32>;
var<private> nodeVar255 : vec4<f32>;
var<private> nodeVar256 : f32;
var<private> nodeVar257 : vec4<f32>;
var<private> nodeVar258 : vec4<f32>;
var<private> nodeVar259 : vec4<f32>;
var<private> nodeVar260 : vec4<f32>;
var<private> nodeVar261 : f32;
var<private> nodeVar262 : vec4<f32>;
var<private> nodeVar263 : vec4<f32>;
var<private> nodeVar264 : vec4<f32>;
var<private> nodeVar265 : vec4<f32>;
var<private> nodeVar266 : f32;
var<private> nodeVar267 : vec4<f32>;
var<private> nodeVar268 : vec4<f32>;
var<private> nodeVar269 : vec4<f32>;
var<private> nodeVar270 : vec4<f32>;
var<private> nodeVar271 : f32;
var<private> nodeVar272 : vec4<f32>;
var<private> nodeVar273 : vec4<f32>;
var<private> nodeVar274 : vec4<f32>;
var<private> nodeVar275 : vec4<f32>;
var<private> nodeVar276 : vec4<f32>;
var<private> nodeVar277 : vec3<f32>;
var<private> nodeVar278 : vec3<f32>;
var<private> nodeVar279 : vec3<f32>;
var<private> nodeVar280 : f32;
var<private> nodeVar281 : f32;
var<private> nodeVar282 : f32;
var<private> nodeVar283 : f32;
var<private> nodeVar284 : f32;
var<private> nodeVar285 : f32;
var<private> nodeVar286 : vec4<f32>;
var<private> nodeVar287 : vec4<f32>;
var<private> nodeVar288 : f32;
var<private> nodeVar289 : vec2<f32>;
var<private> nodeVar290 : vec2<f32>;
var<private> nodeVar291 : vec2<f32>;
var<private> nodeVar292 : vec2<f32>;
var<private> nodeVar293 : f32;
var<private> nodeVar294 : vec2<f32>;
var<private> nodeVar295 : vec2<f32>;
var<private> nodeVar296 : vec2<f32>;
var<private> nodeVar297 : vec2<f32>;
var<private> nodeVar298 : f32;
var<private> nodeVar299 : vec2<f32>;
var<private> nodeVar300 : vec2<f32>;
var<private> nodeVar301 : vec2<f32>;
var<private> nodeVar302 : vec2<f32>;
var<private> nodeVar303 : f32;
var<private> nodeVar304 : vec2<f32>;
var<private> nodeVar305 : vec2<f32>;
var<private> nodeVar306 : vec2<f32>;
var<private> nodeVar307 : vec2<f32>;
var<private> nodeVar308 : vec4<f32>;
var<private> nodeVar309 : vec2<f32>;
var<private> nodeVar310 : vec3<f32>;
var<private> nodeVar311 : f32;
var<private> nodeVar312 : vec3<f32>;
var<private> nodeVar313 : vec3<f32>;
var<private> nodeVar314 : f32;
var<private> nodeVar315 : f32;
var<private> nodeVar316 : vec4<f32>;
var<private> nodeVar317 : vec4<f32>;
var<private> nodeVar318 : vec4<f32>;
var<private> nodeVar319 : vec2<f32>;
var<private> nodeVar320 : vec2<f32>;
var<private> nodeVar321 : vec2<f32>;
var<private> nodeVar322 : f32;
var<private> nodeVar323 : vec3<f32>;
var<private> nodeVar324 : vec3<f32>;
var<private> nodeVar325 : f32;
var<private> nodeVar326 : f32;
var<private> nodeVar327 : vec4<f32>;
var<private> nodeVar328 : vec4<f32>;
var<private> nodeVar329 : vec4<f32>;
var<private> nodeVar330 : vec2<f32>;
var<private> nodeVar331 : vec2<f32>;
var<private> nodeVar332 : vec2<f32>;
var<private> nodeVar333 : f32;
var<private> nodeVar334 : vec3<f32>;
var<private> nodeVar335 : vec3<f32>;
var<private> nodeVar336 : f32;
var<private> nodeVar337 : f32;
var<private> nodeVar338 : vec4<f32>;
var<private> nodeVar339 : vec4<f32>;
var<private> nodeVar340 : vec4<f32>;
var<private> nodeVar341 : vec2<f32>;
var<private> nodeVar342 : vec2<f32>;
var<private> nodeVar343 : vec2<f32>;
var<private> nodeVar344 : f32;
var<private> nodeVar345 : vec3<f32>;
var<private> nodeVar346 : vec3<f32>;
var<private> nodeVar347 : f32;
var<private> nodeVar348 : f32;
var<private> nodeVar349 : vec4<f32>;
var<private> nodeVar350 : vec4<f32>;
var<private> nodeVar351 : vec4<f32>;
var<private> nodeVar352 : vec2<f32>;
var<private> nodeVar353 : vec2<f32>;
var<private> nodeVar354 : vec2<f32>;
var<private> nodeVar355 : f32;
var<private> nodeVar356 : vec3<f32>;
var<private> nodeVar357 : vec3<f32>;
var<private> nodeVar358 : f32;
var<private> nodeVar359 : f32;
var<private> nodeVar360 : vec4<f32>;
var<private> nodeVar361 : vec4<f32>;
var<private> nodeVar362 : vec4<f32>;
var<private> nodeVar363 : vec2<f32>;
var<private> nodeVar364 : vec2<f32>;
var<private> nodeVar365 : vec2<f32>;
var<private> nodeVar366 : f32;
var<private> nodeVar367 : vec3<f32>;
var<private> nodeVar368 : vec3<f32>;
var<private> nodeVar369 : f32;
var<private> nodeVar370 : f32;
var<private> nodeVar371 : vec4<f32>;
var<private> nodeVar372 : vec4<f32>;
var<private> nodeVar373 : vec4<f32>;
var<private> nodeVar374 : vec2<f32>;
var<private> nodeVar375 : vec2<f32>;
var<private> nodeVar376 : vec2<f32>;
var<private> nodeVar377 : f32;

// codes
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


fn atmoMuSUnit ( muS : f32 ) -> f32 {

	


	return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );

}


fn atmoBsplineWeights ( f : f32 ) -> vec4<f32> {

	

	let nodeConst0 = ( f * f );
	let nodeConst1 = ( nodeConst0 * f );

	return vec4<f32>( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 ), ( ( ( ( ( nodeConst1 * -3.0 ) + ( nodeConst0 * 3.0 ) ) + ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( nodeConst1 / 6.0 ) );

}




@compute @workgroup_size( 1, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32> ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 1 * numWorkgroups.x )
		+ globalId.z * ( 1 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Clouds.ColumnTop
	if ( instanceIndex >= object.nodeUniform25 ) { return; }

	nodeVar0 = normalize( vec2<f32>( ( object.nodeUniform0.x + 0.00001 ), object.nodeUniform0.z ) );
	nodeVar1 = vec3<f32>( 0.0, 0.0, 0.0 );
	let nodeConst0 = vec3<f32>( ( ( ( nodeVar0.x * 1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * 1.0 ) ) * 0.49999999999999994 ) );
	nodeVar2 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar3 = atmoBsplineTaps( nodeVar2.x );
	nodeVar4 = ( clamp( nodeVar3.x, nodeVar2.y, nodeVar2.z ) / 512.0 );
	nodeVar5 = ( clamp( nodeVar3.y, nodeVar2.y, nodeVar2.z ) / 512.0 );
	let nodeConst1 = vec2<f32>( nodeVar5, 0.25 );
	nodeVar6 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst1, 0.0 );
	let nodeConst2 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar7 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst2, 0.0 );
	nodeVar8 = mix( nodeVar6, nodeVar7, nodeVar3.z );
	let nodeConst3 = vec2<f32>( nodeVar5, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar10 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 ).xy;
	nodeVar11 = mix( nodeVar9, nodeVar10, nodeVar3.z );
	nodeVar12 = dot( nodeConst0, object.nodeUniform0 );
	nodeVar13 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar14 = atmoBsplineTaps( nodeVar13.x );
	nodeVar15 = ( clamp( nodeVar14.x, nodeVar13.y, nodeVar13.z ) / 512.0 );
	nodeVar16 = ( clamp( nodeVar14.y, nodeVar13.y, nodeVar13.z ) / 512.0 );
	let nodeConst5 = vec2<f32>( nodeVar16, 0.75 );
	nodeVar17 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst5, 0.0 );
	let nodeConst6 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar18 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst6, 0.0 );
	nodeVar19 = mix( nodeVar17, nodeVar18, nodeVar14.z );
	let nodeConst7 = vec2<f32>( nodeVar16, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst8, 0.0 ).xy;
	nodeVar22 = mix( nodeVar20, nodeVar21, nodeVar14.z );
	nodeVar23 = dot( nodeConst0, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar8.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar12, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar8.w, nodeVar11.x, nodeVar11.y ) * vec3<f32>( atmoCornetteShanks( nodeVar12, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar19.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar23, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar19.w, nodeVar22.x, nodeVar22.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar23, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst9 = vec3<f32>( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * 1.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ) );
	nodeVar24 = atmoMuTexel( nodeConst9.y, object.nodeUniform1, 512.0 );
	nodeVar25 = atmoBsplineTaps( nodeVar24.x );
	nodeVar26 = ( clamp( nodeVar25.x, nodeVar24.y, nodeVar24.z ) / 512.0 );
	nodeVar27 = ( clamp( nodeVar25.y, nodeVar24.y, nodeVar24.z ) / 512.0 );
	let nodeConst10 = vec2<f32>( nodeVar27, 0.25 );
	nodeVar28 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst10, 0.0 );
	let nodeConst11 = vec2<f32>( nodeVar26, 0.25 );
	nodeVar29 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst11, 0.0 );
	nodeVar30 = mix( nodeVar28, nodeVar29, nodeVar25.z );
	let nodeConst12 = vec2<f32>( nodeVar27, 0.25 );
	nodeVar31 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst12, 0.0 ).xy;
	let nodeConst13 = vec2<f32>( nodeVar26, 0.25 );
	nodeVar32 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst13, 0.0 ).xy;
	nodeVar33 = mix( nodeVar31, nodeVar32, nodeVar25.z );
	nodeVar34 = dot( nodeConst9, object.nodeUniform0 );
	nodeVar35 = atmoMuTexel( nodeConst9.y, object.nodeUniform1, 512.0 );
	nodeVar36 = atmoBsplineTaps( nodeVar35.x );
	nodeVar37 = ( clamp( nodeVar36.x, nodeVar35.y, nodeVar35.z ) / 512.0 );
	nodeVar38 = ( clamp( nodeVar36.y, nodeVar35.y, nodeVar35.z ) / 512.0 );
	let nodeConst14 = vec2<f32>( nodeVar38, 0.75 );
	nodeVar39 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst14, 0.0 );
	let nodeConst15 = vec2<f32>( nodeVar37, 0.75 );
	nodeVar40 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst15, 0.0 );
	nodeVar41 = mix( nodeVar39, nodeVar40, nodeVar36.z );
	let nodeConst16 = vec2<f32>( nodeVar38, 0.75 );
	nodeVar42 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst16, 0.0 ).xy;
	let nodeConst17 = vec2<f32>( nodeVar37, 0.75 );
	nodeVar43 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst17, 0.0 ).xy;
	nodeVar44 = mix( nodeVar42, nodeVar43, nodeVar36.z );
	nodeVar45 = dot( nodeConst9, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar30.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar34, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar30.w, nodeVar33.x, nodeVar33.y ) * vec3<f32>( atmoCornetteShanks( nodeVar34, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst9, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar41.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar45, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar41.w, nodeVar44.x, nodeVar44.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar45, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst9, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst18 = vec3<f32>( ( ( ( nodeVar0.x * -1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * -1.0 ) ) * 0.49999999999999994 ) );
	nodeVar46 = atmoMuTexel( nodeConst18.y, object.nodeUniform1, 512.0 );
	nodeVar47 = atmoBsplineTaps( nodeVar46.x );
	nodeVar48 = ( clamp( nodeVar47.x, nodeVar46.y, nodeVar46.z ) / 512.0 );
	nodeVar49 = ( clamp( nodeVar47.y, nodeVar46.y, nodeVar46.z ) / 512.0 );
	let nodeConst19 = vec2<f32>( nodeVar49, 0.25 );
	nodeVar50 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst19, 0.0 );
	let nodeConst20 = vec2<f32>( nodeVar48, 0.25 );
	nodeVar51 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst20, 0.0 );
	nodeVar52 = mix( nodeVar50, nodeVar51, nodeVar47.z );
	let nodeConst21 = vec2<f32>( nodeVar49, 0.25 );
	nodeVar53 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst21, 0.0 ).xy;
	let nodeConst22 = vec2<f32>( nodeVar48, 0.25 );
	nodeVar54 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst22, 0.0 ).xy;
	nodeVar55 = mix( nodeVar53, nodeVar54, nodeVar47.z );
	nodeVar56 = dot( nodeConst18, object.nodeUniform0 );
	nodeVar57 = atmoMuTexel( nodeConst18.y, object.nodeUniform1, 512.0 );
	nodeVar58 = atmoBsplineTaps( nodeVar57.x );
	nodeVar59 = ( clamp( nodeVar58.x, nodeVar57.y, nodeVar57.z ) / 512.0 );
	nodeVar60 = ( clamp( nodeVar58.y, nodeVar57.y, nodeVar57.z ) / 512.0 );
	let nodeConst23 = vec2<f32>( nodeVar60, 0.75 );
	nodeVar61 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst23, 0.0 );
	let nodeConst24 = vec2<f32>( nodeVar59, 0.75 );
	nodeVar62 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst24, 0.0 );
	nodeVar63 = mix( nodeVar61, nodeVar62, nodeVar58.z );
	let nodeConst25 = vec2<f32>( nodeVar60, 0.75 );
	nodeVar64 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst25, 0.0 ).xy;
	let nodeConst26 = vec2<f32>( nodeVar59, 0.75 );
	nodeVar65 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst26, 0.0 ).xy;
	nodeVar66 = mix( nodeVar64, nodeVar65, nodeVar58.z );
	nodeVar67 = dot( nodeConst18, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar52.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar56, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar52.w, nodeVar55.x, nodeVar55.y ) * vec3<f32>( atmoCornetteShanks( nodeVar56, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst18, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar63.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar67, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar63.w, nodeVar66.x, nodeVar66.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar67, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst18, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst27 = vec3<f32>( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * -1.0 ) ) * 0.49999999999999994 ), 0.8660254037844387, ( ( ( nodeVar0.x * -1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.49999999999999994 ) );
	nodeVar68 = atmoMuTexel( nodeConst27.y, object.nodeUniform1, 512.0 );
	nodeVar69 = atmoBsplineTaps( nodeVar68.x );
	nodeVar70 = ( clamp( nodeVar69.x, nodeVar68.y, nodeVar68.z ) / 512.0 );
	nodeVar71 = ( clamp( nodeVar69.y, nodeVar68.y, nodeVar68.z ) / 512.0 );
	let nodeConst28 = vec2<f32>( nodeVar71, 0.25 );
	nodeVar72 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst28, 0.0 );
	let nodeConst29 = vec2<f32>( nodeVar70, 0.25 );
	nodeVar73 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst29, 0.0 );
	nodeVar74 = mix( nodeVar72, nodeVar73, nodeVar69.z );
	let nodeConst30 = vec2<f32>( nodeVar71, 0.25 );
	nodeVar75 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst30, 0.0 ).xy;
	let nodeConst31 = vec2<f32>( nodeVar70, 0.25 );
	nodeVar76 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst31, 0.0 ).xy;
	nodeVar77 = mix( nodeVar75, nodeVar76, nodeVar69.z );
	nodeVar78 = dot( nodeConst27, object.nodeUniform0 );
	nodeVar79 = atmoMuTexel( nodeConst27.y, object.nodeUniform1, 512.0 );
	nodeVar80 = atmoBsplineTaps( nodeVar79.x );
	nodeVar81 = ( clamp( nodeVar80.x, nodeVar79.y, nodeVar79.z ) / 512.0 );
	nodeVar82 = ( clamp( nodeVar80.y, nodeVar79.y, nodeVar79.z ) / 512.0 );
	let nodeConst32 = vec2<f32>( nodeVar82, 0.75 );
	nodeVar83 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst32, 0.0 );
	let nodeConst33 = vec2<f32>( nodeVar81, 0.75 );
	nodeVar84 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst33, 0.0 );
	nodeVar85 = mix( nodeVar83, nodeVar84, nodeVar80.z );
	let nodeConst34 = vec2<f32>( nodeVar82, 0.75 );
	nodeVar86 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst34, 0.0 ).xy;
	let nodeConst35 = vec2<f32>( nodeVar81, 0.75 );
	nodeVar87 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst35, 0.0 ).xy;
	nodeVar88 = mix( nodeVar86, nodeVar87, nodeVar80.z );
	nodeVar89 = dot( nodeConst27, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar74.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar78, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar74.w, nodeVar77.x, nodeVar77.y ) * vec3<f32>( atmoCornetteShanks( nodeVar78, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst27, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar85.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar89, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar85.w, nodeVar88.x, nodeVar88.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar89, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst27, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst36 = vec3<f32>( ( ( ( nodeVar0.x * 1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * 1.0 ) ) * 0.8660254037844386 ) );
	nodeVar90 = atmoMuTexel( nodeConst36.y, object.nodeUniform1, 512.0 );
	nodeVar91 = atmoBsplineTaps( nodeVar90.x );
	nodeVar92 = ( clamp( nodeVar91.x, nodeVar90.y, nodeVar90.z ) / 512.0 );
	nodeVar93 = ( clamp( nodeVar91.y, nodeVar90.y, nodeVar90.z ) / 512.0 );
	let nodeConst37 = vec2<f32>( nodeVar93, 0.25 );
	nodeVar94 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst37, 0.0 );
	let nodeConst38 = vec2<f32>( nodeVar92, 0.25 );
	nodeVar95 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst38, 0.0 );
	nodeVar96 = mix( nodeVar94, nodeVar95, nodeVar91.z );
	let nodeConst39 = vec2<f32>( nodeVar93, 0.25 );
	nodeVar97 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst39, 0.0 ).xy;
	let nodeConst40 = vec2<f32>( nodeVar92, 0.25 );
	nodeVar98 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst40, 0.0 ).xy;
	nodeVar99 = mix( nodeVar97, nodeVar98, nodeVar91.z );
	nodeVar100 = dot( nodeConst36, object.nodeUniform0 );
	nodeVar101 = atmoMuTexel( nodeConst36.y, object.nodeUniform1, 512.0 );
	nodeVar102 = atmoBsplineTaps( nodeVar101.x );
	nodeVar103 = ( clamp( nodeVar102.x, nodeVar101.y, nodeVar101.z ) / 512.0 );
	nodeVar104 = ( clamp( nodeVar102.y, nodeVar101.y, nodeVar101.z ) / 512.0 );
	let nodeConst41 = vec2<f32>( nodeVar104, 0.75 );
	nodeVar105 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst41, 0.0 );
	let nodeConst42 = vec2<f32>( nodeVar103, 0.75 );
	nodeVar106 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst42, 0.0 );
	nodeVar107 = mix( nodeVar105, nodeVar106, nodeVar102.z );
	let nodeConst43 = vec2<f32>( nodeVar104, 0.75 );
	nodeVar108 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst43, 0.0 ).xy;
	let nodeConst44 = vec2<f32>( nodeVar103, 0.75 );
	nodeVar109 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst44, 0.0 ).xy;
	nodeVar110 = mix( nodeVar108, nodeVar109, nodeVar102.z );
	nodeVar111 = dot( nodeConst36, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar96.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar100, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar96.w, nodeVar99.x, nodeVar99.y ) * vec3<f32>( atmoCornetteShanks( nodeVar100, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst36, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar107.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar111, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar107.w, nodeVar110.x, nodeVar110.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar111, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst36, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst45 = vec3<f32>( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * 1.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ) );
	nodeVar112 = atmoMuTexel( nodeConst45.y, object.nodeUniform1, 512.0 );
	nodeVar113 = atmoBsplineTaps( nodeVar112.x );
	nodeVar114 = ( clamp( nodeVar113.x, nodeVar112.y, nodeVar112.z ) / 512.0 );
	nodeVar115 = ( clamp( nodeVar113.y, nodeVar112.y, nodeVar112.z ) / 512.0 );
	let nodeConst46 = vec2<f32>( nodeVar115, 0.25 );
	nodeVar116 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst46, 0.0 );
	let nodeConst47 = vec2<f32>( nodeVar114, 0.25 );
	nodeVar117 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst47, 0.0 );
	nodeVar118 = mix( nodeVar116, nodeVar117, nodeVar113.z );
	let nodeConst48 = vec2<f32>( nodeVar115, 0.25 );
	nodeVar119 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst48, 0.0 ).xy;
	let nodeConst49 = vec2<f32>( nodeVar114, 0.25 );
	nodeVar120 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst49, 0.0 ).xy;
	nodeVar121 = mix( nodeVar119, nodeVar120, nodeVar113.z );
	nodeVar122 = dot( nodeConst45, object.nodeUniform0 );
	nodeVar123 = atmoMuTexel( nodeConst45.y, object.nodeUniform1, 512.0 );
	nodeVar124 = atmoBsplineTaps( nodeVar123.x );
	nodeVar125 = ( clamp( nodeVar124.x, nodeVar123.y, nodeVar123.z ) / 512.0 );
	nodeVar126 = ( clamp( nodeVar124.y, nodeVar123.y, nodeVar123.z ) / 512.0 );
	let nodeConst50 = vec2<f32>( nodeVar126, 0.75 );
	nodeVar127 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst50, 0.0 );
	let nodeConst51 = vec2<f32>( nodeVar125, 0.75 );
	nodeVar128 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst51, 0.0 );
	nodeVar129 = mix( nodeVar127, nodeVar128, nodeVar124.z );
	let nodeConst52 = vec2<f32>( nodeVar126, 0.75 );
	nodeVar130 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst52, 0.0 ).xy;
	let nodeConst53 = vec2<f32>( nodeVar125, 0.75 );
	nodeVar131 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst53, 0.0 ).xy;
	nodeVar132 = mix( nodeVar130, nodeVar131, nodeVar124.z );
	nodeVar133 = dot( nodeConst45, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar118.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar122, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar118.w, nodeVar121.x, nodeVar121.y ) * vec3<f32>( atmoCornetteShanks( nodeVar122, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst45, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar129.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar133, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar129.w, nodeVar132.x, nodeVar132.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar133, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst45, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst54 = vec3<f32>( ( ( ( nodeVar0.x * -1.0 ) - ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * 0.0 ) + ( nodeVar0.y * -1.0 ) ) * 0.8660254037844386 ) );
	nodeVar134 = atmoMuTexel( nodeConst54.y, object.nodeUniform1, 512.0 );
	nodeVar135 = atmoBsplineTaps( nodeVar134.x );
	nodeVar136 = ( clamp( nodeVar135.x, nodeVar134.y, nodeVar134.z ) / 512.0 );
	nodeVar137 = ( clamp( nodeVar135.y, nodeVar134.y, nodeVar134.z ) / 512.0 );
	let nodeConst55 = vec2<f32>( nodeVar137, 0.25 );
	nodeVar138 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst55, 0.0 );
	let nodeConst56 = vec2<f32>( nodeVar136, 0.25 );
	nodeVar139 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst56, 0.0 );
	nodeVar140 = mix( nodeVar138, nodeVar139, nodeVar135.z );
	let nodeConst57 = vec2<f32>( nodeVar137, 0.25 );
	nodeVar141 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst57, 0.0 ).xy;
	let nodeConst58 = vec2<f32>( nodeVar136, 0.25 );
	nodeVar142 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst58, 0.0 ).xy;
	nodeVar143 = mix( nodeVar141, nodeVar142, nodeVar135.z );
	nodeVar144 = dot( nodeConst54, object.nodeUniform0 );
	nodeVar145 = atmoMuTexel( nodeConst54.y, object.nodeUniform1, 512.0 );
	nodeVar146 = atmoBsplineTaps( nodeVar145.x );
	nodeVar147 = ( clamp( nodeVar146.x, nodeVar145.y, nodeVar145.z ) / 512.0 );
	nodeVar148 = ( clamp( nodeVar146.y, nodeVar145.y, nodeVar145.z ) / 512.0 );
	let nodeConst59 = vec2<f32>( nodeVar148, 0.75 );
	nodeVar149 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst59, 0.0 );
	let nodeConst60 = vec2<f32>( nodeVar147, 0.75 );
	nodeVar150 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst60, 0.0 );
	nodeVar151 = mix( nodeVar149, nodeVar150, nodeVar146.z );
	let nodeConst61 = vec2<f32>( nodeVar148, 0.75 );
	nodeVar152 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst61, 0.0 ).xy;
	let nodeConst62 = vec2<f32>( nodeVar147, 0.75 );
	nodeVar153 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst62, 0.0 ).xy;
	nodeVar154 = mix( nodeVar152, nodeVar153, nodeVar146.z );
	nodeVar155 = dot( nodeConst54, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar140.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar144, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar140.w, nodeVar143.x, nodeVar143.y ) * vec3<f32>( atmoCornetteShanks( nodeVar144, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst54, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar151.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar155, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar151.w, nodeVar154.x, nodeVar154.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar155, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst54, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst63 = vec3<f32>( ( ( ( nodeVar0.x * 0.0 ) - ( nodeVar0.y * -1.0 ) ) * 0.8660254037844386 ), 0.5000000000000001, ( ( ( nodeVar0.x * -1.0 ) + ( nodeVar0.y * 0.0 ) ) * 0.8660254037844386 ) );
	nodeVar156 = atmoMuTexel( nodeConst63.y, object.nodeUniform1, 512.0 );
	nodeVar157 = atmoBsplineTaps( nodeVar156.x );
	nodeVar158 = ( clamp( nodeVar157.x, nodeVar156.y, nodeVar156.z ) / 512.0 );
	nodeVar159 = ( clamp( nodeVar157.y, nodeVar156.y, nodeVar156.z ) / 512.0 );
	let nodeConst64 = vec2<f32>( nodeVar159, 0.25 );
	nodeVar160 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst64, 0.0 );
	let nodeConst65 = vec2<f32>( nodeVar158, 0.25 );
	nodeVar161 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst65, 0.0 );
	nodeVar162 = mix( nodeVar160, nodeVar161, nodeVar157.z );
	let nodeConst66 = vec2<f32>( nodeVar159, 0.25 );
	nodeVar163 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst66, 0.0 ).xy;
	let nodeConst67 = vec2<f32>( nodeVar158, 0.25 );
	nodeVar164 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst67, 0.0 ).xy;
	nodeVar165 = mix( nodeVar163, nodeVar164, nodeVar157.z );
	nodeVar166 = dot( nodeConst63, object.nodeUniform0 );
	nodeVar167 = atmoMuTexel( nodeConst63.y, object.nodeUniform1, 512.0 );
	nodeVar168 = atmoBsplineTaps( nodeVar167.x );
	nodeVar169 = ( clamp( nodeVar168.x, nodeVar167.y, nodeVar167.z ) / 512.0 );
	nodeVar170 = ( clamp( nodeVar168.y, nodeVar167.y, nodeVar167.z ) / 512.0 );
	let nodeConst68 = vec2<f32>( nodeVar170, 0.75 );
	nodeVar171 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst68, 0.0 );
	let nodeConst69 = vec2<f32>( nodeVar169, 0.75 );
	nodeVar172 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst69, 0.0 );
	nodeVar173 = mix( nodeVar171, nodeVar172, nodeVar168.z );
	let nodeConst70 = vec2<f32>( nodeVar170, 0.75 );
	nodeVar174 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst70, 0.0 ).xy;
	let nodeConst71 = vec2<f32>( nodeVar169, 0.75 );
	nodeVar175 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst71, 0.0 ).xy;
	nodeVar176 = mix( nodeVar174, nodeVar175, nodeVar168.z );
	nodeVar177 = dot( nodeConst63, object.nodeUniform4 );
	nodeVar1 = ( nodeVar1 + ( ( ( ( ( ( nodeVar162.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar166, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar162.w, nodeVar165.x, nodeVar165.y ) * vec3<f32>( atmoCornetteShanks( nodeVar166, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst63, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) * vec3<f32>( object.nodeUniform10 ) ) + ( ( ( ( ( ( nodeVar173.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar177, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar173.w, nodeVar176.x, nodeVar176.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar177, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst63, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) * vec3<f32>( object.nodeUniform14 ) ) ) );
	let nodeConst72 = ( ( object.nodeUniform15 * vec3<f32>( max( object.nodeUniform16.y, 0.0 ) ) ) * vec3<f32>( 0.3183098861837907 ) );
	nodeVar178 = dot( nodeConst72, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	let nodeConst73 = ( nodeVar1 * vec3<f32>( 0.125 ) );
	nodeVar179 = ( ( ( ( nodeVar178 * object.nodeUniform17 ) * 2.0 ) / max( ( ( nodeVar178 * ( ( object.nodeUniform17 * object.nodeUniform18 ) + 1.0 ) ) + dot( nodeConst73, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), 1e-20 ) ) * ( 1.0 - object.nodeUniform19 ) );
	nodeVar180 = ( dot( object.nodeUniform15, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * 0.3183098861837907 );
	nodeVar181 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform0.y ) * 88.0 ) + 0.5 ) );
	let nodeConst74 = ( 6360.0 + object.nodeUniform20 );
	nodeVar182 = atmoMuTexel( 1.0, nodeConst74, 96.0 );
	nodeVar183 = atmoBsplineTaps( nodeVar182.x );
	nodeVar184 = clamp( nodeVar181.x, 0.5, 88.5 );
	nodeVar185 = clamp( nodeVar181.y, 0.5, 88.5 );
	nodeVar186 = ( clamp( nodeVar183.x, nodeVar182.y, nodeVar182.z ) / 96.0 );
	nodeVar187 = ( clamp( nodeVar183.y, nodeVar182.y, nodeVar182.z ) / 96.0 );
	nodeVar188 = ( sqrt( clamp( ( ( nodeConst74 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar189 = floor( nodeVar188 );
	nodeVar190 = atmoBsplineWeights( ( nodeVar188 - nodeVar189 ) );
	nodeVar191 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar192 = ( clamp( ( nodeVar189 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst75 = vec2<f32>( ( ( nodeVar192 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar193 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst75, 0.0 );
	let nodeConst76 = vec2<f32>( ( ( nodeVar192 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar194 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst76, 0.0 );
	let nodeConst77 = vec2<f32>( ( ( nodeVar192 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar195 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst77, 0.0 );
	let nodeConst78 = vec2<f32>( ( ( nodeVar192 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar196 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst78, 0.0 );
	nodeVar191 = ( nodeVar191 + ( mix( mix( nodeVar193, nodeVar194, nodeVar181.z ), mix( nodeVar195, nodeVar196, nodeVar181.z ), nodeVar183.z ) * vec4<f32>( nodeVar190.x ) ) );
	nodeVar197 = ( clamp( ( nodeVar189 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst79 = vec2<f32>( ( ( nodeVar197 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar198 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst79, 0.0 );
	let nodeConst80 = vec2<f32>( ( ( nodeVar197 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar199 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst80, 0.0 );
	let nodeConst81 = vec2<f32>( ( ( nodeVar197 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar200 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst81, 0.0 );
	let nodeConst82 = vec2<f32>( ( ( nodeVar197 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar201 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst82, 0.0 );
	nodeVar191 = ( nodeVar191 + ( mix( mix( nodeVar198, nodeVar199, nodeVar181.z ), mix( nodeVar200, nodeVar201, nodeVar181.z ), nodeVar183.z ) * vec4<f32>( nodeVar190.y ) ) );
	nodeVar202 = ( clamp( ( nodeVar189 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst83 = vec2<f32>( ( ( nodeVar202 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar203 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst83, 0.0 );
	let nodeConst84 = vec2<f32>( ( ( nodeVar202 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar204 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst84, 0.0 );
	let nodeConst85 = vec2<f32>( ( ( nodeVar202 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar205 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst85, 0.0 );
	let nodeConst86 = vec2<f32>( ( ( nodeVar202 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar206 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst86, 0.0 );
	nodeVar191 = ( nodeVar191 + ( mix( mix( nodeVar203, nodeVar204, nodeVar181.z ), mix( nodeVar205, nodeVar206, nodeVar181.z ), nodeVar183.z ) * vec4<f32>( nodeVar190.z ) ) );
	nodeVar207 = ( clamp( ( nodeVar189 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst87 = vec2<f32>( ( ( nodeVar207 + nodeVar185 ) / 1869.0 ), nodeVar187 );
	nodeVar208 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst87, 0.0 );
	let nodeConst88 = vec2<f32>( ( ( nodeVar207 + nodeVar184 ) / 1869.0 ), nodeVar187 );
	nodeVar209 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst88, 0.0 );
	let nodeConst89 = vec2<f32>( ( ( nodeVar207 + nodeVar185 ) / 1869.0 ), nodeVar186 );
	nodeVar210 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst89, 0.0 );
	let nodeConst90 = vec2<f32>( ( ( nodeVar207 + nodeVar184 ) / 1869.0 ), nodeVar186 );
	nodeVar211 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst90, 0.0 );
	nodeVar191 = ( nodeVar191 + ( mix( mix( nodeVar208, nodeVar209, nodeVar181.z ), mix( nodeVar210, nodeVar211, nodeVar181.z ), nodeVar183.z ) * vec4<f32>( nodeVar190.w ) ) );
	nodeVar212 = nodeVar191;
	nodeVar213 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform0.y ) * 88.0 ) + 0.5 ) );
	nodeVar214 = atmoMuTexel( 1.0, nodeConst74, 96.0 );
	nodeVar215 = atmoBsplineTaps( nodeVar214.x );
	nodeVar216 = clamp( nodeVar213.x, 0.5, 88.5 );
	nodeVar217 = clamp( nodeVar213.y, 0.5, 88.5 );
	nodeVar218 = ( clamp( nodeVar215.x, nodeVar214.y, nodeVar214.z ) / 96.0 );
	nodeVar219 = ( clamp( nodeVar215.y, nodeVar214.y, nodeVar214.z ) / 96.0 );
	nodeVar220 = ( sqrt( clamp( ( ( nodeConst74 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar221 = floor( nodeVar220 );
	nodeVar222 = atmoBsplineWeights( ( nodeVar220 - nodeVar221 ) );
	nodeVar223 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar224 = ( clamp( ( nodeVar221 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst91 = vec2<f32>( ( ( nodeVar224 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar225 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst91, 0.0 ).xy;
	let nodeConst92 = vec2<f32>( ( ( nodeVar224 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar226 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst92, 0.0 ).xy;
	let nodeConst93 = vec2<f32>( ( ( nodeVar224 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar227 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst93, 0.0 ).xy;
	let nodeConst94 = vec2<f32>( ( ( nodeVar224 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar228 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst94, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar225, nodeVar226, nodeVar213.z ), mix( nodeVar227, nodeVar228, nodeVar213.z ), nodeVar215.z ) * vec2<f32>( nodeVar222.x ) ), 0.0 ), 1.0 ) );
	nodeVar229 = ( clamp( ( nodeVar221 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst95 = vec2<f32>( ( ( nodeVar229 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar230 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst95, 0.0 ).xy;
	let nodeConst96 = vec2<f32>( ( ( nodeVar229 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar231 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst96, 0.0 ).xy;
	let nodeConst97 = vec2<f32>( ( ( nodeVar229 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar232 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst97, 0.0 ).xy;
	let nodeConst98 = vec2<f32>( ( ( nodeVar229 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar233 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst98, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar230, nodeVar231, nodeVar213.z ), mix( nodeVar232, nodeVar233, nodeVar213.z ), nodeVar215.z ) * vec2<f32>( nodeVar222.y ) ), 0.0 ), 1.0 ) );
	nodeVar234 = ( clamp( ( nodeVar221 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst99 = vec2<f32>( ( ( nodeVar234 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar235 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst99, 0.0 ).xy;
	let nodeConst100 = vec2<f32>( ( ( nodeVar234 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar236 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst100, 0.0 ).xy;
	let nodeConst101 = vec2<f32>( ( ( nodeVar234 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar237 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst101, 0.0 ).xy;
	let nodeConst102 = vec2<f32>( ( ( nodeVar234 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar238 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst102, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar235, nodeVar236, nodeVar213.z ), mix( nodeVar237, nodeVar238, nodeVar213.z ), nodeVar215.z ) * vec2<f32>( nodeVar222.z ) ), 0.0 ), 1.0 ) );
	nodeVar239 = ( clamp( ( nodeVar221 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst103 = vec2<f32>( ( ( nodeVar239 + nodeVar217 ) / 1869.0 ), nodeVar219 );
	nodeVar240 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst103, 0.0 ).xy;
	let nodeConst104 = vec2<f32>( ( ( nodeVar239 + nodeVar216 ) / 1869.0 ), nodeVar219 );
	nodeVar241 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst104, 0.0 ).xy;
	let nodeConst105 = vec2<f32>( ( ( nodeVar239 + nodeVar217 ) / 1869.0 ), nodeVar218 );
	nodeVar242 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst105, 0.0 ).xy;
	let nodeConst106 = vec2<f32>( ( ( nodeVar239 + nodeVar216 ) / 1869.0 ), nodeVar218 );
	nodeVar243 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst106, 0.0 ).xy;
	nodeVar223 = ( nodeVar223 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar240, nodeVar241, nodeVar213.z ), mix( nodeVar242, nodeVar243, nodeVar213.z ), nodeVar215.z ) * vec2<f32>( nodeVar222.w ) ), 0.0 ), 1.0 ) );
	nodeVar244 = nodeVar223;
	nodeVar245 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform4.y ) * 88.0 ) + 0.5 ) );
	let nodeConst107 = ( 6360.0 + object.nodeUniform20 );
	nodeVar246 = atmoMuTexel( 1.0, nodeConst107, 96.0 );
	nodeVar247 = atmoBsplineTaps( nodeVar246.x );
	nodeVar248 = clamp( nodeVar245.x, 0.5, 88.5 );
	nodeVar249 = clamp( nodeVar245.y, 0.5, 88.5 );
	nodeVar250 = ( clamp( nodeVar247.x, nodeVar246.y, nodeVar246.z ) / 96.0 );
	nodeVar251 = ( clamp( nodeVar247.y, nodeVar246.y, nodeVar246.z ) / 96.0 );
	nodeVar252 = ( sqrt( clamp( ( ( nodeConst107 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar253 = floor( nodeVar252 );
	nodeVar254 = atmoBsplineWeights( ( nodeVar252 - nodeVar253 ) );
	nodeVar255 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar256 = ( clamp( ( nodeVar253 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst108 = vec2<f32>( ( ( nodeVar256 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar257 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst108, 0.0 );
	let nodeConst109 = vec2<f32>( ( ( nodeVar256 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar258 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst109, 0.0 );
	let nodeConst110 = vec2<f32>( ( ( nodeVar256 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar259 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst110, 0.0 );
	let nodeConst111 = vec2<f32>( ( ( nodeVar256 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar260 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst111, 0.0 );
	nodeVar255 = ( nodeVar255 + ( mix( mix( nodeVar257, nodeVar258, nodeVar245.z ), mix( nodeVar259, nodeVar260, nodeVar245.z ), nodeVar247.z ) * vec4<f32>( nodeVar254.x ) ) );
	nodeVar261 = ( clamp( ( nodeVar253 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst112 = vec2<f32>( ( ( nodeVar261 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar262 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst112, 0.0 );
	let nodeConst113 = vec2<f32>( ( ( nodeVar261 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar263 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst113, 0.0 );
	let nodeConst114 = vec2<f32>( ( ( nodeVar261 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar264 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst114, 0.0 );
	let nodeConst115 = vec2<f32>( ( ( nodeVar261 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar265 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst115, 0.0 );
	nodeVar255 = ( nodeVar255 + ( mix( mix( nodeVar262, nodeVar263, nodeVar245.z ), mix( nodeVar264, nodeVar265, nodeVar245.z ), nodeVar247.z ) * vec4<f32>( nodeVar254.y ) ) );
	nodeVar266 = ( clamp( ( nodeVar253 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst116 = vec2<f32>( ( ( nodeVar266 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar267 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst116, 0.0 );
	let nodeConst117 = vec2<f32>( ( ( nodeVar266 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar268 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst117, 0.0 );
	let nodeConst118 = vec2<f32>( ( ( nodeVar266 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar269 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst118, 0.0 );
	let nodeConst119 = vec2<f32>( ( ( nodeVar266 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar270 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst119, 0.0 );
	nodeVar255 = ( nodeVar255 + ( mix( mix( nodeVar267, nodeVar268, nodeVar245.z ), mix( nodeVar269, nodeVar270, nodeVar245.z ), nodeVar247.z ) * vec4<f32>( nodeVar254.z ) ) );
	nodeVar271 = ( clamp( ( nodeVar253 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst120 = vec2<f32>( ( ( nodeVar271 + nodeVar249 ) / 1869.0 ), nodeVar251 );
	nodeVar272 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst120, 0.0 );
	let nodeConst121 = vec2<f32>( ( ( nodeVar271 + nodeVar248 ) / 1869.0 ), nodeVar251 );
	nodeVar273 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst121, 0.0 );
	let nodeConst122 = vec2<f32>( ( ( nodeVar271 + nodeVar249 ) / 1869.0 ), nodeVar250 );
	nodeVar274 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst122, 0.0 );
	let nodeConst123 = vec2<f32>( ( ( nodeVar271 + nodeVar248 ) / 1869.0 ), nodeVar250 );
	nodeVar275 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeConst123, 0.0 );
	nodeVar255 = ( nodeVar255 + ( mix( mix( nodeVar272, nodeVar273, nodeVar245.z ), mix( nodeVar274, nodeVar275, nodeVar245.z ), nodeVar247.z ) * vec4<f32>( nodeVar254.w ) ) );
	nodeVar276 = nodeVar255;
	nodeVar277 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform4.y ) * 88.0 ) + 0.5 ) );
	nodeVar278 = atmoMuTexel( 1.0, nodeConst107, 96.0 );
	nodeVar279 = atmoBsplineTaps( nodeVar278.x );
	nodeVar280 = clamp( nodeVar277.x, 0.5, 88.5 );
	nodeVar281 = clamp( nodeVar277.y, 0.5, 88.5 );
	nodeVar282 = ( clamp( nodeVar279.x, nodeVar278.y, nodeVar278.z ) / 96.0 );
	nodeVar283 = ( clamp( nodeVar279.y, nodeVar278.y, nodeVar278.z ) / 96.0 );
	nodeVar284 = ( sqrt( clamp( ( ( nodeConst107 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar285 = floor( nodeVar284 );
	nodeVar286 = atmoBsplineWeights( ( nodeVar284 - nodeVar285 ) );
	nodeVar287 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar288 = ( clamp( ( nodeVar285 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst124 = vec2<f32>( ( ( nodeVar288 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar289 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst124, 0.0 ).xy;
	let nodeConst125 = vec2<f32>( ( ( nodeVar288 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar290 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst125, 0.0 ).xy;
	let nodeConst126 = vec2<f32>( ( ( nodeVar288 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar291 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst126, 0.0 ).xy;
	let nodeConst127 = vec2<f32>( ( ( nodeVar288 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar292 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst127, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar289, nodeVar290, nodeVar277.z ), mix( nodeVar291, nodeVar292, nodeVar277.z ), nodeVar279.z ) * vec2<f32>( nodeVar286.x ) ), 0.0 ), 1.0 ) );
	nodeVar293 = ( clamp( ( nodeVar285 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst128 = vec2<f32>( ( ( nodeVar293 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar294 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst128, 0.0 ).xy;
	let nodeConst129 = vec2<f32>( ( ( nodeVar293 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar295 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst129, 0.0 ).xy;
	let nodeConst130 = vec2<f32>( ( ( nodeVar293 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar296 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst130, 0.0 ).xy;
	let nodeConst131 = vec2<f32>( ( ( nodeVar293 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar297 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst131, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar294, nodeVar295, nodeVar277.z ), mix( nodeVar296, nodeVar297, nodeVar277.z ), nodeVar279.z ) * vec2<f32>( nodeVar286.y ) ), 0.0 ), 1.0 ) );
	nodeVar298 = ( clamp( ( nodeVar285 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst132 = vec2<f32>( ( ( nodeVar298 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar299 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst132, 0.0 ).xy;
	let nodeConst133 = vec2<f32>( ( ( nodeVar298 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar300 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst133, 0.0 ).xy;
	let nodeConst134 = vec2<f32>( ( ( nodeVar298 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar301 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst134, 0.0 ).xy;
	let nodeConst135 = vec2<f32>( ( ( nodeVar298 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar302 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst135, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar299, nodeVar300, nodeVar277.z ), mix( nodeVar301, nodeVar302, nodeVar277.z ), nodeVar279.z ) * vec2<f32>( nodeVar286.z ) ), 0.0 ), 1.0 ) );
	nodeVar303 = ( clamp( ( nodeVar285 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst136 = vec2<f32>( ( ( nodeVar303 + nodeVar281 ) / 1869.0 ), nodeVar283 );
	nodeVar304 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst136, 0.0 ).xy;
	let nodeConst137 = vec2<f32>( ( ( nodeVar303 + nodeVar280 ) / 1869.0 ), nodeVar283 );
	nodeVar305 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst137, 0.0 ).xy;
	let nodeConst138 = vec2<f32>( ( ( nodeVar303 + nodeVar281 ) / 1869.0 ), nodeVar282 );
	nodeVar306 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst138, 0.0 ).xy;
	let nodeConst139 = vec2<f32>( ( ( nodeVar303 + nodeVar280 ) / 1869.0 ), nodeVar282 );
	nodeVar307 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeConst139, 0.0 ).xy;
	nodeVar287 = ( nodeVar287 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar304, nodeVar305, nodeVar277.z ), mix( nodeVar306, nodeVar307, nodeVar277.z ), nodeVar279.z ) * vec2<f32>( nodeVar286.w ) ), 0.0 ), 1.0 ) );
	nodeVar308 = nodeVar287;
	cloudColumnTop.value[ 0u ] = vec4<f32>( nodeConst72, nodeVar179 );
	cloudColumnTop.value[ 1u ] = vec4<f32>( nodeConst73, ( 1.0 - ( ( nodeVar179 * object.nodeUniform24 ) * 0.5 ) ) );
	let nodeConst140 = ( dot( vec3<f32>( nodeVar212.w, nodeVar244.x, nodeVar244.y ), vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * dot( object.nodeUniform9, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) );
	cloudColumnTop.value[ 2u ] = vec4<f32>( ( nodeVar180 / max( ( nodeVar180 + dot( nodeConst73, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), 1e-20 ) ), smoothstep( 0.0, 1.0, ( nodeConst140 / max( ( nodeConst140 + ( dot( ( vec3<f32>( nodeVar276.w, nodeVar308.x, nodeVar308.y ) * vec3<f32>( object.nodeUniform12 ) ), vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * dot( object.nodeUniform13, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), 1e-20 ) ) ), 0.0, 0.0 );
	nodeVar309 = normalize( vec2<f32>( ( object.nodeUniform0.x + 0.00001 ), object.nodeUniform0.z ) );
	nodeVar310 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 16; i ++ ) {

		nodeVar311 = ( ( f32( i ) + 0.5 ) * 0.19634954084936207 );
		let nodeConst141 = cos( nodeVar311 );
		let nodeConst142 = sin( nodeVar311 );
		let nodeConst143 = vec3<f32>( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.998749217771909 ), 0.05, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.998749217771909 ) );
		nodeVar312 = atmoMuTexel( nodeConst143.y, object.nodeUniform1, 512.0 );
		nodeVar313 = atmoBsplineTaps( nodeVar312.x );
		nodeVar314 = ( clamp( nodeVar313.x, nodeVar312.y, nodeVar312.z ) / 512.0 );
		nodeVar315 = ( clamp( nodeVar313.y, nodeVar312.y, nodeVar312.z ) / 512.0 );
		let nodeConst144 = vec2<f32>( nodeVar315, 0.25 );
		nodeVar316 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst144, 0.0 );
		let nodeConst145 = vec2<f32>( nodeVar314, 0.25 );
		nodeVar317 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst145, 0.0 );
		nodeVar318 = mix( nodeVar316, nodeVar317, nodeVar313.z );
		let nodeConst146 = vec2<f32>( nodeVar315, 0.25 );
		nodeVar319 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst146, 0.0 ).xy;
		let nodeConst147 = vec2<f32>( nodeVar314, 0.25 );
		nodeVar320 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst147, 0.0 ).xy;
		nodeVar321 = mix( nodeVar319, nodeVar320, nodeVar313.z );
		nodeVar322 = dot( nodeConst143, object.nodeUniform0 );
		nodeVar323 = atmoMuTexel( nodeConst143.y, object.nodeUniform1, 512.0 );
		nodeVar324 = atmoBsplineTaps( nodeVar323.x );
		nodeVar325 = ( clamp( nodeVar324.x, nodeVar323.y, nodeVar323.z ) / 512.0 );
		nodeVar326 = ( clamp( nodeVar324.y, nodeVar323.y, nodeVar323.z ) / 512.0 );
		let nodeConst148 = vec2<f32>( nodeVar326, 0.75 );
		nodeVar327 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst148, 0.0 );
		let nodeConst149 = vec2<f32>( nodeVar325, 0.75 );
		nodeVar328 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst149, 0.0 );
		nodeVar329 = mix( nodeVar327, nodeVar328, nodeVar324.z );
		let nodeConst150 = vec2<f32>( nodeVar326, 0.75 );
		nodeVar330 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst150, 0.0 ).xy;
		let nodeConst151 = vec2<f32>( nodeVar325, 0.75 );
		nodeVar331 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst151, 0.0 ).xy;
		nodeVar332 = mix( nodeVar330, nodeVar331, nodeVar324.z );
		nodeVar333 = dot( nodeConst143, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar318.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar322, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar318.w, nodeVar321.x, nodeVar321.y ) * vec3<f32>( atmoCornetteShanks( nodeVar322, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst143, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar329.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar333, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar329.w, nodeVar332.x, nodeVar332.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar333, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst143, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );
		let nodeConst152 = vec3<f32>( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.9797958971132712 ), 0.2, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.9797958971132712 ) );
		nodeVar334 = atmoMuTexel( nodeConst152.y, object.nodeUniform1, 512.0 );
		nodeVar335 = atmoBsplineTaps( nodeVar334.x );
		nodeVar336 = ( clamp( nodeVar335.x, nodeVar334.y, nodeVar334.z ) / 512.0 );
		nodeVar337 = ( clamp( nodeVar335.y, nodeVar334.y, nodeVar334.z ) / 512.0 );
		let nodeConst153 = vec2<f32>( nodeVar337, 0.25 );
		nodeVar338 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst153, 0.0 );
		let nodeConst154 = vec2<f32>( nodeVar336, 0.25 );
		nodeVar339 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst154, 0.0 );
		nodeVar340 = mix( nodeVar338, nodeVar339, nodeVar335.z );
		let nodeConst155 = vec2<f32>( nodeVar337, 0.25 );
		nodeVar341 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst155, 0.0 ).xy;
		let nodeConst156 = vec2<f32>( nodeVar336, 0.25 );
		nodeVar342 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst156, 0.0 ).xy;
		nodeVar343 = mix( nodeVar341, nodeVar342, nodeVar335.z );
		nodeVar344 = dot( nodeConst152, object.nodeUniform0 );
		nodeVar345 = atmoMuTexel( nodeConst152.y, object.nodeUniform1, 512.0 );
		nodeVar346 = atmoBsplineTaps( nodeVar345.x );
		nodeVar347 = ( clamp( nodeVar346.x, nodeVar345.y, nodeVar345.z ) / 512.0 );
		nodeVar348 = ( clamp( nodeVar346.y, nodeVar345.y, nodeVar345.z ) / 512.0 );
		let nodeConst157 = vec2<f32>( nodeVar348, 0.75 );
		nodeVar349 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst157, 0.0 );
		let nodeConst158 = vec2<f32>( nodeVar347, 0.75 );
		nodeVar350 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst158, 0.0 );
		nodeVar351 = mix( nodeVar349, nodeVar350, nodeVar346.z );
		let nodeConst159 = vec2<f32>( nodeVar348, 0.75 );
		nodeVar352 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst159, 0.0 ).xy;
		let nodeConst160 = vec2<f32>( nodeVar347, 0.75 );
		nodeVar353 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst160, 0.0 ).xy;
		nodeVar354 = mix( nodeVar352, nodeVar353, nodeVar346.z );
		nodeVar355 = dot( nodeConst152, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar340.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar344, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar340.w, nodeVar343.x, nodeVar343.y ) * vec3<f32>( atmoCornetteShanks( nodeVar344, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst152, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar351.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar355, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar351.w, nodeVar354.x, nodeVar354.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar355, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst152, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );
		let nodeConst161 = vec3<f32>( ( ( ( nodeVar309.x * nodeConst141 ) - ( nodeVar309.y * nodeConst142 ) ) * 0.916515138991168 ), 0.4, ( ( ( nodeVar309.x * nodeConst142 ) + ( nodeVar309.y * nodeConst141 ) ) * 0.916515138991168 ) );
		nodeVar356 = atmoMuTexel( nodeConst161.y, object.nodeUniform1, 512.0 );
		nodeVar357 = atmoBsplineTaps( nodeVar356.x );
		nodeVar358 = ( clamp( nodeVar357.x, nodeVar356.y, nodeVar356.z ) / 512.0 );
		nodeVar359 = ( clamp( nodeVar357.y, nodeVar356.y, nodeVar356.z ) / 512.0 );
		let nodeConst162 = vec2<f32>( nodeVar359, 0.25 );
		nodeVar360 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst162, 0.0 );
		let nodeConst163 = vec2<f32>( nodeVar358, 0.25 );
		nodeVar361 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst163, 0.0 );
		nodeVar362 = mix( nodeVar360, nodeVar361, nodeVar357.z );
		let nodeConst164 = vec2<f32>( nodeVar359, 0.25 );
		nodeVar363 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst164, 0.0 ).xy;
		let nodeConst165 = vec2<f32>( nodeVar358, 0.25 );
		nodeVar364 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst165, 0.0 ).xy;
		nodeVar365 = mix( nodeVar363, nodeVar364, nodeVar357.z );
		nodeVar366 = dot( nodeConst161, object.nodeUniform0 );
		nodeVar367 = atmoMuTexel( nodeConst161.y, object.nodeUniform1, 512.0 );
		nodeVar368 = atmoBsplineTaps( nodeVar367.x );
		nodeVar369 = ( clamp( nodeVar368.x, nodeVar367.y, nodeVar367.z ) / 512.0 );
		nodeVar370 = ( clamp( nodeVar368.y, nodeVar367.y, nodeVar367.z ) / 512.0 );
		let nodeConst166 = vec2<f32>( nodeVar370, 0.75 );
		nodeVar371 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst166, 0.0 );
		let nodeConst167 = vec2<f32>( nodeVar369, 0.75 );
		nodeVar372 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst167, 0.0 );
		nodeVar373 = mix( nodeVar371, nodeVar372, nodeVar368.z );
		let nodeConst168 = vec2<f32>( nodeVar370, 0.75 );
		nodeVar374 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst168, 0.0 ).xy;
		let nodeConst169 = vec2<f32>( nodeVar369, 0.75 );
		nodeVar375 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst169, 0.0 ).xy;
		nodeVar376 = mix( nodeVar374, nodeVar375, nodeVar368.z );
		nodeVar377 = dot( nodeConst161, object.nodeUniform4 );
		nodeVar310 = ( nodeVar310 + ( ( ( ( ( nodeVar362.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar366, object.nodeUniform5 ) ) ) + ( vec3<f32>( nodeVar362.w, nodeVar365.x, nodeVar365.y ) * vec3<f32>( atmoCornetteShanks( nodeVar366, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst161, object.nodeUniform0, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar373.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar377, object.nodeUniform5 ) ) ) + ( ( vec3<f32>( nodeVar373.w, nodeVar376.x, nodeVar376.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar377, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst161, object.nodeUniform4, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) );

	}

	cloudColumnTop.value[ 3u ] = vec4<f32>( ( nodeVar310 * vec3<f32>( 0.020833333333333332 ) ), 0.0 );

	

}
