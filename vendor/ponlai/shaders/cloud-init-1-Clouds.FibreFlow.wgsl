// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba16float, write>;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : f32;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : vec2<f32>;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : vec2<f32>;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;

// codes
fn cloudHash33 ( p : vec3<f32> ) -> vec3<f32> {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = fract( ( p * vec3<f32>( 0.1031, 0.103, 0.0973 ) ) );
	nodeVar0 = ( nodeVar0 + vec3<f32>( dot( nodeVar0, ( nodeVar0.yxz + vec3<f32>( 33.33 ) ) ) ) );

	return fract( ( ( nodeVar0.xxy + nodeVar0.yxx ) * nodeVar0.zyx ) );

}


fn tsl_mod_vec3( x : vec3f, y : vec3f ) -> vec3f { return x - y * floor( x / y ); }
fn cloudPerlin3 ( p : vec3<f32>, period : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;
	var nodeVar1 : vec3<f32>;
	var nodeVar2 : vec3<f32>;

	nodeVar0 = floor( p );
	nodeVar1 = fract( p );
	nodeVar2 = ( ( ( nodeVar1 * nodeVar1 ) * nodeVar1 ) * ( ( nodeVar1 * ( ( nodeVar1 * vec3<f32>( 6.0 ) ) - vec3<f32>( 15.0 ) ) ) + vec3<f32>( 10.0 ) ) );

	return ( mix( mix( mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 0.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 0.0, 0.0 ) ) ), nodeVar2.x ), mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 1.0, 0.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 0.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 1.0, 0.0 ) ) ), nodeVar2.x ), nodeVar2.y ), mix( mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 0.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 0.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 0.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 0.0, 1.0 ) ) ), nodeVar2.x ), mix( dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 0.0, 1.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 0.0, 1.0, 1.0 ) ) ), dot( ( ( cloudHash33( tsl_mod_vec3( ( nodeVar0 + vec3<f32>( 1.0, 1.0, 1.0 ) ), vec3<f32>( period ) ) ) * vec3<f32>( 2.0 ) ) - vec3<f32>( 1.0 ) ), ( nodeVar1 - vec3<f32>( 1.0, 1.0, 1.0 ) ) ), nodeVar2.x ), nodeVar2.y ), nodeVar2.z ) * 1.15 );

}


fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }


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


	// flow -> Clouds.FibreFlow
	if ( instanceIndex >= object.nodeUniform1 ) { return; }

	let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 1024u ) ), i32( ( instanceIndex / 1024u ) ) );
	nodeVar0 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) / vec2<f32>( 1024.0 ) );
	nodeVar1 = clamp( ( ( ( ( ( ( ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 5.0 ) ), 0.9 ), 5.0 ) * 0.55 ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 10.0 ) ), 2.6 ), 10.0 ) * 0.3 ) ) + ( cloudPerlin3( vec3<f32>( ( nodeVar0 * vec2<f32>( 20.0 ) ), 4.0 ), 20.0 ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 1.6 ) - 0.3 ), 0.0, 1.0 );
	let nodeConst1 = ( nodeVar0 * vec2<f32>( 110.0 ) );
	nodeVar2 = floor( nodeConst1 );
	nodeVar3 = fract( nodeConst1 );
	nodeVar4 = 0.0;
	let nodeConst2 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst3 = ( ( vec2<f32>( -1.0, -1.0 ) + ( ( nodeConst2.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst2.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar5 = 1.0;

	} else {

		nodeVar5 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst3, nodeConst3 ) * -34.72222222222222 ) ) * nodeVar5 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst4 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst5 = ( ( vec2<f32>( 0.0, -1.0 ) + ( ( nodeConst4.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst4.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar6 = 1.0;

	} else {

		nodeVar6 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst5, nodeConst5 ) * -34.72222222222222 ) ) * nodeVar6 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst6 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst7 = ( ( vec2<f32>( 1.0, -1.0 ) + ( ( nodeConst6.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst6.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar7 = 1.0;

	} else {

		nodeVar7 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst7, nodeConst7 ) * -34.72222222222222 ) ) * nodeVar7 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst8 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst9 = ( ( vec2<f32>( -1.0, 0.0 ) + ( ( nodeConst8.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst8.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar8 = 1.0;

	} else {

		nodeVar8 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst9, nodeConst9 ) * -34.72222222222222 ) ) * nodeVar8 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst10 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst11 = ( ( vec2<f32>( 0.0, 0.0 ) + ( ( nodeConst10.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst10.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar9 = 1.0;

	} else {

		nodeVar9 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst11, nodeConst11 ) * -34.72222222222222 ) ) * nodeVar9 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst12 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst13 = ( ( vec2<f32>( 1.0, 0.0 ) + ( ( nodeConst12.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst12.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar10 = 1.0;

	} else {

		nodeVar10 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst13, nodeConst13 ) * -34.72222222222222 ) ) * nodeVar10 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst14 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst15 = ( ( vec2<f32>( -1.0, 1.0 ) + ( ( nodeConst14.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst14.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar11 = 1.0;

	} else {

		nodeVar11 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst15, nodeConst15 ) * -34.72222222222222 ) ) * nodeVar11 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst16 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst17 = ( ( vec2<f32>( 0.0, 1.0 ) + ( ( nodeConst16.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst16.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar12 = 1.0;

	} else {

		nodeVar12 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst17, nodeConst17 ) * -34.72222222222222 ) ) * nodeVar12 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst18 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 0.0 ) );
	let nodeConst19 = ( ( vec2<f32>( 1.0, 1.0 ) + ( ( nodeConst18.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar3 );

	if ( ( nodeConst18.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar13 = 1.0;

	} else {

		nodeVar13 = 0.0;

	}

	nodeVar4 = max( nodeVar4, ( ( exp( ( dot( nodeConst19, nodeConst19 ) * -34.72222222222222 ) ) * nodeVar13 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar2 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 110.0 ) ), 7.1 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst20 = ( nodeVar0 * vec2<f32>( 44.0 ) );
	nodeVar14 = floor( nodeConst20 );
	nodeVar15 = fract( nodeConst20 );
	nodeVar16 = 0.0;
	let nodeConst21 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst22 = ( ( vec2<f32>( -1.0, -1.0 ) + ( ( nodeConst21.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst21.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar17 = 1.0;

	} else {

		nodeVar17 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst22, nodeConst22 ) * -15.4320987654321 ) ) * nodeVar17 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst23 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst24 = ( ( vec2<f32>( 0.0, -1.0 ) + ( ( nodeConst23.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst23.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar18 = 1.0;

	} else {

		nodeVar18 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst24, nodeConst24 ) * -15.4320987654321 ) ) * nodeVar18 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst25 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst26 = ( ( vec2<f32>( 1.0, -1.0 ) + ( ( nodeConst25.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst25.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar19 = 1.0;

	} else {

		nodeVar19 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst26, nodeConst26 ) * -15.4320987654321 ) ) * nodeVar19 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst27 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst28 = ( ( vec2<f32>( -1.0, 0.0 ) + ( ( nodeConst27.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst27.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar20 = 1.0;

	} else {

		nodeVar20 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst28, nodeConst28 ) * -15.4320987654321 ) ) * nodeVar20 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst29 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst30 = ( ( vec2<f32>( 0.0, 0.0 ) + ( ( nodeConst29.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst29.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar21 = 1.0;

	} else {

		nodeVar21 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst30, nodeConst30 ) * -15.4320987654321 ) ) * nodeVar21 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst31 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst32 = ( ( vec2<f32>( 1.0, 0.0 ) + ( ( nodeConst31.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst31.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar22 = 1.0;

	} else {

		nodeVar22 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst32, nodeConst32 ) * -15.4320987654321 ) ) * nodeVar22 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst33 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst34 = ( ( vec2<f32>( -1.0, 1.0 ) + ( ( nodeConst33.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst33.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar23 = 1.0;

	} else {

		nodeVar23 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst34, nodeConst34 ) * -15.4320987654321 ) ) * nodeVar23 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst35 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst36 = ( ( vec2<f32>( 0.0, 1.0 ) + ( ( nodeConst35.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst35.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar24 = 1.0;

	} else {

		nodeVar24 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst36, nodeConst36 ) * -15.4320987654321 ) ) * nodeVar24 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst37 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 3.3 ) );
	let nodeConst38 = ( ( vec2<f32>( 1.0, 1.0 ) + ( ( nodeConst37.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar15 );

	if ( ( nodeConst37.z < ( nodeVar1 * 0.3 ) ) ) {

		nodeVar25 = 1.0;

	} else {

		nodeVar25 = 0.0;

	}

	nodeVar16 = max( nodeVar16, ( ( exp( ( dot( nodeConst38, nodeConst38 ) * -15.4320987654321 ) ) * nodeVar25 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar14 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 44.0 ) ), 10.399999999999999 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst39 = ( nodeVar0 * vec2<f32>( 40.0 ) );
	nodeVar26 = floor( nodeConst39 );
	nodeVar27 = fract( nodeConst39 );
	nodeVar28 = 0.0;
	let nodeConst40 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst41 = ( ( vec2<f32>( -1.0, -1.0 ) + ( ( nodeConst40.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst40.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar29 = 1.0;

	} else {

		nodeVar29 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst41, nodeConst41 ) * -49.99999999999999 ) ) * nodeVar29 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst42 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst43 = ( ( vec2<f32>( 0.0, -1.0 ) + ( ( nodeConst42.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst42.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar30 = 1.0;

	} else {

		nodeVar30 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst43, nodeConst43 ) * -49.99999999999999 ) ) * nodeVar30 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst44 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst45 = ( ( vec2<f32>( 1.0, -1.0 ) + ( ( nodeConst44.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst44.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar31 = 1.0;

	} else {

		nodeVar31 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst45, nodeConst45 ) * -49.99999999999999 ) ) * nodeVar31 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst46 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst47 = ( ( vec2<f32>( -1.0, 0.0 ) + ( ( nodeConst46.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst46.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar32 = 1.0;

	} else {

		nodeVar32 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst47, nodeConst47 ) * -49.99999999999999 ) ) * nodeVar32 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst48 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst49 = ( ( vec2<f32>( 0.0, 0.0 ) + ( ( nodeConst48.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst48.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar33 = 1.0;

	} else {

		nodeVar33 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst49, nodeConst49 ) * -49.99999999999999 ) ) * nodeVar33 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst50 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst51 = ( ( vec2<f32>( 1.0, 0.0 ) + ( ( nodeConst50.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst50.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar34 = 1.0;

	} else {

		nodeVar34 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst51, nodeConst51 ) * -49.99999999999999 ) ) * nodeVar34 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst52 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst53 = ( ( vec2<f32>( -1.0, 1.0 ) + ( ( nodeConst52.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst52.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar35 = 1.0;

	} else {

		nodeVar35 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst53, nodeConst53 ) * -49.99999999999999 ) ) * nodeVar35 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst54 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst55 = ( ( vec2<f32>( 0.0, 1.0 ) + ( ( nodeConst54.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst54.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar36 = 1.0;

	} else {

		nodeVar36 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst55, nodeConst55 ) * -49.99999999999999 ) ) * nodeVar36 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst56 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst57 = ( ( vec2<f32>( 1.0, 1.0 ) + ( ( nodeConst56.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar27 );

	if ( ( nodeConst56.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar37 = 1.0;

	} else {

		nodeVar37 = 0.0;

	}

	nodeVar28 = max( nodeVar28, ( ( exp( ( dot( nodeConst57, nodeConst57 ) * -49.99999999999999 ) ) * nodeVar37 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar26 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst58 = ( nodeVar0 * vec2<f32>( 40.0 ) );
	nodeVar38 = floor( nodeConst58 );
	nodeVar39 = fract( nodeConst58 );
	nodeVar40 = 0.0;
	let nodeConst59 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst60 = ( ( vec2<f32>( -1.0, -1.0 ) + ( ( nodeConst59.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst59.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar41 = 1.0;

	} else {

		nodeVar41 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst60, nodeConst60 ) * -5.555555555555555 ) ) * nodeVar41 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst61 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst62 = ( ( vec2<f32>( 0.0, -1.0 ) + ( ( nodeConst61.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst61.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar42 = 1.0;

	} else {

		nodeVar42 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst62, nodeConst62 ) * -5.555555555555555 ) ) * nodeVar42 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst63 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst64 = ( ( vec2<f32>( 1.0, -1.0 ) + ( ( nodeConst63.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst63.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar43 = 1.0;

	} else {

		nodeVar43 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst64, nodeConst64 ) * -5.555555555555555 ) ) * nodeVar43 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, -1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst65 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst66 = ( ( vec2<f32>( -1.0, 0.0 ) + ( ( nodeConst65.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst65.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar44 = 1.0;

	} else {

		nodeVar44 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst66, nodeConst66 ) * -5.555555555555555 ) ) * nodeVar44 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst67 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst68 = ( ( vec2<f32>( 0.0, 0.0 ) + ( ( nodeConst67.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst67.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar45 = 1.0;

	} else {

		nodeVar45 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst68, nodeConst68 ) * -5.555555555555555 ) ) * nodeVar45 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst69 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst70 = ( ( vec2<f32>( 1.0, 0.0 ) + ( ( nodeConst69.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst69.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar46 = 1.0;

	} else {

		nodeVar46 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst70, nodeConst70 ) * -5.555555555555555 ) ) * nodeVar46 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst71 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst72 = ( ( vec2<f32>( -1.0, 1.0 ) + ( ( nodeConst71.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst71.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar47 = 1.0;

	} else {

		nodeVar47 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst72, nodeConst72 ) * -5.555555555555555 ) ) * nodeVar47 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( -1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst73 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst74 = ( ( vec2<f32>( 0.0, 1.0 ) + ( ( nodeConst73.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst73.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar48 = 1.0;

	} else {

		nodeVar48 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst74, nodeConst74 ) * -5.555555555555555 ) ) * nodeVar48 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst75 = cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 6.1 ) );
	let nodeConst76 = ( ( vec2<f32>( 1.0, 1.0 ) + ( ( nodeConst75.xy * vec2<f32>( 0.8 ) ) + vec2<f32>( 0.1 ) ) ) - nodeVar39 );

	if ( ( nodeConst75.z < ( nodeVar1 * 0.4 ) ) ) {

		nodeVar49 = 1.0;

	} else {

		nodeVar49 = 0.0;

	}

	nodeVar40 = max( nodeVar40, ( ( exp( ( dot( nodeConst76, nodeConst76 ) * -5.555555555555555 ) ) * nodeVar49 ) * ( ( cloudHash33( vec3<f32>( tsl_mod_vec2( ( nodeVar38 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 40.0 ) ), 13.2 ) ).x * 0.7 ) + 0.3 ) ) );
	let nodeConst77 = ( nodeVar0 + vec2<f32>( 0.0, 0.0009765625 ) );
	let nodeConst78 = ( nodeVar0 - vec2<f32>( 0.0, 0.0009765625 ) );
	let nodeConst79 = ( nodeVar0 - vec2<f32>( 0.0009765625, 0.0 ) );
	let nodeConst80 = ( nodeVar0 + vec2<f32>( 0.0009765625, 0.0 ) );
	let nodeConst81 = normalize( ( ( vec2<f32>( 1.0, 0.0 ) + vec2<f32>( 0.0, ( cloudPerlin3( vec3<f32>( ( ( nodeVar0 + vec2<f32>( 0.13 ) ) * vec2<f32>( 3.0 ) ), 0.4 ), 3.0 ) * 0.5 ) ) ) + ( ( vec2<f32>( ( ( ( ( cloudPerlin3( vec3<f32>( ( nodeConst77 * vec2<f32>( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst77 + vec2<f32>( 0.37 ) ) * vec2<f32>( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst77 + vec2<f32>( 0.71 ) ) * vec2<f32>( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) - ( ( ( cloudPerlin3( vec3<f32>( ( nodeConst78 * vec2<f32>( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst78 + vec2<f32>( 0.37 ) ) * vec2<f32>( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst78 + vec2<f32>( 0.71 ) ) * vec2<f32>( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) ), ( ( ( ( cloudPerlin3( vec3<f32>( ( nodeConst79 * vec2<f32>( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst79 + vec2<f32>( 0.37 ) ) * vec2<f32>( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst79 + vec2<f32>( 0.71 ) ) * vec2<f32>( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) - ( ( ( cloudPerlin3( vec3<f32>( ( nodeConst80 * vec2<f32>( 3.0 ) ), 0.1 ), 3.0 ) * 0.5 ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst80 + vec2<f32>( 0.37 ) ) * vec2<f32>( 7.0 ) ), 0.2 ), 7.0 ) * 0.25 ) ) + ( cloudPerlin3( vec3<f32>( ( ( nodeConst80 + vec2<f32>( 0.71 ) ) * vec2<f32>( 15.0 ) ), 0.3 ), 15.0 ) * 0.1 ) ) ) ) / vec2<f32>( 0.001953125 ) ) * vec2<f32>( 0.05 ) ) ) );
	textureStore( nodeUniform0, vec2<u32>( nodeConst0 ), vec4<f32>( max( nodeVar4, ( nodeVar16 * 0.8 ) ), atan2( nodeConst81.y, nodeConst81.x ), nodeVar28, nodeVar40 ) );

	

}
