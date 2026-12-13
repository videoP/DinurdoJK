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
@binding( 1 ) @group( 1 ) var nodeUniform1_sampler : sampler;
@binding( 2 ) @group( 1 ) var nodeUniform1 : texture_2d<f32>;

struct objectStruct {
	nodeUniform0 : vec2<f32>,
	nodeUniform4 : mat4x4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec2<i32>;
var<private> nodeVar1 : i32;
var<private> nodeVar2 : i32;
var<private> nodeVar3 : i32;
var<private> nodeVar4 : i32;
var<private> nodeVar5 : bool;
var<private> nodeVar6 : i32;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : f32;
var<private> nodeVar9 : f32;
var<private> nodeVar10 : f32;
var<private> nodeVar11 : f32;
var<private> nodeVar12 : vec2<f32>;
var<private> nodeVar13 : f32;
var<private> nodeVar14 : f32;
var<private> nodeVar15 : f32;
var<private> nodeVar16 : vec2<f32>;
var<private> nodeVar17 : f32;
var<private> nodeVar18 : f32;
var<private> nodeVar19 : f32;
var<private> nodeVar20 : vec2<f32>;
var<private> nodeVar21 : f32;
var<private> nodeVar22 : f32;
var<private> nodeVar23 : f32;
var<private> nodeVar24 : vec2<f32>;
var<private> nodeVar25 : f32;
var<private> nodeVar26 : f32;
var<private> nodeVar27 : f32;
var<private> nodeVar28 : vec2<f32>;
var<private> nodeVar29 : f32;
var<private> nodeVar30 : f32;
var<private> nodeVar31 : f32;
var<private> nodeVar32 : vec2<f32>;
var<private> nodeVar33 : f32;
var<private> nodeVar34 : f32;
var<private> nodeVar35 : f32;
var<private> nodeVar36 : vec2<f32>;
var<private> nodeVar37 : f32;
var<private> nodeVar38 : f32;
var<private> nodeVar39 : f32;
var<private> nodeVar40 : vec2<f32>;
var<private> nodeVar41 : f32;
var<private> nodeVar42 : f32;
var<private> nodeVar43 : f32;
var<private> nodeVar44 : vec2<f32>;
var<private> nodeVar45 : f32;
var<private> nodeVar46 : f32;
var<private> nodeVar47 : f32;
var<private> nodeVar48 : vec2<f32>;
var<private> nodeVar49 : f32;
var<private> nodeVar50 : f32;
var<private> nodeVar51 : f32;
var<private> nodeVar52 : vec2<f32>;
var<private> nodeVar53 : f32;
var<private> nodeVar54 : f32;
var<private> nodeVar55 : f32;
var<private> nodeVar56 : vec2<f32>;
var<private> nodeVar57 : f32;
var<private> nodeVar58 : f32;
var<private> nodeVar59 : f32;
var<private> nodeVar60 : vec2<f32>;
var<private> nodeVar61 : f32;
var<private> nodeVar62 : f32;
var<private> nodeVar63 : f32;
var<private> nodeVar64 : vec2<f32>;
var<private> nodeVar65 : f32;
var<private> nodeVar66 : f32;
var<private> nodeVar67 : f32;
var<private> nodeVar68 : vec2<f32>;
var<private> nodeVar69 : f32;
var<private> nodeVar70 : f32;
var<private> nodeVar71 : f32;
var<private> nodeVar72 : vec2<f32>;
var<private> nodeVar73 : f32;
var<private> nodeVar74 : f32;
var<private> nodeVar75 : f32;
var<private> nodeVar76 : vec2<f32>;
var<private> nodeVar77 : f32;
var<private> nodeVar78 : f32;
var<private> nodeVar79 : f32;
var<private> nodeVar80 : vec2<f32>;
var<private> nodeVar81 : f32;
var<private> nodeVar82 : f32;
var<private> nodeVar83 : f32;
var<private> nodeVar84 : vec2<f32>;
var<private> nodeVar85 : f32;
var<private> nodeVar86 : f32;
var<private> nodeVar87 : f32;
var<private> nodeVar88 : vec2<f32>;
var<private> nodeVar89 : f32;
var<private> nodeVar90 : f32;
var<private> nodeVar91 : f32;
var<private> nodeVar92 : vec2<f32>;
var<private> nodeVar93 : f32;
var<private> nodeVar94 : f32;
var<private> nodeVar95 : f32;
var<private> nodeVar96 : vec2<f32>;
var<private> nodeVar97 : f32;
var<private> nodeVar98 : f32;
var<private> nodeVar99 : f32;
var<private> nodeVar100 : vec2<f32>;
var<private> nodeVar101 : f32;
var<private> nodeVar102 : f32;
var<private> nodeVar103 : f32;
var<private> nodeVar104 : vec2<f32>;
var<private> nodeVar105 : f32;
var<private> nodeVar106 : f32;
var<private> nodeVar107 : f32;
var<private> nodeVar108 : vec2<f32>;
var<private> nodeVar109 : f32;
var<private> nodeVar110 : f32;
var<private> nodeVar111 : f32;
var<private> nodeVar112 : vec2<f32>;
var<private> nodeVar113 : f32;
var<private> nodeVar114 : f32;
var<private> nodeVar115 : f32;
var<private> nodeVar116 : vec2<f32>;
var<private> nodeVar117 : f32;
var<private> nodeVar118 : vec2<f32>;
var<private> nodeVar119 : vec2<f32>;
var<private> nodeVar120 : vec2<f32>;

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
	nodeVar4 = ( nodeVar2 - ( nodeVar3 * 32 ) );
	nodeVar5 = ( nodeVar3 == 64 );
	nodeVar6 = nodeVar4;
	nodeVar7 = vec2<f32>( 0.0, 0.0 );
	nodeVar8 = 0.0;
	let nodeConst0 = ( ( object.nodeUniform0.x / object.nodeUniform0.y ) * 0.75 );
	nodeVar9 = ( -0.5 / ( nodeConst0 * nodeConst0 ) );

