// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 2 ) @group( 0 ) var nodeUniform19 : texture_2d<f32>;
@binding( 3 ) @group( 0 ) var nodeUniform26_sampler : sampler;
@binding( 4 ) @group( 0 ) var nodeUniform26 : texture_3d<f32>;
@binding( 5 ) @group( 0 ) var nodeUniform29_sampler : sampler;
@binding( 6 ) @group( 0 ) var nodeUniform29 : texture_2d<f32>;
@binding( 7 ) @group( 0 ) var nodeUniform30_sampler : sampler;
@binding( 8 ) @group( 0 ) var nodeUniform30 : texture_2d<f32>;
@binding( 9 ) @group( 0 ) var nodeUniform48 : texture_storage_3d<rgba16float, write>;

struct cloudColumnTopReadStruct {
	value : array< vec4<f32> >
};
@binding( 1 ) @group( 0 )
var<storage, read> cloudColumnTopRead : cloudColumnTopReadStruct;

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform1 : mat4x4<f32>,
	nodeUniform2 : vec4<f32>,
	nodeUniform3 : vec3<f32>,
	nodeUniform5 : vec3<f32>,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : vec3<f32>,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : f32,
	nodeUniform13 : vec3<f32>,
	nodeUniform14 : f32,
	nodeUniform15 : f32,
	nodeUniform16 : f32,
	nodeUniform17 : vec3<f32>,
	nodeUniform18 : f32,
	nodeUniform20 : mat3x3<f32>,
	nodeUniform21 : vec4<f32>,
	nodeUniform22 : vec4<f32>,
	nodeUniform23 : vec2<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : vec4<f32>,
	nodeUniform27 : f32,
	nodeUniform28 : f32,
	nodeUniform31 : f32,
	nodeUniform32 : vec3<f32>,
	nodeUniform33 : vec3<f32>,
	nodeUniform34 : vec2<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform36 : f32,
	nodeUniform37 : vec3<f32>,
	nodeUniform38 : vec3<f32>,
	nodeUniform39 : vec3<f32>,
	nodeUniform40 : f32,
	nodeUniform41 : vec3<f32>,
	nodeUniform42 : f32,
	nodeUniform43 : f32,
	nodeUniform44 : vec3<f32>,
	nodeUniform45 : vec3<f32>,
	nodeUniform46 : f32,
	nodeUniform47 : f32,
	nodeUniform49 : vec4<f32>,
	nodeUniform50 : vec3<f32>,
	nodeUniform51 : f32,
	nodeUniform52 : f32,
	nodeUniform53 : u32
};
@binding( 0 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : i32;
var<private> nodeVar1 : i32;
var<private> nodeVar2 : vec3<f32>;
var<private> nodeVar3 : vec3<f32>;
var<private> nodeVar4 : f32;
var<private> nodeVar5 : f32;
var<private> nodeVar6 : f32;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec3<f32>;
var<private> nodeVar14 : vec3<f32>;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : vec2<f32>;
var<private> nodeVar22 : vec2<f32>;
var<private> nodeVar23 : vec3<f32>;
var<private> nodeVar24 : vec3<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : vec4<f32>;
var<private> nodeVar30 : vec3<f32>;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : vec3<f32>;
var<private> nodeVar35 : vec3<f32>;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : vec3<f32>;
var<private> nodeVar39 : vec3<f32>;
var<private> nodeVar40 : vec3<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec3<f32>;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : vec3<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : vec3<f32>;
var<private> nodeVar59 : vec3<f32>;
var<private> nodeVar60 : vec4<f32>;
var<private> nodeVar61 : vec4<f32>;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : vec3<f32>;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : vec3<f32>;
var<private> nodeVar68 : vec3<f32>;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : vec3<f32>;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : vec4<f32>;
var<private> nodeVar75 : vec4<f32>;
var<private> nodeVar76 : vec4<f32>;
var<private> nodeVar77 : vec4<f32>;
var<private> nodeVar78 : vec4<f32>;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : vec2<f32>;
var<private> nodeVar82 : vec2<f32>;
var<private> nodeVar83 : vec2<f32>;
var<private> nodeVar84 : vec3<f32>;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : vec3<f32>;
var<private> nodeVar87 : vec3<f32>;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : vec3<f32>;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : vec4<f32>;
var<private> nodeVar94 : vec4<f32>;
var<private> nodeVar95 : vec4<f32>;
var<private> nodeVar96 : vec4<f32>;
var<private> nodeVar97 : vec4<f32>;
var<private> nodeVar98 : vec2<f32>;
var<private> nodeVar99 : vec2<f32>;
var<private> nodeVar100 : vec2<f32>;
var<private> nodeVar101 : vec2<f32>;
var<private> nodeVar102 : vec2<f32>;
var<private> nodeVar103 : vec3<f32>;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : vec3<f32>;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : vec3<f32>;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : vec3<f32>;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : vec3<f32>;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : vec3<f32>;
var<private> nodeVar118 : vec3<f32>;
var<private> nodeVar119 : vec3<f32>;
var<private> nodeVar120 : vec3<f32>;
var<private> nodeVar121 : f32;

// codes
fn hazeExpShare ( x : f32 ) -> f32 {

	var nodeVar0 : f32;


	if ( ( x < 0.001 ) ) {

		nodeVar0 = ( ( 1.0 - ( x * 0.5 ) ) + ( ( x * x ) / 6.0 ) );

	} else {

		nodeVar0 = ( ( 1.0 - exp( ( - x ) ) ) / max( x, 1e-30 ) );

	}


	return nodeVar0;

}


fn hazeMeanExtinction ( a0 : f32, b0 : f32, layer : vec3<f32>, ground : vec3<f32> ) -> f32 {

	var nodeVar0 : f32;
	var nodeVar1 : f32;
	var nodeVar2 : f32;
	var nodeVar3 : f32;
	var nodeVar4 : f32;
	var nodeVar5 : f32;
	var nodeVar6 : f32;

	nodeVar0 = max( min( a0, b0 ), 0.0 );
	nodeVar1 = max( max( a0, b0 ), 0.0 );
	nodeVar2 = ( nodeVar1 - nodeVar0 );
	let nodeConst0 = min( nodeVar0, layer.z );
	nodeVar3 = ( min( nodeVar1, layer.z ) - nodeConst0 );
	nodeVar4 = ( nodeVar0 - ground.y );
	nodeVar5 = ( nodeVar1 - ground.y );
	let nodeConst1 = ( ground.z * ground.z );

	return ( ( ( select( layer.x, ( layer.x * ( nodeVar3 / max( nodeVar2, 1e-30 ) ) ), ( nodeVar1 > layer.z ) ) * exp( ( - ( nodeConst0 / layer.y ) ) ) ) * hazeExpShare( ( nodeVar3 / layer.y ) ) ) + ( ground.x * ( 1.0 - ( ( nodeVar4 + nodeVar5 ) / max( ( sqrt( ( ( nodeVar4 * nodeVar4 ) + nodeConst1 ) ) + sqrt( ( ( nodeVar5 * nodeVar5 ) + nodeConst1 ) ) ), 0.000001 ) ) ) ) );

}


fn hazeFormKeep ( depth : f32, g : f32 ) -> f32 {

	


	return ( hazeExpShare( ( ( 2.0 - g ) * depth ) ) / max( hazeExpShare( depth ), 1e-30 ) );

}


fn atmoSkyShadow ( dir : vec3<f32>, light : vec3<f32>, depth : f32, softness : f32 ) -> f32 {

	var nodeVar0 : vec3<f32>;

	nodeVar0 = ( vec3<f32>( 0.0, 1.0, 0.0 ) - ( light * vec3<f32>( light.y ) ) );

	return ( 1.0 - ( ( depth * max( ( - dot( dir, light ) ), 0.0 ) ) * exp( ( - ( max( dot( dir, ( nodeVar0 / vec3<f32>( max( length( nodeVar0 ), 0.000001 ) ) ) ), 0.0 ) / softness ) ) ) ) );

}


fn atmoCornetteShanks ( nu : f32, g : f32 ) -> f32 {

	var nodeVar0 : f32;

	nodeVar0 = ( g * g );

	return ( ( ( ( 1.0 - nodeVar0 ) * ( ( nu * nu ) + 1.0 ) ) * 0.1193662073189215 ) / ( ( nodeVar0 + 2.0 ) * pow( max( ( ( nodeVar0 + 1.0 ) - ( ( g * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) ) );

}


fn atmoSkyRayleighPhase ( nu : f32, k : f32 ) -> f32 {

	


	return ( ( ( ( nu * nu ) + 1.0 ) * 0.029841551829730376 ) + ( ( ( k * nu ) + 1.0 ) * 0.039788735772973836 ) );

}


fn tsl_mod_vec2( x : vec2f, y : vec2f ) -> vec2f { return x - y * floor( x / y ); }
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


fn fogField ( p : vec3<f32>, period : f32, rough : f32 ) -> f32 {

	

	let nodeConst0 = ( rough * rough );
	let nodeConst1 = ( nodeConst0 * rough );

	return ( ( ( ( cloudPerlin3( p, period ) + ( cloudPerlin3( ( ( p * vec3<f32>( 2.0 ) ) + vec3<f32>( 17.0, 5.0, 9.0 ) ), ( period * 2.0 ) ) * rough ) ) + ( cloudPerlin3( ( ( p * vec3<f32>( 4.0 ) ) + vec3<f32>( 3.0, 11.0, 23.0 ) ), ( period * 4.0 ) ) * nodeConst0 ) ) + ( cloudPerlin3( ( ( p * vec3<f32>( 8.0 ) ) + vec3<f32>( 13.0, 19.0, 2.0 ) ), ( period * 8.0 ) ) * nodeConst1 ) ) / ( sqrt( ( ( ( nodeConst0 + ( nodeConst0 * nodeConst0 ) ) + ( nodeConst1 * nodeConst1 ) ) + 1.0 ) ) * 0.22 ) );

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


fn hazeDropletPhase ( nu : f32, tau : f32, lobes : vec3<f32>, octaves : vec3<f32> ) -> f32 {

	

	let nodeConst0 = ( lobes.x * 1.0 );
	let nodeConst1 = ( nodeConst0 * nodeConst0 );
	let nodeConst2 = ( lobes.y * 1.0 );
	let nodeConst3 = ( nodeConst2 * nodeConst2 );
	let nodeConst4 = ( 1.0 * octaves.x );
	let nodeConst5 = ( 1.0 * octaves.z );
	let nodeConst6 = ( lobes.x * nodeConst5 );
	let nodeConst7 = ( nodeConst6 * nodeConst6 );
	let nodeConst8 = ( lobes.y * nodeConst5 );
	let nodeConst9 = ( nodeConst8 * nodeConst8 );
	let nodeConst10 = ( 1.0 * octaves.y );
	let nodeConst11 = ( nodeConst4 * octaves.x );
	let nodeConst12 = ( nodeConst5 * octaves.z );
	let nodeConst13 = ( lobes.x * nodeConst12 );
	let nodeConst14 = ( nodeConst13 * nodeConst13 );
	let nodeConst15 = ( lobes.y * nodeConst12 );
	let nodeConst16 = ( nodeConst15 * nodeConst15 );
	let nodeConst17 = ( nodeConst10 * octaves.y );
	let nodeConst18 = ( nodeConst12 * octaves.z );
	let nodeConst19 = ( lobes.x * nodeConst18 );
	let nodeConst20 = ( nodeConst19 * nodeConst19 );
	let nodeConst21 = ( lobes.y * nodeConst18 );
	let nodeConst22 = ( nodeConst21 * nodeConst21 );

	return ( ( ( ( 0.0 + ( ( 1.0 * mix( ( ( 1.0 - nodeConst1 ) / ( pow( max( ( ( 1.0 + nodeConst1 ) - ( ( nodeConst0 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst3 ) / ( pow( max( ( ( 1.0 + nodeConst3 ) - ( ( nodeConst2 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * 1.0 ) ) ) ) ) + ( ( nodeConst4 * mix( ( ( 1.0 - nodeConst7 ) / ( pow( max( ( ( 1.0 + nodeConst7 ) - ( ( nodeConst6 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst9 ) / ( pow( max( ( ( 1.0 + nodeConst9 ) - ( ( nodeConst8 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst10 ) ) ) ) ) + ( ( nodeConst11 * mix( ( ( 1.0 - nodeConst14 ) / ( pow( max( ( ( 1.0 + nodeConst14 ) - ( ( nodeConst13 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst16 ) / ( pow( max( ( ( 1.0 + nodeConst16 ) - ( ( nodeConst15 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * nodeConst17 ) ) ) ) ) + ( ( ( nodeConst11 * octaves.x ) * mix( ( ( 1.0 - nodeConst20 ) / ( pow( max( ( ( 1.0 + nodeConst20 ) - ( ( nodeConst19 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), ( ( 1.0 - nodeConst22 ) / ( pow( max( ( ( 1.0 + nodeConst22 ) - ( ( nodeConst21 * nu ) * 2.0 ) ), 0.0001 ), 1.5 ) * 12.566370614359172 ) ), lobes.z ) ) * exp( ( - ( tau * ( nodeConst17 * octaves.y ) ) ) ) ) );

}


fn bandToDisplay ( t : vec3<f32>, s : f32 ) -> vec3<f32> {

	


	return clamp( ( ( t * vec3<f32>( ( s + 1.0 ) ) ) - vec3<f32>( ( dot( t, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) * s ) ) ), vec3<f32>( 0.0 ), vec3<f32>( 1.0 ) );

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


	// flow -> Haze.Light1
	if ( instanceIndex >= object.nodeUniform53 ) { return; }


	if ( ( instanceIndex < 14400u ) ) {

		nodeVar0 = i32( ( instanceIndex % 160u ) );
		nodeVar1 = i32( ( instanceIndex / 160u ) );
		let nodeConst0 = ( vec2<f32>( ( f32( nodeVar0 ) + 0.5 ), ( f32( nodeVar1 ) + 0.5 ) ) / vec2<f32>( 160.0, 90.0 ) );
		let nodeConst1 = ( object.nodeUniform0 * vec4<f32>( ( ( nodeConst0.x * 2.0 ) - 1.0 ), ( ( ( 1.0 - nodeConst0.y ) * 2.0 ) - 1.0 ), 1.0, 1.0 ) );
		nodeVar2 = normalize( ( nodeConst1.xyz / vec3<f32>( nodeConst1.w ) ) );
		nodeVar3 = normalize( ( object.nodeUniform1 * vec4<f32>( nodeVar2, 0.0 ) ).xyz );
		nodeVar4 = ( - nodeVar2.z );
		nodeVar5 = ( ( object.nodeUniform2.x + ( ( object.nodeUniform2.y * ( exp2( ( 64.0 * object.nodeUniform2.w ) ) - 1.0 ) ) / ( object.nodeUniform2.z - 1.0 ) ) ) / nodeVar4 );
		nodeVar6 = dot( nodeVar3, object.nodeUniform3 );
		nodeVar7 = cloudColumnTopRead.value[ 0u ].w;
		nodeVar8 = cloudColumnTopRead.value[ 1u ].w;
		let nodeConst2 = clamp( nodeVar3.y, -1.0, 1.0 );
		let nodeConst3 = ( ( 1.0 - ( object.nodeUniform6 * object.nodeUniform6 ) ) / pow( max( ( ( 1.0 + ( object.nodeUniform6 * object.nodeUniform6 ) ) - ( ( nodeVar6 * object.nodeUniform6 ) * 2.0 ) ), 0.0001 ), 1.5 ) );
		nodeVar9 = mix( 1.0, ( ( ( ( ( ( ( ( ( ( ( ( ( ( object.nodeUniform5.y * -1.5456 ) + 1.3378 ) * object.nodeUniform5.y ) + -0.3245 ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * 0.327 ) + -0.2387 ) * object.nodeUniform5.y ) + 0.0476 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * 1.7246 ) + -1.0249 ) * object.nodeUniform5.y ) + 0.3233 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * -0.2483 ) + 0.3896 ) * object.nodeUniform5.y ) + -0.0331 ) ) * nodeConst2 ) + ( ( ( ( object.nodeUniform5.y * -0.2595 ) + -0.0508 ) * object.nodeUniform5.y ) + 0.8457 ) ) * nodeVar8 ) + ( nodeConst3 * nodeVar7 ) ), mix( ( object.nodeUniform7 * hazeFormKeep( ( object.nodeUniform8.y * ( nodeVar5 * hazeMeanExtinction( object.nodeUniform9.y, ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar5 ) ), object.nodeUniform10, object.nodeUniform11 ) ) ), object.nodeUniform5.y ) ), object.nodeUniform7, object.nodeUniform12 ) );
		nodeVar10 = dot( nodeVar3, object.nodeUniform13 );
		nodeVar11 = vec2<f32>( nodeVar3.x, nodeVar3.z );
		nodeVar12 = ( ( nodeVar11 / vec2<f32>( max( length( nodeVar11 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
		nodeVar13 = vec3<f32>( nodeVar12.x, 0.29237170472273677, nodeVar12.y );

		if ( ( nodeVar3.y < 0.29237170472273677 ) ) {

			nodeVar14 = nodeVar13;

		} else {

			nodeVar14 = nodeVar3;

		}

		nodeVar15 = atmoSkyShadow( nodeVar14, object.nodeUniform13, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
		nodeVar16 = mix( 1.0, ( ( ( ( ( max( nodeVar3.y, 0.0 ) * 6.0 ) + 3.0 ) / 7.0 ) * nodeVar8 ) + ( nodeConst3 * nodeVar7 ) ), object.nodeUniform12 );
		nodeVar17 = ( 1.0 - object.nodeUniform7 );
		nodeVar18 = atmoCornetteShanks( nodeVar10, object.nodeUniform5.y );
		nodeVar19 = atmoSkyRayleighPhase( nodeVar10, object.nodeUniform16 );
		nodeVar20 = dot( nodeVar3, object.nodeUniform17 );
		nodeVar21 = vec2<f32>( nodeVar3.x, nodeVar3.z );
		nodeVar22 = ( ( nodeVar21 / vec2<f32>( max( length( nodeVar21 ), 0.000001 ) ) ) * vec2<f32>( 0.9563047559630354 ) );
		nodeVar23 = vec3<f32>( nodeVar22.x, 0.29237170472273677, nodeVar22.y );

		if ( ( nodeVar3.y < 0.29237170472273677 ) ) {

			nodeVar24 = nodeVar23;

		} else {

			nodeVar24 = nodeVar3;

		}

		nodeVar25 = atmoSkyShadow( nodeVar24, object.nodeUniform17, object.nodeUniform14, ( object.nodeUniform15 * 0.017453292519943295 ) );
		nodeVar26 = ( 1.0 - object.nodeUniform7 );
		nodeVar27 = atmoCornetteShanks( nodeVar20, object.nodeUniform18 );
		nodeVar28 = atmoSkyRayleighPhase( nodeVar20, object.nodeUniform16 );
		nodeVar29 = textureLoad( nodeUniform19, vec2<i32>( ( object.nodeUniform20 * vec3<f32>( vec2<f32>( vec2<i32>( 0, 0 ) ), 1.0 ) ).xy ), u32( 0u ) );
		nodeVar30 = ( nodeVar29.xyz * vec3<f32>( ( ( nodeVar9 + 0.066 ) * 0.5 ) ) );
		nodeVar31 = dot( nodeVar3, object.nodeUniform13 );
		nodeVar32 = max( object.nodeUniform13.y, 0.05 );
		nodeVar33 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 20.0 ) );
		nodeVar34 = ( nodeVar29.xyz * vec3<f32>( 0.533 ) );
		nodeVar35 = object.nodeUniform13;
		nodeVar36 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 8.0 ) );
		nodeVar37 = ( object.nodeUniform11.y + ( object.nodeUniform11.z * 8.0 ) );
		nodeVar38 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar39 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar40 = vec3<f32>( 0.0, 0.0, 0.0 );
		nodeVar41 = 0.0;
		nodeVar42 = 0.0;
		nodeVar43 = ( object.nodeUniform2.x / nodeVar4 );
		nodeVar44 = ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar43 ) );

		for ( var i : i32 = 0; i < 64; i ++ ) {

			nodeVar45 = ( ( object.nodeUniform2.x + ( ( object.nodeUniform2.y * ( exp2( ( ( f32( i ) + 1.0 ) * object.nodeUniform2.w ) ) - 1.0 ) ) / ( object.nodeUniform2.z - 1.0 ) ) ) / nodeVar4 );
			nodeVar46 = ( object.nodeUniform9.y + ( nodeVar3.y * nodeVar45 ) );
			nodeVar47 = ( nodeVar45 - nodeVar43 );
			nodeVar48 = hazeMeanExtinction( nodeVar44, nodeVar46, object.nodeUniform10, object.nodeUniform11 );
			nodeVar49 = hazeMeanExtinction( nodeVar44, nodeVar46, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 );
			nodeVar50 = 1.0;
			nodeVar51 = ( object.nodeUniform9 + ( nodeVar3 * vec3<f32>( ( ( nodeVar43 + nodeVar45 ) * 0.5 ) ) ) );

			if ( ( ( object.nodeUniform21.y > 0.0 ) && ( min( nodeVar44, nodeVar46 ) < nodeVar37 ) ) ) {

				nodeVar52 = clamp( ( 1.5 - ( nodeVar47 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar53 = ( clamp( ( 1.5 - ( nodeVar47 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar54 = 0.0;

				if ( ( nodeVar52 > 0.0 ) ) {

					let nodeConst4 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.w ) ) );
					let nodeConst5 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar54 = ( ( cloudPerlin3( ( vec3<f32>( ( ( nodeVar51.x - nodeConst4.x ) / object.nodeUniform21.w ), ( ( nodeVar51.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst5 ), ( ( nodeVar51.z - nodeConst4.y ) / object.nodeUniform21.w ) ) + vec3<f32>( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if ( ( nodeVar53 > 0.0 ) ) {

						let nodeConst6 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.x ) ) );
						nodeVar55 = vec3<f32>( ( ( nodeVar51.x - nodeConst6.x ) / object.nodeUniform21.x ), ( ( nodeVar51.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst5 ), ( ( nodeVar51.z - nodeConst6.y ) / object.nodeUniform21.x ) );

						if ( ( object.nodeUniform25.y > 0.0 ) ) {

							nodeVar55 = ( nodeVar55 + ( vec3<f32>( cloudPerlin3( ( nodeVar55 + vec3<f32>( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar55 + vec3<f32>( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * vec3<f32>( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar54 = ( nodeVar54 + ( fogField( nodeVar55, 20.0, object.nodeUniform25.x ) * nodeVar53 ) );
						

					}

					

				}

				nodeVar56 = mix( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar51.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar50 = mix( 1.0, ( max( ( ( nodeVar54 / sqrt( ( object.nodeUniform22.w + ( nodeVar53 * nodeVar53 ) ) ) ) - nodeVar56 ), 0.0 ) / ( ( exp( ( ( nodeVar56 * nodeVar56 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar56 / ( exp( ( nodeVar56 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar52 ) );
				

			}

			nodeVar57 = max( ( nodeVar48 + ( nodeVar49 * ( nodeVar50 - 1.0 ) ) ), 0.0 );
			nodeVar41 = ( nodeVar41 + ( nodeVar47 * nodeVar48 ) );
			nodeVar42 = ( nodeVar42 + ( nodeVar47 * nodeVar57 ) );
			nodeVar58 = ( object.nodeUniform8 * vec3<f32>( ( nodeVar47 * nodeVar57 ) ) );
			nodeVar59 = ( ( vec3<f32>( 1.0, 1.0, 1.0 ) - nodeVar39 ) * ( nodeVar58 * vec3<f32>( hazeExpShare( nodeVar58.x ), hazeExpShare( nodeVar58.y ), hazeExpShare( nodeVar58.z ) ) ) );
			nodeVar60 = textureLoad( nodeUniform26, vec3<i32>( nodeVar0, nodeVar1, i ), u32( 0u ) );
			nodeVar61 = nodeVar60;
			nodeVar62 = ( nodeVar61.x * object.nodeUniform27 );
			nodeVar63 = ( ( nodeVar44 + nodeVar46 ) * 0.5 );
			nodeVar64 = ( max( nodeVar63, 0.0 ) / 1000.0 );
			nodeVar65 = vec3<f32>( 0.0, 0.0, 0.0 );
			nodeVar66 = ( max( nodeVar64, 0.002 ) + 6360.0 );
			nodeVar67 = atmoMuTexel( max( mix( nodeVar3.y, 0.5, object.nodeUniform7 ), ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar66 * nodeVar66 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar66, 128.0 );
			nodeVar68 = atmoBsplineTaps( nodeVar67.x );
			nodeVar69 = ( clamp( nodeVar68.x, nodeVar67.y, nodeVar67.z ) / 128.0 );
			nodeVar70 = ( clamp( nodeVar68.y, nodeVar67.y, nodeVar67.z ) / 128.0 );
			nodeVar71 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar64 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
			nodeVar72 = ( ( clamp( nodeVar71.x, 0.5, 15.5 ) + 0.0 ) / 32.0 );
			nodeVar73 = ( ( clamp( nodeVar71.y, 0.5, 15.5 ) + 0.0 ) / 32.0 );
			let nodeConst7 = vec2<f32>( nodeVar70, nodeVar73 );
			nodeVar74 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst7, 0.0 );
			let nodeConst8 = vec2<f32>( nodeVar69, nodeVar73 );
			nodeVar75 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst8, 0.0 );
			let nodeConst9 = vec2<f32>( nodeVar70, nodeVar72 );
			nodeVar76 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst9, 0.0 );
			let nodeConst10 = vec2<f32>( nodeVar69, nodeVar72 );
			nodeVar77 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst10, 0.0 );
			nodeVar78 = mix( mix( nodeVar74, nodeVar75, nodeVar68.z ), mix( nodeVar76, nodeVar77, nodeVar68.z ), nodeVar71.z );
			let nodeConst11 = vec2<f32>( nodeVar70, nodeVar73 );
			nodeVar79 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst11, 0.0 ).xy;
			let nodeConst12 = vec2<f32>( nodeVar69, nodeVar73 );
			nodeVar80 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst12, 0.0 ).xy;
			let nodeConst13 = vec2<f32>( nodeVar70, nodeVar72 );
			nodeVar81 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst13, 0.0 ).xy;
			let nodeConst14 = vec2<f32>( nodeVar69, nodeVar72 );
			nodeVar82 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst14, 0.0 ).xy;
			nodeVar83 = mix( mix( nodeVar79, nodeVar80, nodeVar68.z ), mix( nodeVar81, nodeVar82, nodeVar68.z ), nodeVar71.z );
			nodeVar84 = ( nodeVar78.xyz * vec3<f32>( nodeVar19 ) );
			let nodeConst15 = ( vec3<f32>( nodeVar78.w, nodeVar83.x, nodeVar83.y ) * vec3<f32>( nodeVar18 ) );
			nodeVar65 = ( nodeVar65 + ( ( ( ( mix( nodeVar84, vec3<f32>( dot( nodeVar84, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( object.nodeUniform32 * vec3<f32>( nodeVar61.y ) ) * vec3<f32>( nodeVar16 ) ) * vec3<f32>( nodeVar17 ) ) + ( object.nodeUniform33 * vec3<f32>( nodeVar62 ) ) ) ) * vec3<f32>( nodeVar15 ) ) * vec3<f32>( object.nodeUniform34.x ) ) + ( ( ( mix( nodeConst15, vec3<f32>( dot( nodeConst15, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform35 ) * vec3<f32>( nodeVar62 ) ) * vec3<f32>( object.nodeUniform34.y ) ) ) );
			nodeVar85 = ( max( nodeVar64, 0.002 ) + 6360.0 );
			nodeVar86 = atmoMuTexel( max( object.nodeUniform17.y, ( ( - sqrt( max( ( 1.0 - ( 40449600.0 / ( nodeVar85 * nodeVar85 ) ) ), 0.0 ) ) ) + 0.000001 ) ), nodeVar85, 128.0 );
			nodeVar87 = atmoBsplineTaps( nodeVar86.x );
			nodeVar88 = ( clamp( nodeVar87.x, nodeVar86.y, nodeVar86.z ) / 128.0 );
			nodeVar89 = ( clamp( nodeVar87.y, nodeVar86.y, nodeVar86.z ) / 128.0 );
			nodeVar90 = atmoBsplineTaps( ( ( sqrt( clamp( ( ( nodeVar64 - 0.002 ) / ( object.nodeUniform28 - 0.002 ) ), 0.0, 1.0 ) ) * 15.0 ) + 0.5 ) );
			nodeVar91 = ( ( clamp( nodeVar90.x, 0.5, 15.5 ) + 16.0 ) / 32.0 );
			nodeVar92 = ( ( clamp( nodeVar90.y, 0.5, 15.5 ) + 16.0 ) / 32.0 );
			let nodeConst16 = vec2<f32>( nodeVar89, nodeVar92 );
			nodeVar93 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst16, 0.0 );
			let nodeConst17 = vec2<f32>( nodeVar88, nodeVar92 );
			nodeVar94 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst17, 0.0 );
			let nodeConst18 = vec2<f32>( nodeVar89, nodeVar91 );
			nodeVar95 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst18, 0.0 );
			let nodeConst19 = vec2<f32>( nodeVar88, nodeVar91 );
			nodeVar96 = textureSampleLevel( nodeUniform29, nodeUniform29_sampler, nodeConst19, 0.0 );
			nodeVar97 = mix( mix( nodeVar93, nodeVar94, nodeVar87.z ), mix( nodeVar95, nodeVar96, nodeVar87.z ), nodeVar90.z );
			let nodeConst20 = vec2<f32>( nodeVar89, nodeVar92 );
			nodeVar98 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst20, 0.0 ).xy;
			let nodeConst21 = vec2<f32>( nodeVar88, nodeVar92 );
			nodeVar99 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst21, 0.0 ).xy;
			let nodeConst22 = vec2<f32>( nodeVar89, nodeVar91 );
			nodeVar100 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst22, 0.0 ).xy;
			let nodeConst23 = vec2<f32>( nodeVar88, nodeVar91 );
			nodeVar101 = textureSampleLevel( nodeUniform30, nodeUniform30_sampler, nodeConst23, 0.0 ).xy;
			nodeVar102 = mix( mix( nodeVar98, nodeVar99, nodeVar87.z ), mix( nodeVar100, nodeVar101, nodeVar87.z ), nodeVar90.z );
			nodeVar103 = ( ( nodeVar97.xyz * vec3<f32>( object.nodeUniform36 ) ) * vec3<f32>( nodeVar28 ) );
			let nodeConst24 = smoothstep( 200.0, 2000.0, ( ( nodeVar43 + nodeVar45 ) * 0.5 ) );
			let nodeConst25 = ( ( vec3<f32>( nodeVar97.w, nodeVar102.x, nodeVar102.y ) * vec3<f32>( object.nodeUniform40 ) ) * vec3<f32>( nodeVar27 ) );
			nodeVar65 = ( nodeVar65 + ( ( ( ( mix( nodeVar103, vec3<f32>( dot( nodeVar103, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * ( ( ( ( ( object.nodeUniform37 + ( ( object.nodeUniform38 - object.nodeUniform37 ) * vec3<f32>( nodeConst24 ) ) ) * vec3<f32>( nodeVar61.y ) ) * vec3<f32>( 1.0 ) ) * vec3<f32>( nodeVar26 ) ) + ( object.nodeUniform39 * vec3<f32>( nodeVar62 ) ) ) ) * vec3<f32>( nodeVar25 ) ) * vec3<f32>( object.nodeUniform34.x ) ) + ( ( ( mix( nodeConst25, vec3<f32>( dot( nodeConst25, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ), object.nodeUniform31 ) * object.nodeUniform41 ) * vec3<f32>( nodeVar62 ) ) * vec3<f32>( object.nodeUniform34.y ) ) ) );
			nodeVar104 = 0.0;

			if ( ( ( object.nodeUniform21.y > 0.0 ) && ( nodeVar51.y < nodeVar36 ) ) ) {

				nodeVar105 = ( nodeVar51 + ( nodeVar35 * vec3<f32>( 4.0 ) ) );
				nodeVar106 = clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar107 = ( clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar108 = 0.0;

				if ( ( nodeVar106 > 0.0 ) ) {

					let nodeConst26 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.w ) ) );
					let nodeConst27 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar108 = ( ( cloudPerlin3( ( vec3<f32>( ( ( nodeVar105.x - nodeConst26.x ) / object.nodeUniform21.w ), ( ( nodeVar105.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst27 ), ( ( nodeVar105.z - nodeConst26.y ) / object.nodeUniform21.w ) ) + vec3<f32>( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if ( ( nodeVar107 > 0.0 ) ) {

						let nodeConst28 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.x ) ) );
						nodeVar109 = vec3<f32>( ( ( nodeVar105.x - nodeConst28.x ) / object.nodeUniform21.x ), ( ( nodeVar105.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst27 ), ( ( nodeVar105.z - nodeConst28.y ) / object.nodeUniform21.x ) );

						if ( ( object.nodeUniform25.y > 0.0 ) ) {

							nodeVar109 = ( nodeVar109 + ( vec3<f32>( cloudPerlin3( ( nodeVar109 + vec3<f32>( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar109 + vec3<f32>( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * vec3<f32>( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar108 = ( nodeVar108 + ( fogField( nodeVar109, 20.0, object.nodeUniform25.x ) * nodeVar107 ) );
						

					}

					

				}

				nodeVar110 = mix( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar105.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar104 = ( nodeVar104 + ( ( hazeMeanExtinction( nodeVar105.y, nodeVar105.y, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) * ( mix( 1.0, ( max( ( ( nodeVar108 / sqrt( ( object.nodeUniform22.w + ( nodeVar107 * nodeVar107 ) ) ) ) - nodeVar110 ), 0.0 ) / ( ( exp( ( ( nodeVar110 * nodeVar110 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar110 / ( exp( ( nodeVar110 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar106 ) ) - 1.0 ) ) * 8.0 ) );
				nodeVar111 = ( nodeVar51 + ( nodeVar35 * vec3<f32>( 14.0 ) ) );
				nodeVar112 = clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.w ) ), 0.0, 1.0 );
				nodeVar113 = ( clamp( ( 1.5 - ( 0.0 / object.nodeUniform21.x ) ), 0.0, 1.0 ) * sqrt( ( 1.0 - object.nodeUniform22.w ) ) );
				nodeVar114 = 0.0;

				if ( ( nodeVar112 > 0.0 ) ) {

					let nodeConst29 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.w ) ) );
					let nodeConst30 = ( object.nodeUniform24 * 0.19999999999999998 );
					nodeVar114 = ( ( cloudPerlin3( ( vec3<f32>( ( ( nodeVar111.x - nodeConst29.x ) / object.nodeUniform21.w ), ( ( nodeVar111.y / ( object.nodeUniform21.w * object.nodeUniform21.z ) ) + nodeConst30 ), ( ( nodeVar111.z - nodeConst29.y ) / object.nodeUniform21.w ) ) + vec3<f32>( 29.0, 13.0, 7.0 ) ), 20.0 ) / 0.22 ) * sqrt( object.nodeUniform22.w ) );

					if ( ( nodeVar113 > 0.0 ) ) {

						let nodeConst31 = tsl_mod_vec2( object.nodeUniform23, ( vec2<f32>( 20.0, 20.0 ) * vec2<f32>( object.nodeUniform21.x ) ) );
						nodeVar115 = vec3<f32>( ( ( nodeVar111.x - nodeConst31.x ) / object.nodeUniform21.x ), ( ( nodeVar111.y / ( object.nodeUniform21.x * object.nodeUniform21.z ) ) + nodeConst30 ), ( ( nodeVar111.z - nodeConst31.y ) / object.nodeUniform21.x ) );

						if ( ( object.nodeUniform25.y > 0.0 ) ) {

							nodeVar115 = ( nodeVar115 + ( vec3<f32>( cloudPerlin3( ( nodeVar115 + vec3<f32>( 5.0, 31.0, 17.0 ) ), 20.0 ), 0.0, cloudPerlin3( ( nodeVar115 + vec3<f32>( 23.0, 3.0, 41.0 ) ), 20.0 ) ) * vec3<f32>( ( object.nodeUniform25.y / 0.22 ) ) ) );
							

						}

						nodeVar114 = ( nodeVar114 + ( fogField( nodeVar115, 20.0, object.nodeUniform25.x ) * nodeVar113 ) );
						

					}

					

				}

				nodeVar116 = mix( object.nodeUniform22.x, object.nodeUniform22.y, smoothstep( 0.0, 1.0, clamp( ( nodeVar111.y / object.nodeUniform22.z ), 0.0, 1.0 ) ) );
				nodeVar104 = ( nodeVar104 + ( ( hazeMeanExtinction( nodeVar111.y, nodeVar111.y, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) * ( mix( 1.0, ( max( ( ( nodeVar114 / sqrt( ( object.nodeUniform22.w + ( nodeVar113 * nodeVar113 ) ) ) ) - nodeVar116 ), 0.0 ) / ( ( exp( ( ( nodeVar116 * nodeVar116 ) * -0.5 ) ) * 0.3989 ) - ( nodeVar116 / ( exp( ( nodeVar116 * 1.702 ) ) + 1.0 ) ) ) ), ( object.nodeUniform21.y * nodeVar112 ) ) - 1.0 ) ) * 12.0 ) );
				

			}

			let nodeConst32 = ( nodeVar30 * vec3<f32>( ( object.nodeUniform7 + ( ( object.nodeUniform42 - object.nodeUniform7 ) * nodeConst24 ) ) ) );
			let nodeConst33 = ( nodeVar84 * object.nodeUniform32 );
			nodeVar117 = mix( ( ( nodeVar65 * vec3<f32>( ( object.nodeUniform5.z * object.nodeUniform5.x ) ) ) + ( ( mix( nodeConst32, ( mix( ( nodeConst33 / vec3<f32>( max( dot( nodeConst33, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ), 1e-12 ) ) ), vec3<f32>( 1.0, 1.0, 1.0 ), object.nodeUniform43 ) * vec3<f32>( dot( nodeConst32, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) ), object.nodeUniform12 ) * vec3<f32>( nodeVar61.y ) ) * vec3<f32>( object.nodeUniform5.x ) ) ), ( ( ( object.nodeUniform35 * vec3<f32>( ( nodeVar62 * hazeDropletPhase( nodeVar31, max( ( ( ( ( object.nodeUniform8.y * max( ( nodeVar33 - nodeVar51.y ), 1.0 ) ) * hazeMeanExtinction( nodeVar51.y, nodeVar33, vec3<f32>( 0.0, 1000.0, 1000000000.0 ), object.nodeUniform11 ) ) / nodeVar32 ) + ( object.nodeUniform8.y * nodeVar104 ) ), 0.0 ), object.nodeUniform44, object.nodeUniform45 ) ) ) ) + ( nodeVar34 * vec3<f32>( nodeVar61.y ) ) ) * vec3<f32>( object.nodeUniform5.x ) ), ( object.nodeUniform46 * clamp( ( ( nodeVar49 * nodeVar50 ) / max( nodeVar57, 1e-30 ) ), 0.0, 1.0 ) ) );
			nodeVar39 = ( nodeVar39 + nodeVar59 );
			nodeVar118 = bandToDisplay( nodeVar39, object.nodeUniform47 );
			nodeVar38 = ( nodeVar38 + ( nodeVar117 * ( nodeVar118 - nodeVar40 ) ) );
			nodeVar40 = nodeVar118;

			if ( ( object.nodeUniform49.w == 1.0 ) ) {

				nodeVar119 = vec3<f32>( ( ( nodeVar61.x * dot( object.nodeUniform50, vec3<f32>( 0.2126, 0.7152, 0.0722 ) ) ) * 0.05729577951308232 ) );

			} else {


				if ( ( nodeVar40.y > 1e-20 ) ) {

					nodeVar120 = ( nodeVar38 / max( nodeVar40, vec3<f32>( 1e-20, 1e-20, 1e-20 ) ) );

				} else {

					nodeVar120 = nodeVar117;

				}

				nodeVar119 = nodeVar120;

			}


			if ( ( nodeVar41 > 1e-30 ) ) {

				nodeVar121 = ( nodeVar42 / max( nodeVar41, 1e-30 ) );

			} else {

				nodeVar121 = 1.0;

			}

			textureStore( nodeUniform48, vec3<u32>( vec3<i32>( nodeVar0, nodeVar1, i ) ), vec4<f32>( min( ( ( nodeVar119 * vec3<f32>( object.nodeUniform51 ) ) * vec3<f32>( object.nodeUniform52 ) ), vec3<f32>( 65504.0, 65504.0, 65504.0 ) ), nodeVar121 ) );
			nodeVar43 = nodeVar45;
			nodeVar44 = nodeVar46;

		}

		

	}


	

}
