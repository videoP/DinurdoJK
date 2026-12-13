// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform4_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform4 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform11_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform11 : texture_3d<f32>;
@binding( 6 ) @group( 0 ) var nodeUniform21 : texture_storage_2d<rgba8unorm, write>;

struct cloudDeckMeanReadStruct {
	value : array< vec2<f32> >
};
@binding( 5 ) @group( 0 )
var<storage, read> cloudDeckMeanRead : cloudDeckMeanReadStruct;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : f32,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform5 : vec2<f32>,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec2<f32>,
	nodeUniform10 : f32,
	nodeUniform12 : f32,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : i32,
	nodeUniform17 : f32,
	nodeUniform18 : f32,
	nodeUniform19 : f32,
	nodeUniform22 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : f32;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec2<f32>;

// codes
fn cloudCastRay ( ground : vec2<f32>, ly : f32 ) -> vec2<f32> {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;
	var nodeVar7 : vec3<f32>;
	var nodeVar8 : f32;
	var nodeVar9 : f32;
	var nodeVar10 : f32;
	var nodeVar11 : f32;
	var nodeVar12 : f32;
	var nodeVar13 : f32;
	var nodeVar14 : vec3<f32>;
	var nodeVar15 : vec4<f32>;
	var nodeVar16 : vec2<f32>;
	var nodeVar17 : f32;
	var nodeVar18 : vec4<f32>;
	var nodeVar19 : f32;
	var nodeVar20 : f32;
	var nodeVar21 : vec4<f32>;
	var nodeVar22 : f32;
	var nodeVar23 : f32;

	nodeVar0 = vec3<f32>( object.nodeUniform0.x, ly, object.nodeUniform0.z );
	nodeVar1 = ( object.nodeUniform1 / ly );
	nodeVar2 = ( ( object.nodeUniform2 / 16.0 ) / ly );
	nodeVar3 = 0.0;

	if ( ( object.nodeUniform3 < 0.32 ) ) {

		nodeVar4 = ( object.nodeUniform3 * 1.53125 );

	} else {


		if ( ( object.nodeUniform3 < 0.8 ) ) {

			nodeVar5 = ( ( ( object.nodeUniform3 - 0.32 ) * 0.3541666666666667 ) + 0.49 );

		} else {

			nodeVar5 = ( ( ( object.nodeUniform3 - 0.8 ) * 1.7 ) + 0.66 );

		}

		nodeVar4 = nodeVar5;

	}

	nodeVar6 = nodeVar4;

	for ( var i : i32 = 0; i < 16; i ++ ) {

		nodeVar7 = ( vec3<f32>( ground.x, 0.0, ground.y ) + ( nodeVar0 * vec3<f32>( ( nodeVar1 + ( ( f32( i ) + 0.5 ) * nodeVar2 ) ) ) ) );
		nodeVar8 = ( ( ( nodeVar7.y + ( dot( nodeVar7.xz, nodeVar7.xz ) / 12720000.0 ) ) - object.nodeUniform1 ) / object.nodeUniform2 );
		nodeVar9 = 0.0;
		nodeVar10 = 0.0;
		nodeVar11 = 0.0;
		nodeVar12 = 0.0;
		nodeVar13 = 0.095;
		nodeVar14 = vec3<f32>( 0.0, 0.0, 0.0 );

		if ( ( ( ( nodeVar8 > -0.1 ) && ( nodeVar8 < 1.3 ) ) && ( nodeVar6 > 0.0 ) ) ) {

			nodeVar15 = textureSampleLevel( nodeUniform4, nodeUniform4_sampler, ( ( ( nodeVar7.xz + object.nodeUniform5 ) + object.nodeUniform6 ) / vec2<f32>( 28672.0 ) ), 0.0 );
			nodeVar16 = nodeVar15.xy;
			nodeVar12 = clamp( ( object.nodeUniform7 + ( ( nodeVar16.y - 0.5 ) * object.nodeUniform8 ) ), 0.0, 1.0 );
			nodeVar13 = mix( 0.2, 0.095, nodeVar12 );
			nodeVar17 = ( ( 1.0 - smoothstep( 0.0, 0.13, nodeVar8 ) ) * mix( 0.0, 0.54, nodeVar12 ) );
			nodeVar11 = smoothstep( ( nodeVar17 - 0.1 ), nodeVar17, nodeVar16.x );
			let nodeConst0 = ( ( ( nodeVar16.x + nodeVar6 ) - 1.0 ) + ( nodeVar6 * 0.9246 ) );

			if ( ( ( mix( ( ( smoothstep( 0.0, 0.15, nodeConst0 ) * ( ( smoothstep( 0.45, 0.95, nodeConst0 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst0, nodeVar12 ) >= ( nodeVar8 - nodeVar13 ) ) && ( nodeVar11 > 0.0 ) ) ) {

				let nodeConst1 = ( ( nodeVar7.xz + object.nodeUniform5 ) + object.nodeUniform6 );
				let nodeConst2 = ( object.nodeUniform9 * vec2<f32>( ( max( nodeVar8, 0.0 ) * 1750.0 ) ) );
				nodeVar14 = vec3<f32>( ( nodeConst1.x - nodeConst2.x ), ( ( nodeVar8 * object.nodeUniform2 ) - object.nodeUniform10 ), ( nodeConst1.y - nodeConst2.y ) );
				nodeVar18 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, ( nodeVar14 / vec3<f32>( 7168.0 ) ), vec2<f32>( 2.0, 2.0 ).x );
				let nodeConst3 = ( ( ( nodeVar16.x + nodeVar6 ) - 1.0 ) + ( ( dot( nodeVar18.xyz, vec3<f32>( 0.7, 0.41, 0.23 ) ) * 0.69 ) * nodeVar6 ) );
				nodeVar10 = mix( ( ( smoothstep( 0.0, 0.15, nodeConst3 ) * ( ( smoothstep( 0.45, 0.95, nodeConst3 ) * 0.92 ) + 0.07999999999999996 ) ) * 0.6 ), nodeConst3, nodeVar12 );
				nodeVar9 = ( ( smoothstep( ( - nodeVar13 ), nodeVar13, ( nodeVar10 - nodeVar8 ) ) * smoothstep( ( - nodeVar13 ), nodeVar13, nodeVar8 ) ) * nodeVar11 );
				

			}

			

		}

		nodeVar19 = 0.0;

		if ( ( nodeVar9 > 0.0 ) ) {

			nodeVar20 = mix( mix( 0.6, 0.24, nodeVar12 ), mix( 1.0, 2.15, nodeVar12 ), clamp( ( nodeVar8 / max( nodeVar10, 0.001 ) ), 0.0, 1.0 ) );
			nodeVar19 = nodeVar9;

			if ( ( min( ( nodeVar10 - nodeVar8 ), nodeVar8 ) < ( ( ( nodeVar20 * nodeVar6 ) * 0.173 ) + nodeVar13 ) ) ) {

				nodeVar21 = textureSampleLevel( nodeUniform11, nodeUniform11_sampler, ( nodeVar14 / vec3<f32>( 896.0 ) ), vec2<f32>( 2.0, 2.0 ).y );
				nodeVar22 = ( ( dot( nodeVar21.xyz, vec3<f32>( 0.113, 0.04, 0.02 ) ) * nodeVar20 ) * nodeVar6 );
				nodeVar19 = ( ( smoothstep( ( - nodeVar13 ), nodeVar13, ( ( nodeVar10 - nodeVar22 ) - nodeVar8 ) ) * smoothstep( ( - nodeVar13 ), nodeVar13, ( nodeVar8 - nodeVar22 ) ) ) * nodeVar11 );
				

			}

			

		}

		nodeVar3 = ( nodeVar3 + ( ( ( ( nodeVar19 * object.nodeUniform12 ) * 0.021111111111111112 ) * object.nodeUniform13 ) * nodeVar2 ) );

		if ( ( nodeVar3 > 12.0 ) ) {

			break;
			

		}


	}

	nodeVar23 = exp( ( - nodeVar3 ) );

	return vec2<f32>( nodeVar23, ( ( nodeVar23 * 0.8 ) + ( exp( ( nodeVar3 * -0.25 ) ) * 0.2 ) ) );

}




@compute @workgroup_size( 64, 1, 1 )
fn main( @builtin( global_invocation_id ) globalId : vec3<u32>,
	@builtin( workgroup_id ) workgroupId : vec3<u32>,
	@builtin( local_invocation_id ) localId : vec3<u32>,
	@builtin( num_workgroups ) numWorkgroups : vec3<u32> ) {

	// local vars
	

	// system
	instanceIndex = globalId.x
		+ globalId.y * ( 64 * numWorkgroups.x )
		+ globalId.z * ( 64 * numWorkgroups.x ) * ( 1 * numWorkgroups.y );

	// flow
	// code


	// flow -> Clouds.Shadow
	if ( instanceIndex >= object.nodeUniform22 ) { return; }

	let nodeConst0 = ( instanceIndex % 256u );
	let nodeConst1 = ( ( ( instanceIndex / 256u ) * 8u ) + u32( object.nodeUniform14 ) );
	nodeVar0 = ( ( ( ( ( vec2<f32>( f32( nodeConst0 ), f32( nodeConst1 ) ) + vec2<f32>( 0.5 ) ) / vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) ) * vec2<f32>( 12000.0 ) ) - object.nodeUniform5 );
	nodeVar1 = 1.0;
	nodeVar2 = 1.0;
	nodeVar3 = 1.0;

	if ( ( object.nodeUniform15 > 0.0 ) ) {

		nodeVar4 = f32( object.nodeUniform16 );
		nodeVar5 = 0.0;
		nodeVar6 = 0.0;
		nodeVar7 = 0.0;
		nodeVar8 = 0.0;
		nodeVar9 = 0.0;

		for ( var i : i32 = 0; i < object.nodeUniform16; i ++ ) {

			nodeVar10 = ( ( ( ( f32( i ) + 0.5 ) / nodeVar4 ) * 2.0 ) - 1.0 );
			nodeVar11 = sqrt( ( 1.0 - ( nodeVar10 * nodeVar10 ) ) );
			nodeVar12 = cloudCastRay( nodeVar0, max( ( object.nodeUniform0.y + ( nodeVar10 * object.nodeUniform17 ) ), 0.08 ) );
			nodeVar5 = ( nodeVar5 + ( nodeVar12.y * nodeVar11 ) );
			nodeVar6 = ( nodeVar6 + ( nodeVar12.x * nodeVar11 ) );
			nodeVar7 = ( nodeVar7 + nodeVar11 );

			if ( ( ( abs( nodeVar10 ) * nodeVar4 ) < 2.0 ) ) {

				nodeVar8 = ( nodeVar8 + nodeVar12.y );
				nodeVar9 = ( nodeVar9 + 1.0 );
				

			}


		}

		nodeVar13 = ( nodeVar5 / nodeVar7 );
		nodeVar1 = mix( 1.0, nodeVar13, object.nodeUniform15 );
		nodeVar2 = mix( 1.0, mix( nodeVar13, ( nodeVar8 / nodeVar9 ), object.nodeUniform18 ), object.nodeUniform15 );
		nodeVar3 = mix( 1.0, ( nodeVar6 / nodeVar7 ), object.nodeUniform15 );
		

	}

	nodeVar14 = ( ( 1.0 - object.nodeUniform15 ) * object.nodeUniform19 );
	nodeVar15 = cloudDeckMeanRead.value[ 64u ];
	nodeVar1 = ( nodeVar1 + ( nodeVar14 * ( nodeVar15.x - 1.0 ) ) );
	nodeVar2 = ( nodeVar2 + ( nodeVar14 * ( nodeVar15.x - 1.0 ) ) );
	nodeVar3 = ( nodeVar3 + ( nodeVar14 * ( nodeVar15.y - 1.0 ) ) );
	textureStore( nodeUniform21, vec2<u32>( vec2<i32>( i32( nodeConst0 ), i32( nodeConst1 ) ) ), vec4<f32>( nodeVar1, nodeVar2, nodeVar3, 1.0 ) );

	

}
