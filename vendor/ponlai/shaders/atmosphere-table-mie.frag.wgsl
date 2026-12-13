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
@binding( 1 ) @group( 1 ) var nodeUniform5_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform5 : texture_2d<f32>;
@binding( 3 ) @group( 1 ) var nodeUniform6_sampler : sampler;
@binding( 4 ) @group( 1 ) var nodeUniform6 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : f32,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec3<f32>;
var<private> nodeVar19 : vec3<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : vec4<f32>;

// codes
fn atmoUnitMuS ( u : f32 ) -> f32 {

	


	return ( ( ( - log( ( 1.0 - ( u * 0.980298312423489 ) ) ) ) - 0.9270509831248421 ) / 3.0 );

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


fn atmoRaySphereNearest ( ro : vec3<f32>, rd : vec3<f32>, radius : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;

	nodeVar0 = dot( ro, rd );
	nodeVar1 = length( ro );
	nodeVar2 = ( ( nodeVar1 - radius ) * ( nodeVar1 + radius ) );
	nodeVar3 = ( ( nodeVar0 * nodeVar0 ) - nodeVar2 );
	let nodeConst0 = sqrt( max( nodeVar3, 0.0 ) );
	nodeVar4 = ( ( - nodeVar0 ) - nodeConst0 );
	nodeVar5 = ( ( - nodeVar0 ) + nodeConst0 );

	if ( ( nodeVar3 < 0.0 ) ) {

		nodeVar6 = -1.0;

	} else {


		if ( ( nodeVar4 > 0.0 ) ) {

			nodeVar7 = nodeVar4;

		} else {


			if ( ( nodeVar5 > 0.0 ) ) {

				nodeVar8 = nodeVar5;

			} else {

				nodeVar8 = -1.0;

			}

			nodeVar7 = nodeVar8;

		}

		nodeVar6 = nodeVar7;

	}


	return nodeVar6;

}


fn atmoMediumScattering ( h : f32, rayleighScale : f32, mieScale : f32 ) -> vec4<f32> {

	


	return vec4<f32>( ( ( vec3<f32>( 0.005802, 0.013558, 0.0331 ) * vec3<f32>( exp( ( ( - h ) / 8.0 ) ) ) ) * vec3<f32>( rayleighScale ) ), ( ( exp( ( ( - h ) / 1.2 ) ) * 0.003996 ) * mieScale ) );

}


fn atmoExtinction ( h : f32, ray : vec3<f32>, mie : f32, ozoneBands : vec3<f32>, ozoneScale : f32 ) -> vec3<f32> {

	


	return ( ( ray + vec3<f32>( ( mie * 1.1111111111111112 ) ) ) + ( ( ozoneBands * vec3<f32>( max( ( 1.0 - ( abs( ( h - 25.0 ) ) / 15.0 ) ), 0.0 ) ) ) * vec3<f32>( ozoneScale ) ) );

}


fn atmoTransmittanceUV ( r : f32, mu : f32 ) -> vec2<f32> {

	var nodeVar0 : f32;

	nodeVar0 = sqrt( max( ( ( r * r ) - 40449600.0 ), 0.0 ) );
	let nodeConst0 = ( 6460.0 - r );

	return vec2<f32>( ( ( ( ( max( ( ( - ( r * mu ) ) + sqrt( max( ( ( ( r * r ) * ( ( mu * mu ) - 1.0 ) ) + 41731600.0 ), 0.0 ) ) ), 0.0 ) - nodeConst0 ) / max( ( ( nodeVar0 + 1132.2543883774529 ) - nodeConst0 ), 0.000001 ) ) * 0.99609375 ) + 0.001953125 ), ( ( ( nodeVar0 / 1132.2543883774529 ) * 0.984375 ) + 0.0078125 ) );

}


fn atmoStepShare ( x : vec3<f32> ) -> vec3<f32> {

	


	return mix( ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - ( x * vec3<f32>( 0.5 ) ) ) + ( ( x * x ) / vec3<f32>( 6.0 ) ) ), ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - exp( ( - x ) ) ) / max( x, vec3<f32>( 1e-30, 1e-30, 1e-30 ) ) ), step( vec3<f32>( 0.01, 0.01, 0.01 ), x ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = floor( ( nodeVarying4 * vec2<f32>( 1869.0, 96.0 ) ) );
	nodeVar1 = floor( ( nodeVar0.x / 89.0 ) );
	nodeVar2 = atmoUnitMuS( ( ( nodeVar0.x - ( nodeVar1 * 89.0 ) ) / 88.0 ) );
	let nodeConst0 = ( nodeVar1 / 20.0 );
	nodeVar3 = ( ( ( nodeConst0 * nodeConst0 ) * 100.0 ) + 6360.0 );
	nodeVar4 = atmoTexelMu( ( nodeVar0.y + 0.5 ), nodeVar3, 96.0 );
	nodeVar5 = sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) );
	nodeVar6 = vec3<f32>( 0.0, nodeVar3, 0.0 );
	nodeVar7 = vec3<f32>( sqrt( max( ( 1.0 - ( nodeVar4 * nodeVar4 ) ), 0.0 ) ), nodeVar4, 0.0 );

	if ( ( nodeVar4 < ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar3 * nodeVar3 ) ) ), 0.0 ) ) ) ) ) {

		nodeVar8 = max( ( ( - ( nodeVar3 * nodeVar4 ) ) - sqrt( max( ( ( ( nodeVar3 * nodeVar3 ) * ( ( nodeVar4 * nodeVar4 ) - 1.0 ) ) + 40449600.0 ), 0.0 ) ) ), 0.0 );

	} else {

		nodeVar8 = max( atmoRaySphereNearest( nodeVar6, nodeVar7, 6460.0 ), 0.0 );

	}

	nodeVar9 = nodeVar8;
	nodeVar10 = vec3<f32>( 1.0, 1.0, 1.0 );
	nodeVar11 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar12 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 32; i ++ ) {

		for ( var j : i32 = 0; j < 8; j ++ ) {

			let nodeConst1 = ( ( f32( i ) + 1.0 ) / 32.0 );
			let nodeConst2 = ( ( nodeConst1 * nodeConst1 ) * nodeVar9 );
			let nodeConst3 = ( f32( i ) / 32.0 );
			let nodeConst4 = ( ( nodeConst3 * nodeConst3 ) * nodeVar9 );
			nodeVar13 = ( nodeConst2 - nodeConst4 );
			nodeVar14 = ( nodeVar6 + ( nodeVar7 * vec3<f32>( mix( nodeConst4, nodeConst2, 0.3 ) ) ) );
			nodeVar15 = length( nodeVar14 );
			nodeVar16 = max( ( nodeVar15 - 6360.0 ), 0.0 );
			nodeVar17 = atmoMediumScattering( nodeVar16, object.nodeUniform0, ( object.nodeUniform1 * object.nodeUniform2 ) );
			nodeVar18 = atmoExtinction( nodeVar16, nodeVar17.xyz, nodeVar17.w, object.nodeUniform3, object.nodeUniform4 );
			let nodeConst5 = ( ( f32( j ) + 0.5 ) * 0.39269908169872414 );
			nodeVar19 = vec3<f32>( ( nodeVar5 * cos( nodeConst5 ) ), nodeVar2, ( nodeVar5 * sin( nodeConst5 ) ) );
			nodeVar20 = dot( ( nodeVar14 / vec3<f32>( nodeVar15 ) ), nodeVar19 );
			let nodeConst6 = atmoTransmittanceUV( nodeVar15, nodeVar20 );
			nodeVar21 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst6, 0.0 );

			if ( ( atmoRaySphereNearest( nodeVar14, nodeVar19, 6360.0 ) > 0.0 ) ) {

				nodeVar22 = 0.0;

			} else {

				nodeVar22 = 1.0;

			}

			nodeVar23 = ( nodeVar21.xyz * vec3<f32>( nodeVar22 ) );
			nodeVar24 = exp( ( - ( nodeVar18 * vec3<f32>( nodeVar13 ) ) ) );
			nodeVar25 = ( ( ( nodeVar10 * vec3<f32>( nodeVar13 ) ) * atmoStepShare( ( nodeVar18 * vec3<f32>( nodeVar13 ) ) ) ) * vec3<f32>( 0.125 ) );
			let nodeConst7 = ( ( vec2<f32>( ( ( ( sign( nodeVar20 ) * sqrt( abs( nodeVar20 ) ) ) * 0.5 ) + 0.5 ), ( ( nodeVar15 - 6360.0 ) / 100.0 ) ) * vec2<f32>( 0.9947916666666666, 0.96875 ) ) + vec2<f32>( 0.0026041666666666665, 0.015625 ) );
			nodeVar26 = textureSampleLevel( nodeUniform6, nodeUniform6_sampler, nodeConst7, 0.0 );
			nodeVar11 = ( nodeVar11 + ( ( ( nodeVar23 * nodeVar17.xyz ) + ( ( nodeVar26.xyz * vec3<f32>( 12.566370614359172 ) ) * ( nodeVar17.xyz + vec3<f32>( nodeVar17.w ) ) ) ) * nodeVar25 ) );
			nodeVar12 = ( nodeVar12 + ( ( nodeVar23 * vec3<f32>( nodeVar17.w ) ) * nodeVar25 ) );

			if ( ( j == 7 ) ) {

				nodeVar10 = ( nodeVar10 * nodeVar24 );
				

			}


		}

	}


	// result

	output.color = vec4<f32>( nodeVar12.y, nodeVar12.z, 0.0, 1.0 );

	return output;

}
