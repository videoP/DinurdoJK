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
@binding( 3 ) @group( 1 ) var nodeUniform3_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform3 : texture_2d<f32>;
@binding( 5 ) @group( 1 ) var nodeUniform4_sampler : sampler;
@binding( 6 ) @group( 1 ) var nodeUniform4 : texture_2d<f32>;

struct objectStruct {
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : vec3<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : vec3<f32>,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform21 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec3<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec4<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : f32;

// codes
fn dirToEquirect ( d : vec3<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), ( ( asin( clamp( d.y, -1.0, 1.0 ) ) / 3.141592653589793 ) + 0.5 ) );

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
fn main(  ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 512; i ++ ) {

		nodeVar1 = ( ( f32( ( i % 32 ) ) + 0.5 ) * 0.19634954084936207 );
		nodeVar2 = ( ( f32( ( i / 32 ) ) + 0.5 ) * 0.09817477042468103 );
		nodeVar3 = vec3<f32>( ( cos( nodeVar2 ) * cos( nodeVar1 ) ), sin( nodeVar2 ), ( cos( nodeVar2 ) * sin( nodeVar1 ) ) );
		nodeVar4 = dirToEquirect( nodeVar3 );
		nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, vec2<f32>( nodeVar4.x, ( ( nodeVar4.y - 0.5 ) * 2.0 ) ), 0.0 );
		nodeVar6 = nodeVar5;
		nodeVar7 = vec4<f32>( ( nodeVar6.xyz * vec3<f32>( object.nodeUniform1 ) ), nodeVar6.w );
		nodeVar8 = atmoMuTexel( nodeVar3.y, object.nodeUniform2, 512.0 );
		nodeVar9 = atmoBsplineTaps( nodeVar8.x );
		nodeVar10 = ( clamp( nodeVar9.x, nodeVar8.y, nodeVar8.z ) / 512.0 );
		nodeVar11 = ( clamp( nodeVar9.y, nodeVar8.y, nodeVar8.z ) / 512.0 );
		let nodeConst0 = vec2<f32>( nodeVar11, 0.25 );
		nodeVar12 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst0, 0.0 );
		let nodeConst1 = vec2<f32>( nodeVar10, 0.25 );
		nodeVar13 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst1, 0.0 );
		nodeVar14 = mix( nodeVar12, nodeVar13, nodeVar9.z );
		let nodeConst2 = vec2<f32>( nodeVar11, 0.25 );
		nodeVar15 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst2, 0.0 ).xy;
		let nodeConst3 = vec2<f32>( nodeVar10, 0.25 );
		nodeVar16 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst3, 0.0 ).xy;
		nodeVar17 = mix( nodeVar15, nodeVar16, nodeVar9.z );
		nodeVar18 = dot( nodeVar3, object.nodeUniform5 );
		nodeVar19 = atmoMuTexel( nodeVar3.y, object.nodeUniform2, 512.0 );
		nodeVar20 = atmoBsplineTaps( nodeVar19.x );
		nodeVar21 = ( clamp( nodeVar20.x, nodeVar19.y, nodeVar19.z ) / 512.0 );
		nodeVar22 = ( clamp( nodeVar20.y, nodeVar19.y, nodeVar19.z ) / 512.0 );
		let nodeConst4 = vec2<f32>( nodeVar22, 0.75 );
		nodeVar23 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst4, 0.0 );
		let nodeConst5 = vec2<f32>( nodeVar21, 0.75 );
		nodeVar24 = textureSampleLevel( nodeUniform3, nodeUniform3_sampler, nodeConst5, 0.0 );
		nodeVar25 = mix( nodeVar23, nodeVar24, nodeVar20.z );
		let nodeConst6 = vec2<f32>( nodeVar22, 0.75 );
		nodeVar26 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst6, 0.0 ).xy;
		let nodeConst7 = vec2<f32>( nodeVar21, 0.75 );
		nodeVar27 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, nodeConst7, 0.0 ).xy;
		nodeVar28 = mix( nodeVar26, nodeVar27, nodeVar20.z );
		nodeVar29 = dot( nodeVar3, object.nodeUniform6 );
		nodeVar0 = ( nodeVar0 + ( ( ( ( ( ( ( ( ( ( nodeVar14.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar18, object.nodeUniform7 ) * atmoPolariser( nodeVar18, object.nodeUniform8 ) ) ) ) + ( vec3<f32>( nodeVar14.w, nodeVar17.x, nodeVar17.y ) * vec3<f32>( atmoCornetteShanks( nodeVar18, object.nodeUniform9 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar3, object.nodeUniform5, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform12 ) * vec3<f32>( object.nodeUniform13 ) ) + ( ( ( ( ( ( nodeVar25.xyz * vec3<f32>( object.nodeUniform14 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar29, object.nodeUniform7 ) * atmoPolariser( nodeVar29, object.nodeUniform8 ) ) ) ) + ( ( vec3<f32>( nodeVar25.w, nodeVar28.x, nodeVar28.y ) * vec3<f32>( object.nodeUniform15 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar29, object.nodeUniform9 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar3, object.nodeUniform6, object.nodeUniform10, ( object.nodeUniform11 * 0.017453292519943295 ) ) ) ) * object.nodeUniform16 ) * vec3<f32>( object.nodeUniform17 ) ) ) * vec3<f32>( nodeVar7.w ) ) + nodeVar7.xyz ) * vec3<f32>( ( sin( nodeVar2 ) * cos( nodeVar2 ) ) ) ) * vec3<f32>( 0.006135923151542565 ) ) );

	}


	// result

	output.color = vec4<f32>( ( nodeVar0 * vec3<f32>( object.nodeUniform18 ) ), 1.0 );

	return output;

}
