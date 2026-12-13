// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform9_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform9 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform10_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform10 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform23_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform23 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform26_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform26 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform28 : texture_storage_2d<rgba16float, write>;
@binding( 10 ) @group( 0 ) var nodeUniform29 : texture_storage_2d<rgba16float, write>;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform1 : vec3<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : vec2<f32>,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : vec2<f32>,
	nodeUniform6 : vec2<f32>,
	nodeUniform7 : vec3<f32>,
	nodeUniform8 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : f32,
	nodeUniform18 : vec3<f32>,
	nodeUniform19 : f32,
	nodeUniform20 : f32,
	nodeUniform21 : vec3<f32>,
	nodeUniform22 : f32,
	nodeUniform24 : mat3x3<f32>,
	nodeUniform25 : vec2<f32>,
	nodeUniform27 : mat3x3<f32>,
	nodeUniform30 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : vec3<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : f32;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec3<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : vec4<f32>;
var<private> nodeVar25 : vec4<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec4<f32>;
var<private> nodeVar34 : vec4<f32>;
var<private> nodeVar35 : vec4<f32>;
var<private> nodeVar36 : vec4<f32>;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec4<f32>;
var<private> nodeVar41 : vec4<f32>;
var<private> nodeVar42 : vec4<f32>;
var<private> nodeVar43 : vec4<f32>;
var<private> nodeVar44 : vec4<f32>;
var<private> nodeVar45 : vec4<f32>;
var<private> nodeVar46 : vec4<f32>;
var<private> nodeVar47 : vec4<f32>;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec4<f32>;
var<private> nodeVar52 : vec4<f32>;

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


	// flow -> Clouds.ViewBox
	if ( instanceIndex >= object.nodeUniform30 ) { return; }

	nodeVar0 = vec2<i32>( i32( ( instanceIndex % object.nodeUniform0 ) ), i32( ( instanceIndex / object.nodeUniform0 ) ) );
	let nodeConst0 = ( ( ( ( ( vec2<f32>( nodeVar0 ) * vec2<f32>( 4.0 ) ) + object.nodeUniform3 ) + vec2<f32>( 0.5 ) ) + object.nodeUniform4 ) / object.nodeUniform5 );
	let nodeConst1 = ( vec2<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeConst0.y * 2.0 ) ) ) * object.nodeUniform6 );
	let nodeConst2 = normalize( ( ( object.nodeUniform1 + ( object.nodeUniform2 * vec3<f32>( nodeConst1.x ) ) ) + ( object.nodeUniform7 * vec3<f32>( nodeConst1.y ) ) ) );
	nodeVar1 = atmoMuTexel( nodeConst2.y, object.nodeUniform8, 512.0 );
	nodeVar2 = atmoBsplineTaps( nodeVar1.x );
	nodeVar3 = ( clamp( nodeVar2.x, nodeVar1.y, nodeVar1.z ) / 512.0 );
	nodeVar4 = ( clamp( nodeVar2.y, nodeVar1.y, nodeVar1.z ) / 512.0 );
	let nodeConst3 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar5 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst3, 0.0 );
	let nodeConst4 = vec2<f32>( nodeVar3, 0.25 );
	nodeVar6 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst4, 0.0 );
	nodeVar7 = mix( nodeVar5, nodeVar6, nodeVar2.z );
	let nodeConst5 = vec2<f32>( nodeVar4, 0.25 );
	nodeVar8 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst5, 0.0 ).xy;
	let nodeConst6 = vec2<f32>( nodeVar3, 0.25 );
	nodeVar9 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst6, 0.0 ).xy;
	nodeVar10 = mix( nodeVar8, nodeVar9, nodeVar2.z );
	nodeVar11 = dot( nodeConst2, object.nodeUniform11 );
	nodeVar12 = atmoMuTexel( nodeConst2.y, object.nodeUniform8, 512.0 );
	nodeVar13 = atmoBsplineTaps( nodeVar12.x );
	nodeVar14 = ( clamp( nodeVar13.x, nodeVar12.y, nodeVar12.z ) / 512.0 );
	nodeVar15 = ( clamp( nodeVar13.y, nodeVar12.y, nodeVar12.z ) / 512.0 );
	let nodeConst7 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar16 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst7, 0.0 );
	let nodeConst8 = vec2<f32>( nodeVar14, 0.75 );
	nodeVar17 = textureSampleLevel( nodeUniform9, nodeUniform9_sampler, nodeConst8, 0.0 );
	nodeVar18 = mix( nodeVar16, nodeVar17, nodeVar13.z );
	let nodeConst9 = vec2<f32>( nodeVar15, 0.75 );
	nodeVar19 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst9, 0.0 ).xy;
	let nodeConst10 = vec2<f32>( nodeVar14, 0.75 );
	nodeVar20 = textureSampleLevel( nodeUniform10, nodeUniform10_sampler, nodeConst10, 0.0 ).xy;
	nodeVar21 = mix( nodeVar19, nodeVar20, nodeVar13.z );
	nodeVar22 = dot( nodeConst2, object.nodeUniform12 );
	nodeVar23 = ( ( ( ( ( ( nodeVar7.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar11, object.nodeUniform13 ) * atmoPolariser( nodeVar11, object.nodeUniform14 ) ) ) ) + ( vec3<f32>( nodeVar7.w, nodeVar10.x, nodeVar10.y ) * vec3<f32>( atmoCornetteShanks( nodeVar11, object.nodeUniform15 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst2, object.nodeUniform11, object.nodeUniform16, ( object.nodeUniform17 * 0.017453292519943295 ) ) ) ) * object.nodeUniform18 ) + ( ( ( ( ( nodeVar18.xyz * vec3<f32>( object.nodeUniform19 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar22, object.nodeUniform13 ) * atmoPolariser( nodeVar22, object.nodeUniform14 ) ) ) ) + ( ( vec3<f32>( nodeVar18.w, nodeVar21.x, nodeVar21.y ) * vec3<f32>( object.nodeUniform20 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar22, object.nodeUniform15 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeConst2, object.nodeUniform12, object.nodeUniform16, ( object.nodeUniform17 * 0.017453292519943295 ) ) ) ) * object.nodeUniform21 ) ) * vec3<f32>( object.nodeUniform22 ) );
	nodeVar24 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	nodeVar25 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst11 = ( object.nodeUniform25 - vec2<f32>( 1.0 ) );
	let nodeConst12 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar26 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst12 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar27 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst12 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar28 = vec4<f32>( ( nodeVar26.xyz + ( nodeVar27.xyz * vec3<f32>( nodeVar26.w ) ) ), ( nodeVar26.w * nodeVar27.w ) );
	let nodeConst13 = vec4<f32>( ( nodeVar28.xyz + ( nodeVar23 * vec3<f32>( nodeVar28.w ) ) ), nodeVar28.w );
	nodeVar24 = nodeConst13;
	nodeVar25 = nodeConst13;
	let nodeConst14 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar29 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst14 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar30 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst14 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar31 = vec4<f32>( ( nodeVar29.xyz + ( nodeVar30.xyz * vec3<f32>( nodeVar29.w ) ) ), ( nodeVar29.w * nodeVar30.w ) );
	let nodeConst15 = vec4<f32>( ( nodeVar31.xyz + ( nodeVar23 * vec3<f32>( nodeVar31.w ) ) ), nodeVar31.w );
	nodeVar24 = min( nodeVar24, nodeConst15 );
	nodeVar25 = max( nodeVar25, nodeConst15 );
	let nodeConst16 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar32 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst16 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar33 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst16 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar34 = vec4<f32>( ( nodeVar32.xyz + ( nodeVar33.xyz * vec3<f32>( nodeVar32.w ) ) ), ( nodeVar32.w * nodeVar33.w ) );
	let nodeConst17 = vec4<f32>( ( nodeVar34.xyz + ( nodeVar23 * vec3<f32>( nodeVar34.w ) ) ), nodeVar34.w );
	nodeVar24 = min( nodeVar24, nodeConst17 );
	nodeVar25 = max( nodeVar25, nodeConst17 );
	let nodeConst18 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar35 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst18 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar36 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst18 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar37 = vec4<f32>( ( nodeVar35.xyz + ( nodeVar36.xyz * vec3<f32>( nodeVar35.w ) ) ), ( nodeVar35.w * nodeVar36.w ) );
	let nodeConst19 = vec4<f32>( ( nodeVar37.xyz + ( nodeVar23 * vec3<f32>( nodeVar37.w ) ) ), nodeVar37.w );
	nodeVar24 = min( nodeVar24, nodeConst19 );
	nodeVar25 = max( nodeVar25, nodeConst19 );
	let nodeConst20 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar38 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst20 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar39 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst20 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar40 = vec4<f32>( ( nodeVar38.xyz + ( nodeVar39.xyz * vec3<f32>( nodeVar38.w ) ) ), ( nodeVar38.w * nodeVar39.w ) );
	let nodeConst21 = vec4<f32>( ( nodeVar40.xyz + ( nodeVar23 * vec3<f32>( nodeVar40.w ) ) ), nodeVar40.w );
	nodeVar24 = min( nodeVar24, nodeConst21 );
	nodeVar25 = max( nodeVar25, nodeConst21 );
	let nodeConst22 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar41 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst22 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar42 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst22 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar43 = vec4<f32>( ( nodeVar41.xyz + ( nodeVar42.xyz * vec3<f32>( nodeVar41.w ) ) ), ( nodeVar41.w * nodeVar42.w ) );
	let nodeConst23 = vec4<f32>( ( nodeVar43.xyz + ( nodeVar23 * vec3<f32>( nodeVar43.w ) ) ), nodeVar43.w );
	nodeVar24 = min( nodeVar24, nodeConst23 );
	nodeVar25 = max( nodeVar25, nodeConst23 );
	let nodeConst24 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar44 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst24 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar45 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst24 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar46 = vec4<f32>( ( nodeVar44.xyz + ( nodeVar45.xyz * vec3<f32>( nodeVar44.w ) ) ), ( nodeVar44.w * nodeVar45.w ) );
	let nodeConst25 = vec4<f32>( ( nodeVar46.xyz + ( nodeVar23 * vec3<f32>( nodeVar46.w ) ) ), nodeVar46.w );
	nodeVar24 = min( nodeVar24, nodeConst25 );
	nodeVar25 = max( nodeVar25, nodeConst25 );
	let nodeConst26 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar47 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst26 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar48 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst26 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar49 = vec4<f32>( ( nodeVar47.xyz + ( nodeVar48.xyz * vec3<f32>( nodeVar47.w ) ) ), ( nodeVar47.w * nodeVar48.w ) );
	let nodeConst27 = vec4<f32>( ( nodeVar49.xyz + ( nodeVar23 * vec3<f32>( nodeVar49.w ) ) ), nodeVar49.w );
	nodeVar24 = min( nodeVar24, nodeConst27 );
	nodeVar25 = max( nodeVar25, nodeConst27 );
	let nodeConst28 = vec2<i32>( clamp( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 0.0, 0.0 ), nodeConst11 ) );
	nodeVar50 = textureLoad( nodeUniform23, vec2<i32>( ( object.nodeUniform24 * vec3<f32>( vec2<f32>( nodeConst28 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar51 = textureLoad( nodeUniform26, vec2<i32>( ( object.nodeUniform27 * vec3<f32>( vec2<f32>( nodeConst28 ), 1.0 ) ).xy ), u32( 0u ) );
	nodeVar52 = vec4<f32>( ( nodeVar50.xyz + ( nodeVar51.xyz * vec3<f32>( nodeVar50.w ) ) ), ( nodeVar50.w * nodeVar51.w ) );
	let nodeConst29 = vec4<f32>( ( nodeVar52.xyz + ( nodeVar23 * vec3<f32>( nodeVar52.w ) ) ), nodeVar52.w );
	nodeVar24 = min( nodeVar24, nodeConst29 );
	nodeVar25 = max( nodeVar25, nodeConst29 );
	textureStore( nodeUniform28, vec2<u32>( nodeVar0 ), vec4<f32>( min( nodeVar24.xyz, vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), nodeVar24.w ) );
	textureStore( nodeUniform29, vec2<u32>( nodeVar0 ), vec4<f32>( min( nodeVar25.xyz, vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), nodeVar25.w ) );

	

}
