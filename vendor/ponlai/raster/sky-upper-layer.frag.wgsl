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

struct objectStruct {
	nodeUniform1 : vec2<f32>,
	nodeUniform2 : f32,
	nodeUniform3 : f32,
	nodeUniform4 : f32,
	nodeUniform7 : mat4x4<f32>
};
@binding( 2 ) @group( 1 )
var<uniform> object : objectStruct;

// vars
var<private> nodeVar0 : vec4<f32>;
var<private> nodeVar1 : vec2<f32>;
var<private> nodeVar2 : vec4<f32>;
var<private> nodeVar3 : vec4<f32>;
var<private> nodeVar4 : vec4<f32>;
var<private> nodeVar5 : vec4<f32>;
var<private> nodeVar6 : vec4<f32>;
var<private> nodeVar7 : vec2<f32>;
var<private> nodeVar8 : vec4<f32>;
var<private> nodeVar9 : vec4<f32>;
var<private> nodeVar10 : vec4<f32>;
var<private> nodeVar11 : vec4<f32>;
var<private> nodeVar12 : vec4<f32>;
var<private> nodeVar13 : vec2<f32>;
var<private> nodeVar14 : vec4<f32>;
var<private> nodeVar15 : vec4<f32>;
var<private> nodeVar16 : vec4<f32>;
var<private> nodeVar17 : vec4<f32>;
var<private> nodeVar18 : vec4<f32>;
var<private> nodeVar19 : vec2<f32>;
var<private> nodeVar20 : vec4<f32>;
var<private> nodeVar21 : vec4<f32>;
var<private> nodeVar22 : vec4<f32>;
var<private> nodeVar23 : vec4<f32>;
var<private> nodeVar24 : vec4<f32>;

// codes
fn equirectToDir ( q : vec2<f32> ) -> vec3<f32> {

	var nodeVar0 : f32;
	var nodeVar1 : f32;

	nodeVar0 = ( ( q.x - 0.5 ) * 6.283185307179586 );
	nodeVar1 = ( ( q.y - 0.5 ) * 3.141592653589793 );

	return vec3<f32>( ( cos( nodeVar1 ) * cos( nodeVar0 ) ), sin( nodeVar1 ), ( cos( nodeVar1 ) * sin( nodeVar0 ) ) );

}


fn cloudDirectionToDome ( d : vec3<f32> ) -> vec2<f32> {

	


	return vec2<f32>( ( ( atan2( d.z, d.x ) * 0.15915494309189535 ) + 0.5 ), sqrt( max( ( asin( clamp( d.y, 0.0, 1.0 ) ) * 0.6366197723675814 ), 0.0 ) ) );

}




