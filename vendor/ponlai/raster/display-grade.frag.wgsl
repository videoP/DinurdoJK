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
@binding( 3 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform9_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform9 : texture_2d<f32>;
@binding( 7 ) @group( 1 ) var nodeUniform23_sampler : sampler;
@binding( 8 ) @group( 1 ) var nodeUniform23 : texture_3d<f32>;
@binding( 9 ) @group( 1 ) var nodeUniform24_sampler : sampler;
@binding( 10 ) @group( 1 ) var nodeUniform24 : texture_3d<f32>;

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : mat3x3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : mat3x3<f32>,
	nodeUniform20 : mat3x3<f32>,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : vec3<f32>,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : f32,
	nodeUniform29 : f32,
	nodeUniform32 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : vec2<i32>;
var<private> nodeVar9 : vec2<i32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec2<f32>;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : vec2<f32>;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : vec2<f32>;
var<private> nodeVar55 : vec2<f32>;
var<private> nodeVar56 : vec2<f32>;
var<private> nodeVar57 : vec2<f32>;
var<private> nodeVar58 : vec2<f32>;
var<private> nodeVar59 : vec2<f32>;
var<private> nodeVar60 : vec2<f32>;
var<private> nodeVar61 : vec2<f32>;
var<private> nodeVar62 : vec2<f32>;
var<private> nodeVar63 : vec2<f32>;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : vec2<f32>;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : vec3<f32>;
var<private> nodeVar69 : vec3<f32>;
var<private> nodeVar70 : vec4<f32>;
var<private> nodeVar71 : vec4<f32>;
var<private> nodeVar72 : vec3<f32>;
var<private> nodeVar73 : vec3<f32>;

// codes
fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }
fn coolShare ( c : vec3<f32>, coolFrom : f32, coolTo : f32 ) -> f32 {

	


	return smoothstep( coolFrom, coolTo, ( ( c.z - c.x ) / max( ( max( max( c.x, c.y ), c.z ) - min( min( c.x, c.y ), c.z ) ), 0.000001 ) ) );

}


fn nightGreenTurn ( c : vec3<f32>, turn : f32 ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;

	nodeVar0 = c;
	nodeVar1 = ( nodeVar0.x - ( ( nodeVar0.y + nodeVar0.z ) * 0.5 ) );
	nodeVar2 = ( ( nodeVar0.y - nodeVar0.z ) * 0.8660254037844386 );

	if ( ( ( abs( nodeVar1 ) + abs( nodeVar2 ) ) > 1e-7 ) ) {

		nodeVar3 = nodeVar1;

	} else {

		nodeVar3 = 1.0;

	}

	let nodeConst0 = max( nodeVar0.x, max( nodeVar0.y, nodeVar0.z ) );
	nodeVar4 = ( ( ( 1.0 - smoothstep( 0.0, 0.9599310885968813, abs( ( tsl_mod_float( ( ( atan2( nodeVar2, nodeVar3 ) - 1.8325957145940461 ) + 3.141592653589793 ), 6.283185307179586 ) - 3.141592653589793 ) ) ) ) * smoothstep( 0.04, 0.3, ( ( nodeConst0 - min( nodeVar0.x, min( nodeVar0.y, nodeVar0.z ) ) ) / max( nodeConst0, 0.00001 ) ) ) ) * turn );
	nodeVar5 = ( ( nodeVar1 * cos( nodeVar4 ) ) - ( nodeVar2 * sin( nodeVar4 ) ) );
	nodeVar6 = ( ( nodeVar1 * sin( nodeVar4 ) ) + ( nodeVar2 * cos( nodeVar4 ) ) );
	nodeVar7 = ( ( ( nodeVar0.x + nodeVar0.y ) + nodeVar0.z ) / 3.0 );

	return max( vec3<f32>( ( nodeVar7 + ( nodeVar5 * 0.6666666666666666 ) ), ( ( nodeVar7 - ( nodeVar5 / 3.0 ) ) + ( nodeVar6 * 0.5773502691896258 ) ), ( ( nodeVar7 - ( nodeVar5 / 3.0 ) ) - ( nodeVar6 * 0.5773502691896258 ) ) ), vec3<f32>( 0.0, 0.0, 0.0 ) );

}


