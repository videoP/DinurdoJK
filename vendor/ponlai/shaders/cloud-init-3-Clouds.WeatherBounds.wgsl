// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0_sampler : sampler;
@binding( 1 ) @group( 0 ) var nodeUniform0 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform2 : texture_storage_2d<rgba8unorm, write>;

struct objectStruct {
	nodeUniform1 : mat3x3<f32>,
	nodeUniform3 : u32
};
@binding( 2 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : f32;
var<private> nodeVar1 : vec4<f32>;

// codes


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


	// flow -> Clouds.WeatherBounds
	if ( instanceIndex >= object.nodeUniform3 ) { return; }

	nodeVar0 = 0.0;

	for ( var i : i32 = 0; i < 18; i ++ ) {

		for ( var j : i32 = 0; j < 18; j ++ ) {

			let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 64u ) ), i32( ( instanceIndex / 64u ) ) );
			nodeVar1 = textureLoad( nodeUniform0, vec2<i32>( ( object.nodeUniform1 * vec3<f32>( vec2<f32>( ( ( ( vec2<i32>( ( ( vec2<f32>( nodeConst0 ) * vec2<f32>( 16.0 ) ) - vec2<f32>( 1.0 ) ) ) + vec2<i32>( i, j ) ) + vec2<i32>( i32( 1024.0 ) ) ) % vec2<i32>( i32( 1024.0 ) ) ) ), 1.0 ) ).xy ), u32( 0u ) );
			nodeVar0 = max( nodeVar0, nodeVar1.x );

		}

	}

	let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 64u ) ), i32( ( instanceIndex / 64u ) ) );
	textureStore( nodeUniform2, vec2<u32>( nodeConst0 ), vec4<f32>( min( ( nodeVar0 + 0.00392156862745098 ), 1.0 ), 0.0, 0.0, 1.0 ) );

	

}
