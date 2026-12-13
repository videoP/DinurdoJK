// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform14_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform14 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform19_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform19 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform27_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform27 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform28_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform28 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform32_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform32 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform42_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform42 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform51 : texture_storage_2d<rgba16float, write>;
@binding( 14 ) @group( 0 ) var nodeUniform53_sampler : sampler;
@binding( 15 ) @group( 0 ) var nodeUniform53 : texture_2d<f32>;
@binding( 16 ) @group( 0 ) var nodeUniform56 : texture_storage_2d<rgba16float, write>;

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
	nodeUniform11 : vec2<f32>,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : vec2<f32>,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform20 : vec2<f32>,
	nodeUniform21 : f32,
	nodeUniform22 : f32,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform26 : vec3<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform33 : vec3<f32>,
	nodeUniform34 : f32,
	nodeUniform35 : f32,
	nodeUniform36 : f32,
	nodeUniform37 : f32,
	nodeUniform38 : vec3<f32>,
	nodeUniform39 : f32,
	nodeUniform40 : f32,
	nodeUniform41 : f32,
	nodeUniform43 : f32,
	nodeUniform44 : vec3<f32>,
	nodeUniform45 : f32,
	nodeUniform46 : vec3<f32>,
	nodeUniform47 : vec3<f32>,
	nodeUniform48 : f32,
	nodeUniform49 : f32,
	nodeUniform50 : vec3<f32>,
	nodeUniform52 : f32,
	nodeUniform54 : mat3x3<f32>,
	nodeUniform55 : vec2<f32>,
	nodeUniform57 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec2<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : vec3<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;
var<private> nodeVar53 : vec4<f32>;
var<private> nodeVar54 : vec4<f32>;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : vec4<f32>;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec4<f32>;
var<private> nodeVar65 : vec4<f32>;
var<private> nodeVar66 : vec3<f32>;
var<private> nodeVar67 : vec3<f32>;
var<private> nodeVar68 : vec3<f32>;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : vec2<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : vec2<f32>;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : vec2<f32>;
var<private> nodeVar84 : vec2<f32>;
var<private> nodeVar85 : vec2<f32>;
var<private> nodeVar86 : vec2<f32>;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : vec2<f32>;
var<private> nodeVar90 : vec2<f32>;
var<private> nodeVar91 : vec2<f32>;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : vec2<f32>;
var<private> nodeVar94 : vec2<f32>;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : vec4<f32>;
var<private> nodeVar98 : vec3<f32>;
var<private> nodeVar99 : vec3<f32>;
var<private> nodeVar100 : vec3<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : vec4<f32>;
var<private> nodeVar108 : vec4<f32>;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : vec4<f32>;
var<private> nodeVar111 : vec4<f32>;
var<private> nodeVar112 : vec4<f32>;
var<private> nodeVar113 : vec4<f32>;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : vec4<f32>;
var<private> nodeVar116 : vec4<f32>;
var<private> nodeVar117 : vec4<f32>;
var<private> nodeVar118 : vec4<f32>;
var<private> nodeVar119 : f32;
var<private> nodeVar120 : vec4<f32>;
var<private> nodeVar121 : vec4<f32>;
var<private> nodeVar122 : vec4<f32>;
var<private> nodeVar123 : vec4<f32>;
var<private> nodeVar124 : f32;
var<private> nodeVar125 : vec4<f32>;
var<private> nodeVar126 : vec4<f32>;
var<private> nodeVar127 : vec4<f32>;
var<private> nodeVar128 : vec4<f32>;
var<private> nodeVar129 : vec4<f32>;
var<private> nodeVar130 : vec3<f32>;
var<private> nodeVar131 : vec3<f32>;
var<private> nodeVar132 : vec3<f32>;
var<private> nodeVar133 : f32;
var<private> nodeVar134 : f32;
var<private> nodeVar135 : f32;
var<private> nodeVar136 : f32;
var<private> nodeVar137 : f32;
var<private> nodeVar138 : f32;
var<private> nodeVar139 : vec4<f32>;
var<private> nodeVar140 : vec4<f32>;
var<private> nodeVar141 : f32;
var<private> nodeVar142 : vec2<f32>;
var<private> nodeVar143 : vec2<f32>;
var<private> nodeVar144 : vec2<f32>;
var<private> nodeVar145 : vec2<f32>;
var<private> nodeVar146 : f32;
var<private> nodeVar147 : vec2<f32>;
var<private> nodeVar148 : vec2<f32>;
var<private> nodeVar149 : vec2<f32>;
var<private> nodeVar150 : vec2<f32>;
var<private> nodeVar151 : f32;
var<private> nodeVar152 : vec2<f32>;
var<private> nodeVar153 : vec2<f32>;
var<private> nodeVar154 : vec2<f32>;
var<private> nodeVar155 : vec2<f32>;
var<private> nodeVar156 : f32;
var<private> nodeVar157 : vec2<f32>;
var<private> nodeVar158 : vec2<f32>;
var<private> nodeVar159 : vec2<f32>;
var<private> nodeVar160 : vec2<f32>;
var<private> nodeVar161 : vec4<f32>;
var<private> nodeVar162 : f32;
var<private> nodeVar163 : f32;
var<private> nodeVar164 : f32;
var<private> nodeVar165 : f32;
var<private> nodeVar166 : f32;
var<private> nodeVar167 : f32;
var<private> nodeVar168 : f32;
var<private> nodeVar169 : vec3<f32>;
var<private> nodeVar170 : vec3<f32>;
var<private> nodeVar171 : vec4<f32>;
var<private> nodeVar172 : f32;
var<private> nodeVar173 : f32;
var<private> nodeVar174 : vec3<f32>;
var<private> nodeVar175 : vec4<f32>;
var<private> nodeVar176 : vec4<f32>;
var<private> nodeVar177 : f32;
var<private> nodeVar178 : vec4<f32>;
var<private> nodeVar179 : vec4<f32>;
var<private> nodeVar180 : f32;
var<private> nodeVar181 : vec4<f32>;
var<private> nodeVar182 : vec4<f32>;
var<private> nodeVar183 : f32;
var<private> nodeVar184 : vec4<f32>;
var<private> nodeVar185 : vec4<f32>;
var<private> nodeVar186 : f32;
var<private> nodeVar187 : vec4<f32>;
var<private> nodeVar188 : vec4<f32>;
var<private> nodeVar189 : f32;
var<private> nodeVar190 : vec4<f32>;
var<private> nodeVar191 : vec4<f32>;
var<private> nodeVar192 : f32;
var<private> nodeVar193 : vec4<f32>;
var<private> nodeVar194 : vec4<f32>;
var<private> nodeVar195 : f32;
var<private> nodeVar196 : vec4<f32>;
var<private> nodeVar197 : vec4<f32>;
var<private> nodeVar198 : f32;
var<private> nodeVar199 : vec4<f32>;
var<private> nodeVar200 : vec4<f32>;
var<private> nodeVar201 : f32;
var<private> nodeVar202 : vec4<f32>;

