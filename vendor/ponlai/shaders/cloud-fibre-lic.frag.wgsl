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

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;

// codes
fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }
fn cloudHash33 ( p : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = fract( ( p * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	nodeVar0 = ( nodeVar0 + vec3<f32>( dot( nodeVar0, ( nodeVar0.yxz + vec3<f32>( 33.33 ) ) ) ) );

	return fract( ( ( nodeVar0.xxy + nodeVar0.yxx ) * nodeVar0.zyx ) );

}


fn cloudPerlin3 ( p : vec3<f32>, period : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;

	nodeVar0 = floor( p );
	nodeVar1 = fract( p );
	nodeVar2 = ( ( ( nodeVar1 * nodeVar1 ) * nodeVar1 ) * ( ( nodeVar1 * ( ( nodeVar1 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );

	return ( mix( mix( mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 0.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 0.0, 0.0 ) ) ), nodeVar2.x ), mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 1.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 1.0, 0.0 ) ) ), nodeVar2.x ), nodeVar2.y ), mix( mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 0.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 0.0, 1.0 ) ) ), nodeVar2.x ), mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 1.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y ), nodeVar2.z ) * 1.15 );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = nodeVarying4;
	nodeVar1 = nodeVar0;
	nodeVar2 = nodeVar0;
	nodeVar3 = 0.0;
	nodeVar4 = 0.0;

	for ( var i : i32 = 0; i < 72; i ++ ) {

		nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeVar1, 0.0 );
		let nodeConst0 = f32( i );
		nodeVar3 = ( nodeVar3 + ( nodeVar5.x * sin( ( ( nodeConst0 + 0.5 ) * 0.04363323129985824 ) ) ) );
		nodeVar1 = ( nodeVar1 - ( vec2<f32>( cos( nodeVar5.y ), sin( nodeVar5.y ) ) / vec2<f32>( 1024.0 ) ) );
		nodeVar6 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeVar2, 0.0 );
		nodeVar4 = ( nodeVar4 + ( nodeVar6.z * exp( ( nodeConst0 * -0.08333333333333333 ) ) ) );
		nodeVar2 = ( nodeVar2 - ( normalize( vec2<f32>( cos( nodeVar6.y ), ( sin( nodeVar6.y ) + ( nodeVar6.w * 1.2 ) ) ) ) / vec2<f32>( 1024.0 ) ) );

	}


	// result

	output.color = vec4<f32>( clamp( max( ( ( 1.0 - exp( ( nodeVar3 * -0.4861111111111111 ) ) ) * clamp( ( ( ( ( ( ( ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 24.0 ) ), 0.71 ), 24.0 ) * 0.55 ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 48.0 ) ), 2.41 ), 48.0 ) * 0.3 ) ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 96.0 ) ), 3.81 ), 96.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.25 ), 0.0, 1.0 ) ), ( 1.0 - exp( ( nodeVar4 * -0.5 ) ) ) ), 0.0, 1.0 ), clamp( ( ( ( ( ( ( ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 5.0 ) ), 0.9 ), 5.0 ) * 0.55 ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 10.0 ) ), 2.6 ), 10.0 ) * 0.3 ) ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 20.0 ) ), 4.0 ), 20.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.3 ), 0.0, 1.0 ), 0.0, 1.0 );

	return output;

}
