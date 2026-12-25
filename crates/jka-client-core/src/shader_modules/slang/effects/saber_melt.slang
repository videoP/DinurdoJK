// Enhanced saber marks: a thin white-hot slot in a band of boiled-up metal.
//
// The simulation (cgame/saber_melt.rs) supplies coarse fields on 0.75 unit
// nodes. Everything finer is made here, in the plane of the struck surface:
// the foam is a smooth union of round lobes, each present only where the foam
// field is high enough at that lobe's own centre, which gives the band its
// scalloped edge. The slot shines by its heat, the foam by its own warmth.
struct MeltView {
    column_major float4x4 view_proj;
    float4 eye_time;
};
[[vk::binding(0, 0)]] ConstantBuffer<MeltView> view : register(b0, space0);
// Heat, cut, foam, foam warmth.
[[vk::binding(1, 0)]] Texture2D<float4> fields : register(t1, space0);
[[vk::binding(2, 0)]] SamplerState linear_clamp : register(s2, space0);

static const float CELL = 0.75;
static const float TILE_CELLS = 16.0;
static const float TILE_BORDER = 4.0;
static const float TILE_NODES = 25.0;
static const float ATLAS_NODES = 350.0;
// Foam field level at the edge of the band.
static const float FOAM_EDGE = 0.46;
// Cut field level at the edge of the slot.
static const float SLOT_EDGE = 0.72;

struct MeltInstance {
    [[vk::location(0)]] float4 origin_seed : TEXCOORD0;
    [[vk::location(1)]] float4 u_key : TEXCOORD1;
    [[vk::location(2)]] float4 v_key : TEXCOORD2;
    [[vk::location(3)]] float4 normal_slot : TEXCOORD3;
    [[vk::location(4)]] float4 albedo : TEXCOORD4;
    [[vk::location(5)]] float4 ambient : TEXCOORD5;
    [[vk::location(6)]] float4 directed : TEXCOORD6;
    [[vk::location(7)]] float4 direction : TEXCOORD7;
    [[vk::location(8)]] float4 sun_directed : TEXCOORD8;
    [[vk::location(9)]] float4 sun_direction : TEXCOORD9;
    // Per vertex: the drawn world triangles under the tile, cut into cells of
    // 2 x 2 nodes. In this struct because Slang offsets a second one's locations.
    [[vk::location(10)]] float3 corner : TEXCOORD10;
    [[vk::location(11)]] float2 local : TEXCOORD11;
    // Normal of the world triangle; cell index / 127.
    [[vk::location(12)]] float4 normal_cell : TEXCOORD12;
};

struct MeltVertex {
    float4 position : SV_Position;
    // Node coordinates inside the tile.
    [[vk::location(0)]] float2 local : TEXCOORD0;
    [[vk::location(1)]] float3 world : TEXCOORD1;
    [[vk::location(2)]] nointerpolation float2 tile_origin : TEXCOORD2;
    // Node coordinates of the tile's corner on the surface plane; seed in z.
    [[vk::location(3)]] nointerpolation float3 plane_seed : TEXCOORD3;
    [[vk::location(4)]] nointerpolation float3 u : TEXCOORD4;
    [[vk::location(5)]] nointerpolation float3 v : TEXCOORD5;
    [[vk::location(6)]] nointerpolation float3 normal : TEXCOORD6;
    [[vk::location(7)]] nointerpolation float3 albedo : TEXCOORD7;
    [[vk::location(8)]] nointerpolation float3 ambient : TEXCOORD8;
    [[vk::location(9)]] nointerpolation float3 directed : TEXCOORD9;
    [[vk::location(10)]] nointerpolation float3 direction : TEXCOORD10;
    [[vk::location(11)]] nointerpolation float3 sun_directed : TEXCOORD11;
    [[vk::location(12)]] nointerpolation float3 sun_direction : TEXCOORD12;
};

float foam_height(float foam) { return 0.85 * smoothstep(0.30, 0.85, foam); }