@fragment
fn main( @location( 0 ) nodeVarying4 : vec2<f32> ) -> OutputStruct {

	// flow
	// code

	nodeVar0 = vec4<f32>( 0.0, 0.0, 0.0, 0.0 );
	let nodeConst0 = ( nodeVarying4 + ( vec2<f32>( 0.001953125, 0.0078125 ) * vec2<f32>( -0.3, -0.3 ) ) );
	let nodeConst1 = equirectToDir( vec2<f32>( nodeConst0.x, ( ( clamp( nodeConst0.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar1 = cloudDirectionToDome( nodeConst1 );
	nodeVar2 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * vec2<f32>( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar3 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * vec2<f32>( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar4 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * vec2<f32>( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar5 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar1 + ( object.nodeUniform1 * vec2<f32>( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar6 = ( ( ( ( nodeVar2 + nodeVar3 ) + nodeVar4 ) + nodeVar5 ) * vec4<f32>( 0.25 ) );
	let nodeConst2 = smoothstep( -0.04, 0.0, nodeConst1.y );
	nodeVar0 = ( nodeVar0 + vec4<f32>( ( ( ( nodeVar6.xyz * vec3<f32>( object.nodeUniform2 ) ) * vec3<f32>( object.nodeUniform3 ) ) * vec3<f32>( nodeConst2 ) ), mix( 1.0, nodeVar6.w, nodeConst2 ) ) );
	let nodeConst3 = ( nodeVarying4 + ( vec2<f32>( 0.001953125, 0.0078125 ) * vec2<f32>( 0.3, -0.3 ) ) );
	let nodeConst4 = equirectToDir( vec2<f32>( nodeConst3.x, ( ( clamp( nodeConst3.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar7 = cloudDirectionToDome( nodeConst4 );
	nodeVar8 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * vec2<f32>( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar9 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * vec2<f32>( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar10 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * vec2<f32>( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar11 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar7 + ( object.nodeUniform1 * vec2<f32>( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar12 = ( ( ( ( nodeVar8 + nodeVar9 ) + nodeVar10 ) + nodeVar11 ) * vec4<f32>( 0.25 ) );
	let nodeConst5 = smoothstep( -0.04, 0.0, nodeConst4.y );
	nodeVar0 = ( nodeVar0 + vec4<f32>( ( ( ( nodeVar12.xyz * vec3<f32>( object.nodeUniform2 ) ) * vec3<f32>( object.nodeUniform3 ) ) * vec3<f32>( nodeConst5 ) ), mix( 1.0, nodeVar12.w, nodeConst5 ) ) );
	let nodeConst6 = ( nodeVarying4 + ( vec2<f32>( 0.001953125, 0.0078125 ) * vec2<f32>( -0.3, 0.3 ) ) );
	let nodeConst7 = equirectToDir( vec2<f32>( nodeConst6.x, ( ( clamp( nodeConst6.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar13 = cloudDirectionToDome( nodeConst7 );
	nodeVar14 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * vec2<f32>( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar15 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * vec2<f32>( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar16 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * vec2<f32>( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar17 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar13 + ( object.nodeUniform1 * vec2<f32>( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar18 = ( ( ( ( nodeVar14 + nodeVar15 ) + nodeVar16 ) + nodeVar17 ) * vec4<f32>( 0.25 ) );
	let nodeConst8 = smoothstep( -0.04, 0.0, nodeConst7.y );
	nodeVar0 = ( nodeVar0 + vec4<f32>( ( ( ( nodeVar18.xyz * vec3<f32>( object.nodeUniform2 ) ) * vec3<f32>( object.nodeUniform3 ) ) * vec3<f32>( nodeConst8 ) ), mix( 1.0, nodeVar18.w, nodeConst8 ) ) );
	let nodeConst9 = ( nodeVarying4 + ( vec2<f32>( 0.001953125, 0.0078125 ) * vec2<f32>( 0.3, 0.3 ) ) );
	let nodeConst10 = equirectToDir( vec2<f32>( nodeConst9.x, ( ( clamp( nodeConst9.y, 0.0, 1.0 ) * 0.5 ) + 0.5 ) ) );
	nodeVar19 = cloudDirectionToDome( nodeConst10 );
	nodeVar20 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * vec2<f32>( -1.0, -1.0 ) ) ), 0.0 );
	nodeVar21 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * vec2<f32>( 1.0, -1.0 ) ) ), 0.0 );
	nodeVar22 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * vec2<f32>( -1.0, 1.0 ) ) ), 0.0 );
	nodeVar23 = textureSampleLevel( nodeUniform0, nodeUniform0_sampler, ( nodeVar19 + ( object.nodeUniform1 * vec2<f32>( 1.0, 1.0 ) ) ), 0.0 );
	nodeVar24 = ( ( ( ( nodeVar20 + nodeVar21 ) + nodeVar22 ) + nodeVar23 ) * vec4<f32>( 0.25 ) );
	let nodeConst11 = smoothstep( -0.04, 0.0, nodeConst10.y );
	nodeVar0 = ( nodeVar0 + vec4<f32>( ( ( ( nodeVar24.xyz * vec3<f32>( object.nodeUniform2 ) ) * vec3<f32>( object.nodeUniform3 ) ) * vec3<f32>( nodeConst11 ) ), mix( 1.0, nodeVar24.w, nodeConst11 ) ) );

	// result

	output.color = vec4<f32>( min( ( ( nodeVar0.xyz * vec3<f32>( 0.25 ) ) * vec3<f32>( object.nodeUniform4 ) ), vec3<f32>( 32768.0, 32768.0, 32768.0 ) ), ( nodeVar0.w * 0.25 ) );

	return output;

}
