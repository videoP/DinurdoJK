// Shared WGSL source fragments. Expanded at their original declaration positions by shader_source_codegen.rs.
// Sections may require declarations in the consumer; see shader_modules/README.md.

// @djk-section BoneMatrix
struct BoneMatrix {
    row0: vec4<f32>,
    row1: vec4<f32>,
    row2: vec4<f32>,
};
// @djk-endsection

// @djk-section transform_point
fn transform_point(bone: BoneMatrix, point: vec3<f32>) -> vec3<f32> {
    let p = vec4<f32>(point, 1.0);
    return vec3<f32>(dot(bone.row0, p), dot(bone.row1, p), dot(bone.row2, p));
}

fn transform_vector(bone: BoneMatrix, vector: vec3<f32>) -> vec3<f32> {
    let v = vec4<f32>(vector, 0.0);
    return vec3<f32>(dot(bone.row0, v), dot(bone.row1, v), dot(bone.row2, v));
}
// @djk-endsection

// @djk-section jka_to_render
fn jka_to_render(world: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(world.x, world.z, -world.y);
}
// @djk-endsection

// @djk-section write_f32
fn write_f32(word: u32, value: f32) {
    output_words[word] = bitcast<u32>(value);
}
// @djk-endsection

// @djk-section jiggle_offset
fn jiggle_offset(draw: SkinDraw, region: u32) -> vec3<f32> {
    switch region {
        case 0u: { return draw.jiggle0.xyz; }
        case 1u: { return draw.jiggle1.xyz; }
        case 2u: { return draw.jiggle2.xyz; }
        case 3u: { return draw.jiggle3.xyz; }
        case 4u: { return draw.jiggle4.xyz; }
        default: { return vec3<f32>(0.0); }
    }
}

fn jiggle_effective_weight(draw: SkinDraw, weight: f32, coord: f32) -> f32 {
    if (abs(coord) < 2.0) {
        let bottom = draw.jiggle0.w;
        let top = draw.jiggle1.w;
        let lower = smoothstep(-0.70 + bottom, -0.15 + bottom, coord);
        var upper = 1.0;
        if (top < 0.0) {
            upper = 1.0 - smoothstep(0.65 + top, 1.0 + top, coord);
        }
        return weight * lower * upper;
    }
    return weight;
}

fn model_to_world(draw: SkinDraw, model_position: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        draw.origin.x + draw.axis0.x * model_position.x + draw.axis1.x * model_position.y + draw.axis2.x * model_position.z,
        draw.origin.y + draw.axis0.y * model_position.x + draw.axis1.y * model_position.y + draw.axis2.y * model_position.z,
        draw.origin.z + draw.axis0.z * model_position.x + draw.axis1.z * model_position.y + draw.axis2.z * model_position.z,
    );
}
// @djk-endsection
