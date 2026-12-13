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
@binding( 1 ) @group( 1 ) var nodeUniform3_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform3 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform6 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec2<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : vec2<f32>;
var<private> nodeVar34 : vec2<f32>;

// codes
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


fn atmoTexelMu ( t : f32, r : f32, n : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;

	nodeVar0 = ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( r * r ) ) ), 0.0 ) ) );
	nodeVar1 = ( n * 0.5 );
	nodeVar2 = ( t - 0.5 );

	if ( ( nodeVar2 >= nodeVar1 ) ) {

		let nodeConst0 = ( ( nodeVar2 - nodeVar1 ) / ( nodeVar1 - 1.0 ) );
		nodeVar3 = ( nodeVar0 + ( max( ( nodeConst0 * nodeConst0 ), 0.000001 ) * ( 1.0 - nodeVar0 ) ) );

	} else {

		let nodeConst1 = ( ( ( nodeVar1 - 1.0 ) - nodeVar2 ) / ( nodeVar1 - 1.0 ) );
		nodeVar3 = ( nodeVar0 - ( max( ( nodeConst1 * nodeConst1 ), 0.000001 ) * ( nodeVar0 + 1.0 ) ) );

	}


	return nodeVar3;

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




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = floor( ( nodeVarying4 * vec2<f32>( 128.0, 32.0 ) ) );
	nodeVar1 = floor( ( nodeVar0.y / 16.0 ) );
	let nodeConst0 = ( ( nodeVar0.y - ( nodeVar1 * 16.0 ) ) / 15.0 );
	nodeVar2 = ( ( ( nodeConst0 * nodeConst0 ) * ( object.nodeUniform0 - 0.002 ) ) + 6360.002 );

	if ( ( nodeVar1 < 0.5 ) ) {

		nodeVar3 = object.nodeUniform1.y;

	} else {

		nodeVar3 = object.nodeUniform2.y;

	}

	nodeVar4 = atmoBsplineTaps( ( ( atmoMuSUnit( nodeVar3 ) * 88.0 ) + 0.5 ) );
	nodeVar5 = atmoMuTexel( atmoTexelMu( ( nodeVar0.x + 0.5 ), nodeVar2, 128.0 ), nodeVar2, 96.0 );
	nodeVar6 = atmoBsplineTaps( nodeVar5.x );
	nodeVar7 = clamp( nodeVar4.x, 0.5, 88.5 );
	nodeVar8 = clamp( nodeVar4.y, 0.5, 88.5 );
	nodeVar9 = ( clamp( nodeVar6.x, nodeVar5.y, nodeVar5.z ) / 96.0 );
	nodeVar10 = ( clamp( nodeVar6.y, nodeVar5.y, nodeVar5.z ) / 96.0 );
	nodeVar11 = ( sqrt( clamp( ( ( nodeVar2 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar12 = floor( nodeVar11 );
	nodeVar13 = atmoBsplineWeights( ( nodeVar11 - nodeVar12 ) );
	nodeVar14 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar15 = ( clamp( ( nodeVar12 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst1 = vec2<f32>( ( ( nodeVar15 + nodeVar8 ) / 1869.0 ), nodeVar10 );
	nodeVar16 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 ).xy;
	let nodeConst2 = vec2<f32>( ( ( nodeVar15 + nodeVar7 ) / 1869.0 ), nodeVar10 );
	nodeVar17 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 ).xy;
	let nodeConst3 = vec2<f32>( ( ( nodeVar15 + nodeVar8 ) / 1869.0 ), nodeVar9 );
	nodeVar18 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = vec2<f32>( ( ( nodeVar15 + nodeVar7 ) / 1869.0 ), nodeVar9 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 ).xy;
	nodeVar14 = ( nodeVar14 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar16, nodeVar17, nodeVar4.z ), mix( nodeVar18, nodeVar19, nodeVar4.z ), nodeVar6.z ) * vec2<f32>( nodeVar13.x ) ), 0.0 ), 1.0 ) );
	nodeVar20 = ( clamp( ( nodeVar12 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst5 = vec2<f32>( ( ( nodeVar20 + nodeVar8 ) / 1869.0 ), nodeVar10 );
	nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = vec2<f32>( ( ( nodeVar20 + nodeVar7 ) / 1869.0 ), nodeVar10 );
	nodeVar22 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 ).xy;
	let nodeConst7 = vec2<f32>( ( ( nodeVar20 + nodeVar8 ) / 1869.0 ), nodeVar9 );
	nodeVar23 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = vec2<f32>( ( ( nodeVar20 + nodeVar7 ) / 1869.0 ), nodeVar9 );
	nodeVar24 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst8, 0.0 ).xy;
	nodeVar14 = ( nodeVar14 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar21, nodeVar22, nodeVar4.z ), mix( nodeVar23, nodeVar24, nodeVar4.z ), nodeVar6.z ) * vec2<f32>( nodeVar13.y ) ), 0.0 ), 1.0 ) );
	nodeVar25 = ( clamp( ( nodeVar12 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst9 = vec2<f32>( ( ( nodeVar25 + nodeVar8 ) / 1869.0 ), nodeVar10 );
	nodeVar26 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst9, 0.0 ).xy;
	let nodeConst10 = vec2<f32>( ( ( nodeVar25 + nodeVar7 ) / 1869.0 ), nodeVar10 );
	nodeVar27 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst10, 0.0 ).xy;
	let nodeConst11 = vec2<f32>( ( ( nodeVar25 + nodeVar8 ) / 1869.0 ), nodeVar9 );
	nodeVar28 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst11, 0.0 ).xy;
	let nodeConst12 = vec2<f32>( ( ( nodeVar25 + nodeVar7 ) / 1869.0 ), nodeVar9 );
	nodeVar29 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst12, 0.0 ).xy;
	nodeVar14 = ( nodeVar14 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar26, nodeVar27, nodeVar4.z ), mix( nodeVar28, nodeVar29, nodeVar4.z ), nodeVar6.z ) * vec2<f32>( nodeVar13.z ) ), 0.0 ), 1.0 ) );
	nodeVar30 = ( clamp( ( nodeVar12 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst13 = vec2<f32>( ( ( nodeVar30 + nodeVar8 ) / 1869.0 ), nodeVar10 );
	nodeVar31 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst13, 0.0 ).xy;
	let nodeConst14 = vec2<f32>( ( ( nodeVar30 + nodeVar7 ) / 1869.0 ), nodeVar10 );
	nodeVar32 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst14, 0.0 ).xy;
	let nodeConst15 = vec2<f32>( ( ( nodeVar30 + nodeVar8 ) / 1869.0 ), nodeVar9 );
	nodeVar33 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst15, 0.0 ).xy;
	let nodeConst16 = vec2<f32>( ( ( nodeVar30 + nodeVar7 ) / 1869.0 ), nodeVar9 );
	nodeVar34 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst16, 0.0 ).xy;
	nodeVar14 = ( nodeVar14 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar31, nodeVar32, nodeVar4.z ), mix( nodeVar33, nodeVar34, nodeVar4.z ), nodeVar6.z ) * vec2<f32>( nodeVar13.w ) ), 0.0 ), 1.0 ) );

	// result

	output.color = nodeVar14;

	return output;

}