// codes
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


fn atmoMuSUnit ( muS : f32 ) -> f32 {

	


	return clamp( ( ( 1.0 - exp( ( ( muS * -3.0 ) - 0.9270509831248421 ) ) ) / 0.980298312423489 ), 0.0, 1.0 );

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


fn atmoBsplineWeights ( f : f32 ) -> vec4<f32> {

	

	let nodeConst0 = ( f * f );
	let nodeConst1 = ( nodeConst0 * f );

	return vec4<f32>( ( ( ( ( ( - nodeConst1 ) + ( nodeConst0 * 3.0 ) ) - ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( ( ( ( nodeConst1 * 3.0 ) - ( nodeConst0 * 6.0 ) ) + 4.0 ) / 6.0 ), ( ( ( ( ( nodeConst1 * -3.0 ) + ( nodeConst0 * 3.0 ) ) + ( f * 3.0 ) ) + 1.0 ) / 6.0 ), ( nodeConst1 / 6.0 ) );

}


fn atmoTransmittanceUV ( r : f32, mu : f32 ) -> vec2<f32> {

	var nodeVar0 : f32;

	nodeVar0 = sqrt( max( ( ( r * r ) - 40449600.0 ), 0.0 ) );
	let nodeConst0 = ( 6460.0 - r );

	return vec2<f32>( ( ( ( ( max( ( ( - ( r * mu ) ) + sqrt( max( ( ( ( r * r ) * ( ( mu * mu ) - 1.0 ) ) + 41731600.0 ), 0.0 ) ) ), 0.0 ) - nodeConst0 ) / max( ( ( nodeVar0 + 1132.2543883774529 ) - nodeConst0 ), 0.000001 ) ) * 0.99609375 ) + 0.001953125 ), ( ( ( nodeVar0 / 1132.2543883774529 ) * 0.984375 ) + 0.0078125 ) );

}


fn atmoSkyRayleighPhase ( nu : f32, k : f32 ) -> f32 {

	


	return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );

}


fn atmoShadowChord ( h : f32, mu : f32, muL : f32, dL : f32, T : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = max( ( 1.0 - ( dL * dL ) ), 0.000001 );
	nodeVar2 = ( nodeVar0 * ( mu - ( muL * dL ) ) );
	nodeVar3 = ( nodeVar0 * muL );
	nodeVar4 = ( ( h * ( nodeVar0 + 6360.0 ) ) - ( nodeVar3 * nodeVar3 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - ( nodeVar1 * nodeVar4 ) );
	nodeVar6 = sqrt( max( nodeVar5, 0.0 ) );
	nodeVar7 = max( ( ( ( - nodeVar2 ) - nodeVar6 ) / nodeVar1 ), 0.0 );
	nodeVar8 = min( ( ( ( - nodeVar2 ) + nodeVar6 ) / nodeVar1 ), T );
	nodeVar9 = step( 0.0, dL );
	nodeVar10 = ( ( - nodeVar3 ) / mix( min( dL, -0.000001 ), max( dL, 0.000001 ), nodeVar9 ) );
	nodeVar11 = ( min( nodeVar8, nodeVar10 ) - nodeVar7 );
	nodeVar12 = ( nodeVar8 - max( nodeVar7, nodeVar10 ) );

	return ( max( mix( nodeVar12, nodeVar11, nodeVar9 ), 0.0 ) * step( 0.0, nodeVar5 ) );

}


fn atmoLitShare ( h : f32, dir : vec3<f32>, light : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = dir.y;
	nodeVar2 = ( nodeVar0 * nodeVar1 );
	nodeVar3 = ( ( - nodeVar2 ) + sqrt( max( ( ( nodeVar2 * nodeVar2 ) + ( ( 6460.0 - nodeVar0 ) * ( nodeVar0 + 6460.0 ) ) ), 0.0 ) ) );
	nodeVar4 = ( h * ( nodeVar0 + 6360.0 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - nodeVar4 );
	nodeVar6 = ( nodeVar4 / max( ( ( - nodeVar2 ) + sqrt( max( nodeVar5, 0.0 ) ) ), 1e-9 ) );
	nodeVar7 = ( step( 0.0, nodeVar5 ) * step( nodeVar2, 0.0 ) );
	nodeVar8 = max( mix( nodeVar3, min( nodeVar3, nodeVar6 ), nodeVar7 ), 0.000001 );
	nodeVar9 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );
	nodeVar10 = ( ( nodeVar9 / vec3<f32>( max( length( nodeVar9 ), 0.000001 ) ) ) * vec3<f32>( 0.004675 ) );
	nodeVar11 = 0.0;
	let nodeConst0 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst0.y, dot( dir, nodeConst0 ), nodeVar8 ) * 0.1955 ) );
	let nodeConst1 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst1.y, dot( dir, nodeConst1 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst2 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst2.y, dot( dir, nodeConst2 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst3 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst3.y, dot( dir, nodeConst3 ), nodeVar8 ) * 0.1955 ) );

	return clamp( ( 1.0 - ( nodeVar11 / nodeVar8 ) ), 0.0, 1.0 );

}




