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
@binding( 1 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform2_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform2 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform16 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec3<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : f32;

// codes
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
fn main(  ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 512; i ++ ) {

		nodeVar1 = ( ( f32( ( i % 32 ) ) + 0.5 ) * 0.19634954084936207 );
		nodeVar2 = ( ( f32( ( i / 32 ) ) + 0.5 ) * 0.09817477042468103 );
		nodeVar3 = vec3<f32>( ( cos( nodeVar2 ) * cos( nodeVar1 ) ), sin( nodeVar2 ), ( cos( nodeVar2 ) * sin( nodeVar1 ) ) );
		nodeVar4 = atmoMuTexel( nodeVar3.y, object.nodeUniform0, 512.0 );
		nodeVar5 = atmoBsplineTaps( nodeVar4.x );
		nodeVar6 = ( clamp( nodeVar5.x, nodeVar4.y, nodeVar4.z ) / 512.0 );
		nodeVar7 = ( clamp( nodeVar5.y, nodeVar4.y, nodeVar4.z ) / 512.0 );
		let nodeConst0 = vec2<f32>( nodeVar7, 0.25 );
		nodeVar8 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst0, 0.0 );
		let nodeConst1 = vec2<f32>( nodeVar6, 0.25 );
		nodeVar9 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst1, 0.0 );
		nodeVar10 = mix( nodeVar8, nodeVar9, nodeVar5.z );
		let nodeConst2 = vec2<f32>( nodeVar7, 0.25 );
		nodeVar11 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst2, 0.0 ).xy;
		let nodeConst3 = vec2<f32>( nodeVar6, 0.25 );
		nodeVar12 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst3, 0.0 ).xy;
		nodeVar13 = mix( nodeVar11, nodeVar12, nodeVar5.z );
		nodeVar14 = dot( nodeVar3, object.nodeUniform3 );
		nodeVar15 = atmoMuTexel( nodeVar3.y, object.nodeUniform0, 512.0 );
		nodeVar16 = atmoBsplineTaps( nodeVar15.x );
		nodeVar17 = ( clamp( nodeVar16.x, nodeVar15.y, nodeVar15.z ) / 512.0 );
		nodeVar18 = ( clamp( nodeVar16.y, nodeVar15.y, nodeVar15.z ) / 512.0 );
		let nodeConst4 = vec2<f32>( nodeVar18, 0.75 );
		nodeVar19 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst4, 0.0 );
		let nodeConst5 = vec2<f32>( nodeVar17, 0.75 );
		nodeVar20 = textureSampleLevel( nodeUniform1, nodeUniform1_sampler, nodeConst5, 0.0 );
		nodeVar21 = mix( nodeVar19, nodeVar20, nodeVar16.z );
		let nodeConst6 = vec2<f32>( nodeVar18, 0.75 );
		nodeVar22 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst6, 0.0 ).xy;
		let nodeConst7 = vec2<f32>( nodeVar17, 0.75 );
		nodeVar23 = textureSampleLevel( nodeUniform2, nodeUniform2_sampler, nodeConst7, 0.0 ).xy;
		nodeVar24 = mix( nodeVar22, nodeVar23, nodeVar16.z );
		nodeVar25 = dot( nodeVar3, object.nodeUniform4 );
		nodeVar0 = ( nodeVar0 + ( ( ( ( ( ( ( nodeVar10.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar14, object.nodeUniform5 ) * atmoPolariser( nodeVar14, object.nodeUniform6 ) ) ) ) + ( vec3<f32>( nodeVar10.w, nodeVar13.x, nodeVar13.y ) * vec3<f32>( atmoCornetteShanks( nodeVar14, object.nodeUniform7 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar3, object.nodeUniform3, object.nodeUniform8, ( object.nodeUniform9 * 0.017453292519943295 ) ) ) ) * object.nodeUniform10 ) + ( ( ( ( ( nodeVar21.xyz * vec3<f32>( object.nodeUniform11 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar25, object.nodeUniform5 ) * atmoPolariser( nodeVar25, object.nodeUniform6 ) ) ) ) + ( ( vec3<f32>( nodeVar21.w, nodeVar24.x, nodeVar24.y ) * vec3<f32>( object.nodeUniform12 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar25, object.nodeUniform7 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar3, object.nodeUniform4, object.nodeUniform8, ( object.nodeUniform9 * 0.017453292519943295 ) ) ) ) * object.nodeUniform13 ) ) * vec3<f32>( ( sin( nodeVar2 ) * cos( nodeVar2 ) ) ) ) * vec3<f32>( 0.006135923151542565 ) ) );

	}


	// result

	output.color = vec4<f32>( nodeVar0, 1.0 );

	return output;

}
