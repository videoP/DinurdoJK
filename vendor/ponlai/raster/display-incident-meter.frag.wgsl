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
@binding( 3 ) @group( 1 ) var nodeUniform8_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform8 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform5 : f32,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform15 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec4<f32>;

// codes
fn exposureTarget ( meter : f32, hasMeter : f32, high : f32, hasHigh : f32, sky : f32, key : f32, highlight : f32, skyShare : f32, offset : f32, card : f32, incident : f32 ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = ( key - sky );

	if ( ( hasMeter > 0.5 ) ) {

		nodeVar1 = ( key - meter );

	} else {

		nodeVar1 = nodeVar0;

	}

	nodeVar2 = nodeVar1;
	nodeVar3 = ( highlight - high );
	nodeVar4 = ( min( nodeVar2, nodeVar3 ) - ( log2( ( exp2( ( abs( ( nodeVar2 - nodeVar3 ) ) / -0.25 ) ) + 1.0 ) ) * 0.25 ) );

	if ( ( incident > 0.5 ) ) {

		nodeVar5 = ( key - card );

	} else {


		if ( ( hasHigh > 0.5 ) ) {

			nodeVar6 = nodeVar4;

		} else {

			nodeVar6 = nodeVar2;

		}

		nodeVar5 = nodeVar6;

	}

	let nodeConst0 = ( ( nodeVar0 - 4.0 ) + offset );
	let nodeConst1 = ( ( nodeVar0 + 5.0 ) + offset );

	return vec3<f32>( clamp( ( mix( nodeVar5, nodeVar0, skyShare ) + offset ), nodeConst0, nodeConst1 ), nodeConst0, nodeConst1 );

}


fn exposureAdapt ( aim : vec3<f32>, previous : vec4<f32>, dt : f32, up : f32, down : f32, snap : f32 ) -> vec4<f32> {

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

	nodeVar0 = aim.x;
	nodeVar1 = aim.y;
	nodeVar2 = aim.z;
	nodeVar3 = ( previous.x - nodeVar0 );
	nodeVar4 = previous.y;

	if ( ( nodeVar3 < 0.0 ) ) {

		nodeVar5 = up;

	} else {

		nodeVar5 = down;

	}

	nodeVar6 = nodeVar5;
	nodeVar7 = ( 1.0 / max( nodeVar6, 0.0001 ) );
	nodeVar8 = exp( ( - ( nodeVar7 * dt ) ) );
	nodeVar9 = ( ( nodeVar4 + ( nodeVar7 * nodeVar3 ) ) * dt );
	nodeVar10 = ( nodeVar0 + ( ( nodeVar3 + nodeVar9 ) * nodeVar8 ) );
	nodeVar11 = ( ( nodeVar4 - ( nodeVar7 * nodeVar9 ) ) * nodeVar8 );

	if ( ( ( nodeVar10 < nodeVar1 ) || ( nodeVar10 > nodeVar2 ) ) ) {

		nodeVar10 = clamp( nodeVar10, nodeVar1, nodeVar2 );
		nodeVar11 = 0.0;
		

	}


	if ( ( snap > 0.5 ) ) {

		nodeVar10 = nodeVar0;
		nodeVar11 = 0.0;
		

	}


	if ( ( nodeVar10 != previous.x ) ) {

		nodeVar12 = 1.0;

	} else {

		nodeVar12 = 0.0;

	}


	return vec4<f32>( nodeVar10, nodeVar11, nodeVar0, nodeVar12 );

}




@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = textureLoad( nodeUniform0, vec2<i32>( 0, 0 ), u32( 0u ) );
	nodeVar1 = textureLoad( nodeUniform8, vec2<i32>( 0, 0 ), u32( 0u ) );

	// result

	output.color = exposureAdapt( exposureTarget( 0.0, 0.0, 0.0, 0.0, nodeVar0.w, object.nodeUniform1, object.nodeUniform2, object.nodeUniform3, object.nodeUniform4, log2( max( ( dot( ( nodeVar0.xyz * vec3<f32>( object.nodeUniform5 ) ), vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) + ( ( dot( object.nodeUniform6, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * max( object.nodeUniform7, 0.0 ) ) * 0.3183098861837907 ) ), 1e-30 ) ), 1.0 ), nodeVar1, object.nodeUniform9, object.nodeUniform10, object.nodeUniform11, object.nodeUniform12 );

	return output;

}
