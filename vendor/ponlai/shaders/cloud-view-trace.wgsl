// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform24 : texture_2d<f32>;
@binding( 2 ) @group( 0 ) var nodeUniform27_sampler : sampler;
@binding( 3 ) @group( 0 ) var nodeUniform27 : texture_2d<f32>;
@binding( 4 ) @group( 0 ) var nodeUniform30_sampler : sampler;
@binding( 5 ) @group( 0 ) var nodeUniform30 : texture_3d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform63_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform63 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform66_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform66 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform67_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform67 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform79 : texture_storage_2d<rgba16float, write>;
@binding( 14 ) @group( 0 ) var nodeUniform81 : texture_storage_2d<rgba16float, write>;
@binding( 15 ) @group( 0 ) var nodeUniform82 : texture_storage_2d<rgba16float, write>;

struct cloudColumnTopReadStruct {
	value : array< vec4<f32> >
};
@binding( 6 ) @group( 0 )
var<storage, read> cloudColumnTopRead : cloudColumnTopReadStruct;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : vec2<f32>,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : vec2<f32>,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : vec3<f32>,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : f32,
	nodeUniform22 : vec2<f32>,
	nodeUniform23 : vec2<f32>,
	nodeUniform25 : mat3x3<f32>,
	nodeUniform26 : f32,
	nodeUniform28 : vec2<f32>,
	nodeUniform29 : f32,
	nodeUniform31 : vec4<f32>,
	nodeUniform32 : vec2<f32>,
	nodeUniform33 : vec4<f32>,
	nodeUniform34 : vec2<f32>,
	nodeUniform35 : vec4<f32>,
	nodeUniform36 : vec2<f32>,
	nodeUniform37 : vec4<f32>,
	nodeUniform38 : vec2<f32>,
	nodeUniform39 : vec4<f32>,
	nodeUniform40 : vec2<f32>,
	nodeUniform41 : vec4<f32>,
	nodeUniform42 : vec2<f32>,
	nodeUniform43 : f32,
	nodeUniform44 : f32,
	nodeUniform45 : f32,
	nodeUniform46 : vec3<f32>,
	nodeUniform47 : vec4<f32>,
	nodeUniform48 : vec3<f32>,
	nodeUniform49 : vec4<f32>,
	nodeUniform50 : vec3<f32>,
	nodeUniform51 : vec4<f32>,
	nodeUniform52 : vec3<f32>,
	nodeUniform53 : vec4<f32>,
	nodeUniform54 : vec3<f32>,
	nodeUniform55 : f32,
	nodeUniform57 : vec3<f32>,
	nodeUniform58 : f32,
	nodeUniform59 : f32,
	nodeUniform60 : f32,
	nodeUniform61 : f32,
	nodeUniform62 : f32,
	nodeUniform64 : f32,
	nodeUniform65 : f32,
	nodeUniform68 : vec3<f32>,
	nodeUniform69 : vec3<f32>,
	nodeUniform70 : f32,
	nodeUniform71 : f32,
	nodeUniform72 : f32,
	nodeUniform73 : f32,
	nodeUniform74 : vec3<f32>,
	nodeUniform75 : f32,
	nodeUniform76 : f32,
	nodeUniform77 : vec3<f32>,
	nodeUniform78 : f32,
	nodeUniform80 : f32,
	nodeUniform83 : u32,
	engineHorizonCloud : f32,
	// DinurdoJK: first instance of a banded dispatch (0 for a whole dispatch).
	engineIndexBase : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : i32;
var<private> nodeVar27 : i32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : i32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : vec2<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : vec3<f32>;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : vec3<f32>;
var<private> nodeVar55 : vec4<f32>;
var<private> nodeVar56 : vec2<f32>;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : bool;
var<private> nodeVar70 : i32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : f32;
var<private> nodeVar76 : f32;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : vec3<f32>;
var<private> nodeVar79 : vec4<f32>;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : vec4<f32>;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : vec4<f32>;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : vec3<f32>;
var<private> nodeVar95 : vec4<f32>;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : vec4<f32>;
var<private> nodeVar99 : f32;
var<private> nodeVar100 : f32;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : vec4<f32>;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : vec3<f32>;
var<private> nodeVar111 : vec4<f32>;
var<private> nodeVar112 : vec2<f32>;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : vec4<f32>;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : f32;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : f32;
var<private> nodeVar120 : f32;
var<private> nodeVar121 : f32;
var<private> nodeVar122 : f32;
var<private> nodeVar123 : f32;
var<private> nodeVar124 : f32;
var<private> nodeVar125 : f32;
var<private> nodeVar126 : vec3<f32>;
var<private> nodeVar127 : vec4<f32>;
var<private> nodeVar128 : vec2<f32>;
var<private> nodeVar129 : f32;
var<private> nodeVar130 : vec4<f32>;
var<private> nodeVar131 : f32;
var<private> nodeVar132 : f32;
var<private> nodeVar133 : f32;
var<private> nodeVar134 : vec4<f32>;
var<private> nodeVar135 : f32;
var<private> nodeVar136 : f32;
var<private> nodeVar137 : f32;
var<private> nodeVar138 : f32;
var<private> nodeVar139 : f32;
var<private> nodeVar140 : f32;
var<private> nodeVar141 : f32;
var<private> nodeVar142 : vec3<f32>;
var<private> nodeVar143 : vec4<f32>;
var<private> nodeVar144 : vec2<f32>;
var<private> nodeVar145 : f32;
var<private> nodeVar146 : vec4<f32>;
var<private> nodeVar147 : f32;
var<private> nodeVar148 : f32;
var<private> nodeVar149 : f32;
var<private> nodeVar150 : vec4<f32>;
var<private> nodeVar151 : f32;
var<private> nodeVar152 : f32;
var<private> nodeVar153 : f32;
var<private> nodeVar154 : f32;
var<private> nodeVar155 : f32;
var<private> nodeVar156 : f32;
var<private> nodeVar157 : f32;
var<private> nodeVar158 : vec3<f32>;
var<private> nodeVar159 : vec4<f32>;
var<private> nodeVar160 : vec2<f32>;
var<private> nodeVar161 : f32;
var<private> nodeVar162 : vec4<f32>;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : f32;
var<private> nodeVar165 : f32;
var<private> nodeVar166 : vec4<f32>;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : f32;
var<private> nodeVar169 : f32;
var<private> nodeVar170 : f32;
var<private> nodeVar171 : f32;
var<private> nodeVar172 : f32;
var<private> nodeVar173 : f32;
var<private> nodeVar174 : f32;
var<private> nodeVar175 : vec3<f32>;
var<private> nodeVar176 : vec4<f32>;
var<private> nodeVar177 : vec2<f32>;
var<private> nodeVar178 : f32;
var<private> nodeVar179 : vec4<f32>;
var<private> nodeVar180 : f32;
var<private> nodeVar181 : f32;
var<private> nodeVar182 : f32;
var<private> nodeVar183 : f32;
var<private> nodeVar184 : f32;
var<private> nodeVar185 : f32;
var<private> nodeVar186 : vec3<f32>;
var<private> nodeVar187 : vec4<f32>;
var<private> nodeVar188 : vec2<f32>;
var<private> nodeVar189 : f32;
var<private> nodeVar190 : vec4<f32>;
var<private> nodeVar191 : i32;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : f32;
var<private> nodeVar194 : f32;
var<private> nodeVar195 : f32;
var<private> nodeVar196 : f32;
var<private> nodeVar197 : vec3<f32>;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : f32;
var<private> nodeVar200 : f32;
var<private> nodeVar201 : f32;
var<private> nodeVar202 : vec3<f32>;
var<private> nodeVar203 : vec3<f32>;
var<private> nodeVar204 : f32;
var<private> nodeVar205 : f32;
var<private> nodeVar206 : f32;
var<private> nodeVar207 : vec3<f32>;
var<private> nodeVar208 : bool;
var<private> nodeVar209 : f32;
var<private> nodeVar210 : vec4<f32>;
var<private> nodeVar211 : f32;
var<private> nodeVar212 : vec3<f32>;
var<private> nodeVar213 : vec3<f32>;
var<private> nodeVar214 : vec3<f32>;
var<private> nodeVar215 : f32;
var<private> nodeVar216 : f32;
var<private> nodeVar217 : vec4<f32>;
var<private> nodeVar218 : vec4<f32>;
var<private> nodeVar219 : vec4<f32>;
var<private> nodeVar220 : vec2<f32>;
var<private> nodeVar221 : vec2<f32>;
var<private> nodeVar222 : vec2<f32>;
var<private> nodeVar223 : f32;
var<private> nodeVar224 : vec3<f32>;
var<private> nodeVar225 : vec3<f32>;
var<private> nodeVar226 : f32;
var<private> nodeVar227 : f32;
var<private> nodeVar228 : vec4<f32>;
var<private> nodeVar229 : vec4<f32>;
var<private> nodeVar230 : vec4<f32>;
var<private> nodeVar231 : vec2<f32>;
var<private> nodeVar232 : vec2<f32>;
var<private> nodeVar233 : vec2<f32>;
var<private> nodeVar234 : f32;
var<private> nodeVar235 : vec3<f32>;
var<private> nodeVar236 : vec3<f32>;
var<private> nodeVar237 : f32;
var<private> nodeVar238 : f32;
var<private> nodeVar239 : f32;
var<private> nodeVar240 : f32;
var<private> nodeVar241 : vec3<f32>;
var<private> nodeVar242 : vec3<f32>;
var<private> nodeVar243 : vec3<f32>;
var<private> nodeVar244 : f32;
var<private> nodeVar245 : f32;
var<private> nodeVar246 : vec4<f32>;
var<private> nodeVar247 : vec4<f32>;
var<private> nodeVar248 : vec4<f32>;
var<private> nodeVar249 : vec2<f32>;
var<private> nodeVar250 : vec2<f32>;
var<private> nodeVar251 : vec2<f32>;
var<private> nodeVar252 : f32;
var<private> nodeVar253 : vec3<f32>;
var<private> nodeVar254 : vec3<f32>;
var<private> nodeVar255 : f32;
var<private> nodeVar256 : f32;
var<private> nodeVar257 : vec4<f32>;
var<private> nodeVar258 : vec4<f32>;
var<private> nodeVar259 : vec4<f32>;
var<private> nodeVar260 : vec2<f32>;
var<private> nodeVar261 : vec2<f32>;
var<private> nodeVar262 : vec2<f32>;
var<private> nodeVar263 : f32;
var<private> nodeVar264 : vec3<f32>;
var<private> nodeVar265 : vec3<f32>;
var<private> nodeVar266 : vec3<f32>;
var<private> nodeVar267 : f32;
var<private> nodeVar268 : f32;
var<private> nodeVar269 : vec4<f32>;
var<private> nodeVar270 : vec4<f32>;
var<private> nodeVar271 : vec4<f32>;
var<private> nodeVar272 : vec2<f32>;
var<private> nodeVar273 : vec2<f32>;
var<private> nodeVar274 : vec2<f32>;
var<private> nodeVar275 : f32;
var<private> nodeVar276 : vec3<f32>;
var<private> nodeVar277 : vec3<f32>;
var<private> nodeVar278 : f32;
var<private> nodeVar279 : f32;
var<private> nodeVar280 : vec4<f32>;
var<private> nodeVar281 : vec4<f32>;
var<private> nodeVar282 : vec4<f32>;
var<private> nodeVar283 : vec2<f32>;
var<private> nodeVar284 : vec2<f32>;
var<private> nodeVar285 : vec2<f32>;
var<private> nodeVar286 : f32;
var<private> nodeVar287 : vec3<f32>;
var<private> nodeVar288 : f32;
var<private> nodeVar289 : f32;
var<private> nodeVar290 : vec2<f32>;
var<private> nodeVar291 : f32;
var<private> nodeVar292 : f32;
var<private> nodeVar293 : f32;
var<private> nodeVar294 : f32;
var<private> nodeVar295 : f32;
var<private> nodeVar296 : f32;
var<private> nodeVar297 : f32;
var<private> nodeVar298 : vec2<f32>;
var<private> nodeVar299 : vec2<f32>;
var<private> nodeVar300 : vec4<f32>;
var<private> nodeVar301 : f32;
var<private> nodeVar302 : f32;
var<private> nodeVar303 : f32;
var<private> nodeVar304 : vec2<f32>;
var<private> nodeVar305 : f32;
var<private> nodeVar306 : vec4<f32>;
var<private> nodeVar307 : vec4<f32>;
var<private> nodeVar308 : f32;
var<private> nodeVar309 : f32;
var<private> nodeVar310 : vec4<f32>;
var<private> nodeVar311 : f32;
var<private> nodeVar312 : f32;
var<private> nodeVar313 : vec4<f32>;
var<private> nodeVar314 : f32;
var<private> nodeVar315 : f32;
var<private> nodeVar316 : vec4<f32>;
var<private> nodeVar317 : f32;
var<private> nodeVar318 : f32;
var<private> nodeVar319 : f32;
var<private> nodeVar320 : vec3<f32>;
var<private> nodeVar321 : vec4<f32>;
var<private> nodeVar322 : vec4<f32>;
var<private> nodeVar323 : f32;
var<private> nodeVar324 : f32;