[shader("vertex")]
MeltVertex saber_melt_vertex(MeltInstance tile) {
    let slot = int(tile.normal_slot.w);
    let columns = int(ATLAS_NODES / TILE_NODES);
    let tile_origin = int2(slot % columns, slot / columns) * int(TILE_NODES);
    let first = tile_origin + int(TILE_BORDER);
    // The whole cell decides, so its triangles stay or go in one piece.
    let cell = int(round(tile.normal_cell.w * 127.0));
    let base = int2(cell % 8, cell / 8) * 2;
    var active_foam = 0.0;
    for (int y = 0; y <= 2; y++) {
        for (int x = 0; x <= 2; x++) {
            let f = fields.Load(int3(first + base + int2(x, y), 0));
            active_foam = max(active_foam, max(f.g, f.b));
        }
    }
    let lower = int2(floor(tile.local));
    let part = tile.local - float2(lower);
    let foam = lerp(
        lerp(fields.Load(int3(first + lower, 0)).b, fields.Load(int3(first + lower + int2(1, 0), 0)).b, part.x),
        lerp(fields.Load(int3(first + lower + int2(0, 1), 0)).b, fields.Load(int3(first + lower + int2(1, 1), 0)).b, part.x), part.y);
    let plane = float2(tile.u_key.w, tile.v_key.w);
    let normal = normalize(tile.normal_cell.xyz);
    let to_eye = view.eye_time.xyz - tile.corner;
    let away = dot(to_eye, normal) <= 0.0;
    // Raised along the plane's normal, the same for every facet: no cracks.
    let world = tile.corner + tile.normal_slot.xyz * (0.05 + length(to_eye) * 0.00025 + foam_height(foam));
    MeltVertex result;
    result.position = mul(view.view_proj, float4(world, 1.0));
    if (away || active_foam < 0.01) { result.position = float4(2.0, 2.0, 0.5, 1.0); }
    result.local = tile.local;
    result.world = world;
    result.tile_origin = float2(tile_origin);
    result.plane_seed = float3(plane, tile.origin_seed.w);
    result.u = tile.u_key.xyz;
    result.v = tile.v_key.xyz;
    result.normal = normal;
    result.albedo = tile.albedo.rgb;
    result.ambient = tile.ambient.rgb;
    result.directed = tile.directed.rgb;
    result.direction = tile.direction.xyz;
    result.sun_directed = tile.sun_directed.rgb;
    result.sun_direction = tile.sun_direction.xyz;
    return result;
}

float2 atlas_uv(float2 tile_origin, float2 local) {
    let node = clamp(local, float2(-TILE_BORDER + 0.01), float2(TILE_CELLS + TILE_BORDER - 0.01));
    return (tile_origin + TILE_BORDER + node + 0.5) / ATLAS_NODES;
}

float4 field_linear(float2 tile_origin, float2 local) {
    return fields.SampleLevel(linear_clamp, atlas_uv(tile_origin, local), 0.0);
}

// Cubic B-spline in four bilinear taps: no node pattern in slot or heat.
float4 field_smooth(float2 tile_origin, float2 local) {
    let cell = floor(local);
    let f = local - cell;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let w2 = 1.0 - w0 - w1 - w3;
    let g0 = w0 + w1;
    let g1 = w2 + w3;
    let a = cell - 1.0 + w1 / g0;
    let b = cell + 1.0 + w3 / g1;
    return (field_linear(tile_origin, a) * g0.x + field_linear(tile_origin, float2(b.x, a.y)) * g1.x) * g0.y
        + (field_linear(tile_origin, float2(a.x, b.y)) * g0.x + field_linear(tile_origin, b) * g1.x) * g1.y;
}

float4 hash4(float2 cell, float seed) {
    var x = asuint(int(cell.x)) * 0x9E3779B1u ^ asuint(int(cell.y)) * 0x85EBCA6Bu ^ uint(seed + 1.0) * 0xC2B2AE35u;
    x ^= x >> 15u; x *= 0x2C1B3C6Du; x ^= x >> 12u; x *= 0x297A2D39u; x ^= x >> 15u;
    let y = x * 0x8DA6B343u ^ (x >> 11u);
    return float4(float(x & 0xffffu), float(x >> 16u), float(y & 0xffffu), float(y >> 16u)) / 65535.0;
}

float noise(float2 p, float seed) {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    return lerp(
        lerp(hash4(cell, seed).x, hash4(cell + float2(1.0, 0.0), seed).x, s.x),
        lerp(hash4(cell + float2(0.0, 1.0), seed).x, hash4(cell + float2(1.0, 1.0), seed).x, s.x), s.y);
}

// Smooth union of parabolic domes, accumulated as exponentials.
struct Lobes {
    float sum;
    float strongest;
    float2 slope;
    float tint;
};