@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32> ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Clouds.ViewHigh
	if ( instanceIndex >= object.nodeUniform57 ) { return; }

	nodeVar0 = vec2<i32>( i32( ( instanceIndex % object.nodeUniform0 ) ), i32( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( vec2<f32>( nodeVar0 ) * vec2<f32>( 4.0 ) ) + object.nodeUniform3 ) + vec2<f32>( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( vec2<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	nodeVar1 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * vec3<f32>( nodeConst1.x ) ) ) + ( object.nodeUniform7 * vec3<f32>( nodeConst1.y ) ) ) );
	nodeVar2 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );

	if ( ( nodeVar1.y > -0.01 ) ) {

		nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );

		if ( ( ( object.nodeUniform8 > 0.01 ) && ( nodeVar1.y > 0.0 ) ) ) {

			nodeVar4 = cloudLayerDistance( object.nodeUniform9, nodeVar1.y, object.nodeUniform10 );
			nodeVar5 = ( nodeVar1.xz * vec2<f32>( nodeVar4 ) );
			nodeVar6 = max( ( nodeVar1.y + ( dot( nodeVar1.xz, nodeVar5 ) / 6360000.0 ) ), 0.02 );
			nodeVar7 = normalize( ( nodeVar1.xz + vec2<f32>( 0.000001, 0.0 ) ) );
			nodeVar8 = vec2<f32>( ( ( object.nodeUniform11.x * 0.9781476007338057 ) - ( object.nodeUniform11.y * 0.20791169081775931 ) ), ( ( object.nodeUniform11.y * 0.9781476007338057 ) + ( object.nodeUniform11.x * 0.20791169081775931 ) ) );
			let nodeConst2 = ( nodeVar5 + object.nodeUniform12 );
			nodeVar9 = vec2<f32>( dot( nodeConst2, nodeVar8 ), dot( nodeConst2, vec2<f32>( ( - nodeVar8.y ), nodeVar8.x ) ) );
			let nodeConst3 = ( nodeVar9 + object.nodeUniform13 );
			nodeVar10 = ( vec2<f32>( ( ( nodeConst3.x * 1.0 ) + ( nodeConst3.y * 0.0 ) ), ( ( nodeConst3.y * 1.0 ) - ( nodeConst3.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
			let nodeConst4 = ( ( object.nodeUniform6.y * 2.0 ) / object.nodeUniform5.y );
			let nodeConst5 = ( vec2<f32>( ( - nodeVar7.y ), nodeVar7.x ) * vec2<f32>( ( nodeVar4 * nodeConst4 ) ) );
			let nodeConst6 = vec2<f32>( dot( nodeConst5, nodeVar8 ), dot( nodeConst5, vec2<f32>( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar11 = ( vec2<f32>( ( ( nodeConst6.x * 1.0 ) + ( nodeConst6.y * 0.0 ) ), ( ( nodeConst6.y * 1.0 ) - ( nodeConst6.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
			let nodeConst7 = ( nodeVar7 * vec2<f32>( ( ( nodeVar4 * nodeConst4 ) / nodeVar6 ) ) );
			let nodeConst8 = vec2<f32>( dot( nodeConst7, nodeVar8 ), dot( nodeConst7, vec2<f32>( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar12 = ( vec2<f32>( ( ( nodeConst8.x * 1.0 ) + ( nodeConst8.y * 0.0 ) ), ( ( nodeConst8.y * 1.0 ) - ( nodeConst8.x * 0.0 ) ) ) / vec2<f32>( 40000.0 ) );
			let nodeConst9 = ( length( nodeVar11 ) * 1024.0 );
			let nodeConst10 = ( length( nodeVar12 ) * 1024.0 );

			if ( ( nodeConst9 > nodeConst10 ) ) {

				nodeVar13 = nodeVar11;

			} else {

				nodeVar13 = nodeVar12;

			}

			nodeVar14 = nodeVar13;
			nodeVar15 = max( log2( max( min( nodeConst9, nodeConst10 ), ( max( nodeConst9, nodeConst10 ) / 3.0 ) ) ), 0.0 );
			nodeVar16 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * vec2<f32>( -0.33333333333333337 ) ) ), nodeVar15 ).xy;
			nodeVar17 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * vec2<f32>( 0.0 ) ) ), nodeVar15 ).xy;
			nodeVar18 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar10 + ( nodeVar14 * vec2<f32>( 0.33333333333333337 ) ) ), nodeVar15 ).xy;
			nodeVar19 = vec3<f32>( ( ( ( ( vec2<f32>( 0.0, 0.0 ) + nodeVar16 ) + nodeVar17 ) + nodeVar18 ) / vec2<f32>( 3.0 ) ), nodeVar15 );
			let nodeConst11 = ( nodeVar9 + object.nodeUniform15 );
			nodeVar20 = ( vec2<f32>( ( ( nodeConst11.x * 0.8775825618903728 ) + ( nodeConst11.y * 0.479425538604203 ) ), ( ( nodeConst11.y * 0.8775825618903728 ) - ( nodeConst11.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
			let nodeConst12 = vec2<f32>( dot( nodeConst5, nodeVar8 ), dot( nodeConst5, vec2<f32>( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar21 = ( vec2<f32>( ( ( nodeConst12.x * 0.8775825618903728 ) + ( nodeConst12.y * 0.479425538604203 ) ), ( ( nodeConst12.y * 0.8775825618903728 ) - ( nodeConst12.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
			let nodeConst13 = vec2<f32>( dot( nodeConst7, nodeVar8 ), dot( nodeConst7, vec2<f32>( ( - nodeVar8.y ), nodeVar8.x ) ) );
			nodeVar22 = ( vec2<f32>( ( ( nodeConst13.x * 0.8775825618903728 ) + ( nodeConst13.y * 0.479425538604203 ) ), ( ( nodeConst13.y * 0.8775825618903728 ) - ( nodeConst13.x * 0.479425538604203 ) ) ) / vec2<f32>( 92000.0 ) );
			let nodeConst14 = ( length( nodeVar21 ) * 1024.0 );
			let nodeConst15 = ( length( nodeVar22 ) * 1024.0 );

			if ( ( nodeConst14 > nodeConst15 ) ) {

				nodeVar23 = nodeVar21;

			} else {

				nodeVar23 = nodeVar22;

			}

			nodeVar24 = nodeVar23;
			nodeVar25 = max( log2( max( min( nodeConst14, nodeConst15 ), ( max( nodeConst14, nodeConst15 ) / 3.0 ) ) ), 0.0 );
			nodeVar26 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * vec2<f32>( -0.33333333333333337 ) ) ), nodeVar25 ).xy;
			nodeVar27 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * vec2<f32>( 0.0 ) ) ), nodeVar25 ).xy;
			nodeVar28 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, ( nodeVar20 + ( nodeVar24 * vec2<f32>( 0.33333333333333337 ) ) ), nodeVar25 ).xy;
			nodeVar29 = vec3<f32>( ( ( ( ( vec2<f32>( 0.0, 0.0 ) + nodeVar26 ) + nodeVar27 ) + nodeVar28 ) / vec2<f32>( 3.0 ) ), nodeVar25 );
			nodeVar30 = textureSampleLevel( nodeUniform19, nodeUniform19_sampler, ( ( nodeVar9 + object.nodeUniform20 ) / vec2<f32>( 409600.0 ) ), 0.0 );
			let nodeConst16 = ( ( nodeVar19.x * 0.6 ) + ( nodeVar29.x * 0.4 ) );
			nodeVar31 = ( ( ( ( ( object.nodeUniform8 * object.nodeUniform16 ) * clamp( ( ( smoothstep( object.nodeUniform17, object.nodeUniform18, nodeVar30.x ) - ( ( 1.0 - nodeConst16 ) * object.nodeUniform21 ) ) / ( 1.0 - object.nodeUniform21 ) ), 0.0, 1.0 ) ) * ( ( ( ( nodeVar19.y * 0.6 ) + ( nodeVar29.y * 0.4 ) ) * object.nodeUniform22 ) + ( nodeConst16 * ( 1.0 - object.nodeUniform22 ) ) ) ) * mix( 1.0, object.nodeUniform23, smoothstep( 1.0, 4.0, nodeVar19.z ) ) ) * ( object.nodeUniform24 / max( ( ( nodeVar4 * 0.006135923151542565 ) / nodeVar6 ), object.nodeUniform24 ) ) );
			nodeVar32 = exp( ( ( - nodeVar31 ) / max( nodeVar6, object.nodeUniform25 ) ) );
			nodeVar33 = ( object.nodeUniform10 / 1000.0 );
			nodeVar34 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform26.y ) * 88.0 ) + 0.5 ) );
			let nodeConst17 = ( 6360.0 + nodeVar33 );
			nodeVar35 = atmoMuTexel( nodeVar1.y, nodeConst17, 96.0 );
			nodeVar36 = atmoBsplineTaps( nodeVar35.x );
			nodeVar37 = clamp( nodeVar34.x, 0.5, 88.5 );
			nodeVar38 = clamp( nodeVar34.y, 0.5, 88.5 );
			nodeVar39 = ( clamp( nodeVar36.x, nodeVar35.y, nodeVar35.z ) / 96.0 );
			nodeVar40 = ( clamp( nodeVar36.y, nodeVar35.y, nodeVar35.z ) / 96.0 );
			nodeVar41 = ( sqrt( clamp( ( ( nodeConst17 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar42 = floor( nodeVar41 );
			nodeVar43 = atmoBsplineWeights( ( nodeVar41 - nodeVar42 ) );
			nodeVar44 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
			nodeVar45 = ( clamp( ( nodeVar42 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst18 = vec2<f32>( ( ( nodeVar45 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar46 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst18, 0.0 );
			let nodeConst19 = vec2<f32>( ( ( nodeVar45 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar47 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst19, 0.0 );
			let nodeConst20 = vec2<f32>( ( ( nodeVar45 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar48 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst20, 0.0 );
			let nodeConst21 = vec2<f32>( ( ( nodeVar45 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar49 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst21, 0.0 );
			nodeVar44 = ( nodeVar44 + ( mix( mix( nodeVar46, nodeVar47, nodeVar34.z ), mix( nodeVar48, nodeVar49, nodeVar34.z ), nodeVar36.z ) * vec4<f32>( nodeVar43.x ) ) );
			nodeVar50 = ( clamp( ( nodeVar42 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst22 = vec2<f32>( ( ( nodeVar50 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar51 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst22, 0.0 );
			let nodeConst23 = vec2<f32>( ( ( nodeVar50 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar52 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst23, 0.0 );
			let nodeConst24 = vec2<f32>( ( ( nodeVar50 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar53 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst24, 0.0 );
			let nodeConst25 = vec2<f32>( ( ( nodeVar50 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar54 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst25, 0.0 );
			nodeVar44 = ( nodeVar44 + ( mix( mix( nodeVar51, nodeVar52, nodeVar34.z ), mix( nodeVar53, nodeVar54, nodeVar34.z ), nodeVar36.z ) * vec4<f32>( nodeVar43.y ) ) );
			nodeVar55 = ( clamp( ( nodeVar42 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst26 = vec2<f32>( ( ( nodeVar55 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar56 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst26, 0.0 );
			let nodeConst27 = vec2<f32>( ( ( nodeVar55 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar57 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst27, 0.0 );
			let nodeConst28 = vec2<f32>( ( ( nodeVar55 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar58 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst28, 0.0 );
			let nodeConst29 = vec2<f32>( ( ( nodeVar55 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar59 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst29, 0.0 );
			nodeVar44 = ( nodeVar44 + ( mix( mix( nodeVar56, nodeVar57, nodeVar34.z ), mix( nodeVar58, nodeVar59, nodeVar34.z ), nodeVar36.z ) * vec4<f32>( nodeVar43.z ) ) );
			nodeVar60 = ( clamp( ( nodeVar42 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst30 = vec2<f32>( ( ( nodeVar60 + nodeVar38 ) / 1869.0 ), nodeVar40 );
			nodeVar61 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst30, 0.0 );
			let nodeConst31 = vec2<f32>( ( ( nodeVar60 + nodeVar37 ) / 1869.0 ), nodeVar40 );
			nodeVar62 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst31, 0.0 );
			let nodeConst32 = vec2<f32>( ( ( nodeVar60 + nodeVar38 ) / 1869.0 ), nodeVar39 );
			nodeVar63 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst32, 0.0 );
			let nodeConst33 = vec2<f32>( ( ( nodeVar60 + nodeVar37 ) / 1869.0 ), nodeVar39 );
			nodeVar64 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst33, 0.0 );
			nodeVar44 = ( nodeVar44 + ( mix( mix( nodeVar61, nodeVar62, nodeVar34.z ), mix( nodeVar63, nodeVar64, nodeVar34.z ), nodeVar36.z ) * vec4<f32>( nodeVar43.w ) ) );
			nodeVar65 = nodeVar44;
			nodeVar66 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform26.y ) * 88.0 ) + 0.5 ) );
			nodeVar67 = atmoMuTexel( nodeVar1.y, nodeConst17, 96.0 );
			nodeVar68 = atmoBsplineTaps( nodeVar67.x );
			nodeVar69 = clamp( nodeVar66.x, 0.5, 88.5 );
			nodeVar70 = clamp( nodeVar66.y, 0.5, 88.5 );
			nodeVar71 = ( clamp( nodeVar68.x, nodeVar67.y, nodeVar67.z ) / 96.0 );
			nodeVar72 = ( clamp( nodeVar68.y, nodeVar67.y, nodeVar67.z ) / 96.0 );
			nodeVar73 = ( sqrt( clamp( ( ( nodeConst17 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar74 = floor( nodeVar73 );
			nodeVar75 = atmoBsplineWeights( ( nodeVar73 - nodeVar74 ) );
			nodeVar76 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
			nodeVar77 = ( clamp( ( nodeVar74 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst34 = vec2<f32>( ( ( nodeVar77 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar78 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst34, 0.0 ).xy;
			let nodeConst35 = vec2<f32>( ( ( nodeVar77 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar79 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst35, 0.0 ).xy;
			let nodeConst36 = vec2<f32>( ( ( nodeVar77 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar80 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst36, 0.0 ).xy;
			let nodeConst37 = vec2<f32>( ( ( nodeVar77 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar81 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst37, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar78, nodeVar79, nodeVar66.z ), mix( nodeVar80, nodeVar81, nodeVar66.z ), nodeVar68.z ) * vec2<f32>( nodeVar75.x ) ), 0.0 ), 1.0 ) );
			nodeVar82 = ( clamp( ( nodeVar74 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst38 = vec2<f32>( ( ( nodeVar82 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar83 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst38, 0.0 ).xy;
			let nodeConst39 = vec2<f32>( ( ( nodeVar82 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar84 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst39, 0.0 ).xy;
			let nodeConst40 = vec2<f32>( ( ( nodeVar82 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar85 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst40, 0.0 ).xy;
			let nodeConst41 = vec2<f32>( ( ( nodeVar82 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar86 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst41, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar83, nodeVar84, nodeVar66.z ), mix( nodeVar85, nodeVar86, nodeVar66.z ), nodeVar68.z ) * vec2<f32>( nodeVar75.y ) ), 0.0 ), 1.0 ) );
			nodeVar87 = ( clamp( ( nodeVar74 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst42 = vec2<f32>( ( ( nodeVar87 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar88 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst42, 0.0 ).xy;
			let nodeConst43 = vec2<f32>( ( ( nodeVar87 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar89 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst43, 0.0 ).xy;
			let nodeConst44 = vec2<f32>( ( ( nodeVar87 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar90 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst44, 0.0 ).xy;
			let nodeConst45 = vec2<f32>( ( ( nodeVar87 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar91 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst45, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar88, nodeVar89, nodeVar66.z ), mix( nodeVar90, nodeVar91, nodeVar66.z ), nodeVar68.z ) * vec2<f32>( nodeVar75.z ) ), 0.0 ), 1.0 ) );
			nodeVar92 = ( clamp( ( nodeVar74 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst46 = vec2<f32>( ( ( nodeVar92 + nodeVar70 ) / 1869.0 ), nodeVar72 );
			nodeVar93 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst46, 0.0 ).xy;
			let nodeConst47 = vec2<f32>( ( ( nodeVar92 + nodeVar69 ) / 1869.0 ), nodeVar72 );
			nodeVar94 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst47, 0.0 ).xy;
			let nodeConst48 = vec2<f32>( ( ( nodeVar92 + nodeVar70 ) / 1869.0 ), nodeVar71 );
			nodeVar95 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst48, 0.0 ).xy;
			let nodeConst49 = vec2<f32>( ( ( nodeVar92 + nodeVar69 ) / 1869.0 ), nodeVar71 );
			nodeVar96 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst49, 0.0 ).xy;
			nodeVar76 = ( nodeVar76 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar93, nodeVar94, nodeVar66.z ), mix( nodeVar95, nodeVar96, nodeVar66.z ), nodeVar68.z ) * vec2<f32>( nodeVar75.w ) ), 0.0 ), 1.0 ) );
			nodeVar97 = nodeVar76;
			nodeVar98 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform29.y ) * 88.0 ) + 0.5 ) );
			let nodeConst50 = ( 6360.0 + nodeVar33 );
			nodeVar99 = atmoMuTexel( nodeVar1.y, nodeConst50, 96.0 );
			nodeVar100 = atmoBsplineTaps( nodeVar99.x );
			nodeVar101 = clamp( nodeVar98.x, 0.5, 88.5 );
			nodeVar102 = clamp( nodeVar98.y, 0.5, 88.5 );
			nodeVar103 = ( clamp( nodeVar100.x, nodeVar99.y, nodeVar99.z ) / 96.0 );
			nodeVar104 = ( clamp( nodeVar100.y, nodeVar99.y, nodeVar99.z ) / 96.0 );
			nodeVar105 = ( sqrt( clamp( ( ( nodeConst50 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar106 = floor( nodeVar105 );
			nodeVar107 = atmoBsplineWeights( ( nodeVar105 - nodeVar106 ) );
			nodeVar108 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
			nodeVar109 = ( clamp( ( nodeVar106 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst51 = vec2<f32>( ( ( nodeVar109 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar110 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst51, 0.0 );
			let nodeConst52 = vec2<f32>( ( ( nodeVar109 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar111 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst52, 0.0 );
			let nodeConst53 = vec2<f32>( ( ( nodeVar109 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar112 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst53, 0.0 );
			let nodeConst54 = vec2<f32>( ( ( nodeVar109 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar113 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst54, 0.0 );
			nodeVar108 = ( nodeVar108 + ( mix( mix( nodeVar110, nodeVar111, nodeVar98.z ), mix( nodeVar112, nodeVar113, nodeVar98.z ), nodeVar100.z ) * vec4<f32>( nodeVar107.x ) ) );
			nodeVar114 = ( clamp( ( nodeVar106 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst55 = vec2<f32>( ( ( nodeVar114 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar115 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst55, 0.0 );
			let nodeConst56 = vec2<f32>( ( ( nodeVar114 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar116 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst56, 0.0 );
			let nodeConst57 = vec2<f32>( ( ( nodeVar114 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar117 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst57, 0.0 );
			let nodeConst58 = vec2<f32>( ( ( nodeVar114 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar118 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst58, 0.0 );
			nodeVar108 = ( nodeVar108 + ( mix( mix( nodeVar115, nodeVar116, nodeVar98.z ), mix( nodeVar117, nodeVar118, nodeVar98.z ), nodeVar100.z ) * vec4<f32>( nodeVar107.y ) ) );
			nodeVar119 = ( clamp( ( nodeVar106 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst59 = vec2<f32>( ( ( nodeVar119 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar120 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst59, 0.0 );
			let nodeConst60 = vec2<f32>( ( ( nodeVar119 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar121 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst60, 0.0 );
			let nodeConst61 = vec2<f32>( ( ( nodeVar119 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar122 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst61, 0.0 );
			let nodeConst62 = vec2<f32>( ( ( nodeVar119 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar123 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst62, 0.0 );
			nodeVar108 = ( nodeVar108 + ( mix( mix( nodeVar120, nodeVar121, nodeVar98.z ), mix( nodeVar122, nodeVar123, nodeVar98.z ), nodeVar100.z ) * vec4<f32>( nodeVar107.z ) ) );
			nodeVar124 = ( clamp( ( nodeVar106 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst63 = vec2<f32>( ( ( nodeVar124 + nodeVar102 ) / 1869.0 ), nodeVar104 );
			nodeVar125 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst63, 0.0 );
			let nodeConst64 = vec2<f32>( ( ( nodeVar124 + nodeVar101 ) / 1869.0 ), nodeVar104 );
			nodeVar126 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst64, 0.0 );
			let nodeConst65 = vec2<f32>( ( ( nodeVar124 + nodeVar102 ) / 1869.0 ), nodeVar103 );
			nodeVar127 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst65, 0.0 );
			let nodeConst66 = vec2<f32>( ( ( nodeVar124 + nodeVar101 ) / 1869.0 ), nodeVar103 );
			nodeVar128 = textureSampleLevel( nodeUniform27, nodeUniform27_sampler, nodeConst66, 0.0 );
			nodeVar108 = ( nodeVar108 + ( mix( mix( nodeVar125, nodeVar126, nodeVar98.z ), mix( nodeVar127, nodeVar128, nodeVar98.z ), nodeVar100.z ) * vec4<f32>( nodeVar107.w ) ) );
			nodeVar129 = nodeVar108;
			nodeVar130 = atmoBsplineTaps( ( ( atmoMuSUnit( object.nodeUniform29.y ) * 88.0 ) + 0.5 ) );
			nodeVar131 = atmoMuTexel( nodeVar1.y, nodeConst50, 96.0 );
			nodeVar132 = atmoBsplineTaps( nodeVar131.x );
			nodeVar133 = clamp( nodeVar130.x, 0.5, 88.5 );
			nodeVar134 = clamp( nodeVar130.y, 0.5, 88.5 );
			nodeVar135 = ( clamp( nodeVar132.x, nodeVar131.y, nodeVar131.z ) / 96.0 );
			nodeVar136 = ( clamp( nodeVar132.y, nodeVar131.y, nodeVar131.z ) / 96.0 );
			nodeVar137 = ( sqrt( clamp( ( ( nodeConst50 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
			nodeVar138 = floor( nodeVar137 );
			nodeVar139 = atmoBsplineWeights( ( nodeVar137 - nodeVar138 ) );
			nodeVar140 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
			nodeVar141 = ( clamp( ( nodeVar138 + -1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst67 = vec2<f32>( ( ( nodeVar141 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar142 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst67, 0.0 ).xy;
			let nodeConst68 = vec2<f32>( ( ( nodeVar141 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar143 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst68, 0.0 ).xy;
			let nodeConst69 = vec2<f32>( ( ( nodeVar141 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar144 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst69, 0.0 ).xy;
			let nodeConst70 = vec2<f32>( ( ( nodeVar141 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar145 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst70, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar142, nodeVar143, nodeVar130.z ), mix( nodeVar144, nodeVar145, nodeVar130.z ), nodeVar132.z ) * vec2<f32>( nodeVar139.x ) ), 0.0 ), 1.0 ) );
			nodeVar146 = ( clamp( ( nodeVar138 + 0.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst71 = vec2<f32>( ( ( nodeVar146 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar147 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst71, 0.0 ).xy;
			let nodeConst72 = vec2<f32>( ( ( nodeVar146 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar148 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst72, 0.0 ).xy;
			let nodeConst73 = vec2<f32>( ( ( nodeVar146 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar149 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst73, 0.0 ).xy;
			let nodeConst74 = vec2<f32>( ( ( nodeVar146 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar150 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst74, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar147, nodeVar148, nodeVar130.z ), mix( nodeVar149, nodeVar150, nodeVar130.z ), nodeVar132.z ) * vec2<f32>( nodeVar139.y ) ), 0.0 ), 1.0 ) );
			nodeVar151 = ( clamp( ( nodeVar138 + 1.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst75 = vec2<f32>( ( ( nodeVar151 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar152 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst75, 0.0 ).xy;
			let nodeConst76 = vec2<f32>( ( ( nodeVar151 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar153 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst76, 0.0 ).xy;
			let nodeConst77 = vec2<f32>( ( ( nodeVar151 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar154 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst77, 0.0 ).xy;
			let nodeConst78 = vec2<f32>( ( ( nodeVar151 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar155 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst78, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar152, nodeVar153, nodeVar130.z ), mix( nodeVar154, nodeVar155, nodeVar130.z ), nodeVar132.z ) * vec2<f32>( nodeVar139.z ) ), 0.0 ), 1.0 ) );
			nodeVar156 = ( clamp( ( nodeVar138 + 2.0 ), 0.0, 20.0 ) * 89.0 );
			let nodeConst79 = vec2<f32>( ( ( nodeVar156 + nodeVar134 ) / 1869.0 ), nodeVar136 );
			nodeVar157 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst79, 0.0 ).xy;
			let nodeConst80 = vec2<f32>( ( ( nodeVar156 + nodeVar133 ) / 1869.0 ), nodeVar136 );
			nodeVar158 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst80, 0.0 ).xy;
			let nodeConst81 = vec2<f32>( ( ( nodeVar156 + nodeVar134 ) / 1869.0 ), nodeVar135 );
			nodeVar159 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst81, 0.0 ).xy;
			let nodeConst82 = vec2<f32>( ( ( nodeVar156 + nodeVar133 ) / 1869.0 ), nodeVar135 );
			nodeVar160 = textureSampleLevel( nodeUniform28, nodeUniform28_sampler, nodeConst82, 0.0 ).xy;
			nodeVar140 = ( nodeVar140 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar157, nodeVar158, nodeVar130.z ), mix( nodeVar159, nodeVar160, nodeVar130.z ), nodeVar132.z ) * vec2<f32>( nodeVar139.w ) ), 0.0 ), 1.0 ) );
			nodeVar161 = nodeVar140;
			nodeVar162 = ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( object.nodeUniform30 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) );
			nodeVar163 = ( asin( clamp( object.nodeUniform26.y, -1.0, 1.0 ) ) + ( dot( nodeVar5, ( object.nodeUniform26.xz / vec2<f32>( max( length( object.nodeUniform26.xz ), 0.0001 ) ) ) ) / object.nodeUniform31 ) );
			nodeVar164 = ( 6360.0 + nodeVar33 );
			nodeVar165 = exp( ( ( ( - nodeVar31 ) / max( object.nodeUniform26.y, 0.1 ) ) * 0.5 ) );
			nodeVar166 = dot( nodeVar1, object.nodeUniform26 );
			nodeVar167 = exp( ( ( ( - nodeVar31 ) / max( object.nodeUniform29.y, 0.1 ) ) * 0.5 ) );
			nodeVar168 = dot( nodeVar1, object.nodeUniform29 );
			let nodeConst83 = max( nodeVar33, 0.0 );
			nodeVar169 = atmoMuTexel( nodeVar1.y, ( nodeConst83 + 6360.0 ), 256.0 );
			let nodeConst84 = max( nodeVar33, 0.0 );
			nodeVar170 = atmoMuTexel( nodeVar1.y, ( nodeConst84 + 6360.0 ), 256.0 );
			let nodeConst85 = atmoTransmittanceUV( nodeVar164, max( sin( clamp( nodeVar163, -1.5707963267948966, 1.5707963267948966 ) ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar164 * nodeVar164 ) ) ), 0.0 ) ) ) + 0.0001 ) ) );
			nodeVar171 = textureSampleLevel( nodeUniform32, nodeUniform32_sampler, nodeConst85, 0.0 );
			let nodeConst86 = ( ( nodeVar171.xyz * object.nodeUniform33 ) * vec3<f32>( smoothstep( 0.0, ( object.nodeUniform34 * 0.017453292519943295 ), ( ( nodeVar163 + acos( ( 6360000.0 / ( object.nodeUniform10 + 6360000.0 ) ) ) ) + 0.00935 ) ) ) );
			let nodeConst87 = ( vec3<f32>( nodeVar129.w, nodeVar161.x, nodeVar161.y ) * vec3<f32>( object.nodeUniform36 ) );
			let nodeConst88 = mix( nodeConst87, vec3<f32>( dot( nodeConst87, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform35 );
			let nodeConst89 = ( nodeVar65.xyz * vec3<f32>( atmoSkyRayleighPhase( dot( nodeVar1, object.nodeUniform26 ), object.nodeUniform39 ) ) );
			let nodeConst90 = vec2<f32>( ( clamp( nodeVar169.x, nodeVar169.y, nodeVar169.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst83 - 0.002 ) / ( object.nodeUniform43 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 0.0 ) / 64.0 ) );
			nodeVar172 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, nodeConst90, 0.0 ).x;
			let nodeConst91 = ( ( nodeVar129.xyz * vec3<f32>( object.nodeUniform45 ) ) * vec3<f32>( atmoSkyRayleighPhase( dot( nodeVar1, object.nodeUniform29 ), object.nodeUniform39 ) ) );
			let nodeConst92 = vec2<f32>( ( clamp( nodeVar170.x, nodeVar170.y, nodeVar170.z ) / 256.0 ), ( ( clamp( ( ( sqrt( sqrt( clamp( ( ( nodeConst84 - 0.002 ) / ( object.nodeUniform43 - 0.002 ) ), 0.0, 1.0 ) ) ) * 31.0 ) + 0.5 ), 0.5, 31.5 ) + 32.0 ) / 64.0 ) );
			nodeVar173 = textureSampleLevel( nodeUniform42, nodeUniform42_sampler, nodeConst92, 0.0 ).x;
			nodeVar3 = vec4<f32>( ( ( ( ( ( mix( nodeConst86, vec3<f32>( dot( nodeConst86, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform35 ) * vec3<f32>( ( mix( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar166 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar166 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar162 ), smoothstep( 0.0, 1.0, ( nodeVar165 * nodeVar32 ) ) ) * nodeVar165 ) ) ) + ( ( nodeConst88 / vec3<f32>( max( dot( nodeConst88, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-20 ) ) ) * vec3<f32>( ( object.nodeUniform37 * ( mix( ( ( 0.9775 / ( pow( max( ( 1.0225 - ( nodeVar168 * -0.3 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ) * 2.16 ), min( ( 0.2775000000000001 / ( pow( max( ( 1.7225 - ( nodeVar168 * 1.7 ) ), 0.001 ), 1.5 ) * 12.566370614359172 ) ), nodeVar162 ), smoothstep( 0.0, 1.0, ( nodeVar167 * nodeVar32 ) ) ) * nodeVar167 ) ) ) ) ) * object.nodeUniform38 ) + ( ( ( ( ( ( mix( nodeConst89, vec3<f32>( dot( nodeConst89, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform40 ) * vec3<f32>( ( ( atmoLitShare( nodeConst83, nodeVar1, object.nodeUniform26 ) + object.nodeUniform41 ) / max( ( nodeVar172 + object.nodeUniform41 ), 0.000001 ) ) ) ) * object.nodeUniform44 ) + ( ( mix( nodeConst91, vec3<f32>( dot( nodeConst91, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform40 ) * vec3<f32>( ( ( atmoLitShare( nodeConst84, nodeVar1, object.nodeUniform29 ) + object.nodeUniform41 ) / max( ( nodeVar173 + object.nodeUniform41 ), 0.000001 ) ) ) ) * object.nodeUniform46 ) ) + object.nodeUniform47 ) * vec3<f32>( ( object.nodeUniform48 * object.nodeUniform49 ) ) ) * object.nodeUniform50 ) ) * vec3<f32>( ( 1.0 - nodeVar32 ) ) ), nodeVar32 );
			

		}

		nodeVar2 = nodeVar3;
		

	}

	textureStore( nodeUniform51, vec2<u32>( nodeVar0 ), vec4<f32>( min( ( nodeVar2.xyz * vec3<f32>( object.nodeUniform52 ) ), vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), nodeVar2.w ) );
	nodeVar174 = vec3<f32>( 1000000000.0, 0.0, 0.0 );
	let nodeConst93 = ( object.nodeUniform55 - vec2<f32>( 1.0 ) );
	nodeVar175 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar176 = nodeVar175;

	if ( ( nodeVar176.y > 0.15 ) ) {

		nodeVar177 = nodeVar176.x;

	} else {

		nodeVar177 = 1000000000.0;

	}


	if ( ( nodeVar177 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar177, nodeVar176.x, nodeVar176.y );
		

	}

	nodeVar178 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar179 = nodeVar178;

	if ( ( nodeVar179.y > 0.15 ) ) {

		nodeVar180 = nodeVar179.x;

	} else {

		nodeVar180 = 1000000000.0;

	}


	if ( ( nodeVar180 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar180, nodeVar179.x, nodeVar179.y );
		

	}

	nodeVar181 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar182 = nodeVar181;

	if ( ( nodeVar182.y > 0.15 ) ) {

		nodeVar183 = nodeVar182.x;

	} else {

		nodeVar183 = 1000000000.0;

	}


	if ( ( nodeVar183 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar183, nodeVar182.x, nodeVar182.y );
		

	}

	nodeVar184 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar185 = nodeVar184;

	if ( ( nodeVar185.y > 0.15 ) ) {

		nodeVar186 = nodeVar185.x;

	} else {

		nodeVar186 = 1000000000.0;

	}


	if ( ( nodeVar186 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar186, nodeVar185.x, nodeVar185.y );
		

	}

	nodeVar187 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar188 = nodeVar187;

	if ( ( nodeVar188.y > 0.15 ) ) {

		nodeVar189 = nodeVar188.x;

	} else {

		nodeVar189 = 1000000000.0;

	}


	if ( ( nodeVar189 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar189, nodeVar188.x, nodeVar188.y );
		

	}

	nodeVar190 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar191 = nodeVar190;

	if ( ( nodeVar191.y > 0.15 ) ) {

		nodeVar192 = nodeVar191.x;

	} else {

		nodeVar192 = 1000000000.0;

	}


	if ( ( nodeVar192 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar192, nodeVar191.x, nodeVar191.y );
		

	}

	nodeVar193 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar194 = nodeVar193;

	if ( ( nodeVar194.y > 0.15 ) ) {

		nodeVar195 = nodeVar194.x;

	} else {

		nodeVar195 = 1000000000.0;

	}


	if ( ( nodeVar195 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar195, nodeVar194.x, nodeVar194.y );
		

	}

	nodeVar196 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar197 = nodeVar196;

	if ( ( nodeVar197.y > 0.15 ) ) {

		nodeVar198 = nodeVar197.x;

	} else {

		nodeVar198 = 1000000000.0;

	}


	if ( ( nodeVar198 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar198, nodeVar197.x, nodeVar197.y );
		

	}

	nodeVar199 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst93 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar200 = nodeVar199;

	if ( ( nodeVar200.y > 0.15 ) ) {

		nodeVar201 = nodeVar200.x;

	} else {

		nodeVar201 = 1000000000.0;

	}


	if ( ( nodeVar201 < nodeVar174.x ) ) {

		nodeVar174 = vec3<f32>( nodeVar201, nodeVar200.x, nodeVar200.y );
		

	}


	if ( ( nodeVar174.x > 100000000.0 ) ) {

		nodeVar202 = textureLoad( nodeUniform53, vec2<i32>( ( object.nodeUniform54 * vec3<f32>( vec2<f32>( nodeVar0 ), 1.0 ) ).xy ), u32( 0u ) );
		nodeVar174 = vec3<f32>( 0.0, nodeVar202.x, nodeVar202.y );
		

	}

	textureStore( nodeUniform56, vec2<u32>( nodeVar0 ), vec4<f32>( nodeVar174.y, nodeVar174.z, 0.0, 1.0 ) );

	

}
