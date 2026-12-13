
[shader("vertex")]
VertexOut vertex(VertexIn wp_input) {
    let levels = int(surface.clipmap.y);
    let segments = surface.clipmap.x;
    let fan = wp_input.level.x < 0.0;
    let level = int(clamp(wp_input.level.x, 0.0, float(levels - 1)));
    let horizon = wp_input.level.x > float(levels) - 0.5;
    let frame = surface.frames[level];
    let finer = surface.frames[max(level - 1, 0)];
    let cell = frame.z;
    
    let lattice = wp_input.position * frame.w;
    
    let inner = max(abs(lattice.x), abs(lattice.y)) <= segments / 4.0 && level > 0 && !horizon;
    let index = lattice + select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
    let snapped = frame.xy + index * cell;
    
    
    let reach = max(abs(snapped.x - surface.clipmap.z), abs(snapped.y - surface.clipmap.w)) / (cell * (segments / 2.0));
    let receding = select(level == int(surface.detail.x), surface.detail.y, 0.0);
    let morph = select(horizon, 0.0, max(smoothstep(0.6, 0.85, reach), receding));
    var grid = snapped - glsl_mod(index, 2.0) * morph * cell;
    
    
    
    let skirt = wp_input.level.x - float(levels);
    let across = grid - wp_naval_camera_camera.position.xz;
    let range = length(across);
    if (skirt > 0.5 && wp_naval_camera_camera.curvature > 0.0) {
        let sea_horizon = sqrt(max(wp_naval_camera_camera.position.y, 0.0) / wp_naval_camera_camera.curvature);
        if (sea_horizon > range && range > 1.0) {
            
            
            let edge = BEYOND_DEPTH * wp_naval_camera_camera.far;
            let first = clamp(sqrt(max(edge * edge - wp_naval_camera_camera.position.y * wp_naval_camera_camera.position.y, 0.0)), range, sea_horizon);
            let reach = first * pow(sea_horizon / first, (skirt - 1.0) / (SKIRT_ROWS - 1.0));
            grid = wp_naval_camera_camera.position.xz + across * (reach / range);
        }
    }
    
    
    
    
    
    var spacing = select(horizon, wp_input.level.y, cell * (morph + 1.0));
    if (horizon && wp_naval_camera_camera.curvature > 0.0) {
        let seen = sqrt(max(wp_naval_camera_camera.position.y, 0.0) / wp_naval_camera_camera.curvature) + sqrt(CREST_BEYOND / wp_naval_camera_camera.curvature);
        let wp_out = grid - wp_naval_camera_camera.position.xz;
        let reach = length(wp_out);
        if (reach > seen) {
            grid = wp_naval_camera_camera.position.xz + wp_out * (seen / reach);
            spacing = 4.0 * seen / segments;
        }
    }
    if (fan) {
        
        
        
        
        
        let row = surface.detail.z + float(wp_input.instance) * FAN_BLOCK_ROWS + wp_input.position.y;
        let bearing = surface.fan.x + wp_input.position.x * surface.fan.y;
        var reach = surface.fan.z * exp(min(row, 0.0) * surface.fan.y);
        if (row > 0.0) {
            reach = 1.0 / max(1.0 / surface.fan.z - surface.detail.w * row, 1e-9);
        }
        reach = min(reach, surface.fan.w);
        grid = wp_naval_camera_camera.position.xz + float2(sin(bearing), cos(bearing)) * reach;
        spacing = reach * max(surface.fan.y, surface.detail.w * reach);
    }
    let offset = jka_hybrid_displacement(grid, spacing);
    var world = float3(grid.x + offset.x, offset.y + wp_naval_ocean_wake_wake_height(grid), grid.y + offset.z);
    
    
    
    
    
    
    if (!horizon && !fan && wp_input.level.y >= 1028.0) {
        let packed = wp_input.level.y - 1024.0;
        let parent_step = floor(packed * 0.5);
        let coarse = clamp(packed - parent_step * 2.0, 0.0, 1.0);
        let base = floor((lattice + segments * 0.5) / parent_step) * parent_step
            - segments * 0.5;
        let uv = clamp((lattice - base) / parent_step, float2(0.0), float2(1.0));
        var a = float2(0.0);
        var b = float2(0.0);
        var wc = 0.0;
        var wa = 0.0;
        var wb = 0.0;
        if (uv.y <= uv.x && uv.y <= 1.0 - uv.x) {
            a = base; b = base + float2(parent_step, 0.0);
            wc = 2.0 * uv.y; wa = 1.0 - uv.x - uv.y; wb = uv.x - uv.y;
        } else if (uv.y >= uv.x && uv.y >= 1.0 - uv.x) {
            a = base + float2(parent_step, parent_step);
            b = base + float2(0.0, parent_step);
            wc = 2.0 * (1.0 - uv.y);
            wa = uv.x + uv.y - 1.0; wb = uv.y - uv.x;
        } else if (uv.x <= uv.y) {
            a = base + float2(0.0, parent_step); b = base;
            wc = 2.0 * uv.x; wa = uv.y - uv.x; wb = 1.0 - uv.x - uv.y;
        } else {
            a = base + float2(parent_step, 0.0);
            b = base + float2(parent_step, parent_step);
            wc = 2.0 * (1.0 - uv.x);
            wa = uv.x - uv.y; wb = uv.x + uv.y - 1.0;
        }
        
        
        
        let shift = select(inner, (finer.xy - frame.xy) * frame.w, float2(0.0));
        let ia = a + shift;
        let ib = b + shift;
        let ic = base + float2(parent_step * 0.5) + shift;
        let pa = frame.xy + ia * cell - glsl_mod(ia, 2.0) * morph * cell;
        let pb = frame.xy + ib * cell - glsl_mod(ib, 2.0) * morph * cell;
        let pc = frame.xy + ic * cell - glsl_mod(ic, 2.0) * morph * cell;
        let da = jka_hybrid_parent_displacement(pa, spacing);
        let db = jka_hybrid_parent_displacement(pb, spacing);
        let dc = jka_hybrid_parent_displacement(pc, spacing);
        let coarse_world = (float3(pa.x + da.x, da.y + wp_naval_ocean_wake_wake_height(pa), pa.y + da.z) * wa
            + float3(pb.x + db.x, db.y + wp_naval_ocean_wake_wake_height(pb), pb.y + db.z) * wb
            + float3(pc.x + dc.x, dc.y + wp_naval_ocean_wake_wake_height(pc), pc.y + dc.z) * wc);
        world = lerp(world, coarse_world, coarse);
    }
    var wp_output: VertexOut = (VertexOut)0;
    wp_output.clip = wp_naval_camera_world_to_clip(world);
    {
        
        
        
        let wp_line = wp_naval_camera_curved(world) - wp_naval_camera_camera.position;
        let limit = wp_naval_camera_camera.far * (BEYOND_DEPTH + (0.9995 - BEYOND_DEPTH) * max(skirt, 0.0) / SKIRT_ROWS);
        if (length(wp_line) > limit) {
            wp_output.clip = mul(float4(wp_naval_camera_camera.position + wp_line * (limit / length(wp_line)), 1.0), wp_naval_camera_camera.view_projection);
        }
    }
    wp_output.grid = grid;
    wp_output.world = world;
    return wp_output;
}
