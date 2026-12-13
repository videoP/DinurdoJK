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

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform4 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;

// codes


@fragment
fn main(  ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar1 = 0.0;
	nodeVar2 = 0.0;

	for ( var i : i32 = 0; i < 2048; i ++ ) {

		nodeVar3 = textureLoad( nodeUniform0, vec2<i32>( ( object.nodeUniform1 * vec3<f32>( vec2<f32>( vec2<i32>( ( i % 64 ), ( i / 64 ) ) ), 1.0 ) ).xy ), u32( 0u ) );
		nodeVar4 = nodeVar3;
		nodeVar5 = max( nodeVar4.w, 0.0 );
		nodeVar6 = sqrt( max( ( 1.0 - ( nodeVar5 * nodeVar5 ) ), 0.0 ) );
		nodeVar0 = ( nodeVar0 + ( nodeVar4.xyz * vec3<f32>( ( ( nodeVar5 * nodeVar6 ) * 0.0030679615757712823 ) ) ) );

		if ( ( nodeVar4.w > 0.0 ) ) {

			nodeVar7 = nodeVar6;

		} else {

			nodeVar7 = 0.0;

		}

		nodeVar1 = ( nodeVar1 + ( log2( max( dot( nodeVar4.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 9.094947017729282e-13 ) ) * nodeVar7 ) );
		nodeVar2 = ( nodeVar2 + nodeVar7 );

	}


	// result

	output.color = vec4<f32>( nodeVar0, ( nodeVar1 / max( nodeVar2, 0.000001 ) ) );

	return output;

}
