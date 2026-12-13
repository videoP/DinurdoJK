// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform10_sampler : sampler_comparison;
@binding( 2 ) @group( 0 ) var nodeUniform10 : texture_depth_2d_array;
@binding( 3 ) @group( 0 ) var nodeUniform14_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform14 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform26_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform26 : texture_3d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform29 : texture_storage_3d<rgba16float, write>;

struct objectStruct {
	nodeUniform0 : vec3<f32>,
	nodeUniform1 : i32,
	nodeUniform2 : mat4x4<f32>,
	nodeUniform3 : mat4x4<f32>,
	nodeUniform4 : vec3<f32>,
	nodeUniform5 : vec4<f32>,
	nodeUniform6 : mat4x4<f32>,
	nodeUniform7 : mat4x4<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : vec2<f32>,
	nodeUniform11 : f32,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform15 : vec2<f32>,
	nodeUniform16 : vec4<f32>,
	nodeUniform17 : vec3<f32>,
	nodeUniform18 : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : f32,
	nodeUniform23 : f32,
	nodeUniform24 : vec2<f32>,
	nodeUniform25 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : mat4x4<f32>,
	nodeUniform30 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : i32;
var<private> nodeVar1 : i32;
var<private> nodeVar2 : i32;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec3<f32>;
var<private> nodeVar7 : vec3<f32>;
var<private> nodeVar8 : vec3<f32>;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec3<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec3<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : vec2<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : vec2<f32>;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : vec2<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : vec2<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec3<f32>;
var<private> nodeVar40 : vec3<f32>;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec3<f32>;
var<private> nodeVar43 : vec4<f32>;

// codes
fn hazeGradientNoise ( p : vec2<f32> ) -> f32 {

	


	return fract( ( fract( dot( p, vec2<f32>( 0.06711056, 0.00583715 ) ) ) * 52.9829189 ) );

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


	// flow -> Haze.Shadow0
	if ( instanceIndex >= object.nodeUniform30 ) { return; }


	if ( ( instanceIndex < 921600u ) ) {

		nodeVar0 = i32( ( instanceIndex % 160u ) );
		nodeVar1 = i32( ( ( instanceIndex / 160u ) % 90u ) );
		nodeVar2 = i32( ( instanceIndex / 14400u ) );
		nodeVar3 = vec3<f32>( f32( nodeVar0 ), f32( nodeVar1 ), f32( nodeVar2 ) );
		nodeVar4 = fract( ( object.nodeUniform0 + vec3<f32>( hazeGradientNoise( ( nodeVar3.xy + vec2<f32>( ( nodeVar3.z * 5.588238 ) ) ) ), hazeGradientNoise( ( ( nodeVar3.yx + vec2<f32>( ( nodeVar3.z * 7.123 ) ) ) + vec2<f32>( 17.3 ) ) ), hazeGradientNoise( vec2<f32>( ( ( nodeVar3.z * 3.17 ) + nodeVar3.x ), ( ( nodeVar3.y * 1.91 ) + 41.7 ) ) ) ) ) );
		nodeVar5 = vec2<f32>( 0.0, 0.0 );

		for ( var i : i32 = 0; i < object.nodeUniform1; i ++ ) {

			let nodeConst0 = fract( ( nodeVar4 + ( vec3<f32>( 0.8191725, 0.6710436, 0.5497005 ) * vec3<f32>( f32( i ) ) ) ) );
			let nodeConst1 = ( ( nodeVar3.xy + nodeConst0.xy ) / vec2<f32>( 160.0, 90.0 ) );
			let nodeConst2 = ( object.nodeUniform2 * vec4<f32>( ( ( nodeConst1.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst1.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ) );
			nodeVar6 = normalize( ( nodeConst2.xyz / vec3<f32>( nodeConst2.w ) ) );
			nodeVar7 = normalize( ( object.nodeUniform3 * vec4<f32>( nodeVar6, 0.0 ) ).xyz );
			nodeVar8 = ( object.nodeUniform4 + ( nodeVar7 * vec3<f32>( ( ( object.nodeUniform5.x + ( ( object.nodeUniform5.y * ( exp2( ( ( nodeVar3.z + nodeConst0.z ) * object.nodeUniform5.w ) ) - 1.0 ) ) / ( object.nodeUniform5.z - 1.0 ) ) ) / ( - nodeVar6.z ) ) ) ) );
			nodeVar9 = ( object.nodeUniform6 * vec4<f32>( nodeVar8, 1.0 ) ).xyz;
			let nodeConst3 = vec3<f32>( nodeVar9.xy, min( nodeVar9.z, 0.99999 ) );
			nodeVar10 = ( object.nodeUniform7 * vec4<f32>( nodeConst3, 1.0 ) ).xyz;
			nodeVar11 = 1.0;

			if ( ( ( ( ( ( ( ( nodeVar10.x >= 0.0 ) && ( nodeVar10.y >= 0.0 ) ) && ( nodeVar10.x <= 1.0 ) ) && ( nodeVar10.y <= 1.0 ) ) && ( nodeVar10.z >= 0.0 ) ) && ( nodeVar10.z <= 1.0 ) ) && ( object.nodeUniform8 < 1.0 ) ) ) {

				nodeVar12 = max( object.nodeUniform9, vec2<f32>( 1.0, 1.0 ) );
				nodeVar13 = fract( ( ( nodeVar10.xy * nodeVar12 ) - vec2<f32>( 0.5 ) ) );
				nodeVar14 = vec4<f32>( textureGatherCompare( nodeUniform10, nodeUniform10_sampler, nodeVar10.xy, 0, nodeVar10.z) );
				nodeVar15 = nodeVar14;
				nodeVar11 = mix( mix( nodeVar15.w, nodeVar15.z, nodeVar13.x ), mix( nodeVar15.x, nodeVar15.y, nodeVar13.x ), nodeVar13.y );
				

			}

			nodeVar16 = nodeConst3;
			nodeVar17 = 1.0;

			if ( ( ( ( ( ( ( ( nodeVar16.x >= 0.0 ) && ( nodeVar16.y >= 0.0 ) ) && ( nodeVar16.x <= 1.0 ) ) && ( nodeVar16.y <= 1.0 ) ) && ( nodeVar16.z >= 0.0 ) ) && ( nodeVar16.z <= 1.0 ) ) && ( object.nodeUniform11 > 0.0 ) ) ) {

				nodeVar18 = max( object.nodeUniform9, vec2<f32>( 1.0, 1.0 ) );
				nodeVar19 = fract( ( ( nodeVar16.xy * nodeVar18 ) - vec2<f32>( 0.5 ) ) );
				nodeVar20 = vec4<f32>( textureGatherCompare( nodeUniform10, nodeUniform10_sampler, nodeVar16.xy, 1, nodeVar16.z) );
				nodeVar21 = nodeVar20;
				nodeVar17 = mix( mix( nodeVar21.w, nodeVar21.z, nodeVar19.x ), mix( nodeVar21.x, nodeVar21.y, nodeVar19.x ), nodeVar19.y );
				

			}

			nodeVar22 = mix( nodeVar11, nodeVar17, object.nodeUniform8 );
			nodeVar23 = ( ( ( nodeVar8.xz - ( object.nodeUniform12.xz * vec2<f32>( ( nodeVar8.y / max( object.nodeUniform12.y, 0.08 ) ) ) ) ) / vec2<f32>( 12000.0 ) ) + vec2<f32>( 0.5 ) );
			nodeVar24 = ( ( nodeVar23 * vec2<f32>( 256.0 ) ) - vec2<f32>( 0.5 ) );
			nodeVar25 = floor( nodeVar24 );
			nodeVar26 = ( nodeVar24 - nodeVar25 );
			let nodeConst4 = ( nodeVar26 * nodeVar26 );
			let nodeConst5 = ( nodeConst4 * nodeVar26 );
			let nodeConst6 = ( ( ( ( nodeConst5 * vec2<f32>( 3.0 ) ) - ( nodeConst4 * vec2<f32>( 6.0 ) ) ) + vec2<f32>( 4.0 ) ) / vec2<f32>( 6.0 ) );
			nodeVar27 = ( ( ( ( ( ( - nodeConst5 ) + ( nodeConst4 * vec2<f32>( 3.0 ) ) ) - ( nodeVar26 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst6 );
			nodeVar28 = ( ( ( nodeVar25 - vec2<f32>( 0.5 ) ) + ( nodeConst6 / nodeVar27 ) ) / vec2<f32>( 256.0 ) );
			let nodeConst7 = ( nodeConst5 / vec2<f32>( 6.0 ) );
			nodeVar29 = ( ( ( nodeVar25 + vec2<f32>( 1.5 ) ) + ( nodeConst7 / ( ( ( ( ( ( nodeConst5 * vec2<f32>( -3.0 ) ) + ( nodeConst4 * vec2<f32>( 3.0 ) ) ) + ( nodeVar26 * vec2<f32>( 3.0 ) ) ) + vec2<f32>( 1.0 ) ) / vec2<f32>( 6.0 ) ) + nodeConst7 ) ) ) / vec2<f32>( 256.0 ) );
			nodeVar30 = ( nodeVar8 - object.nodeUniform13 );
			nodeVar31 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeVar23, 0.0 );
			let nodeConst8 = vec2<f32>( nodeVar29.x, nodeVar29.y );
			nodeVar32 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst8, 0.0 );
			let nodeConst9 = vec2<f32>( nodeVar28.x, nodeVar29.y );
			nodeVar33 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst9, 0.0 );
			let nodeConst10 = vec2<f32>( nodeVar29.x, nodeVar28.y );
			nodeVar34 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst10, 0.0 );
			let nodeConst11 = vec2<f32>( nodeVar28.x, nodeVar28.y );
			nodeVar35 = textureSampleLevel( nodeUniform14, nodeUniform14_sampler, nodeConst11, 0.0 );
			let nodeConst12 = abs( ( nodeVar23 - vec2<f32>( 0.5 ) ) );
			let nodeConst13 = ( nodeVar8.xz - object.nodeUniform15 );
			let nodeConst14 = ( ( nodeVar30 / vec3<f32>( max( length( nodeVar30 ), 0.000001 ) ) ) - object.nodeUniform17 );
			nodeVar36 = mix( vec2<f32>( nodeVar31.y, mix( mix( nodeVar32.y, nodeVar33.y, nodeVar27.x ), mix( nodeVar34.y, nodeVar35.y, nodeVar27.x ), nodeVar27.y ) ), vec2<f32>( 1.0, 1.0 ), max( smoothstep( 0.42, 0.5, max( nodeConst12.x, nodeConst12.y ) ), max( clamp( ( ( dot( nodeConst13, nodeConst13 ) * object.nodeUniform16.x ) + object.nodeUniform16.y ), 0.0, 1.0 ), clamp( ( ( dot( nodeConst14, nodeConst14 ) * object.nodeUniform16.z ) + object.nodeUniform16.w ), 0.0, 1.0 ) ) ) );
			let nodeConst15 = clamp( ( nodeVar36.x + ( object.nodeUniform18.x * ( nodeVar36.x - nodeVar36.y ) ) ), 0.0, 1.0 );
			let nodeConst16 = ( nodeVar8.xz - object.nodeUniform15 );
			let nodeConst17 = ( clamp( ( ( ( nodeVar8.y + ( dot( nodeConst16, nodeConst16 ) / 12720000.0 ) ) - object.nodeUniform19 ) / object.nodeUniform20 ), 0.0, 1.0 ) * ( 1.0 - nodeConst15 ) );
			nodeVar5 = ( nodeVar5 + vec2<f32>( mix( ( nodeVar22 * max( max( object.nodeUniform18.y, ( ( nodeConst15 + nodeConst17 ) - ( ( nodeConst17 * object.nodeUniform18.z ) * clamp( dot( normalize( ( nodeVar8 - object.nodeUniform4 ) ), object.nodeUniform21 ), 0.0, 1.0 ) ) ) ), object.nodeUniform22 ) ), 1.0, object.nodeUniform23 ), max( object.nodeUniform24.x, ( 1.0 * 1.0 ) ) ) );

		}

		nodeVar5 = ( nodeVar5 / vec2<f32>( f32( object.nodeUniform1 ) ) );
		nodeVar37 = nodeVar5;

		if ( ( object.nodeUniform25 >= 0.0 ) ) {

			nodeVar38 = textureLoad( nodeUniform26, vec3<i32>( nodeVar0, nodeVar1, nodeVar2 ), u32( 0u ) );
			nodeVar37 = ( ( ( nodeVar38.xy * vec2<f32>( object.nodeUniform25 ) ) + nodeVar5 ) / vec2<f32>( ( object.nodeUniform25 + 1.0 ) ) );
			

		} else {


			if ( ( object.nodeUniform27 < 1.0 ) ) {

				let nodeConst18 = ( ( nodeVar3.xy + vec2<f32>( 0.5 ) ) / vec2<f32>( 160.0, 90.0 ) );
				let nodeConst19 = ( object.nodeUniform2 * vec4<f32>( ( ( nodeConst18.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst18.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ) );
				nodeVar39 = normalize( ( nodeConst19.xyz / vec3<f32>( nodeConst19.w ) ) );
				nodeVar40 = normalize( ( object.nodeUniform3 * vec4<f32>( nodeVar39, 0.0 ) ).xyz );
				nodeVar41 = ( object.nodeUniform28 * vec4<f32>( ( object.nodeUniform4 + ( nodeVar40 * vec3<f32>( ( ( object.nodeUniform5.x + ( ( object.nodeUniform5.y * ( exp2( ( ( nodeVar3.z + 0.5 ) * object.nodeUniform5.w ) ) - 1.0 ) ) / ( object.nodeUniform5.z - 1.0 ) ) ) / ( - nodeVar39.z ) ) ) ) ), 1.0 ) );
				let nodeConst20 = ( nodeVar41.xy / vec2<f32>( nodeVar41.w ) );
				nodeVar42 = vec3<f32>( ( ( nodeConst20.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst20.y * 0.5 ) ), ( ( log2( ( ( ( max( ( nodeVar41.w - object.nodeUniform5.x ), 0.0 ) * ( object.nodeUniform5.z - 1.0 ) ) / object.nodeUniform5.y ) + 1.0 ) ) / object.nodeUniform5.w ) / 64.0 ) );

				if ( ( ( ( ( ( ( nodeVar41.w > 0.0 ) && ( nodeVar42.x >= 0.0 ) ) && ( nodeVar42.x <= 1.0 ) ) && ( nodeVar42.y >= 0.0 ) ) && ( nodeVar42.y <= 1.0 ) ) && ( nodeVar42.z <= 1.0 ) ) ) {

					nodeVar43 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeVar42, 0.0 );
					nodeVar37 = mix( nodeVar43.xy, nodeVar5, object.nodeUniform27 );
					

				}

				

			}

			

		}

		textureStore( nodeUniform29, vec3<u32>( vec3<i32>( nodeVar0, nodeVar1, nodeVar2 ) ), vec4<f32>( nodeVar37, 0.0, 1.0 ) );
		

	}


	

}
