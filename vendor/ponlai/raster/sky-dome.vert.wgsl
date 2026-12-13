// Three.js r187 - Node System

// directives


// structs


// uniforms

struct objectStruct {
	nodeUniform0 : mat4x4<f32>,
	nodeUniform2 : vec3<f32>,
	nodeUniform3 : f32,
	nodeUniform6 : f32,
	nodeUniform7 : f32,
	nodeUniform8 : f32,
	nodeUniform9 : vec3<f32>,
	nodeUniform10 : vec3<f32>,
	nodeUniform11 : vec3<f32>,
	nodeUniform12 : vec2<f32>,
	nodeUniform13 : f32,
	nodeUniform14 : vec2<f32>,
	nodeUniform16 : f32,
	nodeUniform18 : vec2<f32>,
	nodeUniform19 : vec2<f32>,
	nodeUniform20 : vec2<f32>,
	nodeUniform21 : f32,
	nodeUniform23 : vec2<f32>,
	nodeUniform24 : f32,
	nodeUniform25 : f32,
	nodeUniform26 : f32,
	nodeUniform27 : f32,
	nodeUniform28 : vec2<f32>,
	nodeUniform29 : vec3<f32>,
	nodeUniform30 : vec4<f32>,
	nodeUniform31 : vec3<f32>,
	nodeUniform32 : vec4<f32>,
	nodeUniform33 : vec3<f32>,
	nodeUniform34 : vec4<f32>,
	nodeUniform35 : vec3<f32>,
	nodeUniform36 : vec4<f32>,
	nodeUniform37 : f32,
	nodeUniform38 : mat3x3<f32>,
	nodeUniform41 : f32,
	nodeUniform42 : f32,
	nodeUniform45 : vec3<f32>,
	nodeUniform46 : vec3<f32>,
	nodeUniform47 : f32,
	nodeUniform49 : mat3x3<f32>,
	nodeUniform50 : f32,
	nodeUniform51 : vec3<f32>,
	nodeUniform53 : f32,
	nodeUniform54 : f32,
	nodeUniform55 : f32,
	nodeUniform56 : f32,
	nodeUniform57 : f32,
	nodeUniform58 : f32,
	nodeUniform59 : f32,
	nodeUniform60 : f32,
	nodeUniform61 : f32,
	nodeUniform62 : f32,
	nodeUniform63 : f32,
	nodeUniform64 : f32,
	nodeUniform65 : mat4x4<f32>,
	nodeUniform66 : mat4x4<f32>,
	nodeUniform67 : vec3<f32>,
	nodeUniform68 : f32,
	nodeUniform69 : vec4<f32>,
	nodeUniform70 : vec3<f32>,
	nodeUniform71 : vec4<f32>,
	nodeUniform73 : f32,
	nodeUniform74 : vec3<f32>,
	nodeUniform75 : vec3<f32>,
	nodeUniform76 : vec3<f32>,
	nodeUniform77 : f32,
	nodeUniform78 : f32,
	nodeUniform80 : f32,
	nodeUniform81 : f32,
	nodeUniform82 : f32,
	nodeUniform83 : f32,
	nodeUniform84 : f32,
	nodeUniform85 : f32,
	nodeUniform86 : f32,
	nodeUniform87 : vec3<f32>,
	nodeUniform88 : f32,
	nodeUniform89 : f32,
	nodeUniform90 : f32,
	nodeUniform91 : vec3<f32>,
	nodeUniform92 : f32,
	nodeUniform93 : f32,
	nodeUniform94 : f32,
	nodeUniform95 : f32,
	nodeUniform96 : vec3<f32>,
	nodeUniform97 : vec3<f32>,
	nodeUniform99 : f32,
	nodeUniform101 : vec3<f32>,
	nodeUniform102 : vec3<f32>,
	nodeUniform103 : f32,
	nodeUniform104 : f32,
	nodeUniform105 : f32,
	nodeUniform106 : f32,
	nodeUniform108 : mat4x4<f32>,
	nodeUniform112 : mat3x3<f32>,
	engineSkyControls : vec4<f32>
};
@binding( 0 ) @group( 1 )
var<uniform> object : objectStruct;

struct renderStruct {
	nodeUniform110 : vec2<f32>,
	nodeUniform107 : mat4x4<f32>,
	cameraProjectionMatrix : mat4x4<f32>,
	cameraViewMatrix : mat4x4<f32>,
	cameraPosition : vec3<f32>,
	nodeUniform109 : vec2<f32>
};
@binding( 0 ) @group( 0 )
var<uniform> render : renderStruct;

// varyings

struct VaryingsStruct {
	@location( 0 ) v_positionWorld : vec3<f32>,
	@location( 1 ) vMotionPrevious : vec4<f32>,
	@builtin( position ) builtinClipSpace : vec4<f32>
};
var<private> varyings : VaryingsStruct;

// vars
var<private> modelViewMatrix : mat4x4<f32>;
var<private> v_modelViewProjection : vec4<f32>;
var<private> v_positionView : vec3<f32>;
var<private> positionLocal : vec3<f32>;
var<private> positionPrevious : vec3<f32>;
var<private> VERTEX_v_modelViewProjection : vec4<f32>;

// codes


@vertex
fn main( @location( 0 ) position : vec3<f32> ) -> VaryingsStruct {

	// flow
	// code

	positionLocal = position;
	varyings.v_positionWorld = ( object.nodeUniform0 * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	positionPrevious = position;
	let nodeConst65 = ( render.nodeUniform107 * ( object.nodeUniform108 * vec4<f32>( positionPrevious, 1.0 ) ) );
	varyings.vMotionPrevious = nodeConst65;
	modelViewMatrix = ( render.cameraViewMatrix * object.nodeUniform0 );
	v_positionView = ( modelViewMatrix * vec4<f32>( positionLocal, 1.0 ) ).xyz;
	let VERTEX_nodeConst68 = ( render.cameraProjectionMatrix * vec4<f32>( v_positionView, 1.0 ) );
	VERTEX_v_modelViewProjection = VERTEX_nodeConst68;

	// result

	varyings.builtinClipSpace = VERTEX_v_modelViewProjection;

	return varyings;

}
