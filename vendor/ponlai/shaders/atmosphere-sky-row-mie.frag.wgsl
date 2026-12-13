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
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : f32,
	nodeUniform6 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : vec2<f32>;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar30 : vec2<f32>;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : vec2<f32>;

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

	nodeVar0 = floor( ( nodeVarying4 * vec2<f32>( 512.0, 2.0 ) ) );

	if ( ( nodeVar0.y < 0.5 ) ) {

		nodeVar1 = object.nodeUniform0.y;

	} else {

		nodeVar1 = object.nodeUniform1.y;

	}

	nodeVar2 = atmoBsplineTaps( ( ( atmoMuSUnit( nodeVar1 ) * 88.0 ) + 0.5 ) );
	nodeVar3 = atmoMuTexel( atmoTexelMu( ( nodeVar0.x + 0.5 ), object.nodeUniform2, 512.0 ), object.nodeUniform2, 96.0 );
	nodeVar4 = atmoBsplineTaps( nodeVar3.x );
	nodeVar5 = clamp( nodeVar2.x, 0.5, 88.5 );
	nodeVar6 = clamp( nodeVar2.y, 0.5, 88.5 );
	nodeVar7 = ( clamp( nodeVar4.x, nodeVar3.y, nodeVar3.z ) / 96.0 );
	nodeVar8 = ( clamp( nodeVar4.y, nodeVar3.y, nodeVar3.z ) / 96.0 );
	nodeVar9 = ( sqrt( clamp( ( ( object.nodeUniform2 - 6360.0 ) / 100.0 ), 0.0, 1.0 ) ) * 20.0 );
	nodeVar10 = floor( nodeVar9 );
	nodeVar11 = atmoBsplineWeights( ( nodeVar9 - nodeVar10 ) );
	nodeVar12 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar13 = ( clamp( ( nodeVar10 + -1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst0 = vec2<f32>( ( ( nodeVar13 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar14 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst0, 0.0 ).xy;
	let nodeConst1 = vec2<f32>( ( ( nodeVar13 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar15 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 ).xy;
	let nodeConst2 = vec2<f32>( ( ( nodeVar13 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar16 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst2, 0.0 ).xy;
	let nodeConst3 = vec2<f32>( ( ( nodeVar13 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar17 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst3, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar14, nodeVar15, nodeVar2.z ), mix( nodeVar16, nodeVar17, nodeVar2.z ), nodeVar4.z ) * vec2<f32>( nodeVar11.x ) ), 0.0 ), 1.0 ) );
	nodeVar18 = ( clamp( ( nodeVar10 + 0.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst4 = vec2<f32>( ( ( nodeVar18 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar19 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 ).xy;
	let nodeConst5 = vec2<f32>( ( ( nodeVar18 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar20 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = vec2<f32>( ( ( nodeVar18 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar21 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst6, 0.0 ).xy;
	let nodeConst7 = vec2<f32>( ( ( nodeVar18 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar22 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst7, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar19, nodeVar20, nodeVar2.z ), mix( nodeVar21, nodeVar22, nodeVar2.z ), nodeVar4.z ) * vec2<f32>( nodeVar11.y ) ), 0.0 ), 1.0 ) );
	nodeVar23 = ( clamp( ( nodeVar10 + 1.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst8 = vec2<f32>( ( ( nodeVar23 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar24 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst8, 0.0 ).xy;
	let nodeConst9 = vec2<f32>( ( ( nodeVar23 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar25 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst9, 0.0 ).xy;
	let nodeConst10 = vec2<f32>( ( ( nodeVar23 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar26 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst10, 0.0 ).xy;
	let nodeConst11 = vec2<f32>( ( ( nodeVar23 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar27 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst11, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar24, nodeVar25, nodeVar2.z ), mix( nodeVar26, nodeVar27, nodeVar2.z ), nodeVar4.z ) * vec2<f32>( nodeVar11.z ) ), 0.0 ), 1.0 ) );
	nodeVar28 = ( clamp( ( nodeVar10 + 2.0 ), 0.0, 20.0 ) * 89.0 );
	let nodeConst12 = vec2<f32>( ( ( nodeVar28 + nodeVar6 ) / 1869.0 ), nodeVar8 );
	nodeVar29 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst12, 0.0 ).xy;
	let nodeConst13 = vec2<f32>( ( ( nodeVar28 + nodeVar5 ) / 1869.0 ), nodeVar8 );
	nodeVar30 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst13, 0.0 ).xy;
	let nodeConst14 = vec2<f32>( ( ( nodeVar28 + nodeVar6 ) / 1869.0 ), nodeVar7 );
	nodeVar31 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst14, 0.0 ).xy;
	let nodeConst15 = vec2<f32>( ( ( nodeVar28 + nodeVar5 ) / 1869.0 ), nodeVar7 );
	nodeVar32 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst15, 0.0 ).xy;
	nodeVar12 = ( nodeVar12 + vec4<f32>( vec3<f32>( ( mix( mix( nodeVar29, nodeVar30, nodeVar2.z ), mix( nodeVar31, nodeVar32, nodeVar2.z ), nodeVar4.z ) * vec2<f32>( nodeVar11.w ) ), 0.0 ), 1.0 ) );

	// result

	output.color = nodeVar12;

	return output;

}
