@compute @workgroup_size(4, 4, 4)
fn hv_build_lighting_cache(@builtin(global_invocation_id) gid: vec3<u32>) {
    let size = textureDimensions(hv_cache_write);
    if (any(gid >= size)) {
        return;
    }
    let uvw = (vec3<f32>(gid) + 0.5) / vec3<f32>(size);
    let world = hv_from_uvw(uvw);
    var light = vec3<f32>(0.0);
    // A trilinear sample needs its neighbouring cache points as well.
    let pad = 2.0 * hv_box_half_extent().y / f32(size.y);
    if (hv_support(world, pad)) {
        light = hv_cache_light(world);
    }
    textureStore(hv_cache_write, gid, vec4<f32>(light, 0.0));
}


// Standard instances have no spatial bounds for a block of march samples.
fn hv_empty_run(first: vec3<f32>, delta: vec3<f32>) -> bool { return false; }

fn hv_march_sample(world: vec3<f32>, eye: vec3<f32>, ray_dx: vec3<f32>, ray_dy: vec3<f32>) -> HvSample {
    if (!hv_support(world, 0.0)) {
        return HvSample();
    }
    return hv_sample(world, eye, ray_dx, ray_dy);
}
