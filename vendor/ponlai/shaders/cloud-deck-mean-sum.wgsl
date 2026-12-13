// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms

struct cloudDeckMeanStruct {
	value : array< vec2<f32> >
};
@binding( 0 ) @group( 0 )
var<storage, read_write> cloudDeckMean : cloudDeckMeanStruct;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;

// codes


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


	// flow -> Clouds.DeckMeanSum
	if ( instanceIndex >= object.nodeUniform1 ) { return; }

	nodeVar0 = vec2<f32>( 0.0, 0.0 );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		nodeVar0 = ( nodeVar0 + cloudDeckMean.value[ i ] );

	}

	cloudDeckMean.value[ 64u ] = ( nodeVar0 / vec2<f32>( 64.0 ) );

	

}
