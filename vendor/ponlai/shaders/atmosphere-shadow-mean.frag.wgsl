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
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform5 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec3<f32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;

// codes
fn atmoShadowChord ( h : f32, mu : f32, muL : f32, dL : f32, T : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = max( ( 1.0 - ( dL * dL ) ), 0.000001 );
	nodeVar2 = ( nodeVar0 * ( mu - ( muL * dL ) ) );
	nodeVar3 = ( nodeVar0 * muL );
	nodeVar4 = ( ( h * ( nodeVar0 + 6360.0 ) ) - ( nodeVar3 * nodeVar3 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - ( nodeVar1 * nodeVar4 ) );
	nodeVar6 = sqrt( max( nodeVar5, 0.0 ) );
	nodeVar7 = max( ( ( ( - nodeVar2 ) - nodeVar6 ) / nodeVar1 ), 0.0 );
	nodeVar8 = min( ( ( ( - nodeVar2 ) + nodeVar6 ) / nodeVar1 ), T );
	nodeVar9 = step( 0.0, dL );
	nodeVar10 = ( ( - nodeVar3 ) / mix( min( dL, -0.000001 ), max( dL, 0.000001 ), nodeVar9 ) );
	nodeVar11 = ( min( nodeVar8, nodeVar10 ) - nodeVar7 );
	nodeVar12 = ( nodeVar8 - max( nodeVar7, nodeVar10 ) );

	return ( max( mix( nodeVar12, nodeVar11, nodeVar9 ), 0.0 ) * step( 0.0, nodeVar5 ) );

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


fn atmoLitShare ( h : f32, dir : vec3<f32>, light : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : f32;
	var nodeVar8 : f32;
	var nodeVar9 : vec3<f32>;
	var nodeVar10 : vec3<f32>;
	var nodeVar11 : f32;

	nodeVar0 = ( h + 6360.0 );
	nodeVar1 = dir.y;
	nodeVar2 = ( nodeVar0 * nodeVar1 );
	nodeVar3 = ( ( - nodeVar2 ) + sqrt( max( ( ( nodeVar2 * nodeVar2 ) + ( ( 6460.0 - nodeVar0 ) * ( nodeVar0 + 6460.0 ) ) ), 0.0 ) ) );
	nodeVar4 = ( h * ( nodeVar0 + 6360.0 ) );
	nodeVar5 = ( ( nodeVar2 * nodeVar2 ) - nodeVar4 );
	nodeVar6 = ( nodeVar4 / max( ( ( - nodeVar2 ) + sqrt( max( nodeVar5, 0.0 ) ) ), 1e-9 ) );
	nodeVar7 = ( step( 0.0, nodeVar5 ) * step( nodeVar2, 0.0 ) );
	nodeVar8 = max( mix( nodeVar3, min( nodeVar3, nodeVar6 ), nodeVar7 ), 0.000001 );
	nodeVar9 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );
	nodeVar10 = ( ( nodeVar9 / vec3<f32>( max( length( nodeVar9 ), 0.000001 ) ) ) * vec3<f32>( 0.004675 ) );
	nodeVar11 = 0.0;
	let nodeConst0 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst0.y, dot( dir, nodeConst0 ), nodeVar8 ) * 0.1955 ) );
	let nodeConst1 = normalize( ( light + ( nodeVar10 * vec3<f32>( -0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst1.y, dot( dir, nodeConst1 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst2 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.244 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst2.y, dot( dir, nodeConst2 ), nodeVar8 ) * 0.3045 ) );
	let nodeConst3 = normalize( ( light + ( nodeVar10 * vec3<f32>( 0.705 ) ) ) );
	nodeVar11 = ( nodeVar11 + ( atmoShadowChord( h, nodeVar1, nodeConst3.y, dot( dir, nodeConst3 ), nodeVar8 ) * 0.1955 ) );

	return clamp( ( 1.0 - ( nodeVar11 / nodeVar8 ) ), 0.0, 1.0 );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = floor( ( nodeVarying4 * vec2<f32>( 256.0, 64.0 ) ) );
	nodeVar1 = floor( ( nodeVar0.y / 32.0 ) );
	nodeVar2 = ( ( nodeVar0.y - ( nodeVar1 * 32.0 ) ) / 31.0 );
	nodeVar3 = ( ( ( ( nodeVar2 * nodeVar2 ) * ( nodeVar2 * nodeVar2 ) ) * ( object.nodeUniform0 - 0.002 ) ) + 0.002 );
	nodeVar4 = atmoTexelMu( ( nodeVar0.x + 0.5 ), ( nodeVar3 + 6360.0 ), 256.0 );
	nodeVar5 = vec3<f32>( sqrt( max( ( 1.0 - ( nodeVar4 * nodeVar4 ) ), 0.0 ) ), nodeVar4, 0.0 );

	if ( ( nodeVar1 < 0.5 ) ) {

		nodeVar6 = object.nodeUniform1.y;

	} else {

		nodeVar6 = object.nodeUniform2.y;

	}

	nodeVar7 = nodeVar6;
	nodeVar8 = sqrt( max( ( 1.0 - ( nodeVar7 * nodeVar7 ) ), 0.0 ) );
	nodeVar9 = 0.0;

	for ( var i : i32 = 0; i < 16; i ++ ) {

		nodeVar10 = ( ( f32( i ) + 0.5 ) * 0.19634954084936207 );
		nodeVar9 = ( nodeVar9 + atmoLitShare( nodeVar3, nodeVar5, vec3<f32>( ( nodeVar8 * cos( nodeVar10 ) ), nodeVar7, ( nodeVar8 * sin( nodeVar10 ) ) ) ) );

	}


	// result

	output.color = vec4<f32>( ( nodeVar9 / 16.0 ), 0.0, 0.0, 1.0 );

	return output;

}
