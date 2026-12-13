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

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : f32,
	nodeUniform6 : vec3<f32>,
	nodeUniform9 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : vec3<f32>;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec3<f32>;
var<private> nodeVar22 : vec3<f32>;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec3<f32>;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : vec3<f32>;
var<private> nodeVar28 : vec3<f32>;
var<private> nodeVar29 : vec3<f32>;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec4<f32>;

// codes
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

	nodeVar0 = ( ( nodeVarying4 - vec2<f32>( 0.0026041666666666665, 0.015625 ) ) * vec2<f32>( 1.0052356020942408, 1.032258064516129 ) );
	nodeVar1 = ( ( nodeVar0.x * 2.0 ) - 1.0 );
	nodeVar2 = ( nodeVar1 * abs( nodeVar1 ) );
	nodeVar3 = vec3<f32>( 0.0, nodeVar2, ( - sqrt( max( ( 1.0 - ( nodeVar2 * nodeVar2 ) ), 0.0 ) ) ) );
	nodeVar4 = vec3<f32>( 0.0, ( ( clamp( nodeVar0.y, 0.001, 0.999 ) * 100.0 ) + 6360.0 ), 0.0 );
	nodeVar5 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar6 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar7 = vec3<f32>( 1.0, 1.0, 1.0 );
	nodeVar8 = vec3<f32>( 0.0, 0.0, 0.0 );
	nodeVar9 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 64; i ++ ) {

		for ( var j : i32 = 0; j < 20; j ++ ) {

			nodeVar10 = ( ( ( f32( ( i % 8 ) ) + 0.5 ) / 8.0 ) * 6.283185307179586 );
			nodeVar11 = acos( ( 1.0 - ( ( ( f32( ( i / 8 ) ) + 0.5 ) / 8.0 ) * 2.0 ) ) );
			nodeVar12 = vec3<f32>( ( cos( nodeVar10 ) * sin( nodeVar11 ) ), cos( nodeVar11 ), ( sin( nodeVar10 ) * sin( nodeVar11 ) ) );
			nodeVar13 = atmoRaySphereNearest( nodeVar4, nodeVar12, 6360.0 );

			if ( ( nodeVar13 > 0.0 ) ) {

				nodeVar14 = nodeVar13;

			} else {

				nodeVar14 = atmoRaySphereNearest( nodeVar4, nodeVar12, 6460.0 );

			}

			nodeVar15 = nodeVar14;
			nodeVar16 = ( nodeVar15 / 20.0 );

			if ( ( j == 0 ) ) {

				nodeVar7 = vec3<f32>( 1.0, 1.0, 1.0 );
				nodeVar8 = vec3<f32>( 0.0, 0.0, 0.0 );
				nodeVar9 = vec3<f32>( 0.0, 0.0, 0.0 );
				

			}

			nodeVar17 = ( nodeVar4 + ( nodeVar12 * vec3<f32>( ( ( f32( j ) + 0.3 ) * nodeVar16 ) ) ) );
			nodeVar18 = length( nodeVar17 );
			nodeVar19 = ( nodeVar18 - 6360.0 );
			nodeVar20 = atmoMediumScattering( nodeVar19, object.nodeUniform0, ( object.nodeUniform1 * object.nodeUniform2 ) );
			nodeVar21 = atmoExtinction( nodeVar19, nodeVar20.xyz, nodeVar20.w, object.nodeUniform3, object.nodeUniform4 );
			nodeVar22 = ( nodeVar20.xyz + vec3<f32>( nodeVar20.w ) );
			nodeVar23 = dot( ( nodeVar17 / vec3<f32>( nodeVar18 ) ), nodeVar3 );
			let nodeConst0 = atmoTransmittanceUV( nodeVar18, nodeVar23 );
			nodeVar24 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst0, 0.0 );
			nodeVar25 = nodeVar24.xyz;

			if ( ( atmoRaySphereNearest( nodeVar17, nodeVar3, 6360.0 ) > 0.0 ) ) {

				nodeVar26 = 0.0;

			} else {

				nodeVar26 = 1.0;

			}

			nodeVar27 = ( ( ( nodeVar25 * vec3<f32>( nodeVar26 ) ) * nodeVar22 ) * vec3<f32>( 0.07957747154594767 ) );
			nodeVar28 = exp( ( - ( nodeVar21 * vec3<f32>( nodeVar16 ) ) ) );
			nodeVar29 = ( ( nodeVar7 * vec3<f32>( nodeVar16 ) ) * atmoStepShare( ( nodeVar21 * vec3<f32>( nodeVar16 ) ) ) );
			nodeVar8 = ( nodeVar8 + ( nodeVar27 * nodeVar29 ) );
			nodeVar9 = ( nodeVar9 + ( nodeVar22 * nodeVar29 ) );
			nodeVar7 = ( nodeVar7 * nodeVar28 );

			if ( ( j == 19 ) ) {


				if ( ( nodeVar13 > 0.0 ) ) {

					nodeVar30 = dot( normalize( ( nodeVar4 + ( nodeVar12 * vec3<f32>( nodeVar15 ) ) ) ), nodeVar3 );
					let nodeConst1 = atmoTransmittanceUV( 6360.0, nodeVar30 );
					nodeVar31 = textureSampleLevel( nodeUniform5, nodeUniform5_sampler, nodeConst1, 0.0 );
					nodeVar8 = ( nodeVar8 + ( ( ( ( nodeVar31.xyz * nodeVar7 ) * vec3<f32>( max( nodeVar30, 0.0 ) ) ) * object.nodeUniform6 ) / vec3<f32>( 3.141592653589793 ) ) );
					

				}

				nodeVar5 = ( nodeVar5 + nodeVar8 );
				nodeVar6 = ( nodeVar6 + nodeVar9 );
				

			}


		}

	}


	// result

	output.color = vec4<f32>( ( ( nodeVar5 / vec3<f32>( 64.0 ) ) / max( ( vec3<f32>( 1.0, 1.0, 1.0 ) - ( nodeVar6 / vec3<f32>( 64.0 ) ) ), vec3<f32>( 0.0001, 0.0001, 0.0001 ) ) ), 1.0 );

	return output;

}