// Adds the lobes of one size around p. `soft`: how far neighbours fuse.
void add_lobes(inout Lobes lobes, float2 tile_origin, float2 plane, float2 p, float size, float seed, float soft, float time) {
    let home = floor(p / size);
    for (int j = -1; j <= 1; j++) {
        for (int i = -1; i <= 1; i++) {
            let cell = home + float2(i, j);
            let h = hash4(cell, seed);
            let centre = (cell + 0.5 + (h.xy - 0.5) * 0.80) * size;
            var d = p - centre;
            // Out of reach even fully grown: no need to look the foam up.
            let widest = size * (0.44 + 0.34 * h.w) * 1.10;
            if (dot(d, d) > 1.7 * widest * widest) { continue; }
            let f = field_linear(tile_origin, centre / CELL - plane);
            let grown = smoothstep(FOAM_EDGE - 0.12, FOAM_EDGE + 0.20, f.b + (h.z - 0.5) * 0.36);
            if (grown <= 0.02) { continue; }
            let boil = 1.0 + 0.10 * smoothstep(0.3, 0.9, f.r) * sin(time * (2.0 + 4.0 * h.w) + h.x * 40.0);
            let radius = size * (0.44 + 0.34 * h.w) * grown * boil;
            // Slightly stretched, each its own way.
            let angle = h.z * 6.2831;
            let axis = float2(cos(angle), sin(angle));
            d += axis * dot(d, axis) * 0.22;
            let r2 = dot(d, d) / (radius * radius);
            // Fades out inside the 3 x 3 cells searched, so no facets show.
            if (r2 > 1.7) { continue; }
            let w = exp(radius * (1.0 - r2) * soft) - exp(-0.7 * radius * soft);
            lobes.sum += w;
            lobes.strongest = max(lobes.strongest, w);
            lobes.slope += w * 2.0 * d / radius;
            lobes.tint += w * h.w;
        }
    }
}

struct Relief {
    float height;   // world units over the wall; negative outside
    float2 slope;   // outward lean
    float crease;   // 0 where lobes meet
    float tint;
};

Relief finish_lobes(Lobes lobes, float soft) {
    Relief result;
    if (lobes.sum <= 0.0) { return { -1.0, float2(0.0), 1.0, 0.5 }; }
    result.height = log(lobes.sum) / soft;
    result.slope = lobes.slope / lobes.sum;
    result.crease = smoothstep(0.15, 0.95, lobes.strongest / lobes.sum);
    result.tint = lobes.tint / lobes.sum;
    return result;
}

// Radiance of hot metal, scene linear. Above one it burns out to white-yellow.
float3 incandescence(float heat) {
    if (heat < 0.30) { return lerp(float3(0.0), float3(0.55, 0.045, 0.004), smoothstep(0.04, 0.30, heat)); }
    if (heat < 0.60) { return lerp(float3(0.55, 0.045, 0.004), float3(1.6, 0.48, 0.035), (heat - 0.30) / 0.30); }
    if (heat < 0.95) { return lerp(float3(1.6, 0.48, 0.035), float3(2.2, 1.35, 0.16), (heat - 0.60) / 0.35); }
    if (heat < 1.30) { return lerp(float3(2.2, 1.35, 0.16), float3(2.4, 2.2, 0.75), (heat - 0.95) / 0.35); }
    return lerp(float3(2.4, 2.2, 0.75), float3(2.1, 2.9, 2.7), saturate((heat - 1.30) / 0.30));
}

struct Melt {
    float3 lit;       // reflected light, premultiplied
    float3 emission;
    float alpha;
};