fn toneCurve ( c : vec3<f32>, input : mat3x3<f32>, output : mat3x3<f32>, num : vec3<f32>, den : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = max( ( input * c ), vec3<f32>( 0.0, 0.0, 0.0 ) );

	return clamp( ( output * clamp( ( ( ( ( ( ( nodeVar0 * vec3<f32>( num.x ) ) + vec3<f32>( num.y ) ) * nodeVar0 ) + vec3<f32>( num.z ) ) * nodeVar0 ) / ( ( ( ( ( ( nodeVar0 * vec3<f32>( den.x ) ) + vec3<f32>( den.y ) ) * nodeVar0 ) + vec3<f32>( den.z ) ) * nodeVar0 ) + vec3<f32>( 1.0 ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

}


fn bt709 ( l : vec3<f32> ) -> vec3<f32> {

	


	return mix( ( l * vec3<f32>( 4.5 ) ), ( ( pow( max( l, vec3<f32>( 0.018, 0.018, 0.018 ) ), vec3<f32>( 0.45, 0.45, 0.45 ) ) * vec3<f32>( 1.099 ) ) - vec3<f32>( 0.099 ) ), step( vec3<f32>( 0.018, 0.018, 0.018 ), l ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( nodeVarying4, 1.0 ) ).xy );
	nodeVar1 = textureLoad( nodeUniform2, vec2<i32>( 0, 0 ), u32( 0u ) );
	nodeVar2 = ( nodeVar0.xyz * vec3<f32>( ( exp2( nodeVar1.x ) / object.nodeUniform3 ) ) );
	nodeVar2 = ( nodeVar2 + ( ( vec3<f32>( dot( nodeVar2, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) - nodeVar2 ) * vec3<f32>( ( object.nodeUniform4 * mix( 1.0, coolShare( ( object.nodeUniform5 * nodeVar2 ), object.nodeUniform6, object.nodeUniform7 ), object.nodeUniform8 ) ) ) ) );
	nodeVar3 = ( log2( max( dot( nodeVar2, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 5.960464477539063e-8 ) ) - -2.473931188332412 );
	nodeVar4 = ( ( clamp( nodeVar3, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 );
	nodeVar5 = min( floor( nodeVar4 ), 62.0 );
	nodeVar6 = clamp( ( ( nodeVarying4 * vec2<f32>( 64.0, 32.0 ) ) - vec2<f32>( 0.5 ) ), vec2<f32>( 0.0, 0.0 ), vec2<f32>( 63.0, 31.0 ) );
	nodeVar7 = floor( nodeVar6 );
	nodeVar8 = vec2<i32>( nodeVar7 );
	nodeVar9 = vec2<i32>( min( ( nodeVar7 + vec2<f32>( 1.0 ) ), vec2<f32>( 63.0, 31.0 ) ) );
	nodeVar10 = ( nodeVar6 - nodeVar7 );
	nodeVar11 = textureLoad( nodeUniform9, vec2<i32>( nodeVar8.x, ( nodeVar8.y + ( i32( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar12 = nodeVar11;
	nodeVar13 = ( nodeVar12.y + 0.001 );
	nodeVar14 = ( nodeVar12.x / nodeVar13 );
	nodeVar15 = ( nodeVar12.y / nodeVar13 );
	nodeVar16 = textureLoad( nodeUniform9, vec2<i32>( nodeVar9.x, ( nodeVar8.y + ( i32( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar17 = nodeVar16;
	nodeVar18 = ( nodeVar17.y + 0.001 );
	nodeVar19 = ( nodeVar17.x / nodeVar18 );
	nodeVar20 = ( nodeVar17.y / nodeVar18 );
	nodeVar21 = textureLoad( nodeUniform9, vec2<i32>( nodeVar8.x, ( nodeVar9.y + ( i32( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar22 = nodeVar21;
	nodeVar23 = ( nodeVar22.y + 0.001 );
	nodeVar24 = ( nodeVar22.x / nodeVar23 );
	nodeVar25 = ( nodeVar22.y / nodeVar23 );
	nodeVar26 = textureLoad( nodeUniform9, vec2<i32>( nodeVar9.x, ( nodeVar9.y + ( i32( ( nodeVar5 + 0.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar27 = nodeVar26;
	nodeVar28 = ( nodeVar27.y + 0.001 );
	nodeVar29 = ( nodeVar27.x / nodeVar28 );
	nodeVar30 = ( nodeVar27.y / nodeVar28 );
	nodeVar31 = textureLoad( nodeUniform9, vec2<i32>( nodeVar8.x, ( nodeVar8.y + ( i32( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar32 = nodeVar31;
	nodeVar33 = ( nodeVar32.y + 0.001 );
	nodeVar34 = ( nodeVar32.x / nodeVar33 );
	nodeVar35 = ( nodeVar32.y / nodeVar33 );
	nodeVar36 = textureLoad( nodeUniform9, vec2<i32>( nodeVar9.x, ( nodeVar8.y + ( i32( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar37 = nodeVar36;
	nodeVar38 = ( nodeVar37.y + 0.001 );
	nodeVar39 = ( nodeVar37.x / nodeVar38 );
	nodeVar40 = ( nodeVar37.y / nodeVar38 );
	nodeVar41 = textureLoad( nodeUniform9, vec2<i32>( nodeVar8.x, ( nodeVar9.y + ( i32( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar42 = nodeVar41;
	nodeVar43 = ( nodeVar42.y + 0.001 );
	nodeVar44 = ( nodeVar42.x / nodeVar43 );
	nodeVar45 = ( nodeVar42.y / nodeVar43 );
	nodeVar46 = textureLoad( nodeUniform9, vec2<i32>( nodeVar9.x, ( nodeVar9.y + ( i32( ( nodeVar5 + 1.0 ) ) * 32 ) ) ), u32( 0u ) ).xy;
	nodeVar47 = nodeVar46;
	nodeVar48 = ( nodeVar47.y + 0.001 );
	nodeVar49 = ( nodeVar47.x / nodeVar48 );
	nodeVar50 = ( nodeVar47.y / nodeVar48 );
	nodeVar51 = textureLoad( nodeUniform9, vec2<i32>( 0, 2080 ), u32( 0u ) ).xy;
	nodeVar52 = nodeVar51;
	nodeVar53 = ( ( ( ( ( ( ( ( ( ( ( nodeVar52.x / max( nodeVar52.y, 0.000001 ) ) * 0.001 ) + nodeVar14 ) + nodeVar19 ) + nodeVar24 ) + nodeVar29 ) + nodeVar34 ) + nodeVar39 ) + nodeVar44 ) + nodeVar49 ) / ( ( ( ( ( ( ( ( 0.001 + nodeVar15 ) + nodeVar20 ) + nodeVar25 ) + nodeVar30 ) + nodeVar35 ) + nodeVar40 ) + nodeVar45 ) + nodeVar50 ) );
	nodeVar54 = ( ( nodeVarying4 * vec2<f32>( 64.0, 32.0 ) ) - vec2<f32>( 0.5 ) );
	nodeVar55 = floor( nodeVar54 );
	nodeVar56 = ( nodeVar54 - nodeVar55 );
	let nodeConst0 = ( nodeVar56 * nodeVar56 );
	let nodeConst1 = ( nodeConst0 * nodeVar56 );
	let nodeConst2 = ( ( ( ( nodeConst1 * vec2<f32>( 3.0 ) ) - ( nodeConst0 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
	nodeVar57 = ( ( pow( ( vec2<f32>( 1.0 ) - nodeVar56 ), vec2<f32>( 3.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst2 );
	let nodeConst3 = ( nodeConst1 / vec2<f32>( 6.0 ) );
	nodeVar58 = ( ( ( ( ( ( nodeConst1 * vec2<f32>( -3.0 ) ) + ( nodeConst0 * vec2<f32>( 3.0 ) ) ) + ( nodeVar56 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst3 );
	nodeVar59 = ( ( nodeVar55 - vec2<f32>( 0.5 ) ) + ( nodeConst2 / nodeVar57 ) );
	nodeVar60 = ( ( nodeVar55 + vec2<f32>( 1.5 ) ) + ( nodeConst3 / nodeVar58 ) );
	nodeVar61 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, vec2<f32>( ( clamp( nodeVar59.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar59.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar62 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, vec2<f32>( ( clamp( nodeVar60.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar59.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar63 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, vec2<f32>( ( clamp( nodeVar59.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar60.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar64 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, vec2<f32>( ( clamp( nodeVar60.x, 0.5, 63.5 ) / 64.0 ), ( ( clamp( nodeVar60.y, 0.5, 31.5 ) + 2048.0 ) / 2081.0 ) ), 0.0 ).xy;
	nodeVar65 = ( ( ( ( nodeVar61 * vec2<f32>( ( nodeVar57.x * nodeVar57.y ) ) ) + ( nodeVar62 * vec2<f32>( ( nodeVar58.x * nodeVar57.y ) ) ) ) + ( nodeVar63 * vec2<f32>( ( nodeVar57.x * nodeVar58.y ) ) ) ) + ( nodeVar64 * vec2<f32>( ( nodeVar58.x * nodeVar58.y ) ) ) );
	nodeVar66 = mix( ( nodeVar65.x / max( nodeVar65.y, 0.000001 ) ), mix( mix( mix( ( nodeVar14 + ( ( 1.0 - nodeVar15 ) * nodeVar53 ) ), ( nodeVar19 + ( ( 1.0 - nodeVar20 ) * nodeVar53 ) ), nodeVar10.x ), mix( ( nodeVar24 + ( ( 1.0 - nodeVar25 ) * nodeVar53 ) ), ( nodeVar29 + ( ( 1.0 - nodeVar30 ) * nodeVar53 ) ), nodeVar10.x ), nodeVar10.y ), mix( mix( ( nodeVar34 + ( ( 1.0 - nodeVar35 ) * nodeVar53 ) ), ( nodeVar39 + ( ( 1.0 - nodeVar40 ) * nodeVar53 ) ), nodeVar10.x ), mix( ( nodeVar44 + ( ( 1.0 - nodeVar45 ) * nodeVar53 ) ), ( nodeVar49 + ( ( 1.0 - nodeVar50 ) * nodeVar53 ) ), nodeVar10.x ), nodeVar10.y ), ( nodeVar4 - nodeVar5 ) ), 0.4 );
	nodeVar67 = ( nodeVar66 - object.nodeUniform10 );
	nodeVar2 = ( nodeVar2 * vec3<f32>( exp2( ( ( object.nodeUniform11 * nodeVar67 ) + ( ( object.nodeUniform12 - object.nodeUniform11 ) * ( ( nodeVar67 + sqrt( ( ( nodeVar67 * nodeVar67 ) + ( object.nodeUniform13 * object.nodeUniform13 ) ) ) ) * 0.5 ) ) ) ) ) );
	nodeVar2 = ( nodeVar2 * vec3<f32>( exp2( ( min( ( log2( max( dot( nodeVar2, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 0.000001 ) ) - log2( object.nodeUniform14 ) ), 0.0 ) * object.nodeUniform15 ) ) ) );

	if ( ( object.nodeUniform16 > 0.001 ) ) {

		nodeVar2 = nightGreenTurn( nodeVar2, ( object.nodeUniform16 * 0.0 ) );
		nodeVar2 = ( nodeVar2 * mix( vec3<f32>( 1.0, 1.0, 1.0 ), vec3<f32>( 0.8852094152559522, 1.0116679031496596, 1.222432049639172 ), ( object.nodeUniform16 * 0.0 ) ) );
		

	}

	nodeVar2 = ( nodeVar2 * ( ( ( mix( vec3<f32>( 0.95, 1.0, 1.04 ), vec3<f32>( 1.06, 1.0, 0.9 ), smoothstep( 0.04, 0.9, dot( nodeVar2, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ) - vec3<f32>( 1.0 ) ) * vec3<f32>( object.nodeUniform17 ) ) + vec3<f32>( 1.0 ) ) );
	nodeVar2 = ( pow( ( max( nodeVar2, vec3<f32>( 0.0, 0.0, 0.0 ) ) / vec3<f32>( 0.18 ) ), vec3<f32>( ( 1.0 - ( object.nodeUniform17 * 0.2 ) ) ) ) * vec3<f32>( 0.18 ) );
	nodeVar2 = ( nodeVar2 * vec3<f32>( mix( 1.0, ( 1.0 - ( smoothstep( 0.5, 1.0, length( ( nodeVarying4 - vec2<f32>( 0.5 ) ) ) ) * 0.73 ) ), object.nodeUniform18 ) ) );
	nodeVar68 = toneCurve( nodeVar2, object.nodeUniform19, object.nodeUniform20, object.nodeUniform21, object.nodeUniform22 );
	nodeVar69 = sqrt( max( nodeVar68, vec3<f32>( 0.0, 0.0, 0.0 ) ) );
	nodeVar70 = textureSampleLevel( nodeUniform23, nodeUniform23_sampler, ( ( nodeVar69 * vec3<f32>( 0.96875 ) ) + vec3<f32>( 0.015625 ) ), 0.0 );
	nodeVar71 = textureSampleLevel( nodeUniform24, nodeUniform24_sampler, ( ( nodeVar69 * vec3<f32>( 0.96875 ) ) + vec3<f32>( 0.015625 ) ), 0.0 );
	nodeVar72 = mix( nodeVar70.xyz, nodeVar71.xyz, object.nodeUniform25 );
	nodeVar73 = ( nodeVar72 * nodeVar72 );
	let nodeConst4 = dot( nodeVar73, vec3<f32>( 0.2126, 0.7152, 0.0722 ) );
	nodeVar73 = ( nodeVar73 + ( ( vec3<f32>( nodeConst4 ) - nodeVar73 ) * vec3<f32>( ( ( object.nodeUniform26 * smoothstep( object.nodeUniform27, object.nodeUniform28, nodeConst4 ) ) * object.nodeUniform29 ) ) ) );

	// result

	output.color = vec4<f32>( bt709( clamp( nodeVar73, vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) ) ), 1.0 );

	return output;

}
