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
var<private> nodeVar2 : i32;
var<private> nodeVar3 : i32;
var<private> nodeVar4 : bool;
var<private> nodeVar5 : i32;
var<private> nodeVar6 : vec2<f32>;
var<private> nodeVar7 : f32;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : vec2<f32>;
var<private> nodeVar12 : f32;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : vec2<f32>;
var<private> nodeVar16 : f32;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : f32;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : vec2<f32>;
var<private> nodeVar24 : f32;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : vec2<f32>;
var<private> nodeVar28 : f32;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : vec2<f32>;
var<private> nodeVar32 : f32;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : vec2<f32>;
var<private> nodeVar36 : f32;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : vec2<f32>;
var<private> nodeVar40 : f32;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : vec2<f32>;
var<private> nodeVar44 : f32;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : vec2<f32>;
var<private> nodeVar48 : f32;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : vec2<f32>;
var<private> nodeVar52 : f32;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : vec2<f32>;
var<private> nodeVar56 : f32;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : vec2<f32>;
var<private> nodeVar60 : f32;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : vec2<f32>;
var<private> nodeVar64 : f32;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : vec2<f32>;
var<private> nodeVar68 : f32;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : vec2<f32>;
var<private> nodeVar72 : f32;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : vec2<f32>;
var<private> nodeVar76 : f32;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : f32;
var<private> nodeVar79 : vec2<f32>;
var<private> nodeVar80 : f32;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : vec2<f32>;
var<private> nodeVar84 : f32;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : vec2<f32>;
var<private> nodeVar88 : f32;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : vec2<f32>;
var<private> nodeVar92 : f32;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : f32;
var<private> nodeVar95 : vec2<f32>;
var<private> nodeVar96 : f32;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : vec2<f32>;
var<private> nodeVar100 : f32;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : vec2<f32>;
var<private> nodeVar104 : f32;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : vec2<f32>;
var<private> nodeVar108 : f32;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : vec2<f32>;
var<private> nodeVar112 : f32;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : vec2<f32>;
var<private> nodeVar116 : f32;
var<private> nodeVar117 : vec2<f32>;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : vec2<f32>;

// codes


