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

struct objectStruct {
	nodeUniform0 : f32,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : f32,
	nodeUniform7 : mat4x4<f32>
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
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec4<f32>;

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




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = nodeVarying4;
	nodeVar1 = ( ( ( nodeVar0.y - 0.0078125 ) * 1.0158730158730158 ) * 1132.2543883774529 );
	nodeVar2 = sqrt( ( ( nodeVar1 * nodeVar1 ) + 40449600.0 ) );
	nodeVar3 = mix( ( 6460.0 - nodeVar2 ), ( nodeVar1 + 1132.2543883774529 ), ( ( nodeVar0.x - 0.001953125 ) * 1.003921568627451 ) );

	if ( ( nodeVar3 == 0.0 ) ) {

		nodeVar4 = 1.0;

	} else {

		nodeVar4 = ( ( ( 1281999.9999999998 - ( nodeVar1 * nodeVar1 ) ) - ( nodeVar3 * nodeVar3 ) ) / max( ( ( nodeVar2 * nodeVar3 ) * 2.0 ), 0.000001 ) );

	}

	nodeVar5 = clamp( nodeVar4, -1.0, 1.0 );
	nodeVar6 = vec3<f32>( 0.0, nodeVar2, 0.0 );
	nodeVar7 = vec3<f32>( sqrt( max( ( 1.0 - ( nodeVar5 * nodeVar5 ) ), 0.0 ) ), nodeVar5, 0.0 );
	nodeVar8 = ( max( atmoRaySphereNearest( nodeVar6, nodeVar7, 6460.0 ), 0.0 ) / 40.0 );
	nodeVar9 = vec3<f32>( 0.0, 0.0, 0.0 );

	for ( var i : i32 = 0; i < 40; i ++ ) {

		nodeVar10 = ( length( ( nodeVar6 + ( nodeVar7 * vec3<f32>( ( ( f32( i ) + 0.5 ) * nodeVar8 ) ) ) ) ) - 6360.0 );
		nodeVar11 = atmoMediumScattering( nodeVar10, object.nodeUniform0, ( object.nodeUniform1 * object.nodeUniform2 ) );
		nodeVar9 = ( nodeVar9 + ( atmoExtinction( nodeVar10, nodeVar11.xyz, nodeVar11.w, object.nodeUniform3, object.nodeUniform4 ) * vec3<f32>( nodeVar8 ) ) );

	}


	// result

	output.color = vec4<f32>( exp( ( - nodeVar9 ) ), 1.0 );

	return output;

}
