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
@binding( 3 ) @group( 1 ) var nodeUniform5_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform5 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform16 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<f32>;

// codes
fn equirectToDir ( q : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return vec3<f32>( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );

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


fn atmoSkyRayleighPhase ( nu : f32, k : f32 ) -> f32 {

	


	return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );

}


fn atmoPolariser ( nu : f32, p : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( nu * nu );

	return ( 1.0 - ( ( p * ( 1.0 - nodeVar0 ) ) / ( nodeVar0 + 1.0 ) ) );

}


fn atmoCornetteShanks ( nu : f32, g : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );

}


fn atmoSkyShadow ( dir : vec3<f32>, light : vec3<f32>, depth : f32, softness : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / vec3<f32>( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	let nodeConst0 = equirectToDir( nodeVarying4 );
	nodeVar0 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar1 = atmoBsplineTaps( nodeVar0.x );
	nodeVar2 = ( clamp( nodeVar1.y, nodeVar0.y, nodeVar0.z ) / 512.0 );
	let nodeConst1 = vec2<f32>( nodeVar2, 0.25 );
	nodeVar3 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeConst1, 0.0 );
	nodeVar4 = ( clamp( nodeVar1.x, nodeVar0.y, nodeVar0.z ) / 512.0 );
	let nodeConst2 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeConst2, 0.0 );
	nodeVar6 = mix( nodeVar3, nodeVar5, nodeVar1.z );
	nodeVar7 = dot( nodeConst0, object.nodeUniform2 );
	let nodeConst3 = vec2<f32>( nodeVar2, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst3, 0.0 ).xy;
	let nodeConst4 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst4, 0.0 ).xy;
	nodeVar10 = mix( nodeVar8, nodeVar9, nodeVar1.z );
	nodeVar11 = atmoMuTexel( nodeConst0.y, object.nodeUniform1, 512.0 );
	nodeVar12 = atmoBsplineTaps( nodeVar11.x );
	nodeVar13 = ( clamp( nodeVar12.y, nodeVar11.y, nodeVar11.z ) / 512.0 );
	let nodeConst5 = vec2<f32>( nodeVar13, 0.75 );
	nodeVar14 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeConst5, 0.0 );
	nodeVar15 = ( clamp( nodeVar12.x, nodeVar11.y, nodeVar11.z ) / 512.0 );
	let nodeConst6 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar16 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, nodeConst6, 0.0 );
	nodeVar17 = mix( nodeVar14, nodeVar16, nodeVar12.z );
	nodeVar18 = dot( nodeConst0, object.nodeUniform11 );
	let nodeConst7 = vec2<f32>( nodeVar13, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst7, 0.0 ).xy;
	let nodeConst8 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst8, 0.0 ).xy;
	nodeVar21 = mix( nodeVar19, nodeVar20, nodeVar12.z );

	// result

	output.color = vec4<f32>( ( ( ( ( ( nodeVar6.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar7, object.nodeUniform3 ) * atmoPolariser( nodeVar7, object.nodeUniform4 ) ) ) ) + ( vec3<f32>( nodeVar6.w, nodeVar10.x, nodeVar10.y ) * vec3<f32>( atmoCornetteShanks( nodeVar7, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform2, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform9 ) + ( ( ( ( ( nodeVar17.xyz * vec3<f32>( object.nodeUniform10 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar18, object.nodeUniform3 ) * atmoPolariser( nodeVar18, object.nodeUniform4 ) ) ) ) + ( ( vec3<f32>( nodeVar17.w, nodeVar21.x, nodeVar21.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar18, object.nodeUniform6 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst0, object.nodeUniform11, object.nodeUniform7, ( object.nodeUniform8 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ), 1.0 );

	return output;

}
