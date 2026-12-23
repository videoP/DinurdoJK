// DinurdoJK acid presentation, NOT a port of MI_Mud1_WorldSpace.
// Shares FNL SURFACE flow phases and density-normal helpers; no lava thermal
// tone-map, black crust, fire or new simulation. The host specializes FLUID_ACID.
fn acid_shade(in: LavaVertexOut, front: bool) -> NinjaLavaSurface {
    let sim_uv = lava_sim_uv(in.world_cm.xy);
    let sim = ninja_lava_sim(lava_sim, lava_sim_sampler, sim_uv);
    let trail_n = ninja_river_height_normal_level(lava_sim, lava_sim_sampler, sim_uv, 0.004, -2.0,
        vec4<f32>(0.0, 0.0, 1.0, 0.0));
    // Keep small bubbles visible in the normal field even below mesh spacing.
    let event = lava_activity(vec3<f32>(in.world_cm.xy, in.base_z));
    return acid_shade_with_sim(in.world_cm.xy + in.flow_shift, sim, trail_n, event.yz, in.tint,
        vec2<f32>(0.0), front);
}

// acid_shade with the trail sample (`sim`, its height normal `trail_n`) and the event
// slope supplied by the host. `flow_velocity` joins the tile velocity in the flow phases,
// as the SURFACE graph adds SimVelocity to TileMap1Velocity (zero for authored sheets).
fn acid_shade_with_sim(world_xy: vec2<f32>, sim: vec4<f32>, trail_n: vec3<f32>, event_slope: vec2<f32>,
    tint: vec3<f32>, flow_velocity: vec2<f32>, front: bool) -> NinjaLavaSurface {
    // Enhanced water wake trail: RG velocity, B density (idle 0, 0, 1). Only a real furrow
    // (painted density) stirs: residual sim velocity is thresholded so it cannot
    // restyle the whole pool, and the colour advection is kept small.
    let furrow = 1.0 - clamp(sim.b, 0.0, 1.0);
    let stir = saturate(smoothstep(0.02, 0.25, furrow) + smoothstep(0.6, 2.0, length(sim.rg)) * 0.5);
    let xy = world_xy - clamp(sim.rg, vec2<f32>(-1.0), vec2<f32>(1.0)) * 10.0 * stir;
    let time = lava.time_origin.x;
    let uv = ninja_lava_tile1_uv(xy, time);
    let tile = textureSampleLevel(lava_tile, lava_tile_sampler, uv, 0.0);
    var p = ninja_lava_flow_params();
    p.strength = 0.15;
    p.speed = 0.65;
    p.uv_tile = 28.0;
    let r = ninja_lava_flow_resolved();
    let phase = ninja_river_flow_phases(ninja_river_flow_base_uv(xy, time, p, r), time,
        tile.rg + flow_velocity, clamp(tile.b, 0.0, 1.0), p, r);
    let detail = ninja_river_flow_raw(lava_flow, lava_flow_sampler, phase);
    // Density controls chemical coloration, never a solid black crust.
    let mixing = saturate(smoothstep(0.12, 0.88, clamp(tile.b, 0.0, 1.0) * 0.8 + detail.b * 0.2) + stir * 0.35);
    // r_slimeColor is the bright chemical colour. r_slimeSourceHints keeps its
    // brightness but takes the pool's authored hue. The dark mix is the squared
    // colour (deeper and more saturated), which for the original 0.48 0.92 0.035
    // reproduces the first-pass 0.025 0.24 0.018 dark green closely.
    var bright = lava.acid_color.rgb;
    if (lava.acid_color.w > 0.5 && max(tint.r, max(tint.g, tint.b)) > 0.0) {
        bright = tint * max(bright.r, max(bright.g, bright.b));
    }
    let dark = bright * bright * 0.28 + bright * 0.02;
    let base = mix(dark, bright, mixing);
    let tile_n = ninja_river_height_normal_level(lava_tile, lava_tile_sampler, uv, 0.002,
        9.6, vec4<f32>(0.0, 0.0, 1.0, 0.0));
    let detail_n = (detail.rg * 2.0 - vec2<f32>(1.0)) * 0.20;
    let normal = normalize(vec3<f32>(tile_n.xy + detail_n + trail_n.xy - event_slope, 1.0)) * select(-1.0, 1.0, front);
    let roughness = mix(0.23, 0.34, mixing) + stir * 0.12;
    let emission = base * lava.window.w;
    return NinjaLavaSurface(base, emission, normal, roughness, 0.5);
}