@fragment
fn main( @builtin( position ) fragCoord : vec4<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec2<i32>( fragCoord.xy );

	if ( ( nodeVar0.y == 2080 ) ) {

		nodeVar1 = 2079;

	} else {

		nodeVar1 = nodeVar0.y;

	}

	nodeVar2 = nodeVar1;
	nodeVar3 = ( nodeVar2 / 32 );
	nodeVar4 = ( nodeVar3 == 64 );
	nodeVar5 = nodeVar0.x;
	nodeVar6 = vec2<f32>( 0.0, 0.0 );
	nodeVar7 = 0.0;
	nodeVar8 = ( -0.5 / ( 1.5 * 1.5 ) );

	if ( nodeVar4 ) {

		nodeVar9 = 0.0010245727853352745;

	} else {

		nodeVar9 = exp( ( nodeVar8 * 169.0 ) );

	}

	nodeVar10 = nodeVar9;
	nodeVar7 = ( nodeVar7 + nodeVar10 );
	let nodeConst0 = ( nodeVar5 + -13 );
	nodeVar11 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst0, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst0 >= 0 ) && ( nodeConst0 < 64 ) ) ) {

		nodeVar12 = nodeVar10;

	} else {

		nodeVar12 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar11 * vec2<f32>( nodeVar12 ) ) );

	if ( nodeVar4 ) {

		nodeVar13 = 0.0019936282189582147;

	} else {

		nodeVar13 = exp( ( nodeVar8 * 144.0 ) );

	}

	nodeVar14 = nodeVar13;
	nodeVar7 = ( nodeVar7 + nodeVar14 );
	let nodeConst1 = ( nodeVar5 + -12 );
	nodeVar15 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst1, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst1 >= 0 ) && ( nodeConst1 < 64 ) ) ) {

		nodeVar16 = nodeVar14;

	} else {

		nodeVar16 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar15 * vec2<f32>( nodeVar16 ) ) );

	if ( nodeVar4 ) {

		nodeVar17 = 0.0036780482321592417;

	} else {

		nodeVar17 = exp( ( nodeVar8 * 121.0 ) );

	}

	nodeVar18 = nodeVar17;
	nodeVar7 = ( nodeVar7 + nodeVar18 );
	let nodeConst2 = ( nodeVar5 + -11 );
	nodeVar19 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst2, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst2 >= 0 ) && ( nodeConst2 < 64 ) ) ) {

		nodeVar20 = nodeVar18;

	} else {

		nodeVar20 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar19 * vec2<f32>( nodeVar20 ) ) );

	if ( nodeVar4 ) {

		nodeVar21 = 0.006433725972796768;

	} else {

		nodeVar21 = exp( ( nodeVar8 * 100.0 ) );

	}

	nodeVar22 = nodeVar21;
	nodeVar7 = ( nodeVar7 + nodeVar22 );
	let nodeConst3 = ( nodeVar5 + -10 );
	nodeVar23 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst3, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst3 >= 0 ) && ( nodeConst3 < 64 ) ) ) {

		nodeVar24 = nodeVar22;

	} else {

		nodeVar24 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar23 * vec2<f32>( nodeVar24 ) ) );

	if ( nodeVar4 ) {

		nodeVar25 = 0.010670372729573083;

	} else {

		nodeVar25 = exp( ( nodeVar8 * 81.0 ) );

	}

	nodeVar26 = nodeVar25;
	nodeVar7 = ( nodeVar7 + nodeVar26 );
	let nodeConst4 = ( nodeVar5 + -9 );
	nodeVar27 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst4, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst4 >= 0 ) && ( nodeConst4 < 64 ) ) ) {

		nodeVar28 = nodeVar26;

	} else {

		nodeVar28 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar27 * vec2<f32>( nodeVar28 ) ) );

	if ( nodeVar4 ) {

		nodeVar29 = 0.016779094207143623;

	} else {

		nodeVar29 = exp( ( nodeVar8 * 64.0 ) );

	}

	nodeVar30 = nodeVar29;
	nodeVar7 = ( nodeVar7 + nodeVar30 );
	let nodeConst5 = ( nodeVar5 + -8 );
	nodeVar31 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst5, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst5 >= 0 ) && ( nodeConst5 < 64 ) ) ) {

		nodeVar32 = nodeVar30;

	} else {

		nodeVar32 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar31 * vec2<f32>( nodeVar32 ) ) );

	if ( nodeVar4 ) {

		nodeVar33 = 0.025016660004489367;

	} else {

		nodeVar33 = exp( ( nodeVar8 * 49.0 ) );

	}

	nodeVar34 = nodeVar33;
	nodeVar7 = ( nodeVar7 + nodeVar34 );
	let nodeConst6 = ( nodeVar5 + -7 );
	nodeVar35 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst6, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst6 >= 0 ) && ( nodeConst6 < 64 ) ) ) {

		nodeVar36 = nodeVar34;

	} else {

		nodeVar36 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar35 * vec2<f32>( nodeVar36 ) ) );

	if ( nodeVar4 ) {

		nodeVar37 = 0.0353640528944009;

	} else {

		nodeVar37 = exp( ( nodeVar8 * 36.0 ) );

	}

	nodeVar38 = nodeVar37;
	nodeVar7 = ( nodeVar7 + nodeVar38 );
	let nodeConst7 = ( nodeVar5 + -6 );
	nodeVar39 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst7, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst7 >= 0 ) && ( nodeConst7 < 64 ) ) ) {

		nodeVar40 = nodeVar38;

	} else {

		nodeVar40 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar39 * vec2<f32>( nodeVar40 ) ) );

	if ( nodeVar4 ) {

		nodeVar41 = 0.04739872158419048;

	} else {

		nodeVar41 = exp( ( nodeVar8 * 25.0 ) );

	}

	nodeVar42 = nodeVar41;
	nodeVar7 = ( nodeVar7 + nodeVar42 );
	let nodeConst8 = ( nodeVar5 + -5 );
	nodeVar43 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst8, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst8 >= 0 ) && ( nodeConst8 < 64 ) ) ) {

		nodeVar44 = nodeVar42;

	} else {

		nodeVar44 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar43 * vec2<f32>( nodeVar44 ) ) );

	if ( nodeVar4 ) {

		nodeVar45 = 0.06023419582204014;

	} else {

		nodeVar45 = exp( ( nodeVar8 * 16.0 ) );

	}

	nodeVar46 = nodeVar45;
	nodeVar7 = ( nodeVar7 + nodeVar46 );
	let nodeConst9 = ( nodeVar5 + -4 );
	nodeVar47 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst9, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst9 >= 0 ) && ( nodeConst9 < 64 ) ) ) {

		nodeVar48 = nodeVar46;

	} else {

		nodeVar48 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar47 * vec2<f32>( nodeVar48 ) ) );

	if ( nodeVar4 ) {

		nodeVar49 = 0.07257574394020286;

	} else {

		nodeVar49 = exp( ( nodeVar8 * 9.0 ) );

	}

	nodeVar50 = nodeVar49;
	nodeVar7 = ( nodeVar7 + nodeVar50 );
	let nodeConst10 = ( nodeVar5 + -3 );
	nodeVar51 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst10, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst10 >= 0 ) && ( nodeConst10 < 64 ) ) ) {

		nodeVar52 = nodeVar50;

	} else {

		nodeVar52 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar51 * vec2<f32>( nodeVar52 ) ) );

	if ( nodeVar4 ) {

		nodeVar53 = 0.08291092636230724;

	} else {

		nodeVar53 = exp( ( nodeVar8 * 4.0 ) );

	}

	nodeVar54 = nodeVar53;
	nodeVar7 = ( nodeVar7 + nodeVar54 );
	let nodeConst11 = ( nodeVar5 + -2 );
	nodeVar55 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst11, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst11 >= 0 ) && ( nodeConst11 < 64 ) ) ) {

		nodeVar56 = nodeVar54;

	} else {

		nodeVar56 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar55 * vec2<f32>( nodeVar56 ) ) );

	if ( nodeVar4 ) {

		nodeVar57 = 0.08980570577416948;

	} else {

		nodeVar57 = exp( ( nodeVar8 * 1.0 ) );

	}

	nodeVar58 = nodeVar57;
	nodeVar7 = ( nodeVar7 + nodeVar58 );
	let nodeConst12 = ( nodeVar5 + -1 );
	nodeVar59 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst12, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst12 >= 0 ) && ( nodeConst12 < 64 ) ) ) {

		nodeVar60 = nodeVar58;

	} else {

		nodeVar60 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar59 * vec2<f32>( nodeVar60 ) ) );

	if ( nodeVar4 ) {

		nodeVar61 = 0.09222910294446676;

	} else {

		nodeVar61 = exp( ( nodeVar8 * 0.0 ) );

	}

	nodeVar62 = nodeVar61;
	nodeVar7 = ( nodeVar7 + nodeVar62 );
	let nodeConst13 = ( nodeVar5 + 0 );
	nodeVar63 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst13, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst13 >= 0 ) && ( nodeConst13 < 64 ) ) ) {

		nodeVar64 = nodeVar62;

	} else {

		nodeVar64 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar63 * vec2<f32>( nodeVar64 ) ) );

	if ( nodeVar4 ) {

		nodeVar65 = 0.08980570577416948;

	} else {

		nodeVar65 = exp( ( nodeVar8 * 1.0 ) );

	}

	nodeVar66 = nodeVar65;
	nodeVar7 = ( nodeVar7 + nodeVar66 );
	let nodeConst14 = ( nodeVar5 + 1 );
	nodeVar67 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst14, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst14 >= 0 ) && ( nodeConst14 < 64 ) ) ) {

		nodeVar68 = nodeVar66;

	} else {

		nodeVar68 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar67 * vec2<f32>( nodeVar68 ) ) );

	if ( nodeVar4 ) {

		nodeVar69 = 0.08291092636230724;

	} else {

		nodeVar69 = exp( ( nodeVar8 * 4.0 ) );

	}

	nodeVar70 = nodeVar69;
	nodeVar7 = ( nodeVar7 + nodeVar70 );
	let nodeConst15 = ( nodeVar5 + 2 );
	nodeVar71 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst15, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst15 >= 0 ) && ( nodeConst15 < 64 ) ) ) {

		nodeVar72 = nodeVar70;

	} else {

		nodeVar72 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar71 * vec2<f32>( nodeVar72 ) ) );

	if ( nodeVar4 ) {

		nodeVar73 = 0.07257574394020286;

	} else {

		nodeVar73 = exp( ( nodeVar8 * 9.0 ) );

	}

	nodeVar74 = nodeVar73;
	nodeVar7 = ( nodeVar7 + nodeVar74 );
	let nodeConst16 = ( nodeVar5 + 3 );
	nodeVar75 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst16, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst16 >= 0 ) && ( nodeConst16 < 64 ) ) ) {

		nodeVar76 = nodeVar74;

	} else {

		nodeVar76 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar75 * vec2<f32>( nodeVar76 ) ) );

	if ( nodeVar4 ) {

		nodeVar77 = 0.06023419582204014;

	} else {

		nodeVar77 = exp( ( nodeVar8 * 16.0 ) );

	}

	nodeVar78 = nodeVar77;
	nodeVar7 = ( nodeVar7 + nodeVar78 );
	let nodeConst17 = ( nodeVar5 + 4 );
	nodeVar79 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst17, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst17 >= 0 ) && ( nodeConst17 < 64 ) ) ) {

		nodeVar80 = nodeVar78;

	} else {

		nodeVar80 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar79 * vec2<f32>( nodeVar80 ) ) );

	if ( nodeVar4 ) {

		nodeVar81 = 0.04739872158419048;

	} else {

		nodeVar81 = exp( ( nodeVar8 * 25.0 ) );

	}

	nodeVar82 = nodeVar81;
	nodeVar7 = ( nodeVar7 + nodeVar82 );
	let nodeConst18 = ( nodeVar5 + 5 );
	nodeVar83 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst18, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst18 >= 0 ) && ( nodeConst18 < 64 ) ) ) {

		nodeVar84 = nodeVar82;

	} else {

		nodeVar84 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar83 * vec2<f32>( nodeVar84 ) ) );

	if ( nodeVar4 ) {

		nodeVar85 = 0.0353640528944009;

	} else {

		nodeVar85 = exp( ( nodeVar8 * 36.0 ) );

	}

	nodeVar86 = nodeVar85;
	nodeVar7 = ( nodeVar7 + nodeVar86 );
	let nodeConst19 = ( nodeVar5 + 6 );
	nodeVar87 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst19, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst19 >= 0 ) && ( nodeConst19 < 64 ) ) ) {

		nodeVar88 = nodeVar86;

	} else {

		nodeVar88 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar87 * vec2<f32>( nodeVar88 ) ) );

	if ( nodeVar4 ) {

		nodeVar89 = 0.025016660004489367;

	} else {

		nodeVar89 = exp( ( nodeVar8 * 49.0 ) );

	}

	nodeVar90 = nodeVar89;
	nodeVar7 = ( nodeVar7 + nodeVar90 );
	let nodeConst20 = ( nodeVar5 + 7 );
	nodeVar91 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst20, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst20 >= 0 ) && ( nodeConst20 < 64 ) ) ) {

		nodeVar92 = nodeVar90;

	} else {

		nodeVar92 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar91 * vec2<f32>( nodeVar92 ) ) );

	if ( nodeVar4 ) {

		nodeVar93 = 0.016779094207143623;

	} else {

		nodeVar93 = exp( ( nodeVar8 * 64.0 ) );

	}

	nodeVar94 = nodeVar93;
	nodeVar7 = ( nodeVar7 + nodeVar94 );
	let nodeConst21 = ( nodeVar5 + 8 );
	nodeVar95 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst21, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst21 >= 0 ) && ( nodeConst21 < 64 ) ) ) {

		nodeVar96 = nodeVar94;

	} else {

		nodeVar96 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar95 * vec2<f32>( nodeVar96 ) ) );

	if ( nodeVar4 ) {

		nodeVar97 = 0.010670372729573083;

	} else {

		nodeVar97 = exp( ( nodeVar8 * 81.0 ) );

	}

	nodeVar98 = nodeVar97;
	nodeVar7 = ( nodeVar7 + nodeVar98 );
	let nodeConst22 = ( nodeVar5 + 9 );
	nodeVar99 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst22, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst22 >= 0 ) && ( nodeConst22 < 64 ) ) ) {

		nodeVar100 = nodeVar98;

	} else {

		nodeVar100 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar99 * vec2<f32>( nodeVar100 ) ) );

	if ( nodeVar4 ) {

		nodeVar101 = 0.006433725972796768;

	} else {

		nodeVar101 = exp( ( nodeVar8 * 100.0 ) );

	}

	nodeVar102 = nodeVar101;
	nodeVar7 = ( nodeVar7 + nodeVar102 );
	let nodeConst23 = ( nodeVar5 + 10 );
	nodeVar103 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst23, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst23 >= 0 ) && ( nodeConst23 < 64 ) ) ) {

		nodeVar104 = nodeVar102;

	} else {

		nodeVar104 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar103 * vec2<f32>( nodeVar104 ) ) );

	if ( nodeVar4 ) {

		nodeVar105 = 0.0036780482321592417;

	} else {

		nodeVar105 = exp( ( nodeVar8 * 121.0 ) );

	}

	nodeVar106 = nodeVar105;
	nodeVar7 = ( nodeVar7 + nodeVar106 );
	let nodeConst24 = ( nodeVar5 + 11 );
	nodeVar107 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst24, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst24 >= 0 ) && ( nodeConst24 < 64 ) ) ) {

		nodeVar108 = nodeVar106;

	} else {

		nodeVar108 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar107 * vec2<f32>( nodeVar108 ) ) );

	if ( nodeVar4 ) {

		nodeVar109 = 0.0019936282189582147;

	} else {

		nodeVar109 = exp( ( nodeVar8 * 144.0 ) );

	}

	nodeVar110 = nodeVar109;
	nodeVar7 = ( nodeVar7 + nodeVar110 );
	let nodeConst25 = ( nodeVar5 + 12 );
	nodeVar111 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst25, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst25 >= 0 ) && ( nodeConst25 < 64 ) ) ) {

		nodeVar112 = nodeVar110;

	} else {

		nodeVar112 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar111 * vec2<f32>( nodeVar112 ) ) );

	if ( nodeVar4 ) {

		nodeVar113 = 0.0010245727853352745;

	} else {

		nodeVar113 = exp( ( nodeVar8 * 169.0 ) );

	}

	nodeVar114 = nodeVar113;
	nodeVar7 = ( nodeVar7 + nodeVar114 );
	let nodeConst26 = ( nodeVar5 + 13 );
	nodeVar115 = textureLoad( nodeUniform0, vec2<i32>( clamp( nodeConst26, 0, 63 ), nodeVar2 ), u32( 0u ) ).xy;

	if ( ( ( nodeConst26 >= 0 ) && ( nodeConst26 < 64 ) ) ) {

		nodeVar116 = nodeVar114;

	} else {

		nodeVar116 = 0.0;

	}

	nodeVar6 = ( nodeVar6 + ( nodeVar115 * vec2<f32>( nodeVar116 ) ) );
	nodeVar117 = ( nodeVar6 / vec2<f32>( nodeVar7 ) );

	if ( ( nodeVar0.y == 2080 ) ) {

		nodeVar118 = vec2<f32>( 0.0, 0.0 );

		for ( var i : i32 = 0; i < 32; i ++ ) {

			nodeVar119 = textureLoad( nodeUniform0, vec2<i32>( nodeVar0.x, ( i + 2048 ) ), u32( 0u ) ).xy;
			nodeVar118 = ( nodeVar118 + nodeVar119 );

		}

		nodeVar117 = ( nodeVar118 / vec2<f32>( 32.0 ) );
		

	}


	// result

	output.color = vec4<f32>( nodeVar117, 0.0, 1.0 );

	return output;

}
