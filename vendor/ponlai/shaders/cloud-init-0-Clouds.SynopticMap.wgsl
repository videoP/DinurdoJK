// Three.js r187 - Node System

// directives


// system
var<private> instanceIndex : u32;

// locals


// structs


// uniforms
@binding( 0 ) @group( 0 ) var nodeUniform0 : texture_storage_2d<rgba8unorm, write>;

struct objectStruct {
	nodeUniform1 : u32
};
@binding( 1 ) @group( 0 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec2<f32>;
var<private> nodeVar3 : vec2<f32>;
var<private> nodeVar4 : vec2<f32>;
var<private> nodeVar5 : vec2<f32>;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : vec2<f32>;
var<private> nodeVar9 : vec2<f32>;
var<private> nodeVar10 : vec2<f32>;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec2<f32>;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : vec2<f32>;
var<private> nodeVar18 : vec2<f32>;

// codes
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


	// flow -> Clouds.SynopticMap
	if ( instanceIndex >= object.nodeUniform1 ) { return; }

	let nodeConst0 = vec2<i32>( i32( ( instanceIndex % 512u ) ), i32( ( instanceIndex / 512u ) ) );
	nodeVar0 = ( ( vec2<f32>( nodeConst0 ) + vec2<f32>( 0.5 ) ) / vec2<f32>( 512.0 ) );
	let nodeConst1 = ( ( nodeVar0 + vec2<f32>( 0.83 ) ) * vec2<f32>( 20.0, 28.0 ) );
	nodeVar1 = floor( nodeConst1 );
	nodeVar2 = fract( nodeConst1 );
	nodeVar3 = ( ( nodeVar2 * nodeVar2 ) * ( ( nodeVar2 * ( ( nodeVar2 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst2 = ( ( nodeVar0 + vec2<f32>( 1.4109999999999998 ) ) * vec2<f32>( 40.0, 56.0 ) );
	nodeVar4 = floor( nodeConst2 );
	nodeVar5 = fract( nodeConst2 );
	nodeVar6 = ( ( nodeVar5 * nodeVar5 ) * ( ( nodeVar5 * ( ( nodeVar5 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst3 = ( ( nodeVar0 + vec2<f32>( 1.9089999999999998 ) ) * vec2<f32>( 80.0, 112.0 ) );
	nodeVar7 = floor( nodeConst3 );
	nodeVar8 = fract( nodeConst3 );
	nodeVar9 = ( ( nodeVar8 * nodeVar8 ) * ( ( nodeVar8 * ( ( nodeVar8 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst4 = ( ( nodeVar0 + vec2<f32>( 0.21 ) ) * vec2<f32>( 56.0, 80.0 ) );
	nodeVar10 = floor( nodeConst4 );
	nodeVar11 = fract( nodeConst4 );
	nodeVar12 = ( ( nodeVar11 * nodeVar11 ) * ( ( nodeVar11 * ( ( nodeVar11 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst5 = ( ( nodeVar0 + vec2<f32>( 0.357 ) ) * vec2<f32>( 112.0, 160.0 ) );
	nodeVar13 = floor( nodeConst5 );
	nodeVar14 = fract( nodeConst5 );
	nodeVar15 = ( ( nodeVar14 * nodeVar14 ) * ( ( nodeVar14 * ( ( nodeVar14 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst6 = ( ( nodeVar0 + vec2<f32>( 0.48299999999999993 ) ) * vec2<f32>( 224.0, 320.0 ) );
	nodeVar16 = floor( nodeConst6 );
	nodeVar17 = fract( nodeConst6 );
	nodeVar18 = ( ( nodeVar17 * nodeVar17 ) * ( ( nodeVar17 * ( ( nodeVar17 * vec2<f32>( 6.0 ) ) - vec2<f32>( 15.0 ) ) ) + vec2<f32>( 10.0 ) ) );
	let nodeConst7 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 20.0, 28.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst8 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 20.0, 28.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst9 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 20.0, 28.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst10 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar1 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 20.0, 28.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst11 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 40.0, 56.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst12 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 40.0, 56.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst13 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 40.0, 56.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst14 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar4 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 40.0, 56.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst15 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 80.0, 112.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst16 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 80.0, 112.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst17 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 80.0, 112.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst18 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar7 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 80.0, 112.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst19 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 56.0, 80.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst20 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 56.0, 80.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst21 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 56.0, 80.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst22 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar10 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 56.0, 80.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst23 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 112.0, 160.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst24 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 112.0, 160.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst25 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 112.0, 160.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst26 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar13 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 112.0, 160.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst27 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + vec2<f32>( 0.0, 0.0 ) ), vec2<f32>( 224.0, 320.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst28 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + vec2<f32>( 1.0, 0.0 ) ), vec2<f32>( 224.0, 320.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst29 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + vec2<f32>( 0.0, 1.0 ) ), vec2<f32>( 224.0, 320.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	let nodeConst30 = ( fract( ( sin( dot( tsl_mod_vec2( ( nodeVar16 + vec2<f32>( 1.0, 1.0 ) ), vec2<f32>( 224.0, 320.0 ) ), vec2<f32>( 127.1, 311.7 ) ) ) * 43758.5453 ) ) * 6.283185307179586 );
	textureStore( nodeUniform0, vec2<u32>( nodeConst0 ), vec4<f32>( clamp( ( ( ( ( ( ( ( mix( mix( dot( vec2<f32>( cos( nodeConst7 ), sin( nodeConst7 ) ), ( nodeVar2 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst8 ), sin( nodeConst8 ) ), ( nodeVar2 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar3.x ), mix( dot( vec2<f32>( cos( nodeConst9 ), sin( nodeConst9 ) ), ( nodeVar2 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst10 ), sin( nodeConst10 ) ), ( nodeVar2 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar3.x ), nodeVar3.y ) * 0.55 ) + ( mix( mix( dot( vec2<f32>( cos( nodeConst11 ), sin( nodeConst11 ) ), ( nodeVar5 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst12 ), sin( nodeConst12 ) ), ( nodeVar5 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar6.x ), mix( dot( vec2<f32>( cos( nodeConst13 ), sin( nodeConst13 ) ), ( nodeVar5 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst14 ), sin( nodeConst14 ) ), ( nodeVar5 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar6.x ), nodeVar6.y ) * 0.3 ) ) + ( mix( mix( dot( vec2<f32>( cos( nodeConst15 ), sin( nodeConst15 ) ), ( nodeVar8 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst16 ), sin( nodeConst16 ) ), ( nodeVar8 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar9.x ), mix( dot( vec2<f32>( cos( nodeConst17 ), sin( nodeConst17 ) ), ( nodeVar8 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst18 ), sin( nodeConst18 ) ), ( nodeVar8 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar9.x ), nodeVar9.y ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 0.7 ) + ( ( ( ( ( ( mix( mix( dot( vec2<f32>( cos( nodeConst19 ), sin( nodeConst19 ) ), ( nodeVar11 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst20 ), sin( nodeConst20 ) ), ( nodeVar11 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar12.x ), mix( dot( vec2<f32>( cos( nodeConst21 ), sin( nodeConst21 ) ), ( nodeVar11 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst22 ), sin( nodeConst22 ) ), ( nodeVar11 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar12.x ), nodeVar12.y ) * 0.55 ) + ( mix( mix( dot( vec2<f32>( cos( nodeConst23 ), sin( nodeConst23 ) ), ( nodeVar14 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst24 ), sin( nodeConst24 ) ), ( nodeVar14 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar15.x ), mix( dot( vec2<f32>( cos( nodeConst25 ), sin( nodeConst25 ) ), ( nodeVar14 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst26 ), sin( nodeConst26 ) ), ( nodeVar14 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar15.x ), nodeVar15.y ) * 0.3 ) ) + ( mix( mix( dot( vec2<f32>( cos( nodeConst27 ), sin( nodeConst27 ) ), ( nodeVar17 - vec2<f32>( 0.0, 0.0 ) ) ), dot( vec2<f32>( cos( nodeConst28 ), sin( nodeConst28 ) ), ( nodeVar17 - vec2<f32>( 1.0, 0.0 ) ) ), nodeVar18.x ), mix( dot( vec2<f32>( cos( nodeConst29 ), sin( nodeConst29 ) ), ( nodeVar17 - vec2<f32>( 0.0, 1.0 ) ) ), dot( vec2<f32>( cos( nodeConst30 ), sin( nodeConst30 ) ), ( nodeVar17 - vec2<f32>( 1.0, 1.0 ) ) ), nodeVar18.x ), nodeVar18.y ) * 0.15 ) ) * 1.6 ) + 0.5 ) * 0.3 ) ), 0.0, 1.0 ), 0.0, 0.0, 1.0 ) );

	

}
