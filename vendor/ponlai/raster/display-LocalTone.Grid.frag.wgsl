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
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : i32;
var<private> nodeVar2 : vec2<i32>;
var<private> nodeVar3 : bool;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec2<i32>;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec2<i32>( fragCoord.xy );
	nodeVar1 = ( nodeVar0.y / 32 );
	nodeVar2 = ( ( vec2<i32>( nodeVar0.x, ( nodeVar0.y - ( nodeVar1 * 32 ) ) ) * vec2<i32>( 4 ) ) - vec2<i32>( 2 ) );
	nodeVar3 = ( nodeVar1 == 64 );
	nodeVar4 = vec2<f32>( 0.0, 0.0 );

	for ( var i : i32 = 0; i < 8; i ++ ) {

		for ( var j : i32 = 0; j < 8; j ++ ) {

			nodeVar5 = ( nodeVar2 + vec2<i32>( j, i ) );

			if ( ( ( ( ( nodeVar5.x >= 0 ) && ( nodeVar5.y >= 0 ) ) && ( nodeVar5.x < 256 ) ) && ( nodeVar5.y < 128 ) ) ) {

				nodeVar6 = 1.0;

			} else {

				nodeVar6 = 0.0;

			}

			nodeVar7 = nodeVar6;
			nodeVar8 = textureLoad( nodeUniform0, vec2<i32>( clamp( vec2<f32>( nodeVar5 ), vec2<f32>( 0.0, 0.0 ), vec2<f32>( 255.0, 127.0 ) ) ), u32( 0u ) );
			nodeVar9 = nodeVar8;
			nodeVar10 = ( ( f32( j ) * 2.0 ) + -7.5 );
			nodeVar11 = ( ( f32( i ) * 2.0 ) + -7.5 );
			nodeVar12 = ( ( max( ( 1.0 - abs( ( ( nodeVar10 + 0.0 ) / 8.0 ) ) ), 0.0 ) * max( ( 1.0 - abs( ( ( nodeVar11 + 0.0 ) / 8.0 ) ) ), 0.0 ) ) * nodeVar7 );
			nodeVar13 = ( ( ( clamp( nodeVar9.x, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 ) - f32( nodeVar1 ) );

			if ( nodeVar3 ) {

				nodeVar14 = nodeVar12;

			} else {

				nodeVar14 = ( nodeVar12 * ( ( ( max( ( 1.0 - abs( ( nodeVar13 + 1.0 ) ) ), 0.0 ) + ( max( ( 1.0 - abs( nodeVar13 ) ), 0.0 ) * 2.0 ) ) + max( ( 1.0 - abs( ( nodeVar13 - 1.0 ) ) ), 0.0 ) ) * 0.25 ) );

			}

			nodeVar4 = ( nodeVar4 + vec2<f32>( ( nodeVar9.x * nodeVar14 ), nodeVar14 ) );
			nodeVar15 = ( ( max( ( 1.0 - abs( ( ( nodeVar10 + 1.0 ) / 8.0 ) ) ), 0.0 ) * max( ( 1.0 - abs( ( ( nodeVar11 + 0.0 ) / 8.0 ) ) ), 0.0 ) ) * nodeVar7 );
			nodeVar16 = ( ( ( clamp( nodeVar9.y, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 ) - f32( nodeVar1 ) );

			if ( nodeVar3 ) {

				nodeVar17 = nodeVar15;

			} else {

				nodeVar17 = ( nodeVar15 * ( ( ( max( ( 1.0 - abs( ( nodeVar16 + 1.0 ) ) ), 0.0 ) + ( max( ( 1.0 - abs( nodeVar16 ) ), 0.0 ) * 2.0 ) ) + max( ( 1.0 - abs( ( nodeVar16 - 1.0 ) ) ), 0.0 ) ) * 0.25 ) );

			}

			nodeVar4 = ( nodeVar4 + vec2<f32>( ( nodeVar9.y * nodeVar17 ), nodeVar17 ) );
			nodeVar18 = ( ( max( ( 1.0 - abs( ( ( nodeVar10 + 0.0 ) / 8.0 ) ) ), 0.0 ) * max( ( 1.0 - abs( ( ( nodeVar11 + 1.0 ) / 8.0 ) ) ), 0.0 ) ) * nodeVar7 );
			nodeVar19 = ( ( ( clamp( nodeVar9.z, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 ) - f32( nodeVar1 ) );

			if ( nodeVar3 ) {

				nodeVar20 = nodeVar18;

			} else {

				nodeVar20 = ( nodeVar18 * ( ( ( max( ( 1.0 - abs( ( nodeVar19 + 1.0 ) ) ), 0.0 ) + ( max( ( 1.0 - abs( nodeVar19 ) ), 0.0 ) * 2.0 ) ) + max( ( 1.0 - abs( ( nodeVar19 - 1.0 ) ) ), 0.0 ) ) * 0.25 ) );

			}

			nodeVar4 = ( nodeVar4 + vec2<f32>( ( nodeVar9.z * nodeVar20 ), nodeVar20 ) );
			nodeVar21 = ( ( max( ( 1.0 - abs( ( ( nodeVar10 + 1.0 ) / 8.0 ) ) ), 0.0 ) * max( ( 1.0 - abs( ( ( nodeVar11 + 1.0 ) / 8.0 ) ) ), 0.0 ) ) * nodeVar7 );
			nodeVar22 = ( ( ( clamp( nodeVar9.w, -10.0, 6.0 ) - -10.0 ) / 0.25396825396825395 ) - f32( nodeVar1 ) );

			if ( nodeVar3 ) {

				nodeVar23 = nodeVar21;

			} else {

				nodeVar23 = ( nodeVar21 * ( ( ( max( ( 1.0 - abs( ( nodeVar22 + 1.0 ) ) ), 0.0 ) + ( max( ( 1.0 - abs( nodeVar22 ) ), 0.0 ) * 2.0 ) ) + max( ( 1.0 - abs( ( nodeVar22 - 1.0 ) ) ), 0.0 ) ) * 0.25 ) );

			}

			nodeVar4 = ( nodeVar4 + vec2<f32>( ( nodeVar9.w * nodeVar23 ), nodeVar23 ) );

		}

	}


	// result

	output.color = vec4<f32>( ( nodeVar4 / vec2<f32>( 64.0 ) ), 0.0, 1.0 );

	return output;

}
