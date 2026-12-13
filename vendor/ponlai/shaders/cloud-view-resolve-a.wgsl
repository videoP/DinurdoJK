// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 1 ) @group( 0 ) var nodeUniform6_sampler : sampler;
@binding( 2 ) @group( 0 ) var nodeUniform6 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform19_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform19 : texture_2d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform20_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform20 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform21_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform21 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform22_sampler : sampler;
@binding( 10 ) @group( 0 ) var nodeUniform22 : texture_2d<f32>;
@binding( 11 ) @group( 0 ) var nodeUniform25_sampler : sampler;
@binding( 12 ) @group( 0 ) var nodeUniform25 : texture_2d<f32>;
@binding( 13 ) @group( 0 ) var nodeUniform26_sampler : sampler;
@binding( 14 ) @group( 0 ) var nodeUniform26 : texture_2d<f32>;
@binding( 15 ) @group( 0 ) var nodeUniform39_sampler : sampler;
@binding( 16 ) @group( 0 ) var nodeUniform39 : texture_2d<f32>;
@binding( 17 ) @group( 0 ) var nodeUniform41_sampler : sampler;
@binding( 18 ) @group( 0 ) var nodeUniform41 : texture_2d<f32>;
@binding( 19 ) @group( 0 ) var nodeUniform45_sampler : sampler;
@binding( 20 ) @group( 0 ) var nodeUniform45 : texture_2d<f32>;
@binding( 21 ) @group( 0 ) var nodeUniform50 : texture_storage_2d<rgba16float, write>;
@binding( 22 ) @group( 0 ) var nodeUniform51 : texture_storage_2d<rgba16float, write>;