	if ( nodeVar5 ) {

		nodeVar10 = 0.0010245727853352745;

	} else {

		nodeVar10 = exp( ( nodeVar9 * 169.0 ) );

	}

	nodeVar11 = nodeVar10;
	nodeVar8 = ( nodeVar8 + nodeVar11 );
	let nodeConst1 = ( nodeVar6 + -13 );
	nodeVar12 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst1, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst1 >= 0 ) && ( nodeConst1 < 32 ) ) ) {

		nodeVar13 = nodeVar11;

	} else {

		nodeVar13 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar12 * vec2<f32>( nodeVar13 ) ) );

	if ( nodeVar5 ) {

		nodeVar14 = 0.0019936282189582147;

	} else {

		nodeVar14 = exp( ( nodeVar9 * 144.0 ) );

	}

	nodeVar15 = nodeVar14;
	nodeVar8 = ( nodeVar8 + nodeVar15 );
	let nodeConst2 = ( nodeVar6 + -12 );
	nodeVar16 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst2, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst2 >= 0 ) && ( nodeConst2 < 32 ) ) ) {

		nodeVar17 = nodeVar15;

	} else {

		nodeVar17 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar16 * vec2<f32>( nodeVar17 ) ) );

	if ( nodeVar5 ) {

		nodeVar18 = 0.0036780482321592417;

	} else {

		nodeVar18 = exp( ( nodeVar9 * 121.0 ) );

	}

	nodeVar19 = nodeVar18;
	nodeVar8 = ( nodeVar8 + nodeVar19 );
	let nodeConst3 = ( nodeVar6 + -11 );
	nodeVar20 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst3, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst3 >= 0 ) && ( nodeConst3 < 32 ) ) ) {

		nodeVar21 = nodeVar19;

	} else {

		nodeVar21 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar20 * vec2<f32>( nodeVar21 ) ) );

	if ( nodeVar5 ) {

		nodeVar22 = 0.006433725972796768;

	} else {

		nodeVar22 = exp( ( nodeVar9 * 100.0 ) );

	}

	nodeVar23 = nodeVar22;
	nodeVar8 = ( nodeVar8 + nodeVar23 );
	let nodeConst4 = ( nodeVar6 + -10 );
	nodeVar24 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst4, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst4 >= 0 ) && ( nodeConst4 < 32 ) ) ) {

		nodeVar25 = nodeVar23;

	} else {

		nodeVar25 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar24 * vec2<f32>( nodeVar25 ) ) );

	if ( nodeVar5 ) {

		nodeVar26 = 0.010670372729573083;

	} else {

		nodeVar26 = exp( ( nodeVar9 * 81.0 ) );

	}

	nodeVar27 = nodeVar26;
	nodeVar8 = ( nodeVar8 + nodeVar27 );
	let nodeConst5 = ( nodeVar6 + -9 );
	nodeVar28 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst5, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst5 >= 0 ) && ( nodeConst5 < 32 ) ) ) {

		nodeVar29 = nodeVar27;

	} else {

		nodeVar29 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar28 * vec2<f32>( nodeVar29 ) ) );

	if ( nodeVar5 ) {

		nodeVar30 = 0.016779094207143623;

	} else {

		nodeVar30 = exp( ( nodeVar9 * 64.0 ) );

	}

	nodeVar31 = nodeVar30;
	nodeVar8 = ( nodeVar8 + nodeVar31 );
	let nodeConst6 = ( nodeVar6 + -8 );
	nodeVar32 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst6, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst6 >= 0 ) && ( nodeConst6 < 32 ) ) ) {

		nodeVar33 = nodeVar31;

	} else {

		nodeVar33 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar32 * vec2<f32>( nodeVar33 ) ) );

	if ( nodeVar5 ) {

		nodeVar34 = 0.025016660004489367;

	} else {

		nodeVar34 = exp( ( nodeVar9 * 49.0 ) );

	}

	nodeVar35 = nodeVar34;
	nodeVar8 = ( nodeVar8 + nodeVar35 );
	let nodeConst7 = ( nodeVar6 + -7 );
	nodeVar36 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst7, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst7 >= 0 ) && ( nodeConst7 < 32 ) ) ) {

		nodeVar37 = nodeVar35;

	} else {

		nodeVar37 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar36 * vec2<f32>( nodeVar37 ) ) );

	if ( nodeVar5 ) {

		nodeVar38 = 0.0353640528944009;

	} else {

		nodeVar38 = exp( ( nodeVar9 * 36.0 ) );

	}

	nodeVar39 = nodeVar38;
	nodeVar8 = ( nodeVar8 + nodeVar39 );
	let nodeConst8 = ( nodeVar6 + -6 );
	nodeVar40 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst8, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst8 >= 0 ) && ( nodeConst8 < 32 ) ) ) {

		nodeVar41 = nodeVar39;

	} else {

		nodeVar41 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar40 * vec2<f32>( nodeVar41 ) ) );

	if ( nodeVar5 ) {

		nodeVar42 = 0.04739872158419048;

	} else {

		nodeVar42 = exp( ( nodeVar9 * 25.0 ) );

	}

	nodeVar43 = nodeVar42;
	nodeVar8 = ( nodeVar8 + nodeVar43 );
	let nodeConst9 = ( nodeVar6 + -5 );
	nodeVar44 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst9, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst9 >= 0 ) && ( nodeConst9 < 32 ) ) ) {

		nodeVar45 = nodeVar43;

	} else {

		nodeVar45 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar44 * vec2<f32>( nodeVar45 ) ) );

	if ( nodeVar5 ) {

		nodeVar46 = 0.06023419582204014;

	} else {

		nodeVar46 = exp( ( nodeVar9 * 16.0 ) );

	}

	nodeVar47 = nodeVar46;
	nodeVar8 = ( nodeVar8 + nodeVar47 );
	let nodeConst10 = ( nodeVar6 + -4 );
	nodeVar48 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst10, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst10 >= 0 ) && ( nodeConst10 < 32 ) ) ) {

		nodeVar49 = nodeVar47;

	} else {

		nodeVar49 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar48 * vec2<f32>( nodeVar49 ) ) );

	if ( nodeVar5 ) {

		nodeVar50 = 0.07257574394020286;

	} else {

		nodeVar50 = exp( ( nodeVar9 * 9.0 ) );

	}

	nodeVar51 = nodeVar50;
	nodeVar8 = ( nodeVar8 + nodeVar51 );
	let nodeConst11 = ( nodeVar6 + -3 );
	nodeVar52 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst11, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst11 >= 0 ) && ( nodeConst11 < 32 ) ) ) {

		nodeVar53 = nodeVar51;

	} else {

		nodeVar53 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar52 * vec2<f32>( nodeVar53 ) ) );

	if ( nodeVar5 ) {

		nodeVar54 = 0.08291092636230724;

	} else {

		nodeVar54 = exp( ( nodeVar9 * 4.0 ) );

	}

	nodeVar55 = nodeVar54;
	nodeVar8 = ( nodeVar8 + nodeVar55 );
	let nodeConst12 = ( nodeVar6 + -2 );
	nodeVar56 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst12, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst12 >= 0 ) && ( nodeConst12 < 32 ) ) ) {

		nodeVar57 = nodeVar55;

	} else {

		nodeVar57 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar56 * vec2<f32>( nodeVar57 ) ) );

	if ( nodeVar5 ) {

		nodeVar58 = 0.08980570577416948;

	} else {

		nodeVar58 = exp( ( nodeVar9 * 1.0 ) );

	}

	nodeVar59 = nodeVar58;
	nodeVar8 = ( nodeVar8 + nodeVar59 );
	let nodeConst13 = ( nodeVar6 + -1 );
	nodeVar60 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst13, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst13 >= 0 ) && ( nodeConst13 < 32 ) ) ) {

		nodeVar61 = nodeVar59;

	} else {

		nodeVar61 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar60 * vec2<f32>( nodeVar61 ) ) );

	if ( nodeVar5 ) {

		nodeVar62 = 0.09222910294446676;

	} else {

		nodeVar62 = exp( ( nodeVar9 * 0.0 ) );

	}

	nodeVar63 = nodeVar62;
	nodeVar8 = ( nodeVar8 + nodeVar63 );
	let nodeConst14 = ( nodeVar6 + 0 );
	nodeVar64 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst14, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst14 >= 0 ) && ( nodeConst14 < 32 ) ) ) {

		nodeVar65 = nodeVar63;

	} else {

		nodeVar65 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar64 * vec2<f32>( nodeVar65 ) ) );

	if ( nodeVar5 ) {

		nodeVar66 = 0.08980570577416948;

	} else {

		nodeVar66 = exp( ( nodeVar9 * 1.0 ) );

	}

	nodeVar67 = nodeVar66;
	nodeVar8 = ( nodeVar8 + nodeVar67 );
	let nodeConst15 = ( nodeVar6 + 1 );
	nodeVar68 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst15, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst15 >= 0 ) && ( nodeConst15 < 32 ) ) ) {

		nodeVar69 = nodeVar67;

	} else {

		nodeVar69 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar68 * vec2<f32>( nodeVar69 ) ) );

	if ( nodeVar5 ) {

		nodeVar70 = 0.08291092636230724;

	} else {

		nodeVar70 = exp( ( nodeVar9 * 4.0 ) );

	}

	nodeVar71 = nodeVar70;
	nodeVar8 = ( nodeVar8 + nodeVar71 );
	let nodeConst16 = ( nodeVar6 + 2 );
	nodeVar72 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst16, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst16 >= 0 ) && ( nodeConst16 < 32 ) ) ) {

		nodeVar73 = nodeVar71;

	} else {

		nodeVar73 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar72 * vec2<f32>( nodeVar73 ) ) );

	if ( nodeVar5 ) {

		nodeVar74 = 0.07257574394020286;

	} else {

		nodeVar74 = exp( ( nodeVar9 * 9.0 ) );

	}

	nodeVar75 = nodeVar74;
	nodeVar8 = ( nodeVar8 + nodeVar75 );
	let nodeConst17 = ( nodeVar6 + 3 );
	nodeVar76 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst17, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst17 >= 0 ) && ( nodeConst17 < 32 ) ) ) {

		nodeVar77 = nodeVar75;

	} else {

		nodeVar77 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar76 * vec2<f32>( nodeVar77 ) ) );

	if ( nodeVar5 ) {

		nodeVar78 = 0.06023419582204014;

	} else {

		nodeVar78 = exp( ( nodeVar9 * 16.0 ) );

	}

	nodeVar79 = nodeVar78;
	nodeVar8 = ( nodeVar8 + nodeVar79 );
	let nodeConst18 = ( nodeVar6 + 4 );
	nodeVar80 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst18, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst18 >= 0 ) && ( nodeConst18 < 32 ) ) ) {

		nodeVar81 = nodeVar79;

	} else {

		nodeVar81 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar80 * vec2<f32>( nodeVar81 ) ) );

	if ( nodeVar5 ) {

		nodeVar82 = 0.04739872158419048;

	} else {

		nodeVar82 = exp( ( nodeVar9 * 25.0 ) );

	}

	nodeVar83 = nodeVar82;
	nodeVar8 = ( nodeVar8 + nodeVar83 );
	let nodeConst19 = ( nodeVar6 + 5 );
	nodeVar84 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst19, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst19 >= 0 ) && ( nodeConst19 < 32 ) ) ) {

		nodeVar85 = nodeVar83;

	} else {

		nodeVar85 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar84 * vec2<f32>( nodeVar85 ) ) );

	if ( nodeVar5 ) {

		nodeVar86 = 0.0353640528944009;

	} else {

		nodeVar86 = exp( ( nodeVar9 * 36.0 ) );

	}

	nodeVar87 = nodeVar86;
	nodeVar8 = ( nodeVar8 + nodeVar87 );
	let nodeConst20 = ( nodeVar6 + 6 );
	nodeVar88 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst20, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst20 >= 0 ) && ( nodeConst20 < 32 ) ) ) {

		nodeVar89 = nodeVar87;

	} else {

		nodeVar89 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar88 * vec2<f32>( nodeVar89 ) ) );

	if ( nodeVar5 ) {

		nodeVar90 = 0.025016660004489367;

	} else {

		nodeVar90 = exp( ( nodeVar9 * 49.0 ) );

	}

	nodeVar91 = nodeVar90;
	nodeVar8 = ( nodeVar8 + nodeVar91 );
	let nodeConst21 = ( nodeVar6 + 7 );
	nodeVar92 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst21, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst21 >= 0 ) && ( nodeConst21 < 32 ) ) ) {

		nodeVar93 = nodeVar91;

	} else {

		nodeVar93 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar92 * vec2<f32>( nodeVar93 ) ) );

	if ( nodeVar5 ) {

		nodeVar94 = 0.016779094207143623;

	} else {

		nodeVar94 = exp( ( nodeVar9 * 64.0 ) );

	}

	nodeVar95 = nodeVar94;
	nodeVar8 = ( nodeVar8 + nodeVar95 );
	let nodeConst22 = ( nodeVar6 + 8 );
	nodeVar96 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst22, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst22 >= 0 ) && ( nodeConst22 < 32 ) ) ) {

		nodeVar97 = nodeVar95;

	} else {

		nodeVar97 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar96 * vec2<f32>( nodeVar97 ) ) );

	if ( nodeVar5 ) {

		nodeVar98 = 0.010670372729573083;

	} else {

		nodeVar98 = exp( ( nodeVar9 * 81.0 ) );

	}

	nodeVar99 = nodeVar98;
	nodeVar8 = ( nodeVar8 + nodeVar99 );
	let nodeConst23 = ( nodeVar6 + 9 );
	nodeVar100 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst23, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst23 >= 0 ) && ( nodeConst23 < 32 ) ) ) {

		nodeVar101 = nodeVar99;

	} else {

		nodeVar101 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar100 * vec2<f32>( nodeVar101 ) ) );

	if ( nodeVar5 ) {

		nodeVar102 = 0.006433725972796768;

	} else {

		nodeVar102 = exp( ( nodeVar9 * 100.0 ) );

	}

	nodeVar103 = nodeVar102;
	nodeVar8 = ( nodeVar8 + nodeVar103 );
	let nodeConst24 = ( nodeVar6 + 10 );
	nodeVar104 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst24, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst24 >= 0 ) && ( nodeConst24 < 32 ) ) ) {

		nodeVar105 = nodeVar103;

	} else {

		nodeVar105 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar104 * vec2<f32>( nodeVar105 ) ) );

	if ( nodeVar5 ) {

		nodeVar106 = 0.0036780482321592417;

	} else {

		nodeVar106 = exp( ( nodeVar9 * 121.0 ) );

	}

	nodeVar107 = nodeVar106;
	nodeVar8 = ( nodeVar8 + nodeVar107 );
	let nodeConst25 = ( nodeVar6 + 11 );
	nodeVar108 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst25, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst25 >= 0 ) && ( nodeConst25 < 32 ) ) ) {

		nodeVar109 = nodeVar107;

	} else {

		nodeVar109 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar108 * vec2<f32>( nodeVar109 ) ) );

	if ( nodeVar5 ) {

		nodeVar110 = 0.0019936282189582147;

	} else {

		nodeVar110 = exp( ( nodeVar9 * 144.0 ) );

	}

	nodeVar111 = nodeVar110;
	nodeVar8 = ( nodeVar8 + nodeVar111 );
	let nodeConst26 = ( nodeVar6 + 12 );
	nodeVar112 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst26, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst26 >= 0 ) && ( nodeConst26 < 32 ) ) ) {

		nodeVar113 = nodeVar111;

	} else {

		nodeVar113 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar112 * vec2<f32>( nodeVar113 ) ) );

	if ( nodeVar5 ) {

		nodeVar114 = 0.0010245727853352745;

	} else {

		nodeVar114 = exp( ( nodeVar9 * 169.0 ) );

	}

	nodeVar115 = nodeVar114;
	nodeVar8 = ( nodeVar8 + nodeVar115 );
	let nodeConst27 = ( nodeVar6 + 13 );
	nodeVar116 = textureLoad( nodeUniform1, vec2<i32>( nodeVar0.x, ( clamp( nodeConst27, 0, 31 ) + ( nodeVar3 * 32 ) ) ), u32( 0u ) ).xy;

	if ( ( ( nodeConst27 >= 0 ) && ( nodeConst27 < 32 ) ) ) {

		nodeVar117 = nodeVar115;

	} else {

		nodeVar117 = 0.0;

	}

	nodeVar7 = ( nodeVar7 + ( nodeVar116 * vec2<f32>( nodeVar117 ) ) );
	nodeVar118 = ( nodeVar7 / vec2<f32>( nodeVar8 ) );

	if ( ( nodeVar0.y == 2080 ) ) {

		nodeVar119 = vec2<f32>( 0.0, 0.0 );

		for ( var i : i32 = 0; i < 64; i ++ ) {

			nodeVar120 = textureLoad( nodeUniform1, vec2<i32>( i, 2080 ), u32( 0u ) ).xy;
			nodeVar119 = ( nodeVar119 + nodeVar120 );

		}

		nodeVar118 = ( nodeVar119 / vec2<f32>( 64.0 ) );
		

	}


	// result

	output.color = vec4<f32>( nodeVar118, 0.0, 1.0 );

	return output;

}
