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

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform3 : f32,
	nodeUniform6 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec4<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = floor( fragCoord.xy );
	nodeVar1 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( vec2<f32>( ( ( ( nodeVar0.x * 2.0 ) + 0.5 ) / 512.0 ), ( ( ( nodeVar0.y * 2.0 ) + 0.5 ) / 256.0 ) ), 1.0 ) ).xy );
	nodeVar2 = textureLoad( nodeUniform2, vec2<i32>( 0, 0 ), u32( 0u ) );
	let nodeConst0 = ( exp2( nodeVar2.x ) / object.nodeUniform3 );
	nodeVar3 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( vec2<f32>( ( ( ( nodeVar0.x * 2.0 ) + 1.5 ) / 512.0 ), ( ( ( nodeVar0.y * 2.0 ) + 0.5 ) / 256.0 ) ), 1.0 ) ).xy );
	nodeVar4 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( vec2<f32>( ( ( ( nodeVar0.x * 2.0 ) + 0.5 ) / 512.0 ), ( ( ( nodeVar0.y * 2.0 ) + 1.5 ) / 256.0 ) ), 1.0 ) ).xy );
	nodeVar5 = textureSample( nodeUniform0, nodeUniform0_sampler, ( object.nodeUniform1 * vec3<f32>( vec2<f32>( ( ( ( nodeVar0.x * 2.0 ) + 1.5 ) / 512.0 ), ( ( ( nodeVar0.y * 2.0 ) + 1.5 ) / 256.0 ) ), 1.0 ) ).xy );

	// result

	output.color = vec4<f32>( ( log2( max( ( dot( nodeVar1.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst0 ), 5.960464477539063e-8 ) ) - -2.473931188332412 ), ( log2( max( ( dot( nodeVar3.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst0 ), 5.960464477539063e-8 ) ) - -2.473931188332412 ), ( log2( max( ( dot( nodeVar4.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst0 ), 5.960464477539063e-8 ) ) - -2.473931188332412 ), ( log2( max( ( dot( nodeVar5.xyz, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * nodeConst0 ), 5.960464477539063e-8 ) ) - -2.473931188332412 ) );

	return output;

}