struct objectStruct {
	nodeUniform0 : u32,
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform4 : vec2<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform7 : mat3x3<f32>,
	nodeUniform8 : f32,
	nodeUniform9 : f32,
	nodeUniform10 : f32,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : vec3<f32>,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : vec2<f32>,
	nodeUniform15 : vec3<f32>,
	nodeUniform16 : f32,
	nodeUniform17 : vec2<f32>,
	nodeUniform18 : vec2<f32>,
	nodeUniform23 : f32,
	nodeUniform24 : f32,
	nodeUniform27 : vec3<f32>,
	nodeUniform28 : vec3<f32>,
	nodeUniform29 : f32,
	nodeUniform30 : f32,
	nodeUniform31 : f32,
	nodeUniform32 : f32,
	nodeUniform33 : f32,
	nodeUniform34 : vec3<f32>,
	nodeUniform35 : f32,
	nodeUniform36 : f32,
	nodeUniform37 : vec3<f32>,
	nodeUniform38 : f32,
	nodeUniform40 : mat3x3<f32>,
	nodeUniform42 : mat3x3<f32>,
	nodeUniform43 : f32,
	nodeUniform44 : f32,
	nodeUniform46 : mat3x3<f32>,
	nodeUniform47 : mat3x3<f32>,
	nodeUniform48 : f32,
	nodeUniform49 : mat3x3<f32>,
	nodeUniform52 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec3<f32>;
var<private> nodeVar5 : vec2<i32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec4<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : vec3<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec3<f32>;
var<private> nodeVar12 : bool;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec4<f32>;
var<private> nodeVar20 : vec3<f32>;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : vec2<f32>;
var<private> nodeVar26 : vec4<f32>;
var<private> nodeVar27 : vec4<f32>;
var<private> nodeVar28 : vec4<f32>;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec4<f32>;
var<private> nodeVar31 : vec4<f32>;
var<private> nodeVar32 : vec4<f32>;
var<private> nodeVar33 : vec3<f32>;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : vec4<f32>;
var<private> nodeVar38 : vec4<f32>;
var<private> nodeVar39 : vec4<f32>;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : vec2<f32>;
var<private> nodeVar42 : vec2<f32>;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec3<f32>;
var<private> nodeVar45 : vec3<f32>;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : vec4<f32>;
var<private> nodeVar49 : vec4<f32>;
var<private> nodeVar50 : vec4<f32>;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : vec2<f32>;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : vec3<f32>;
var<private> nodeVar56 : vec4<f32>;
var<private> nodeVar57 : vec4<f32>;
var<private> nodeVar58 : vec4<f32>;
var<private> nodeVar59 : vec4<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : vec4<f32>;
var<private> nodeVar63 : vec4<f32>;
var<private> nodeVar64 : vec4<f32>;
var<private> nodeVar65 : vec4<f32>;
var<private> nodeVar66 : vec3<f32>;
var<private> nodeVar67 : vec4<f32>;

// codes
fn cloudLayerDistance ( h : f32, mu : f32, a : f32 ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;

	nodeVar0 = ( h + 6360000.0 );
	nodeVar1 = ( nodeVar0 * mu );
	nodeVar2 = ( ( a - h ) * ( ( h + a ) + 12720000.0 ) );
	nodeVar3 = sqrt( max( ( ( nodeVar1 * nodeVar1 ) + nodeVar2 ), 0.0 ) );

	if ( ( nodeVar1 > 0.0 ) ) {

		nodeVar4 = ( nodeVar2 / ( nodeVar3 + nodeVar1 ) );

	} else {

		nodeVar4 = ( nodeVar3 - nodeVar1 );

	}


	return nodeVar4;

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


fn tsl_mod_float( x : f32, y : f32 ) -> f32 { return x - y * floor( x / y ); }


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


	// flow -> Clouds.ViewResolve
	if ( instanceIndex >= object.nodeUniform52 ) { return; }

	nodeVar0 = vec2<i32>( i32( ( instanceIndex % object.nodeUniform0 ) ), i32( ( instanceIndex / object.nodeUniform0 ) ) );
	nodeVar1 = ( ( vec2<f32>( nodeVar0 ) + vec2<f32>( 0.5 ) ) / object.nodeUniform1 );
	let nodeConst0 = ( vec2<f32>( ( ( nodeVar1.x * 2.0 ) - 1.0 ), ( 1.0 - ( nodeVar1.y * 2.0 ) ) ) * object.nodeUniform4 );
	nodeVar2 = normalize( ( ( object.nodeUniform2 + ( object.nodeUniform3 * vec3<f32>( nodeConst0.x ) ) ) + ( object.nodeUniform5 * vec3<f32>( nodeConst0.y ) ) ) );
	nodeVar3 = vec4<f32>( 0.0, 0.0, 0.0, 1.0 );
	nodeVar4 = vec3<f32>( 0.0, 0.0, 0.0 );

	if ( ( nodeVar2.y > -0.035 ) ) {

		nodeVar5 = ( nodeVar0 / vec2<i32>( i32( 4.0 ) ) );
		nodeVar6 = textureLoad( nodeUniform6, vec2<i32>( ( object.nodeUniform7 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
		nodeVar7 = nodeVar6;

		if ( ( object.nodeUniform9 > 0.01 ) ) {

			nodeVar8 = object.nodeUniform10;

		} else {

			nodeVar8 = 10000.0;

		}

		nodeVar9 = normalize( ( ( nodeVar2 * vec3<f32>( cloudLayerDistance( object.nodeUniform8, nodeVar2.y, nodeVar8 ) ) ) + object.nodeUniform11 ) );
		let nodeConst1 = ( vec2<f32>( dot( nodeVar9, object.nodeUniform12 ), dot( nodeVar9, object.nodeUniform13 ) ) / ( object.nodeUniform14 * vec2<f32>( max( dot( nodeVar9, object.nodeUniform15 ), 0.0001 ) ) ) );
		let nodeConst2 = normalize( ( ( nodeVar2 * vec3<f32>( nodeVar7.x ) ) + object.nodeUniform11 ) );
		let nodeConst3 = ( vec2<f32>( dot( nodeConst2, object.nodeUniform12 ), dot( nodeConst2, object.nodeUniform13 ) ) / ( object.nodeUniform14 * vec2<f32>( max( dot( nodeConst2, object.nodeUniform15 ), 0.0001 ) ) ) );
		nodeVar10 = mix( vec2<f32>( ( ( nodeConst1.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst1.y * 0.5 ) ) ), vec2<f32>( ( ( nodeConst3.x * 0.5 ) + 0.5 ), ( 0.5 - ( nodeConst3.y * 0.5 ) ) ), smoothstep( 0.1, 0.5, nodeVar7.y ) );

		if ( ( nodeVar7.y > 0.3 ) ) {

			nodeVar11 = nodeConst2;

		} else {

			nodeVar11 = nodeVar9;

		}

		nodeVar12 = ( ( ( ( ( ( ( object.nodeUniform16 > 0.5 ) && ( dot( nodeVar11, object.nodeUniform15 ) > 0.01 ) ) && ( nodeVar10.x > 0.0 ) ) && ( nodeVar10.x < 1.0 ) ) && ( nodeVar10.y > 0.0 ) ) && ( nodeVar10.y < 1.0 ) ) && ( nodeVar11.y > -0.05 ) );
		nodeVar13 = ( ( ( ( vec2<f32>( nodeVar0 ) - object.nodeUniform17 ) / vec2<f32>( 4.0 ) ) + vec2<f32>( 0.5 ) ) / object.nodeUniform18 );
		nodeVar14 = textureSampleLevel( nodeUniform19, nodeUniform19_sampler, nodeVar13, 0.0 );
		nodeVar15 = nodeVar14;
		nodeVar16 = textureSampleLevel( nodeUniform20, nodeUniform20_sampler, nodeVar13, 0.0 );
		nodeVar17 = nodeVar16;
		nodeVar18 = vec4<f32>( ( nodeVar15.xyz + ( nodeVar17.xyz * vec3<f32>( nodeVar15.w ) ) ), ( nodeVar15.w * nodeVar17.w ) );
		nodeVar19 = textureSampleLevel( nodeUniform21, nodeUniform21_sampler, nodeVar13, 0.0 );
		nodeVar20 = vec3<f32>( nodeVar19.z, nodeVar19.y, clamp( ( nodeVar15.w * ( 1.0 - nodeVar17.w ) ), 0.0, 1.0 ) );

		if ( nodeVar12 ) {

			let nodeConst4 = ( nodeVar10 * object.nodeUniform1 );
			nodeVar21 = ( floor( ( nodeConst4 - vec2<f32>( 0.5 ) ) ) + vec2<f32>( 0.5 ) );
			nodeVar22 = ( nodeConst4 - nodeVar21 );
			nodeVar23 = ( nodeVar22 * ( ( nodeVar22 * ( ( nodeVar22 * vec2<f32>( -1.5 ) ) + vec2<f32>( 2.0 ) ) ) + vec2<f32>( 0.5 ) ) );
			nodeVar24 = ( ( ( ( nodeVar22 * nodeVar22 ) * ( ( nodeVar22 * vec2<f32>( 1.5 ) ) - vec2<f32>( 2.5 ) ) ) + vec2<f32>( 1.0 ) ) + nodeVar23 );
			nodeVar25 = ( ( nodeVar21 + ( nodeVar23 / nodeVar24 ) ) / object.nodeUniform1 );
			let nodeConst5 = ( ( nodeVar21 - vec2<f32>( 1.0 ) ) / object.nodeUniform1 );
			nodeVar26 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeVar25.x, nodeConst5.y ), 0.0 );
			let nodeConst6 = ( nodeVar22 * ( ( nodeVar22 * ( ( nodeVar22 * vec2<f32>( -0.5 ) ) + vec2<f32>( 1.0 ) ) ) - vec2<f32>( 0.5 ) ) );
			let nodeConst7 = ( nodeVar24.x * nodeConst6.y );
			nodeVar27 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst5.x, nodeVar25.y ), 0.0 );
			let nodeConst8 = ( nodeConst6.x * nodeVar24.y );
			nodeVar28 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, nodeVar25, 0.0 );
			let nodeConst9 = ( nodeVar24.x * nodeVar24.y );
			let nodeConst10 = ( ( nodeVar21 + vec2<f32>( 2.0 ) ) / object.nodeUniform1 );
			nodeVar29 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeConst10.x, nodeVar25.y ), 0.0 );
			let nodeConst11 = ( ( nodeVar22 * nodeVar22 ) * ( ( nodeVar22 * vec2<f32>( 0.5 ) ) - vec2<f32>( 0.5 ) ) );
			let nodeConst12 = ( nodeConst11.x * nodeVar24.y );
			nodeVar30 = textureSampleLevel( nodeUniform22, nodeUniform22_sampler, vec2<f32>( nodeVar25.x, nodeConst10.y ), 0.0 );
			let nodeConst13 = ( nodeVar24.x * nodeConst11.y );
			nodeVar31 = max( ( ( ( ( ( ( nodeVar26 * vec4<f32>( nodeConst7 ) ) + ( nodeVar27 * vec4<f32>( nodeConst8 ) ) ) + ( nodeVar28 * vec4<f32>( nodeConst9 ) ) ) + ( nodeVar29 * vec4<f32>( nodeConst12 ) ) ) + ( nodeVar30 * vec4<f32>( nodeConst13 ) ) ) / vec4<f32>( ( ( ( ( nodeConst7 + nodeConst8 ) + nodeConst9 ) + nodeConst12 ) + nodeConst13 ) ) ), vec4<f32>( 0.0, 0.0, 0.0, 0.0 ) );
			nodeVar32 = vec4<f32>( ( nodeVar31.xyz * vec3<f32>( object.nodeUniform23 ) ), nodeVar31.w );
			nodeVar33 = atmoMuTexel( nodeVar2.y, object.nodeUniform24, 512.0 );
			nodeVar34 = atmoBsplineTaps( nodeVar33.x );
			nodeVar35 = ( clamp( nodeVar34.x, nodeVar33.y, nodeVar33.z ) / 512.0 );
			nodeVar36 = ( clamp( nodeVar34.y, nodeVar33.y, nodeVar33.z ) / 512.0 );
			let nodeConst14 = vec2<f32>( nodeVar36, 0.25 );
			nodeVar37 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst14, 0.0 );
			let nodeConst15 = vec2<f32>( nodeVar35, 0.25 );
			nodeVar38 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst15, 0.0 );
			nodeVar39 = mix( nodeVar37, nodeVar38, nodeVar34.z );
			let nodeConst16 = vec2<f32>( nodeVar36, 0.25 );
			nodeVar40 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst16, 0.0 ).xy;
			let nodeConst17 = vec2<f32>( nodeVar35, 0.25 );
			nodeVar41 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst17, 0.0 ).xy;
			nodeVar42 = mix( nodeVar40, nodeVar41, nodeVar34.z );
			nodeVar43 = dot( nodeVar2, object.nodeUniform27 );
			nodeVar44 = atmoMuTexel( nodeVar2.y, object.nodeUniform24, 512.0 );
			nodeVar45 = atmoBsplineTaps( nodeVar44.x );
			nodeVar46 = ( clamp( nodeVar45.x, nodeVar44.y, nodeVar44.z ) / 512.0 );
			nodeVar47 = ( clamp( nodeVar45.y, nodeVar44.y, nodeVar44.z ) / 512.0 );
			let nodeConst18 = vec2<f32>( nodeVar47, 0.75 );
			nodeVar48 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst18, 0.0 );
			let nodeConst19 = vec2<f32>( nodeVar46, 0.75 );
			nodeVar49 = textureSampleLevel( nodeUniform25, nodeUniform25_sampler, nodeConst19, 0.0 );
			nodeVar50 = mix( nodeVar48, nodeVar49, nodeVar45.z );
			let nodeConst20 = vec2<f32>( nodeVar47, 0.75 );
			nodeVar51 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst20, 0.0 ).xy;
			let nodeConst21 = vec2<f32>( nodeVar46, 0.75 );
			nodeVar52 = textureSampleLevel( nodeUniform26, nodeUniform26_sampler, nodeConst21, 0.0 ).xy;
			nodeVar53 = mix( nodeVar51, nodeVar52, nodeVar45.z );
			nodeVar54 = dot( nodeVar2, object.nodeUniform28 );
			nodeVar55 = ( ( ( ( ( ( nodeVar39.xyz * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar43, object.nodeUniform29 ) * atmoPolariser( nodeVar43, object.nodeUniform30 ) ) ) ) + ( vec3<f32>( nodeVar39.w, nodeVar42.x, nodeVar42.y ) * vec3<f32>( atmoCornetteShanks( nodeVar43, object.nodeUniform31 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar2, object.nodeUniform27, object.nodeUniform32, ( object.nodeUniform33 * 0.017453292519943295 ) ) ) ) * object.nodeUniform34 ) + ( ( ( ( ( nodeVar50.xyz * vec3<f32>( object.nodeUniform35 ) ) * vec3<f32>( ( atmoSkyRayleighPhase( nodeVar54, object.nodeUniform29 ) * atmoPolariser( nodeVar54, object.nodeUniform30 ) ) ) ) + ( ( vec3<f32>( nodeVar50.w, nodeVar53.x, nodeVar53.y ) * vec3<f32>( object.nodeUniform36 ) ) * vec3<f32>( atmoCornetteShanks( nodeVar54, object.nodeUniform31 ) ) ) ) * vec3<f32>( atmoSkyShadow( nodeVar2, object.nodeUniform28, object.nodeUniform32, ( object.nodeUniform33 * 0.017453292519943295 ) ) ) ) * object.nodeUniform37 ) ) * vec3<f32>( object.nodeUniform38 ) );
			nodeVar56 = textureLoad( nodeUniform39, vec2<i32>( ( object.nodeUniform40 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
			nodeVar57 = textureLoad( nodeUniform41, vec2<i32>( ( object.nodeUniform42 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
			let nodeConst22 = ( ( ( nodeVar57 - nodeVar56 ) * vec4<f32>( 0.25 ) ) + vec4<f32>( ( vec3<f32>( 0.01, 0.01, 0.01 ) * vec3<f32>( object.nodeUniform38 ) ), 0.01 ) );
			nodeVar58 = clamp( vec4<f32>( ( nodeVar32.xyz + ( nodeVar55 * vec3<f32>( nodeVar32.w ) ) ), nodeVar32.w ), ( nodeVar56 - nodeConst22 ), ( nodeVar57 + nodeConst22 ) );

			if ( ( ( object.nodeUniform43 < 0.0 ) && ( object.nodeUniform44 > 0.5 ) ) ) {

				nodeVar59 = vec4<f32>( max( ( nodeVar58.xyz - ( nodeVar55 * vec3<f32>( nodeVar58.w ) ) ), vec3<f32>( 0.0, 0.0, 0.0 ) ), nodeVar58.w );

			} else {

				nodeVar59 = nodeVar32;

			}

			nodeVar3 = nodeVar59;
			nodeVar60 = textureSampleLevel( nodeUniform45, nodeUniform45_sampler, nodeVar10, 0.0 );
			nodeVar4 = nodeVar60.xyz;
			

		} else {

			nodeVar3 = nodeVar18;
			nodeVar4 = nodeVar20;
			

		}


		if ( ( ( ( nodeVar0.x % 4 ) == i32( object.nodeUniform17.x ) ) && ( ( nodeVar0.y % 4 ) == i32( object.nodeUniform17.y ) ) ) ) {

			nodeVar61 = textureLoad( nodeUniform19, vec2<i32>( ( object.nodeUniform46 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
			nodeVar62 = nodeVar61;
			nodeVar63 = textureLoad( nodeUniform20, vec2<i32>( ( object.nodeUniform47 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
			nodeVar64 = nodeVar63;

			if ( ( nodeVar12 && ( object.nodeUniform43 < 0.0 ) ) ) {

				let nodeConst23 = vec4<f32>( ( nodeVar62.xyz + ( nodeVar64.xyz * vec3<f32>( nodeVar62.w ) ) ), ( nodeVar62.w * nodeVar64.w ) );
				let nodeConst24 = clamp( ( ( length( ( ( nodeVar10 - nodeVar1 ) * object.nodeUniform1 ) ) * 0.1 ) + object.nodeUniform48 ), object.nodeUniform48, 0.35 );
				nodeVar65 = mix( nodeVar3, nodeConst23, nodeConst24 );

			} else {

				let nodeConst23 = vec4<f32>( ( nodeVar62.xyz + ( nodeVar64.xyz * vec3<f32>( nodeVar62.w ) ) ), ( nodeVar62.w * nodeVar64.w ) );
				nodeVar65 = nodeConst23;

			}

			nodeVar3 = nodeVar65;

			if ( ( nodeVar12 && ( object.nodeUniform43 < 0.0 ) ) ) {

				nodeVar67 = textureLoad( nodeUniform21, vec2<i32>( ( object.nodeUniform49 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
				let nodeConst25 = vec3<f32>( nodeVar67.z, nodeVar67.y, clamp( ( nodeVar62.w * ( 1.0 - nodeVar64.w ) ), 0.0, 1.0 ) );
				let nodeConst24 = clamp( ( ( length( ( ( nodeVar10 - nodeVar1 ) * object.nodeUniform1 ) ) * 0.1 ) + object.nodeUniform48 ), object.nodeUniform48, 0.35 );
				nodeVar66 = mix( nodeVar4, nodeConst25, nodeConst24 );

			} else {

				nodeVar67 = textureLoad( nodeUniform21, vec2<i32>( ( object.nodeUniform49 * vec3<f32>( vec2<f32>( nodeVar5 ), 1.0 ) ).xy ), u32( 0u ) );
				let nodeConst25 = vec3<f32>( nodeVar67.z, nodeVar67.y, clamp( ( nodeVar62.w * ( 1.0 - nodeVar64.w ) ), 0.0, 1.0 ) );
				nodeVar66 = nodeConst25;

			}

			nodeVar4 = nodeVar66;
			

		} else {


			if ( ( ( object.nodeUniform43 >= 0.0 ) && nodeVar12 ) ) {

				let nodeConst26 = f32( ( nodeVar0.x % 4 ) );
				let nodeConst27 = f32( ( nodeVar0.y % 4 ) );
				let nodeConst28 = tsl_mod_float( nodeConst27, 2.0 );
				let nodeConst29 = floor( ( nodeConst27 / 2.0 ) );

				if ( ( ( ( ( ( abs( ( tsl_mod_float( nodeConst26, 2.0 ) - nodeConst28 ) ) * 2.0 ) + nodeConst28 ) * 4.0 ) + ( ( abs( ( floor( ( nodeConst26 / 2.0 ) ) - nodeConst29 ) ) * 2.0 ) + nodeConst29 ) ) > object.nodeUniform43 ) ) {

					nodeVar3 = mix( nodeVar3, nodeVar18, ( 1.0 / ( object.nodeUniform43 + 1.0 ) ) );
					nodeVar4 = mix( nodeVar4, nodeVar20, ( 1.0 / ( object.nodeUniform43 + 1.0 ) ) );
					

				}

				

			}

			

		}

		

	}

	textureStore( nodeUniform50, vec2<u32>( nodeVar0 ), vec4<f32>( min( nodeVar3.xyz, vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), clamp( nodeVar3.w, 0.0, 1.0 ) ) );
	textureStore( nodeUniform51, vec2<u32>( nodeVar0 ), vec4<f32>( nodeVar4, 1.0 ) );

	

}