Melt shade(MeltVertex input) {
    let seed = input.plane_seed.z;
    let plane = input.plane_seed.xy;
    let time = view.eye_time.w;
    let origin = input.tile_origin;
    let p = (plane + input.local) * CELL;
    let px = max(max(length(ddx(p)), length(ddy(p))), 1e-3);
    // Detail that is finer than a pixel fades to its mean.
    let fine = 1.0 - smoothstep(0.16, 0.5, px);

    let slow = float2(noise(p * 0.55, seed + 11.0), noise(p * 0.55, seed + 12.0)) - 0.5;
    let quick = float2(noise(p * 2.1, seed + 13.0), noise(p * 2.1, seed + 14.0)) - 0.5;
    let field = field_smooth(origin, input.local + (slow * 0.8 + quick * 0.3) / CELL);
    let heat = field.r;
    let warm = field.a;

    // The slot: a ragged, thin line through the band.
    let ragged = (noise(p * 0.9, seed + 21.0) - 0.5) * 0.42 + (noise(p * 2.6, seed + 22.0) - 0.5) * 0.16 * fine;
    let cut_level = field.g + ragged * smoothstep(0.1, 0.6, field.g);
    let cut_aa = max(fwidth(cut_level), 0.03);
    let slot = smoothstep(SLOT_EDGE - cut_aa, SLOT_EDGE + cut_aa, cut_level);
    let lip = smoothstep(0.30, SLOT_EDGE, cut_level) * (1.0 - slot);

    // Molten metal runs along the slot: cyan-white cores between yellow.
    let run = noise(p * float2(0.75, 0.95) + float2(time * 0.25, -time * 0.5), seed + 41.0);
    let grain = noise(p * float2(3.1, 4.6) + float2(time * 0.5, -time * 1.1), seed + 42.0);
    let core = smoothstep(SLOT_EDGE, SLOT_EDGE + 0.30, cut_level);
    let slot_heat = heat * lerp(0.92, 1.38, core * lerp(0.35, 1.0, run)) + 0.12 * (grain - 0.5) * smoothstep(0.1, 0.5, heat);
    let slot_emission = incandescence(slot_heat) * lerp(0.75, 1.15, grain);

    // Solid slag behind the lobes well inside the band.
    let bed = smoothstep(FOAM_EDGE + 0.10, FOAM_EDGE + 0.30, field.b);
    if (slot >= 1.0 && bed >= 1.0) {
        // Nothing but molten metal here.
        return { float3(0.008, 0.006, 0.005) * (input.ambient + 0.2), slot_emission, 1.0 };
    }

    // Big lobes with middling ones fused onto them; small ones ride on top.
    let q = p + slow * 0.9 + quick * 0.30;
    Lobes body = (Lobes)0;
    add_lobes(body, origin, plane, q, 2.5, seed + 1.0, 2.7, time);
    add_lobes(body, origin, plane, q, 1.3, seed + 2.0, 2.7, time);
    let big = finish_lobes(body, 2.7);
    Lobes froth = (Lobes)0;
    if (fine > 0.0) { add_lobes(froth, origin, plane, q, 0.62, seed + 3.0, 6.5, time); }
    let small = finish_lobes(froth, 6.5);

    let edge_height = max(big.height, small.height);
    let cover = max(smoothstep(-px * 1.2, px * 1.2 + 0.03, edge_height), bed);
    let thick = saturate(max(big.height, 0.0) / 0.95);
    let froth_up = saturate(small.height / 0.30) * fine;

    let slope = big.slope * 0.55 + small.slope * 0.09 * froth_up;
    let normal = normalize(input.normal + (input.u * slope.x + input.v * slope.y) * 0.8);
    var light = input.ambient;
    light += input.directed * saturate(dot(normal, input.direction));
    light += input.sun_directed * saturate(dot(normal, input.sun_direction));
    let to_eye = normalize(view.eye_time.xyz - input.world);

    // The slot lights the lobes from its side.
    var facing = 0.0;
    if (cover > 0.0) {
        let toward = float2(
            field_linear(origin, input.local + float2(1.2, 0.0)).g + field_linear(origin, input.local + float2(2.6, 0.0)).b
                - field_linear(origin, input.local - float2(1.2, 0.0)).g - field_linear(origin, input.local - float2(2.6, 0.0)).b,
            field_linear(origin, input.local + float2(0.0, 1.2)).g + field_linear(origin, input.local + float2(0.0, 2.6)).b
                - field_linear(origin, input.local - float2(0.0, 1.2)).g - field_linear(origin, input.local - float2(0.0, 2.6)).b);
        facing = clamp(dot(slope, toward) * 0.9, -1.0, 1.0);
    }

    // Cooled foam is brown-tan slag with a trace of the wall in it.
    let shape = lerp(0.50, 1.0, big.crease);
    var albedo = lerp(float3(0.125, 0.082, 0.052), input.albedo * 0.45, 0.25);
    albedo *= lerp(0.70, 1.15, big.tint) * lerp(0.45, 1.05, thick) * shape;
    // A few dark ticks where gas broke out.
    let pit_cell = floor(q / 1.25);
    let pit = hash4(pit_cell, seed + 31.0);
    let pit_at = (pit_cell + 0.25 + pit.xy * 0.5) * 1.25;
    let pit_shape = length((q - pit_at) * float2(1.0, 0.38 + 0.5 * pit.w)) / (0.05 + 0.10 * pit.w);
    let pits = (pit.z < 0.34 ? 1.0 - smoothstep(0.45, 1.25, pit_shape) : 0.0) * fine * bed * (1.0 - slot);
    albedo *= 1.0 - 0.85 * pits;

    // Light inside the foam: brown-orange in the creases, amber through the
    // walls of the lobes, cream where they are thin at the rim or face the slot.
    let rim = (1.0 - smoothstep(0.02, 0.42, max(big.height, 0.0))) * (1.0 - bed * 0.6);
    let inner = saturate(0.50 + 0.42 * facing + 0.34 * (thick - 0.5) + 0.55 * rim + 0.10 * (froth_up - 0.5) + 0.45 * (big.tint - 0.5));
    var amber = lerp(float3(0.17, 0.021, 0.0008), float3(0.50, 0.120, 0.009), smoothstep(0.0, 0.55, inner));
    amber = lerp(amber, float3(0.95, 0.45, 0.090), smoothstep(0.50, 1.0, inner));
    // It dims to orange, then to a dull red, as it cools.
    let glow = smoothstep(0.02, 0.75, warm);
    amber = lerp(float3(amber.r, amber.g * 0.45, amber.b * 0.25), amber, smoothstep(0.10, 0.60, warm));
    var foam_emission = amber * glow * shape * (1.0 - 0.80 * pits);
    // Right by the blade the foam itself burns out.
    foam_emission += incandescence(heat * 1.05) * smoothstep(0.44, 0.92, heat) * lerp(0.45, 0.95, thick) * shape;
    foam_emission += float3(1.5, 0.52, 0.05) * lip * smoothstep(0.12, 0.6, heat) * 0.75;

    // Sheen of the molten skin.
    let half_vector = normalize(to_eye + input.direction);
    let sheen = pow(saturate(dot(normal, half_vector)), 24.0) * 0.12 * shape;

    // Glowing foam outshines what the room puts on it.
    let foam_lit = (albedo * light + sheen * input.directed) * cover * lerp(1.0, 0.25, glow);
    Melt result;
    result.alpha = max(cover, slot);
    result.lit = lerp(foam_lit, float3(0.008, 0.006, 0.005) * (light + 0.2), slot);
    result.emission = lerp(foam_emission * cover, slot_emission, slot);

    // Scorch on the wall just outside the band, with an orange glow on it.
    let open = 1.0 - max(cover, slot);
    let scorch = saturate(smoothstep(0.03, 0.42, field.b) * 0.55 * (0.7 + 0.6 * noise(p * 1.3, seed + 51.0)));
    result.alpha += (1.0 - result.alpha) * scorch;
    result.lit += open * scorch * float3(0.030, 0.020, 0.014) * light;
    result.emission += open * float3(0.45, 0.085, 0.004) * smoothstep(0.02, 0.42, field.b) * glow * 0.6;

    // Fine spatter thrown beyond the edge: glints in clusters.
    let bead_cell = floor(q / 0.40);
    let bead = hash4(bead_cell, seed + 61.0);
    let bead_radius = 0.022 + 0.070 * bead.w * bead.w * bead.w;
    let bead_d = length((q - (bead_cell + 0.2 + bead.xy * 0.6) * 0.40) * float2(1.0, 0.55 + 0.45 * bead.x));
    let cluster = smoothstep(0.42, 0.75, noise(p * 0.8, seed + 62.0));
    let bead_zone = smoothstep(0.012, 0.20, field.b) * (1.0 - cover) * lerp(0.08, 0.42, cluster);
    let beads = (bead.z < bead_zone ? saturate((bead_radius - bead_d) / px + 0.5) : 0.0) * min(bead_radius * 2.0 / px, 1.0);
    result.lit = lerp(result.lit, float3(0.40, 0.38, 0.36) * light, beads);
    result.alpha = max(result.alpha, beads);
    result.emission += beads * lerp(float3(1.1, 0.42, 0.08), float3(0.85, 0.95, 1.0), step(0.55, bead.y)) * smoothstep(0.03, 0.35, warm + field.b * 0.4) * smoothstep(0.0, 0.05, warm);
    return result;
}

// Premultiplied over the wall.
[shader("fragment")]
float4 saber_melt_fragment(MeltVertex input) : SV_Target0 {
    let melt = shade(input);
    if (melt.alpha <= 0.003 && max(melt.emission.r, melt.emission.b) <= 0.003) { discard; }
    return float4(melt.lit + melt.emission, melt.alpha);
}

// Source of the r_glow pass: only what shines, the slot above all.
[shader("fragment")]
float4 saber_melt_glow_fragment(MeltVertex input) : SV_Target0 {
    let emission = shade(input).emission;
    if (max(emission.r, emission.b) <= 0.003) { discard; }
    return float4(emission, 1.0);
}