// codes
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


fn hazeReach ( dy : f32, y : f32, layer : vec3<f32>, ground : vec3<f32>, sigma : f32, t0 : f32, t1 : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	nodeVar0 = t1;

	if ( ( ( ( t1 * hazeMeanExtinction( y, ( y + ( dy * t1 ) ), layer, ground ) ) * sigma ) > 6.214608098422191 ) ) {

		nodeVar1 = log( max( t0, 1.0 ) );
		nodeVar2 = log( max( t1, 1.0 ) );

		for ( var i : i32 = 0; i < 12; i ++ ) {

			nodeVar3 = ( ( nodeVar1 + nodeVar2 ) * 0.5 );
			let nodeConst0 = exp( nodeVar3 );

			if ( ( ( ( nodeConst0 * hazeMeanExtinction( y, ( y + ( dy * nodeConst0 ) ), layer, ground ) ) * sigma ) > 6.214608098422191 ) ) {

				nodeVar2 = nodeVar3;
				

			} else {

				nodeVar1 = nodeVar3;
				

			}


		}

		nodeVar0 = exp( nodeVar2 );
		

	}


	return nodeVar0;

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




@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32> ) {

	// local vars
	

	// system
	instanceIndex = object.engineIndexBase + globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Clouds.ViewTrace
	if ( instanceIndex >= object.nodeUniform83 ) { return; }

	nodeVar0 = vec2<i32>( i32( ( instanceIndex % object.nodeUniform0 ) ), i32( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( vec2<f32>( nodeVar0 ) * vec2<f32>( 4.0 ) ) + object.nodeUniform3 ) + vec2<f32>( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( vec2<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	nodeVar1 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * vec3<f32>( nodeConst1.x ) ) ) + ( object.nodeUniform7 * vec3<f32>( nodeConst1.y ) ) ) );
	nodeVar2 = cloudLayerDistance( object.nodeUniform8, nodeVar1.y, object.nodeUniform9 );
	// The legacy normalized authoring value now controls distance, not opacity.
	let cloudLimit = min(200000.0, mix(250000.0, 45000.0, clamp(object.nodeUniform15, 0.0, 1.0)));
	let cloudShellExit = cloudLayerDistance(object.nodeUniform8, nodeVar1.y, object.nodeUniform9 + object.nodeUniform10);
	nodeVar3 = min(cloudShellExit, cloudLimit);

	if ( ( object.nodeUniform11 > 0.999 ) ) {

		nodeVar3 = min( nodeVar3, hazeReach( nodeVar1.y, object.nodeUniform8, object.nodeUniform12, object.nodeUniform13, object.nodeUniform14, max( nodeVar2, 100.0 ), nodeVar3 ) );
		

	}



	nodeVar4 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar5 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar6 = 0.0;
	nodeVar7 = 0.0;
	nodeVar8 = 0.0;
	nodeVar9 = 0.0;
	nodeVar10 = 0.0;
	nodeVar11 = 1.0;
	nodeVar12 = 0.0;

	if ( ( object.nodeUniform16 < 0.32 ) ) {

		nodeVar13 = ( object.nodeUniform16 * 1.53125 );

	} else {


		if ( ( object.nodeUniform16 < 0.8 ) ) {

			nodeVar14 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar14 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar13 = nodeVar14;

	}

	nodeVar15 = nodeVar13;

	if ( ( ( ( nodeVar1.y > -0.001 ) && ( nodeVar3 > nodeVar2 ) ) && ( nodeVar15 > 0.0 ) ) ) {

		nodeVar16 = dot( nodeVar1, object.nodeUniform17 );
		nodeVar17 = ( ( vec3<f32>( ( 0.3599999999999999 / ( pow( max( ( 1.6400000000000001 - ( nodeVar16 * 1.6 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.84 / ( pow( max( ( 1.1600000000000001 - ( nodeVar16 * 0.8 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar16 * 0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * vec3<f32>( 0.8 ) ) + ( vec3<f32>( ( 0.96 / ( pow( max( ( 1.04 - ( nodeVar16 * -0.4 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.99 / ( pow( max( ( 1.01 - ( nodeVar16 * -0.2 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), ( 0.9975 / ( pow( max( ( 1.0025 - ( nodeVar16 * -0.1 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) ) * vec3<f32>( 0.2 ) ) );
		nodeVar18 = ( ( 1.0 - smoothstep( 0.2, 0.95, nodeVar16 ) ) * 0.7 );
		nodeVar19 = clamp( ( object.nodeUniform18 + ( ( 0.0 - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
		nodeVar20 = clamp( ( object.nodeUniform18 + ( ( 1.0 - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
		nodeVar21 = max( mix( 0.2, 0.095, nodeVar19 ), mix( 0.2, 0.095, nodeVar20 ) );
		nodeVar22 = min( mix( 0.0, 0.54, nodeVar19 ), mix( 0.0, 0.54, nodeVar20 ) );
		nodeVar23 = ( object.nodeUniform20 * 0.021111111111111112 );
		nodeVar24 = smoothstep( 0.4, 0.8, object.nodeUniform16 );
		let nodeConst2 = fract( ( fract( ( sin( dot( ( ( vec2<f32>( nodeVar0 ) * vec2<f32>( 4.0 ) ) + object.nodeUniform3 ), vec2<f32>( 12.9898, 78.233 ) ) ) * 43758.5453 ) ) + object.nodeUniform21 ) );
		nodeVar25 = ( nodeVar2 + ( nodeConst2 * 25.0 ) );
		nodeVar26 = 1;
		nodeVar27 = 0;
		nodeVar28 = 0.0;
		nodeVar29 = -1.0;
		nodeVar30 = -1.0;
		nodeVar31 = -1.0;
		nodeVar32 = 1.0;
		nodeVar33 = -250000.0;
		nodeVar34 = -1.0;
		nodeVar35 = -1;
		nodeVar36 = 0.0;
		nodeVar37 = 0.0;

		for ( var i : i32 = 0; i < 256; i ++ ) {


			if ( ( ( nodeVar25 >= nodeVar3 ) || ( nodeVar11 < 0.003 ) ) ) {

				break;
				

			}


			if ( ( nodeVar26 == 1 ) ) {


				if ( ( ( nodeVar25 >= nodeVar31 ) || ( nodeVar25 < nodeVar30 ) ) ) {

					nodeVar38 = ( ( ( ( ( nodeVar1.xz * vec2<f32>( nodeVar25 ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ) * vec2<f32>( 64.0 ) );
					nodeVar39 = textureLoad( nodeUniform24, vec2<i32>( ( object.nodeUniform25 * vec3<f32>( vec2<f32>( ( ( ( vec2<i32>( floor( nodeVar38 ) ) % vec2<i32>( i32( 64.0 ) ) ) + vec2<i32>( i32( 64.0 ) ) ) % vec2<i32>( i32( 64.0 ) ) ) ), 1.0 ) ).xy ), u32( 0u ) );
					nodeVar32 = nodeVar39.x;
					nodeVar40 = fract( nodeVar38 );
					nodeVar30 = nodeVar25;

					if ( ( nodeVar1.x >= 0.0 ) ) {

						nodeVar41 = ( 1.0 - nodeVar40.x );

					} else {

						nodeVar41 = nodeVar40.x;

					}


					if ( ( nodeVar1.z >= 0.0 ) ) {

						nodeVar42 = ( 1.0 - nodeVar40.y );

					} else {

						nodeVar42 = nodeVar40.y;

					}

					let nodeConst3 = ( vec2<f32>( nodeVar41, nodeVar42 ) / max( ( abs( nodeVar1.xz ) * vec2<f32>( 0.002232142857142857 ) ), vec2<f32>( 1e-7, 1e-7 ) ) );
					nodeVar31 = min( nodeVar3, ( nodeVar25 + max( min( nodeConst3.x, nodeConst3.y ), 0.05 ) ) );
					

				}

				let nodeConst4 = ( nodeVar15 + ( smoothstep( 20000.0, 65000.0, nodeVar31 ) * 0.12 ) );
				nodeVar43 = ( ( ( nodeVar32 + nodeConst4 ) - 1.0 ) + ( nodeConst4 * 0.9246 ) );
				let nodeConst5 = clamp( ( ( ( - nodeVar1.y ) * 6360000.0 ) / max( dot( nodeVar1.xz, nodeVar1.xz ), 0.000001 ) ), nodeVar25, nodeVar31 );

				if ( ( ( max( mix( ( ( smoothstep( 0.0, 0.15, nodeVar43 ) * ( ( smoothstep( 0.45, 0.95, nodeVar43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar43, nodeVar19 ), mix( ( ( smoothstep( 0.0, 0.15, nodeVar43 ) * ( ( smoothstep( 0.45, 0.95, nodeVar43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeVar43, nodeVar20 ) ) < ( ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeConst5 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeConst5 ) * nodeConst5 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ) - nodeVar21 ) ) || ( nodeVar32 <= ( ( ( 1.0 - smoothstep( 0.0, 0.13, max( ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar25 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar25 ) * nodeVar25 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ), ( ( ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar31 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar31 ) * nodeVar31 ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 ) ) ) ) * nodeVar22 ) - 0.1 ) ) ) ) {

					let nodeConst6 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
					nodeVar25 = ( nodeVar31 + ( ( max( 25.0, ( ( nodeVar31 * nodeConst6 ) * 1.5 ) ) * nodeConst2 ) + 0.05 ) );
					continue;
					

				}

				

			}

			let nodeConst6 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
			nodeVar44 = max( 25.0, ( ( nodeVar25 * nodeConst6 ) * 1.5 ) );
			nodeVar45 = vec3<f32>( ( nodeVar1.x * nodeVar25 ), ( object.nodeUniform8 + ( nodeVar1.y * nodeVar25 ) ), ( nodeVar1.z * nodeVar25 ) );
			nodeVar46 = ( nodeVar15 + ( smoothstep( 20000.0, 65000.0, nodeVar25 ) * 0.12 ) );
			let nodeConst7 = ( nodeVar25 * ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform26 ) );
			nodeVar47 = vec2<f32>( max( log2( max( ( nodeConst7 * 0.008928571428571428 ), 1.0 ) ), 0.0 ), max( log2( max( ( nodeConst7 * 0.07142857142857142 ), 1.0 ) ), 0.0 ) );
			nodeVar48 = ( ( ( nodeVar45.y + ( dot( nodeVar45.xz, nodeVar45.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
			nodeVar49 = 0.0;
			nodeVar50 = 0.0;
			nodeVar51 = 0.0;
			nodeVar52 = 0.0;
			nodeVar53 = 0.095;
			nodeVar54 = vec3<f32>( 0.0, 0.0, 0.0 );

			if ( ( ( ( nodeVar48 > -0.1 ) && ( nodeVar48 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

				nodeVar55 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeVar45.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
				nodeVar56 = nodeVar55.xy;
				nodeVar52 = clamp( ( object.nodeUniform18 + ( ( nodeVar56.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
				nodeVar53 = mix( 0.2, 0.095, nodeVar52 );
				nodeVar57 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar48 ) ) * mix( 0.0, 0.54, nodeVar52 ) );
				nodeVar51 = smoothstep( ( nodeVar57 - 0.1 ), nodeVar57, nodeVar56.x );
				let nodeConst8 = ( ( ( nodeVar56.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

				if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst8 ) * ( ( smoothstep( 0.45, 0.95, nodeConst8 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst8, nodeVar52 ) >= ( nodeVar48 - nodeVar53 ) ) && ( nodeVar51 > 0.0 ) ) ) {

					let nodeConst9 = ( ( nodeVar45.xz + object.nodeUniform22 ) + object.nodeUniform23 );
					let nodeConst10 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar48, 0.0 ) * 1750.0 ) ) );
					nodeVar54 = vec3<f32>( ( nodeConst9.x - nodeConst10.x ), ( ( nodeVar48 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst9.y - nodeConst10.y ) );
					nodeVar58 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar54 / vec3<f32>( 7168.0 ) ), nodeVar47.x );
					let nodeConst11 = ( ( ( nodeVar56.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar58.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
					nodeVar50 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst11 ) * ( ( smoothstep( 0.45, 0.95, nodeConst11 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst11, nodeVar52 );
					nodeVar49 = ( ( smoothstep( ( - nodeVar53 ), nodeVar53, ( nodeVar50 - nodeVar48 ) ) * smoothstep( ( - nodeVar53 ), nodeVar53, nodeVar48 ) ) * nodeVar51 );
					

				}

				

			}

			nodeVar59 = 0.0;

			if ( ( nodeVar49 > 0.0 ) ) {

				nodeVar60 = mix( mix( 0.6, 0.24, nodeVar52 ), mix( 1.0, 2.15, nodeVar52 ), clamp( ( nodeVar48 / max( nodeVar50, 0.001 ) ), 0.0, 1.0 ) );
				nodeVar59 = nodeVar49;

				if ( ( min( ( nodeVar50 - nodeVar48 ), nodeVar48 ) < ( ( ( nodeVar60 * nodeVar46 ) * 0.173 ) + nodeVar53 ) ) ) {

					nodeVar61 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar54 / vec3<f32>( 896.0 ) ), nodeVar47.y );
					nodeVar62 = ( ( dot( nodeVar61.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar60 ) * nodeVar46 );
					nodeVar59 = ( ( smoothstep( ( - nodeVar53 ), nodeVar53, ( ( nodeVar50 - nodeVar62 ) - nodeVar48 ) ) * smoothstep( ( - nodeVar53 ), nodeVar53, ( nodeVar48 - nodeVar62 ) ) ) * nodeVar51 );
					

				}

				

			}

			nodeVar63 = nodeVar59;

			if ( ( nodeVar26 == 1 ) ) {


				if ( ( nodeVar63 > 0.0 ) ) {

					nodeVar29 = nodeVar25;
					nodeVar25 = min( ( max( nodeVar2, ( nodeVar25 - ( nodeVar44 * 4.0 ) ) ) + nodeVar44 ), nodeVar29 );
					nodeVar26 = 0;
					nodeVar27 = 0;
					

				} else {

					nodeVar25 = ( nodeVar25 + ( nodeVar44 * 4.0 ) );
					

				}

				continue;
				

			}


			if ( ( nodeVar63 <= 0.0 ) ) {

				nodeVar33 = -250000.0;
				nodeVar27 = ( nodeVar27 + 1 );

				if ( ( nodeVar25 < nodeVar29 ) ) {

					nodeVar25 = min( ( nodeVar25 + nodeVar44 ), nodeVar29 );
					

				} else {


					if ( ( nodeVar27 >= 4 ) ) {

						nodeVar26 = 1;
						

					}


					if ( ( nodeVar26 == 1 ) ) {

						nodeVar64 = ( nodeVar44 * 4.0 );

					} else {

						nodeVar64 = nodeVar44;

					}

					nodeVar25 = ( nodeVar25 + nodeVar64 );
					

				}

				continue;
				

			}

			nodeVar27 = 0;
			nodeVar29 = -1.0;
			nodeVar65 = ( ( nodeVar63 * nodeVar23 ) * ( exp2(-max(nodeVar25 - 25000.0, 0.0) / 10000.0) * (1.0 - smoothstep(cloudLimit - 20000.0, cloudLimit, nodeVar25)) ) );
			nodeVar66 = min( mix( clamp( ( 0.5 / max( nodeVar65, 0.000001 ) ), ( nodeVar44 * 0.15 ), nodeVar44 ), ( nodeVar44 * 3.0 ), smoothstep( 1.0, 3.0, nodeVar28 ) ), ( nodeVar3 - nodeVar25 ) );
			nodeVar67 = clamp( nodeVar48, 0.0, 1.0 );
			nodeVar68 = exp( ( - ( nodeVar65 * nodeVar66 ) ) );
			nodeVar69 = ( ( 1.0 - nodeVar11 ) >= 0.5 );

			if ( nodeVar69 ) {

				nodeVar70 = 1;

			} else {

				nodeVar70 = 0;

			}


			if ( ( ( ( abs( ( nodeVar25 - nodeVar33 ) ) >= min( ( nodeVar44 * 3.0 ), 26.88 ) ) || ( abs( ( nodeVar63 - nodeVar34 ) ) > 0.08 ) ) || ( nodeVar70 != nodeVar35 ) ) ) {

				nodeVar71 = 0.0;

				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst12 = ( nodeVar45 + object.nodeUniform31.xyz );
					nodeVar72 = ( ( ( nodeConst12.y + ( dot( nodeConst12.xz, nodeConst12.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar73 = 0.0;
					nodeVar74 = 0.0;
					nodeVar75 = 0.0;
					nodeVar76 = 0.0;
					nodeVar77 = 0.095;
					nodeVar78 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar72 > -0.1 ) && ( nodeVar72 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar79 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst12.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar80 = nodeVar79.xy;
						nodeVar76 = clamp( ( object.nodeUniform18 + ( ( nodeVar80.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar77 = mix( 0.2, 0.095, nodeVar76 );
						nodeVar81 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar72 ) ) * mix( 0.0, 0.54, nodeVar76 ) );
						nodeVar75 = smoothstep( ( nodeVar81 - 0.1 ), nodeVar81, nodeVar80.x );
						let nodeConst13 = ( ( ( nodeVar80.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst13 ) * ( ( smoothstep( 0.45, 0.95, nodeConst13 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst13, nodeVar76 ) >= ( nodeVar72 - nodeVar77 ) ) && ( nodeVar75 > 0.0 ) ) ) {

							let nodeConst14 = ( ( nodeConst12.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst15 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar72, 0.0 ) * 1750.0 ) ) );
							nodeVar78 = vec3<f32>( ( nodeConst14.x - nodeConst15.x ), ( ( nodeVar72 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst14.y - nodeConst15.y ) );
							let nodeConst16 = max( nodeVar47, object.nodeUniform32 );
							nodeVar82 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar78 / vec3<f32>( 7168.0 ) ), nodeConst16.x );
							let nodeConst17 = ( ( ( nodeVar80.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar82.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar74 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst17 ) * ( ( smoothstep( 0.45, 0.95, nodeConst17 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst17, nodeVar76 );
							nodeVar73 = ( ( smoothstep( ( - nodeVar77 ), nodeVar77, ( nodeVar74 - nodeVar72 ) ) * smoothstep( ( - nodeVar77 ), nodeVar77, nodeVar72 ) ) * nodeVar75 );
							

						}

						

					}

					nodeVar83 = nodeVar73;

					if ( ( ! nodeVar69 ) ) {

						nodeVar84 = 0.0;

						if ( ( nodeVar73 > 0.0 ) ) {

							nodeVar85 = mix( mix( 0.6, 0.24, nodeVar76 ), mix( 1.0, 2.15, nodeVar76 ), clamp( ( nodeVar72 / max( nodeVar74, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar84 = nodeVar73;

							if ( ( min( ( nodeVar74 - nodeVar72 ), nodeVar72 ) < ( ( ( nodeVar85 * nodeVar46 ) * 0.173 ) + nodeVar77 ) ) ) {

								let nodeConst16 = max( nodeVar47, object.nodeUniform32 );
								nodeVar86 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar78 / vec3<f32>( 896.0 ) ), nodeConst16.y );
								nodeVar87 = ( ( dot( nodeVar86.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar85 ) * nodeVar46 );
								nodeVar84 = ( ( smoothstep( ( - nodeVar77 ), nodeVar77, ( ( nodeVar74 - nodeVar87 ) - nodeVar72 ) ) * smoothstep( ( - nodeVar77 ), nodeVar77, ( nodeVar72 - nodeVar87 ) ) ) * nodeVar75 );
								

							}

							

						}

						nodeVar83 = nodeVar84;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar83 * object.nodeUniform31.w ) * nodeVar23 ) );
					

				}


				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst18 = ( nodeVar45 + object.nodeUniform33.xyz );
					nodeVar88 = ( ( ( nodeConst18.y + ( dot( nodeConst18.xz, nodeConst18.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar89 = 0.0;
					nodeVar90 = 0.0;
					nodeVar91 = 0.0;
					nodeVar92 = 0.0;
					nodeVar93 = 0.095;
					nodeVar94 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar88 > -0.1 ) && ( nodeVar88 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar95 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst18.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar96 = nodeVar95.xy;
						nodeVar92 = clamp( ( object.nodeUniform18 + ( ( nodeVar96.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar93 = mix( 0.2, 0.095, nodeVar92 );
						nodeVar97 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar88 ) ) * mix( 0.0, 0.54, nodeVar92 ) );
						nodeVar91 = smoothstep( ( nodeVar97 - 0.1 ), nodeVar97, nodeVar96.x );
						let nodeConst19 = ( ( ( nodeVar96.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst19 ) * ( ( smoothstep( 0.45, 0.95, nodeConst19 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst19, nodeVar92 ) >= ( nodeVar88 - nodeVar93 ) ) && ( nodeVar91 > 0.0 ) ) ) {

							let nodeConst20 = ( ( nodeConst18.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst21 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar88, 0.0 ) * 1750.0 ) ) );
							nodeVar94 = vec3<f32>( ( nodeConst20.x - nodeConst21.x ), ( ( nodeVar88 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst20.y - nodeConst21.y ) );
							let nodeConst22 = max( nodeVar47, object.nodeUniform34 );
							nodeVar98 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar94 / vec3<f32>( 7168.0 ) ), nodeConst22.x );
							let nodeConst23 = ( ( ( nodeVar96.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar98.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar90 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst23 ) * ( ( smoothstep( 0.45, 0.95, nodeConst23 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst23, nodeVar92 );
							nodeVar89 = ( ( smoothstep( ( - nodeVar93 ), nodeVar93, ( nodeVar90 - nodeVar88 ) ) * smoothstep( ( - nodeVar93 ), nodeVar93, nodeVar88 ) ) * nodeVar91 );
							

						}

						

					}

					nodeVar99 = nodeVar89;

					if ( ( ! nodeVar69 ) ) {

						nodeVar100 = 0.0;

						if ( ( nodeVar89 > 0.0 ) ) {

							nodeVar101 = mix( mix( 0.6, 0.24, nodeVar92 ), mix( 1.0, 2.15, nodeVar92 ), clamp( ( nodeVar88 / max( nodeVar90, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar100 = nodeVar89;

							if ( ( min( ( nodeVar90 - nodeVar88 ), nodeVar88 ) < ( ( ( nodeVar101 * nodeVar46 ) * 0.173 ) + nodeVar93 ) ) ) {

								let nodeConst22 = max( nodeVar47, object.nodeUniform34 );
								nodeVar102 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar94 / vec3<f32>( 896.0 ) ), nodeConst22.y );
								nodeVar103 = ( ( dot( nodeVar102.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar101 ) * nodeVar46 );
								nodeVar100 = ( ( smoothstep( ( - nodeVar93 ), nodeVar93, ( ( nodeVar90 - nodeVar103 ) - nodeVar88 ) ) * smoothstep( ( - nodeVar93 ), nodeVar93, ( nodeVar88 - nodeVar103 ) ) ) * nodeVar91 );
								

							}

							

						}

						nodeVar99 = nodeVar100;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar99 * object.nodeUniform33.w ) * nodeVar23 ) );
					

				}


				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst24 = ( nodeVar45 + object.nodeUniform35.xyz );
					nodeVar104 = ( ( ( nodeConst24.y + ( dot( nodeConst24.xz, nodeConst24.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar105 = 0.0;
					nodeVar106 = 0.0;
					nodeVar107 = 0.0;
					nodeVar108 = 0.0;
					nodeVar109 = 0.095;
					nodeVar110 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar104 > -0.1 ) && ( nodeVar104 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar111 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst24.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar112 = nodeVar111.xy;
						nodeVar108 = clamp( ( object.nodeUniform18 + ( ( nodeVar112.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar109 = mix( 0.2, 0.095, nodeVar108 );
						nodeVar113 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar104 ) ) * mix( 0.0, 0.54, nodeVar108 ) );
						nodeVar107 = smoothstep( ( nodeVar113 - 0.1 ), nodeVar113, nodeVar112.x );
						let nodeConst25 = ( ( ( nodeVar112.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst25 ) * ( ( smoothstep( 0.45, 0.95, nodeConst25 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst25, nodeVar108 ) >= ( nodeVar104 - nodeVar109 ) ) && ( nodeVar107 > 0.0 ) ) ) {

							let nodeConst26 = ( ( nodeConst24.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst27 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar104, 0.0 ) * 1750.0 ) ) );
							nodeVar110 = vec3<f32>( ( nodeConst26.x - nodeConst27.x ), ( ( nodeVar104 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst26.y - nodeConst27.y ) );
							let nodeConst28 = max( nodeVar47, object.nodeUniform36 );
							nodeVar114 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar110 / vec3<f32>( 7168.0 ) ), nodeConst28.x );
							let nodeConst29 = ( ( ( nodeVar112.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar114.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar106 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst29 ) * ( ( smoothstep( 0.45, 0.95, nodeConst29 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst29, nodeVar108 );
							nodeVar105 = ( ( smoothstep( ( - nodeVar109 ), nodeVar109, ( nodeVar106 - nodeVar104 ) ) * smoothstep( ( - nodeVar109 ), nodeVar109, nodeVar104 ) ) * nodeVar107 );
							

						}

						

					}

					nodeVar115 = nodeVar105;

					if ( ( ! nodeVar69 ) ) {

						nodeVar116 = 0.0;

						if ( ( nodeVar105 > 0.0 ) ) {

							nodeVar117 = mix( mix( 0.6, 0.24, nodeVar108 ), mix( 1.0, 2.15, nodeVar108 ), clamp( ( nodeVar104 / max( nodeVar106, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar116 = nodeVar105;

							if ( ( min( ( nodeVar106 - nodeVar104 ), nodeVar104 ) < ( ( ( nodeVar117 * nodeVar46 ) * 0.173 ) + nodeVar109 ) ) ) {

								let nodeConst28 = max( nodeVar47, object.nodeUniform36 );
								nodeVar118 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar110 / vec3<f32>( 896.0 ) ), nodeConst28.y );
								nodeVar119 = ( ( dot( nodeVar118.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar117 ) * nodeVar46 );
								nodeVar116 = ( ( smoothstep( ( - nodeVar109 ), nodeVar109, ( ( nodeVar106 - nodeVar119 ) - nodeVar104 ) ) * smoothstep( ( - nodeVar109 ), nodeVar109, ( nodeVar104 - nodeVar119 ) ) ) * nodeVar107 );
								

							}

							

						}

						nodeVar115 = nodeVar116;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar115 * object.nodeUniform35.w ) * nodeVar23 ) );
					

				}


				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst30 = ( nodeVar45 + object.nodeUniform37.xyz );
					nodeVar120 = ( ( ( nodeConst30.y + ( dot( nodeConst30.xz, nodeConst30.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar121 = 0.0;
					nodeVar122 = 0.0;
					nodeVar123 = 0.0;
					nodeVar124 = 0.0;
					nodeVar125 = 0.095;
					nodeVar126 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar120 > -0.1 ) && ( nodeVar120 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar127 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst30.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar128 = nodeVar127.xy;
						nodeVar124 = clamp( ( object.nodeUniform18 + ( ( nodeVar128.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar125 = mix( 0.2, 0.095, nodeVar124 );
						nodeVar129 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar120 ) ) * mix( 0.0, 0.54, nodeVar124 ) );
						nodeVar123 = smoothstep( ( nodeVar129 - 0.1 ), nodeVar129, nodeVar128.x );
						let nodeConst31 = ( ( ( nodeVar128.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst31 ) * ( ( smoothstep( 0.45, 0.95, nodeConst31 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst31, nodeVar124 ) >= ( nodeVar120 - nodeVar125 ) ) && ( nodeVar123 > 0.0 ) ) ) {

							let nodeConst32 = ( ( nodeConst30.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst33 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar120, 0.0 ) * 1750.0 ) ) );
							nodeVar126 = vec3<f32>( ( nodeConst32.x - nodeConst33.x ), ( ( nodeVar120 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst32.y - nodeConst33.y ) );
							let nodeConst34 = max( nodeVar47, object.nodeUniform38 );
							nodeVar130 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar126 / vec3<f32>( 7168.0 ) ), nodeConst34.x );
							let nodeConst35 = ( ( ( nodeVar128.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar130.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar122 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst35 ) * ( ( smoothstep( 0.45, 0.95, nodeConst35 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst35, nodeVar124 );
							nodeVar121 = ( ( smoothstep( ( - nodeVar125 ), nodeVar125, ( nodeVar122 - nodeVar120 ) ) * smoothstep( ( - nodeVar125 ), nodeVar125, nodeVar120 ) ) * nodeVar123 );
							

						}

						

					}

					nodeVar131 = nodeVar121;

					if ( ( ! nodeVar69 ) ) {

						nodeVar132 = 0.0;

						if ( ( nodeVar121 > 0.0 ) ) {

							nodeVar133 = mix( mix( 0.6, 0.24, nodeVar124 ), mix( 1.0, 2.15, nodeVar124 ), clamp( ( nodeVar120 / max( nodeVar122, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar132 = nodeVar121;

							if ( ( min( ( nodeVar122 - nodeVar120 ), nodeVar120 ) < ( ( ( nodeVar133 * nodeVar46 ) * 0.173 ) + nodeVar125 ) ) ) {

								let nodeConst34 = max( nodeVar47, object.nodeUniform38 );
								nodeVar134 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar126 / vec3<f32>( 896.0 ) ), nodeConst34.y );
								nodeVar135 = ( ( dot( nodeVar134.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar133 ) * nodeVar46 );
								nodeVar132 = ( ( smoothstep( ( - nodeVar125 ), nodeVar125, ( ( nodeVar122 - nodeVar135 ) - nodeVar120 ) ) * smoothstep( ( - nodeVar125 ), nodeVar125, ( nodeVar120 - nodeVar135 ) ) ) * nodeVar123 );
								

							}

							

						}

						nodeVar131 = nodeVar132;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar131 * object.nodeUniform37.w ) * nodeVar23 ) );
					

				}


				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst36 = ( nodeVar45 + object.nodeUniform39.xyz );
					nodeVar136 = ( ( ( nodeConst36.y + ( dot( nodeConst36.xz, nodeConst36.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar137 = 0.0;
					nodeVar138 = 0.0;
					nodeVar139 = 0.0;
					nodeVar140 = 0.0;
					nodeVar141 = 0.095;
					nodeVar142 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar136 > -0.1 ) && ( nodeVar136 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar143 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst36.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar144 = nodeVar143.xy;
						nodeVar140 = clamp( ( object.nodeUniform18 + ( ( nodeVar144.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar141 = mix( 0.2, 0.095, nodeVar140 );
						nodeVar145 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar136 ) ) * mix( 0.0, 0.54, nodeVar140 ) );
						nodeVar139 = smoothstep( ( nodeVar145 - 0.1 ), nodeVar145, nodeVar144.x );
						let nodeConst37 = ( ( ( nodeVar144.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst37 ) * ( ( smoothstep( 0.45, 0.95, nodeConst37 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst37, nodeVar140 ) >= ( nodeVar136 - nodeVar141 ) ) && ( nodeVar139 > 0.0 ) ) ) {

							let nodeConst38 = ( ( nodeConst36.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst39 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar136, 0.0 ) * 1750.0 ) ) );
							nodeVar142 = vec3<f32>( ( nodeConst38.x - nodeConst39.x ), ( ( nodeVar136 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst38.y - nodeConst39.y ) );
							let nodeConst40 = max( nodeVar47, object.nodeUniform40 );
							nodeVar146 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar142 / vec3<f32>( 7168.0 ) ), nodeConst40.x );
							let nodeConst41 = ( ( ( nodeVar144.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar146.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar138 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst41 ) * ( ( smoothstep( 0.45, 0.95, nodeConst41 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst41, nodeVar140 );
							nodeVar137 = ( ( smoothstep( ( - nodeVar141 ), nodeVar141, ( nodeVar138 - nodeVar136 ) ) * smoothstep( ( - nodeVar141 ), nodeVar141, nodeVar136 ) ) * nodeVar139 );
							

						}

						

					}

					nodeVar147 = nodeVar137;

					if ( ( ! nodeVar69 ) ) {

						nodeVar148 = 0.0;

						if ( ( nodeVar137 > 0.0 ) ) {

							nodeVar149 = mix( mix( 0.6, 0.24, nodeVar140 ), mix( 1.0, 2.15, nodeVar140 ), clamp( ( nodeVar136 / max( nodeVar138, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar148 = nodeVar137;

							if ( ( min( ( nodeVar138 - nodeVar136 ), nodeVar136 ) < ( ( ( nodeVar149 * nodeVar46 ) * 0.173 ) + nodeVar141 ) ) ) {

								let nodeConst40 = max( nodeVar47, object.nodeUniform40 );
								nodeVar150 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar142 / vec3<f32>( 896.0 ) ), nodeConst40.y );
								nodeVar151 = ( ( dot( nodeVar150.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar149 ) * nodeVar46 );
								nodeVar148 = ( ( smoothstep( ( - nodeVar141 ), nodeVar141, ( ( nodeVar138 - nodeVar151 ) - nodeVar136 ) ) * smoothstep( ( - nodeVar141 ), nodeVar141, ( nodeVar136 - nodeVar151 ) ) ) * nodeVar139 );
								

							}

							

						}

						nodeVar147 = nodeVar148;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar147 * object.nodeUniform39.w ) * nodeVar23 ) );
					

				}


				if ( ( nodeVar71 < 32.0 ) ) {

					let nodeConst42 = ( nodeVar45 + object.nodeUniform41.xyz );
					nodeVar152 = ( ( ( nodeConst42.y + ( dot( nodeConst42.xz, nodeConst42.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
					nodeVar153 = 0.0;
					nodeVar154 = 0.0;
					nodeVar155 = 0.0;
					nodeVar156 = 0.0;
					nodeVar157 = 0.095;
					nodeVar158 = vec3<f32>( 0.0, 0.0, 0.0 );

					if ( ( ( ( nodeVar152 > -0.1 ) && ( nodeVar152 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

						nodeVar159 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst42.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
						nodeVar160 = nodeVar159.xy;
						nodeVar156 = clamp( ( object.nodeUniform18 + ( ( nodeVar160.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
						nodeVar157 = mix( 0.2, 0.095, nodeVar156 );
						nodeVar161 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar152 ) ) * mix( 0.0, 0.54, nodeVar156 ) );
						nodeVar155 = smoothstep( ( nodeVar161 - 0.1 ), nodeVar161, nodeVar160.x );
						let nodeConst43 = ( ( ( nodeVar160.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

						if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst43 ) * ( ( smoothstep( 0.45, 0.95, nodeConst43 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst43, nodeVar156 ) >= ( nodeVar152 - nodeVar157 ) ) && ( nodeVar155 > 0.0 ) ) ) {

							let nodeConst44 = ( ( nodeConst42.xz + object.nodeUniform22 ) + object.nodeUniform23 );
							let nodeConst45 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar152, 0.0 ) * 1750.0 ) ) );
							nodeVar158 = vec3<f32>( ( nodeConst44.x - nodeConst45.x ), ( ( nodeVar152 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst44.y - nodeConst45.y ) );
							let nodeConst46 = max( nodeVar47, object.nodeUniform42 );
							nodeVar162 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar158 / vec3<f32>( 7168.0 ) ), nodeConst46.x );
							let nodeConst47 = ( ( ( nodeVar160.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar162.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
							nodeVar154 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst47 ) * ( ( smoothstep( 0.45, 0.95, nodeConst47 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst47, nodeVar156 );
							nodeVar153 = ( ( smoothstep( ( - nodeVar157 ), nodeVar157, ( nodeVar154 - nodeVar152 ) ) * smoothstep( ( - nodeVar157 ), nodeVar157, nodeVar152 ) ) * nodeVar155 );
							

						}

						

					}

					nodeVar163 = nodeVar153;

					if ( ( ! nodeVar69 ) ) {

						nodeVar164 = 0.0;

						if ( ( nodeVar153 > 0.0 ) ) {

							nodeVar165 = mix( mix( 0.6, 0.24, nodeVar156 ), mix( 1.0, 2.15, nodeVar156 ), clamp( ( nodeVar152 / max( nodeVar154, 0.001 ) ), 0.0, 1.0 ) );
							nodeVar164 = nodeVar153;

							if ( ( min( ( nodeVar154 - nodeVar152 ), nodeVar152 ) < ( ( ( nodeVar165 * nodeVar46 ) * 0.173 ) + nodeVar157 ) ) ) {

								let nodeConst46 = max( nodeVar47, object.nodeUniform42 );
								nodeVar166 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar158 / vec3<f32>( 896.0 ) ), nodeConst46.y );
								nodeVar167 = ( ( dot( nodeVar166.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar165 ) * nodeVar46 );
								nodeVar164 = ( ( smoothstep( ( - nodeVar157 ), nodeVar157, ( ( nodeVar154 - nodeVar167 ) - nodeVar152 ) ) * smoothstep( ( - nodeVar157 ), nodeVar157, ( nodeVar152 - nodeVar167 ) ) ) * nodeVar155 );
								

							}

							

						}

						nodeVar163 = nodeVar164;
						

					}

					nodeVar71 = ( nodeVar71 + ( ( nodeVar163 * object.nodeUniform41.w ) * nodeVar23 ) );
					

				}

				nodeVar36 = nodeVar71;
				nodeVar168 = 0.0;
				let nodeConst48 = ( nodeVar45 + vec3<f32>( 0.0, 125.0, 0.0 ) );
				nodeVar169 = ( ( ( nodeConst48.y + ( dot( nodeConst48.xz, nodeConst48.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
				nodeVar170 = 0.0;
				nodeVar171 = 0.0;
				nodeVar172 = 0.0;
				nodeVar173 = 0.0;
				nodeVar174 = 0.095;
				nodeVar175 = vec3<f32>( 0.0, 0.0, 0.0 );

				if ( ( ( ( nodeVar169 > -0.1 ) && ( nodeVar169 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

					nodeVar176 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst48.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
					nodeVar177 = nodeVar176.xy;
					nodeVar173 = clamp( ( object.nodeUniform18 + ( ( nodeVar177.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
					nodeVar174 = mix( 0.2, 0.095, nodeVar173 );
					nodeVar178 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar169 ) ) * mix( 0.0, 0.54, nodeVar173 ) );
					nodeVar172 = smoothstep( ( nodeVar178 - 0.1 ), nodeVar178, nodeVar177.x );
					let nodeConst49 = ( ( ( nodeVar177.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

					if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst49 ) * ( ( smoothstep( 0.45, 0.95, nodeConst49 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst49, nodeVar173 ) >= ( nodeVar169 - nodeVar174 ) ) && ( nodeVar172 > 0.0 ) ) ) {

						let nodeConst50 = ( ( nodeConst48.xz + object.nodeUniform22 ) + object.nodeUniform23 );
						let nodeConst51 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar169, 0.0 ) * 1750.0 ) ) );
						nodeVar175 = vec3<f32>( ( nodeConst50.x - nodeConst51.x ), ( ( nodeVar169 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst50.y - nodeConst51.y ) );
						nodeVar179 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar175 / vec3<f32>( 7168.0 ) ), ( nodeVar47 + vec2<f32>( 1.0 ) ).x );
						let nodeConst52 = ( ( ( nodeVar177.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar179.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
						nodeVar171 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst52 ) * ( ( smoothstep( 0.45, 0.95, nodeConst52 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst52, nodeVar173 );
						nodeVar170 = ( ( smoothstep( ( - nodeVar174 ), nodeVar174, ( nodeVar171 - nodeVar169 ) ) * smoothstep( ( - nodeVar174 ), nodeVar174, nodeVar169 ) ) * nodeVar172 );
						

					}

					

				}

				nodeVar168 = ( nodeVar168 + ( nodeVar170 * 250.0 ) );
				let nodeConst53 = ( nodeVar45 + vec3<f32>( 0.0, 600.0, 0.0 ) );
				nodeVar180 = ( ( ( nodeConst53.y + ( dot( nodeConst53.xz, nodeConst53.xz ) / 12720000.0 ) ) - object.nodeUniform9 ) / object.nodeUniform10 );
				nodeVar181 = 0.0;
				nodeVar182 = 0.0;
				nodeVar183 = 0.0;
				nodeVar184 = 0.0;
				nodeVar185 = 0.095;
				nodeVar186 = vec3<f32>( 0.0, 0.0, 0.0 );

				if ( ( ( ( nodeVar180 > -0.1 ) && ( nodeVar180 < 1.3 ) ) && ( nodeVar46 > 0.0 ) ) ) {

					nodeVar187 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeConst53.xz + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
					nodeVar188 = nodeVar187.xy;
					nodeVar184 = clamp( ( object.nodeUniform18 + ( ( nodeVar188.y - 0.5 ) * object.nodeUniform19 ) ), 0.0, 1.0 );
					nodeVar185 = mix( 0.2, 0.095, nodeVar184 );
					nodeVar189 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar180 ) ) * mix( 0.0, 0.54, nodeVar184 ) );
					nodeVar183 = smoothstep( ( nodeVar189 - 0.1 ), nodeVar189, nodeVar188.x );
					let nodeConst54 = ( ( ( nodeVar188.x + nodeVar46 ) - 1.0 ) + ( nodeVar46 * 0.9246 ) );

					if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst54 ) * ( ( smoothstep( 0.45, 0.95, nodeConst54 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst54, nodeVar184 ) >= ( nodeVar180 - nodeVar185 ) ) && ( nodeVar183 > 0.0 ) ) ) {

						let nodeConst55 = ( ( nodeConst53.xz + object.nodeUniform22 ) + object.nodeUniform23 );
						let nodeConst56 = ( object.nodeUniform28 * vec2<f32>( ( max( nodeVar180, 0.0 ) * 1750.0 ) ) );
						nodeVar186 = vec3<f32>( ( nodeConst55.x - nodeConst56.x ), ( ( nodeVar180 * object.nodeUniform10 ) - object.nodeUniform29 ), ( nodeConst55.y - nodeConst56.y ) );
						nodeVar190 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, ( nodeVar186 / vec3<f32>( 7168.0 ) ), ( nodeVar47 + vec2<f32>( 1.0 ) ).x );
						let nodeConst57 = ( ( ( nodeVar188.x + nodeVar46 ) - 1.0 ) + ( ( dot( nodeVar190.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar46 ) );
						nodeVar182 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst57 ) * ( ( smoothstep( 0.45, 0.95, nodeConst57 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst57, nodeVar184 );
						nodeVar181 = ( ( smoothstep( ( - nodeVar185 ), nodeVar185, ( nodeVar182 - nodeVar180 ) ) * smoothstep( ( - nodeVar185 ), nodeVar185, nodeVar180 ) ) * nodeVar183 );
						

					}

					

				}

				nodeVar168 = ( nodeVar168 + ( nodeVar181 * 700.0 ) );
				nodeVar37 = ( nodeVar168 * nodeVar23 );
				nodeVar33 = nodeVar25;
				nodeVar34 = nodeVar63;

				if ( nodeVar69 ) {

					nodeVar191 = 1;

				} else {

					nodeVar191 = 0;

				}

				nodeVar35 = nodeVar191;
				

			}

			let nodeConst58 = ( nodeVar65 * 25.0 );
			nodeVar192 = exp( ( ( nodeVar36 + nodeConst58 ) * -0.25 ) );
			nodeVar193 = ( nodeVar192 * nodeVar192 );
			nodeVar194 = ( nodeVar11 * ( 1.0 - nodeVar68 ) );
			nodeVar6 = ( nodeVar6 + ( ( ( nodeVar194 * dot( vec3<f32>( ( nodeVar193 * nodeVar193 ), ( nodeVar193 * 0.5 ), ( nodeVar192 * 0.25 ) ), nodeVar17 ) ) * mix( 1.0, ( 1.0 - exp( ( nodeVar63 * -2.0 ) ) ), nodeVar18 ) ) * mix( 1.0, mix( 0.15, 1.0, smoothstep( 0.0, 0.13, nodeVar67 ) ), 0.88 ) ) );
			nodeVar195 = ( ( ( 0.8 / ( ( ( nodeVar37 + nodeConst58 ) * 0.35 ) + 1.0 ) ) + 0.2 ) * nodeVar194 );
			nodeVar196 = sqrt( nodeVar67 );
			nodeVar7 = ( nodeVar7 + ( nodeVar195 * ( ( nodeVar196 * 0.55 ) + 0.44999999999999996 ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar195 * ( ( 1.0 - nodeVar196 ) * 0.55 ) ) );
			nodeVar9 = ( nodeVar9 + ( nodeVar194 * ( 1.0 - nodeVar67 ) ) );
			nodeVar10 = ( nodeVar10 + ( ( ( ( nodeVar194 * ( 1.0 - nodeVar192 ) ) * ( 1.0 / ( ( ( ( max( ( ( min( nodeVar50, 1.0 ) - ( ( nodeVar46 * mix( 1.0, 2.15, nodeVar52 ) ) * 0.08287866586423415 ) ) - nodeVar48 ), 0.0 ) * object.nodeUniform10 ) * nodeVar23 ) * 0.14999999999999997 ) + 1.0 ) ) ) * mix( ( mix( 1.0, 0.3, nodeVar52 ) * mix( 1.0, object.nodeUniform43, nodeVar52 ) ), 1.0, nodeVar24 ) ) * object.nodeUniform44 ) );

			if ( ( object.nodeUniform45 > 0.5 ) ) {

				nodeVar197 = vec3<f32>( ( nodeVar45.x + object.nodeUniform22.x ), nodeVar45.y, ( nodeVar45.z + object.nodeUniform22.y ) );
				let nodeConst59 = length( ( nodeVar197 - object.nodeUniform47.xyz ) );
				let nodeConst60 = ( object.nodeUniform47.w * 0.2 );
				let nodeConst61 = length( ( nodeVar197 - object.nodeUniform49.xyz ) );
				let nodeConst62 = ( object.nodeUniform49.w * 0.2 );
				let nodeConst63 = length( ( nodeVar197 - object.nodeUniform51.xyz ) );
				let nodeConst64 = ( object.nodeUniform51.w * 0.2 );
				let nodeConst65 = length( ( nodeVar197 - object.nodeUniform53.xyz ) );
				let nodeConst66 = ( object.nodeUniform53.w * 0.2 );
				nodeVar5 = ( nodeVar5 + ( ( ( ( ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( object.nodeUniform46 * vec3<f32>( ( exp( ( - ( nodeConst59 / object.nodeUniform47.w ) ) ) / ( ( ( nodeConst59 * nodeConst59 ) / ( nodeConst60 * nodeConst60 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform48 * vec3<f32>( ( exp( ( - ( nodeConst61 / object.nodeUniform49.w ) ) ) / ( ( ( nodeConst61 * nodeConst61 ) / ( nodeConst62 * nodeConst62 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform50 * vec3<f32>( ( exp( ( - ( nodeConst63 / object.nodeUniform51.w ) ) ) / ( ( ( nodeConst63 * nodeConst63 ) / ( nodeConst64 * nodeConst64 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform52 * vec3<f32>( ( exp( ( - ( nodeConst65 / object.nodeUniform53.w ) ) ) / ( ( ( nodeConst65 * nodeConst65 ) / ( nodeConst66 * nodeConst66 ) ) + 1.0 ) ) ) ) ) * vec3<f32>( nodeVar194 ) ) );
				

			}

			nodeVar12 = ( nodeVar12 + ( nodeVar194 * nodeVar25 ) );
			nodeVar11 = ( nodeVar11 * nodeVar68 );
			nodeVar28 = ( nodeVar28 + ( nodeVar65 * nodeVar66 ) );
			nodeVar25 = ( nodeVar25 + nodeVar66 );

		}

		

	}

	nodeVar198 = ( 1.0 - nodeVar11 );

	if ( ( nodeVar198 > 0.0 ) ) {

		nodeVar199 = ( ( max( nodeVar1.y, 0.0 ) * 0.8571428571428571 ) + 0.42857142857142855 );
		nodeVar4 = ( ( ( object.nodeUniform54 * vec3<f32>( ( nodeVar6 * object.nodeUniform55 ) ) ) + ( ( ( ( ( cloudColumnTopRead.value[ 1u ].xyz + object.nodeUniform57 ) * vec3<f32>( nodeVar7 ) ) + ( ( cloudColumnTopRead.value[ 3u ].xyz + object.nodeUniform57 ) * vec3<f32>( nodeVar8 ) ) ) + ( ( ( cloudColumnTopRead.value[ 0u ].xyz + cloudColumnTopRead.value[ 1u ].xyz ) * vec3<f32>( 0.0091, 0.0152, 0.0185 ) ) * vec3<f32>( nodeVar9 ) ) ) * vec3<f32>( ( object.nodeUniform58 * 1.393 ) ) ) ) + ( cloudColumnTopRead.value[ 0u ].xyz * vec3<f32>( ( nodeVar10 * ( nodeVar199 + ( ( 1.0 - nodeVar199 ) * object.nodeUniform59 ) ) ) ) ) );
		

	}


	if ( ( nodeVar198 > 0.0001 ) ) {

		nodeVar200 = ( nodeVar12 / max( nodeVar198, 0.0001 ) );

	} else {

		nodeVar200 = ( nodeVar2 + 4000.0 );

	}

	nodeVar201 = nodeVar200;
	nodeVar202 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar203 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar204 = 1.0;
	nodeVar205 = min( cloudLayerDistance( object.nodeUniform8, nodeVar1.y, object.nodeUniform9 ), 42000.0 );

	if ( ( ( ( nodeVar205 > 1400.0 ) && ( nodeVar1.y > 0.0 ) ) && ( max( object.nodeUniform60, max( object.nodeUniform61, ( ( object.nodeUniform16 - 0.5 ) * object.nodeUniform62 ) ) ) > 0.0 ) ) ) {

		nodeVar206 = dot( nodeVar1, object.nodeUniform17 );
		nodeVar207 = ( object.nodeUniform54 * vec3<f32>( object.nodeUniform55 ) );
		nodeVar208 = ( ( object.nodeUniform17.y > 0.01 ) && ( max( nodeVar207.x, max( nodeVar207.y, nodeVar207.z ) ) > 0.00001 ) );
		nodeVar209 = ( acos( clamp( ( - nodeVar206 ), -1.0, 1.0 ) ) * 0.8952465548919113 );
		nodeVar210 = textureSampleLevel( nodeUniform63, nodeUniform63_sampler, vec2<f32>( min( nodeVar209, 1.0 ), 0.5 ), 0.0 );

		if ( ( nodeVar209 < 1.0 ) ) {

			nodeVar211 = object.nodeUniform64;

		} else {

			nodeVar211 = 0.0;

		}

		nodeVar212 = ( ( ( ( ( nodeVar210.xyz * vec3<f32>( ( ( smoothstep( 0.71875, 0.75, nodeVar209 ) * 0.8 ) + 1.0 ) ) ) * vec3<f32>( nodeVar211 ) ) * vec3<f32>( 1.0 ) ) + vec3<f32>( ( ( min( ( ( 0.4375 / ( pow( max( ( 1.5625 - ( nodeVar206 * 1.5 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 12.566370614359172 ), 8.0 ) * 0.85 ) + 0.15 ) ) ) * vec3<f32>( 0.07957747154594767 ) );
		nodeVar213 = atmoMuTexel( vec3<f32>( 0.0, 1.0, 0.0 ).y, object.nodeUniform65, 512.0 );
		nodeVar214 = atmoBsplineTaps( nodeVar213.x );
		nodeVar215 = ( clamp( nodeVar214.x, nodeVar213.y, nodeVar213.z ) / 512.0 );
		nodeVar216 = ( clamp( nodeVar214.y, nodeVar213.y, nodeVar213.z ) / 512.0 );
		let nodeConst67 = vec2<f32>( nodeVar216, 0.25 );
		nodeVar217 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst67, 0.0 );
		let nodeConst68 = vec2<f32>( nodeVar215, 0.25 );
		nodeVar218 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst68, 0.0 );
		nodeVar219 = mix( nodeVar217, nodeVar218, nodeVar214.z );
		let nodeConst69 = vec2<f32>( nodeVar216, 0.25 );
		nodeVar220 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst69, 0.0 ).xy;
		let nodeConst70 = vec2<f32>( nodeVar215, 0.25 );
		nodeVar221 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst70, 0.0 ).xy;
		nodeVar222 = mix( nodeVar220, nodeVar221, nodeVar214.z );
		nodeVar223 = dot( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform68 );
		nodeVar224 = atmoMuTexel( vec3<f32>( 0.0, 1.0, 0.0 ).y, object.nodeUniform65, 512.0 );
		nodeVar225 = atmoBsplineTaps( nodeVar224.x );
		nodeVar226 = ( clamp( nodeVar225.x, nodeVar224.y, nodeVar224.z ) / 512.0 );
		nodeVar227 = ( clamp( nodeVar225.y, nodeVar224.y, nodeVar224.z ) / 512.0 );
		let nodeConst71 = vec2<f32>( nodeVar227, 0.75 );
		nodeVar228 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst71, 0.0 );
		let nodeConst72 = vec2<f32>( nodeVar226, 0.75 );
		nodeVar229 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst72, 0.0 );
		nodeVar230 = mix( nodeVar228, nodeVar229, nodeVar225.z );
		let nodeConst73 = vec2<f32>( nodeVar227, 0.75 );
		nodeVar231 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst73, 0.0 ).xy;
		let nodeConst74 = vec2<f32>( nodeVar226, 0.75 );
		nodeVar232 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst74, 0.0 ).xy;
		nodeVar233 = mix( nodeVar231, nodeVar232, nodeVar225.z );
		nodeVar234 = dot( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform69 );
		nodeVar235 = ( ( ( ( ( ( nodeVar219.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar223, object.nodeUniform70 ) ) ) + ( vec3<f32>( nodeVar219.w, nodeVar222.x, nodeVar222.y ) * vec3<f32>( atmoCornetteShanks( nodeVar223, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar230.xyz * vec3<f32>( object.nodeUniform75 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar234, object.nodeUniform70 ) ) ) + ( ( vec3<f32>( nodeVar230.w, nodeVar233.x, nodeVar233.y ) * vec3<f32>( object.nodeUniform76 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar234, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( vec3<f32>( 0.0, 1.0, 0.0 ), object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 );
		nodeVar236 = ( cloudColumnTopRead.value[ 3u ].xyz + object.nodeUniform57 );

		if ( ( object.nodeUniform16 < 0.32 ) ) {

			nodeVar237 = ( object.nodeUniform16 * 1.53125 );

		} else {


			if ( ( object.nodeUniform16 < 0.8 ) ) {

				nodeVar238 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

			} else {

				nodeVar238 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

			}

			nodeVar237 = nodeVar238;

		}

		nodeVar239 = smoothstep( 0.7, 0.95, nodeVar237 );
		nodeVar240 = mix( 1.0, 0.3, nodeVar239 );
		nodeVar241 = ( ( mix( nodeVar235, nodeVar236, 0.55 ) * vec3<f32>( 0.34825 ) ) * vec3<f32>( nodeVar240 ) );
		let nodeConst75 = normalize( vec3<f32>( ( nodeVar1.x + 0.00001 ), 0.03, nodeVar1.z ) );
		nodeVar242 = atmoMuTexel( nodeConst75.y, object.nodeUniform65, 512.0 );
		nodeVar243 = atmoBsplineTaps( nodeVar242.x );
		nodeVar244 = ( clamp( nodeVar243.x, nodeVar242.y, nodeVar242.z ) / 512.0 );
		nodeVar245 = ( clamp( nodeVar243.y, nodeVar242.y, nodeVar242.z ) / 512.0 );
		let nodeConst76 = vec2<f32>( nodeVar245, 0.25 );
		nodeVar246 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst76, 0.0 );
		let nodeConst77 = vec2<f32>( nodeVar244, 0.25 );
		nodeVar247 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst77, 0.0 );
		nodeVar248 = mix( nodeVar246, nodeVar247, nodeVar243.z );
		let nodeConst78 = vec2<f32>( nodeVar245, 0.25 );
		nodeVar249 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst78, 0.0 ).xy;
		let nodeConst79 = vec2<f32>( nodeVar244, 0.25 );
		nodeVar250 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst79, 0.0 ).xy;
		nodeVar251 = mix( nodeVar249, nodeVar250, nodeVar243.z );
		nodeVar252 = dot( nodeConst75, object.nodeUniform68 );
		nodeVar253 = atmoMuTexel( nodeConst75.y, object.nodeUniform65, 512.0 );
		nodeVar254 = atmoBsplineTaps( nodeVar253.x );
		nodeVar255 = ( clamp( nodeVar254.x, nodeVar253.y, nodeVar253.z ) / 512.0 );
		nodeVar256 = ( clamp( nodeVar254.y, nodeVar253.y, nodeVar253.z ) / 512.0 );
		let nodeConst80 = vec2<f32>( nodeVar256, 0.75 );
		nodeVar257 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst80, 0.0 );
		let nodeConst81 = vec2<f32>( nodeVar255, 0.75 );
		nodeVar258 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst81, 0.0 );
		nodeVar259 = mix( nodeVar257, nodeVar258, nodeVar254.z );
		let nodeConst82 = vec2<f32>( nodeVar256, 0.75 );
		nodeVar260 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst82, 0.0 ).xy;
		let nodeConst83 = vec2<f32>( nodeVar255, 0.75 );
		nodeVar261 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst83, 0.0 ).xy;
		nodeVar262 = mix( nodeVar260, nodeVar261, nodeVar254.z );
		nodeVar263 = dot( nodeConst75, object.nodeUniform69 );
		nodeVar264 = ( ( ( ( ( ( ( nodeVar248.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar252, object.nodeUniform70 ) ) ) + ( vec3<f32>( nodeVar248.w, nodeVar251.x, nodeVar251.y ) * vec3<f32>( atmoCornetteShanks( nodeVar252, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst75, object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar259.xyz * vec3<f32>( object.nodeUniform75 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar263, object.nodeUniform70 ) ) ) + ( ( vec3<f32>( nodeVar259.w, nodeVar262.x, nodeVar262.y ) * vec3<f32>( object.nodeUniform76 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar263, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst75, object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 ) * vec3<f32>( nodeVar240 ) );
		nodeVar265 = atmoMuTexel( nodeVar1.y, object.nodeUniform65, 512.0 );
		nodeVar266 = atmoBsplineTaps( nodeVar265.x );
		nodeVar267 = ( clamp( nodeVar266.x, nodeVar265.y, nodeVar265.z ) / 512.0 );
		nodeVar268 = ( clamp( nodeVar266.y, nodeVar265.y, nodeVar265.z ) / 512.0 );
		let nodeConst84 = vec2<f32>( nodeVar268, 0.25 );
		nodeVar269 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst84, 0.0 );
		let nodeConst85 = vec2<f32>( nodeVar267, 0.25 );
		nodeVar270 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst85, 0.0 );
		nodeVar271 = mix( nodeVar269, nodeVar270, nodeVar266.z );
		let nodeConst86 = vec2<f32>( nodeVar268, 0.25 );
		nodeVar272 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst86, 0.0 ).xy;
		let nodeConst87 = vec2<f32>( nodeVar267, 0.25 );
		nodeVar273 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst87, 0.0 ).xy;
		nodeVar274 = mix( nodeVar272, nodeVar273, nodeVar266.z );
		nodeVar275 = dot( nodeVar1, object.nodeUniform68 );
		nodeVar276 = atmoMuTexel( nodeVar1.y, object.nodeUniform65, 512.0 );
		nodeVar277 = atmoBsplineTaps( nodeVar276.x );
		nodeVar278 = ( clamp( nodeVar277.x, nodeVar276.y, nodeVar276.z ) / 512.0 );
		nodeVar279 = ( clamp( nodeVar277.y, nodeVar276.y, nodeVar276.z ) / 512.0 );
		let nodeConst88 = vec2<f32>( nodeVar279, 0.75 );
		nodeVar280 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst88, 0.0 );
		let nodeConst89 = vec2<f32>( nodeVar278, 0.75 );
		nodeVar281 = textureSampleLevel( nodeUniform66, nodeUniform66_sampler, nodeConst89, 0.0 );
		nodeVar282 = mix( nodeVar280, nodeVar281, nodeVar277.z );
		let nodeConst90 = vec2<f32>( nodeVar279, 0.75 );
		nodeVar283 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst90, 0.0 ).xy;
		let nodeConst91 = vec2<f32>( nodeVar278, 0.75 );
		nodeVar284 = textureSampleLevel( nodeUniform67, nodeUniform67_sampler, nodeConst91, 0.0 ).xy;
		nodeVar285 = mix( nodeVar283, nodeVar284, nodeVar277.z );
		nodeVar286 = dot( nodeVar1, object.nodeUniform69 );
		nodeVar287 = mix( ( ( ( ( ( ( nodeVar271.xyz * vec3<f32>( atmoSkyRayleighPhase( nodeVar275, object.nodeUniform70 ) ) ) + ( vec3<f32>( nodeVar271.w, nodeVar274.x, nodeVar274.y ) * vec3<f32>( atmoCornetteShanks( nodeVar275, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar1, object.nodeUniform68, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform74 ) + ( ( ( ( ( nodeVar282.xyz * vec3<f32>( object.nodeUniform75 ) ) * vec3<f32>( atmoSkyRayleighPhase( nodeVar286, object.nodeUniform70 ) ) ) + ( ( vec3<f32>( nodeVar282.w, nodeVar285.x, nodeVar285.y ) * vec3<f32>( object.nodeUniform76 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar286, object.nodeUniform71 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar1, object.nodeUniform69, object.nodeUniform72, ( object.nodeUniform73 * 0.017453292519943295 ) ) ) ) * object.nodeUniform77 ) ) + object.nodeUniform57 ), nodeVar241, nodeVar239 );
		nodeVar288 = ( -0.000033333333333333335 / ( ( nodeVar239 * 5.0 ) + 1.0 ) );
		nodeVar289 = ( nodeVar205 - 700.0 );
		nodeVar290 = ( object.nodeUniform28 * vec2<f32>( object.nodeUniform78 ) );
		nodeVar291 = ( object.nodeUniform29 * 3.2 );
		nodeVar292 = max( object.nodeUniform17.y, 0.03 );

		for ( var i : i32 = 0; i < 16; i ++ ) {


			if ( ( nodeVar204 < 0.01 ) ) {

				break;
				

			}

			nodeVar293 = ( ( pow( ( f32( i ) / 16.0 ), 1.8 ) * nodeVar289 ) + 700.0 );
			nodeVar294 = ( ( ( pow( ( ( f32( i ) + 1.0 ) / 16.0 ), 1.8 ) * nodeVar289 ) + 700.0 ) - nodeVar293 );
			let nodeConst2 = fract( ( fract( ( sin( dot( ( ( vec2<f32>( nodeVar0 ) * vec2<f32>( 4.0 ) ) + object.nodeUniform3 ), vec2<f32>( 12.9898, 78.233 ) ) ) * 43758.5453 ) ) + object.nodeUniform21 ) );
			nodeVar295 = ( nodeVar293 + ( nodeVar294 * nodeConst2 ) );
			nodeVar296 = ( ( object.nodeUniform8 + ( nodeVar1.y * nodeVar295 ) ) + ( ( ( dot( nodeVar1.xz, nodeVar1.xz ) * nodeVar295 ) * nodeVar295 ) / 12720000.0 ) );
			nodeVar297 = max( ( object.nodeUniform9 - nodeVar296 ), 0.0 );
			nodeVar298 = ( nodeVar1.xz * vec2<f32>( nodeVar295 ) );
			nodeVar299 = ( nodeVar298 - ( nodeVar290 * vec2<f32>( nodeVar297 ) ) );
			nodeVar300 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( nodeVar299 + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );
			let nodeConst92 = smoothstep( 0.25, 0.45, nodeVar300.x );
			let nodeConst93 = mix( 0.2, 0.095, object.nodeUniform18 );

			if ( ( object.nodeUniform16 < 0.32 ) ) {

				nodeVar301 = ( object.nodeUniform16 * 1.53125 );

			} else {


				if ( ( object.nodeUniform16 < 0.8 ) ) {

					nodeVar302 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

				} else {

					nodeVar302 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

				}

				nodeVar301 = nodeVar302;

			}

			let nodeConst94 = ( ( ( nodeVar300.x + nodeVar301 ) - 1.0 ) + ( nodeVar301 * 0.45 ) );
			let nodeConst95 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst94 ) * ( ( smoothstep( 0.45, 0.95, nodeConst94 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst94, object.nodeUniform18 );
			let nodeConst96 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.13f ) ) * mix( 0.0, 0.54, object.nodeUniform18 ) );
			let nodeConst97 = ( smoothstep( ( - nodeConst93 ), nodeConst93, ( nodeConst95 - 0.13 ) ) * smoothstep( ( nodeConst96 - 0.1 ), nodeConst96, nodeVar300.x ) );
			nodeVar303 = max( ( ( object.nodeUniform60 * ( ( ( nodeConst92 * nodeConst92 ) * 0.75 ) + 0.25 ) ) * nodeConst97 ), max( ( ( ( ( smoothstep( 0.2, 0.35, nodeConst95 ) * nodeConst97 ) * ( smoothstep( 0.55, 0.62, nodeVar301 ) * ( 1.0 - smoothstep( 0.7, 0.85, nodeVar301 ) ) ) ) * object.nodeUniform62 ) * 0.4 ), ( ( ( max( ( object.nodeUniform61 - object.nodeUniform60 ), 0.0 ) * smoothstep( 0.12, 0.3, nodeConst95 ) ) * nodeConst97 ) * 0.5 ) ) );

			if ( ( nodeVar303 > 0.003 ) ) {

				nodeVar304 = ( ( nodeVar299 + object.nodeUniform22 ) + object.nodeUniform23 );
				nodeVar305 = ( ( nodeVar296 + nodeVar291 ) / 3822.933333333334 );
				let nodeConst98 = ( nodeVar295 * ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform26 ) );
				nodeVar306 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, vec3<f32>( ( nodeVar304.x / 2048.0 ), ( nodeVar305 / 6.0 ), ( nodeVar304.y / 2048.0 ) ), max( log2( max( ( nodeConst98 * 0.03125 ), 1.0 ) ), 0.0 ) );
				nodeVar307 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, vec3<f32>( ( nodeVar304.x / 512.0 ), nodeVar305, ( nodeVar304.y / 512.0 ) ), max( log2( max( ( nodeConst98 * 0.125 ), 1.0 ) ), 0.0 ) );
				let nodeConst99 = ( ( ( 1.0 - clamp( ( nodeVar303 * 2.5 ), 0.0, 1.0 ) ) * 2600.0 ) - 1500.0 );
				nodeVar308 = ( ( ( nodeVar303 * ( clamp( ( ( nodeVar306.x * 3.0 ) - 1.2 ), 0.0, 1.0 ) * ( ( ( nodeVar307.y * nodeVar307.y ) * 2.6 ) + 0.15 ) ) ) * ( ( smoothstep( nodeConst99, ( nodeConst99 + 1500.0 ), nodeVar296 ) * smoothstep( 0.0, 300.0, nodeVar297 ) ) * smoothstep( 700.0, 1750.0, nodeVar295 ) ) ) * 0.0004 );
				nodeVar309 = 0.0;

				if ( nodeVar208 ) {

					let nodeConst100 = mix( 0.2, 0.095, object.nodeUniform18 );
					nodeVar310 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * vec2<f32>( ( ( nodeVar297 + ( object.nodeUniform10 * 0.02 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform16 < 0.32 ) ) {

						nodeVar311 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if ( ( object.nodeUniform16 < 0.8 ) ) {

							nodeVar312 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar312 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar311 = nodeVar312;

					}

					let nodeConst101 = ( ( ( nodeVar310.x + nodeVar311 ) - 1.0 ) + ( nodeVar311 * 0.45 ) );
					let nodeConst102 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.02f ) ) * mix( 0.0, 0.54, object.nodeUniform18 ) );
					let nodeConst103 = mix( 0.2, 0.095, object.nodeUniform18 );
					nodeVar313 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * vec2<f32>( ( ( nodeVar297 + ( object.nodeUniform10 * 0.18 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform16 < 0.32 ) ) {

						nodeVar314 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if ( ( object.nodeUniform16 < 0.8 ) ) {

							nodeVar315 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar315 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar314 = nodeVar315;

					}

					let nodeConst104 = ( ( ( nodeVar313.x + nodeVar314 ) - 1.0 ) + ( nodeVar314 * 0.45 ) );
					let nodeConst105 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.18f ) ) * mix( 0.0, 0.54, object.nodeUniform18 ) );
					let nodeConst106 = mix( 0.2, 0.095, object.nodeUniform18 );
					nodeVar316 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, ( ( ( ( nodeVar298 + ( object.nodeUniform17.xz * vec2<f32>( ( ( nodeVar297 + ( object.nodeUniform10 * 0.4 ) ) / nodeVar292 ) ) ) ) + object.nodeUniform22 ) + object.nodeUniform23 ) / vec2<f32>( 28672.0 ) ), 0.0 );

					if ( ( object.nodeUniform16 < 0.32 ) ) {

						nodeVar317 = ( object.nodeUniform16 * 1.53125 );

					} else {


						if ( ( object.nodeUniform16 < 0.8 ) ) {

							nodeVar318 = ( ( ( object.nodeUniform16 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

						} else {

							nodeVar318 = ( ( ( object.nodeUniform16 - 0.8 ) * 1.7 ) + 0.66 );

						}

						nodeVar317 = nodeVar318;

					}

					let nodeConst107 = ( ( ( nodeVar316.x + nodeVar317 ) - 1.0 ) + ( nodeVar317 * 0.45 ) );
					let nodeConst108 = ( ( 1.0 - smoothstep( 0.0f, 0.13f, 0.4f ) ) * mix( 0.0, 0.54, object.nodeUniform18 ) );
					nodeVar309 = exp( ( - ( ( ( ( smoothstep( ( - nodeConst100 ), nodeConst100, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst101 ) * ( ( smoothstep( 0.45, 0.95, nodeConst101 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst101, object.nodeUniform18 ) - 0.02 ) ) * smoothstep( ( nodeConst102 - 0.1 ), nodeConst102, nodeVar310.x ) ) + ( smoothstep( ( - nodeConst103 ), nodeConst103, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst104 ) * ( ( smoothstep( 0.45, 0.95, nodeConst104 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst104, object.nodeUniform18 ) - 0.18 ) ) * smoothstep( ( nodeConst105 - 0.1 ), nodeConst105, nodeVar313.x ) ) ) + ( smoothstep( ( - nodeConst106 ), nodeConst106, ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst107 ) * ( ( smoothstep( 0.45, 0.95, nodeConst107 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst107, object.nodeUniform18 ) - 0.4 ) ) * smoothstep( ( nodeConst108 - 0.1 ), nodeConst108, nodeVar316.x ) ) ) * 3.0 ) ) );
					

				}

				nodeVar319 = ( 1.0 - exp( ( - ( nodeVar308 * nodeVar294 ) ) ) );
				let nodeConst109 = exp( ( nodeVar295 * nodeVar288 ) );
				nodeVar202 = ( nodeVar202 + ( ( mix( nodeVar287, ( ( ( nodeVar207 * nodeVar212 ) * vec3<f32>( nodeVar309 ) ) + ( ( ( ( nodeVar241 * vec3<f32>( 0.4 ) ) + ( nodeVar264 * vec3<f32>( 0.2 ) ) ) * vec3<f32>( object.nodeUniform58 ) ) + ( object.nodeUniform57 * vec3<f32>( 0.3 ) ) ) ), nodeConst109 ) * vec3<f32>( nodeVar204 ) ) * vec3<f32>( nodeVar319 ) ) );

				if ( ( object.nodeUniform45 > 0.5 ) ) {

					let nodeConst110 = vec3<f32>( nodeVar298.x, nodeVar296, nodeVar298.y );
					nodeVar320 = vec3<f32>( ( nodeConst110.x + object.nodeUniform22.x ), nodeConst110.y, ( nodeConst110.z + object.nodeUniform22.y ) );
					let nodeConst111 = length( ( nodeVar320 - object.nodeUniform47.xyz ) );
					let nodeConst112 = ( object.nodeUniform47.w * 0.2 );
					let nodeConst113 = length( ( nodeVar320 - object.nodeUniform49.xyz ) );
					let nodeConst114 = ( object.nodeUniform49.w * 0.2 );
					let nodeConst115 = length( ( nodeVar320 - object.nodeUniform51.xyz ) );
					let nodeConst116 = ( object.nodeUniform51.w * 0.2 );
					let nodeConst117 = length( ( nodeVar320 - object.nodeUniform53.xyz ) );
					let nodeConst118 = ( object.nodeUniform53.w * 0.2 );
					nodeVar203 = ( nodeVar203 + ( ( ( ( ( ( ( ( vec3<f32>( 0.0, 0.0, 0.0 ) + ( object.nodeUniform46 * vec3<f32>( ( exp( ( - ( nodeConst111 / object.nodeUniform47.w ) ) ) / ( ( ( nodeConst111 * nodeConst111 ) / ( nodeConst112 * nodeConst112 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform48 * vec3<f32>( ( exp( ( - ( nodeConst113 / object.nodeUniform49.w ) ) ) / ( ( ( nodeConst113 * nodeConst113 ) / ( nodeConst114 * nodeConst114 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform50 * vec3<f32>( ( exp( ( - ( nodeConst115 / object.nodeUniform51.w ) ) ) / ( ( ( nodeConst115 * nodeConst115 ) / ( nodeConst116 * nodeConst116 ) ) + 1.0 ) ) ) ) ) + ( object.nodeUniform52 * vec3<f32>( ( exp( ( - ( nodeConst117 / object.nodeUniform53.w ) ) ) / ( ( ( nodeConst117 * nodeConst117 ) / ( nodeConst118 * nodeConst118 ) ) + 1.0 ) ) ) ) ) * vec3<f32>( 0.5 ) ) * vec3<f32>( nodeConst109 ) ) * vec3<f32>( nodeVar204 ) ) * vec3<f32>( nodeVar319 ) ) );
					

				}

				nodeVar204 = ( nodeVar204 * ( 1.0 - nodeVar319 ) );
				

			}


		}

		

	}

	nodeVar321 = vec4<f32>( nodeVar202, nodeVar204 );
	// Far-field artistic aerial fade: preserve nearby clouds, but do not let
	// long grazing rays turn the periodic weather field into a dense carpet.
	// Scale premultiplied radiance and opacity together to preserve compositing.
	let distantVisibility = exp2(-max(nodeVar2 - 35000.0, 0.0) / 20000.0);
	nodeVar4 = nodeVar4 * distantVisibility;
	nodeVar11 = 1.0 - (1.0 - nodeVar11) * distantVisibility;
	nodeVar5 = nodeVar5 * distantVisibility;
	// Cheap continuation of the cloud layer beyond the useful detailed march.
	// Optical depth, rather than linear coverage, makes the veil visible even
	// for fair-weather presets. Begin the transition before the hard limit.
	let veilStart = min(cloudLimit - 20000.0, 45000.0);
	let veilEnd = min(cloudLimit, 100000.0);
	let veilLength = max(cloudShellExit - max(nodeVar2, veilStart), 0.0);
	let veilOpticalDepth = clamp(object.nodeUniform16, 0.0, 1.0) * veilLength / 10000.0;
	let horizonStrength = clamp(object.engineHorizonCloud, 0.0, 1.0)
	    * (1.0 - exp(-veilOpticalDepth))
	    * smoothstep(veilStart, veilEnd, nodeVar2)
	    * smoothstep(-0.003, 0.0, nodeVar1.y);
	let horizonColor = max((cloudColumnTopRead.value[1u].xyz + object.nodeUniform57) * object.nodeUniform58 * 1.393, vec3<f32>(0.0));
	// Add radiance behind the detailed clouds without inventing opacity or depth.
	// The sky, including sun/moon glow, retains its existing transmittance.
	let horizonWeight = nodeVar11 * horizonStrength;
	nodeVar4 = nodeVar4 + horizonColor * horizonWeight;
	let nodeConst119 = clamp( ( ( nodeVar11 - 0.003 ) / 0.997 ), 0.0, 1.0 );
	let nodeConst120 = vec4<f32>( nodeVar4, nodeConst119 );
	nodeVar322 = vec4<f32>( ( nodeVar321.xyz + ( nodeConst120.xyz * vec3<f32>( nodeVar321.w ) ) ), ( nodeVar321.w * nodeConst120.w ) );
	textureStore( nodeUniform79, vec2<u32>( nodeVar0 ), vec4<f32>( min( ( nodeVar322.xyz * vec3<f32>( object.nodeUniform80 ) ), vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), nodeVar322.w ) );
	textureStore( nodeUniform81, vec2<u32>( nodeVar0 ), vec4<f32>( ( ( nodeVar5 * vec3<f32>( nodeVar321.w ) ) + nodeVar203 ), 1.0 ) );
	nodeVar323 = min( nodeVar201, 65000.0 );
	nodeVar324 = ( 1.0 - nodeConst119 );
	textureStore( nodeUniform82, vec2<u32>( nodeVar0 ), vec4<f32>( nodeVar323, nodeVar324, ( ( nodeVar323 * nodeVar324 ) / 1000.0 ), 1.0 ) );

	

}
