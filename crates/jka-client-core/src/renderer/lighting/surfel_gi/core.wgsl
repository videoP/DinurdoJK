// Wicked Engine surfel GI math and cache kernels, translated to WGSL.
// See PORT_STATUS.md and LICENSE-WickedEngine.txt. No scene/RT implementation here.
const PI: f32 = 3.141592654;
const TABLE_SIZE: u32 = 128u * 64u * 128u;
const LEVELS: u32 = 8u;
const TOTAL_CELLS: u32 = TABLE_SIZE * LEVELS;
const MOMENT_RES: u32 = 4u;
const WEIGHT_EPSILON: f32 = 0.0001;
const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);
const BASIS_L0: f32 = 0.28209479177387814;
const BASIS_L1: f32 = 0.4886025119029199;

struct Frame {
    // camera position and upstream-to-engine length scale
    camera_scale: vec4<f32>,
    // projection[1][1], internal height, unused, unused
    projection: vec4<f32>,
    // alive count, frame index, ray budget, integration dispatch width
    counts: vec4<u32>,
    // full-resolution receiver extent, half-resolution gather extent
    screen: vec4<u32>,
}
struct Geometry { position_radius: vec4<f32>, normal: vec4<f32> }
struct State {
    ray_offset: u32, ray_count: u32, properties: u32, max_inconsistency: f32,
}
struct StateStorage { ray_data: u32, properties: atomic<u32>, max_inconsistency: f32 }
struct SH { c0: vec4<f32>, c1: vec4<f32>, c2: vec4<f32>, c3: vec4<f32> }
struct Variance {
    mean_vbbr: vec4<f32>, short_mean_inconsistency: vec4<f32>, variance: vec4<f32>,
}
struct Cell { count: atomic<u32>, offset: u32 }
struct Counters { cell_allocator: atomic<u32>, ray_count: atomic<u32>, live_count: atomic<u32>, _pad: u32 }
struct Pool { previous_live: u32, dead_count: atomic<u32>, spawn_requests: atomic<u32>, births: atomic<u32> }
struct Receiver { position_valid: vec4<f32>, normal: vec4<f32> }
struct Gathered { irradiance_weight: vec4<f32>, coverage_nearest: vec4<f32> }

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<storage, read_write> surfels: array<PackedSurfel>;
@group(0) @binding(2) var<storage, read_write> alive: array<u32>;
@group(0) @binding(3) var<storage, read_write> grid: array<Cell>;
@group(0) @binding(4) var<storage, read_write> cell_ids: array<u32>;
@group(0) @binding(5) var<storage, read_write> counters: Counters;
@group(0) @binding(6) var<storage, read_write> states: array<StateStorage>;
@group(0) @binding(7) var<storage, read_write> rays: array<vec4<u32>>;
@group(0) @binding(8) var<storage, read_write> variance_data: array<vec4<u32>>;
@group(0) @binding(10) var<storage, read_write> previous_sh: array<PackedSH>;
@group(0) @binding(12) var<storage, read> receivers: array<Receiver>;
@group(0) @binding(13) var<storage, read_write> coverage_output: array<vec4<f32>>;
@group(0) @binding(14) var<storage, read_write> trace_args: array<u32,6>;
@group(0) @binding(15) var<storage, read_write> dead: array<u32>;
@group(0) @binding(16) var<storage, read_write> pool: Pool;
@group(0) @binding(17) var<storage, read_write> attachments: array<vec4<u32>>;
@group(0) @binding(18) var<storage, read_write> resolved: array<vec4<f32>>;


fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sq(x: f32) -> f32 { return x*x; }
fn load_geometry(id: u32) -> Geometry {
    return Geometry(vec4<f32>(surfels[id].position, unpack_radius(surfels[id].radius)),
        vec4<f32>(unpack_normal(surfels[id].normal), 0));
}
fn load_state(id: u32) -> State {
    let ray_data = states[id].ray_data;
    return State(ray_data & 0xffffffu, ray_data >> 24u, atomicLoad(&states[id].properties), states[id].max_inconsistency);
}
fn store_state(id: u32,s: State) {
    states[id].ray_data=(s.ray_offset & 0xffffffu) | (s.ray_count << 24u);
    atomicStore(&states[id].properties,s.properties);
    states[id].max_inconsistency=s.max_inconsistency;
}
fn life(s: State) -> u32 { return s.properties & 255u; }
fn recycle(s: State) -> u32 { return (s.properties >> 8u) & 255u; }
fn cell_size(level: u32) -> f32 { return 3.0 * frame.camera_scale.w * f32(1u << level); }
fn cell_of(p: vec3<f32>, level: u32) -> vec3<i32> { return vec3<i32>(floor(p/cell_size(level))); }
fn continuous_level(p: vec3<f32>) -> f32 {
    let dist = distance(p, frame.camera_scale.xyz);
    let world_per_pixel = 2.0 * dist / (frame.projection.x * frame.projection.y);
    let growth = 1.0 + dist / (50.0 * frame.camera_scale.w);
    return log2(max(32.0 * world_per_pixel * growth / cell_size(0u), 1.0));
}
fn level_at(p: vec3<f32>) -> u32 { return u32(clamp(floor(continuous_level(p)), 0.0, 7.0)); }
fn level_from_radius(r: f32) -> u32 {
    return min(7u, firstLeadingBit(max(1u, u32(r / cell_size(0u) + 0.5))));
}
fn hash01(id: u32) -> f32 {
    var x = id;
    x = (x ^ (x >> 16u)) * 0x7feb352du;
    x = (x ^ (x >> 15u)) * 0x846ca68bu;
    x = x ^ (x >> 16u);
    return f32(x & 0xffffffu) / 16777216.0;
}
fn stable_level(p: vec3<f32>, radius: f32, id: u32, snap: bool) -> u32 {
    let desired_level = continuous_level(p);
    if snap { return u32(clamp(floor(desired_level), 0.0, 7.0)); }
    let current = level_from_radius(radius);
    let dither = hash01(id) - 0.5;
    if desired_level >= f32(current) + 1.25 + dither { return min(current+1u, 7u); }
    if desired_level < f32(current) - 0.25 + dither { return current - min(current,1u); }
    return current;
}
// Probability from surfel_updateCS, to be called by the future attachment / recycler.
// Unlike the persistent BSP placement experiment, the baseline must preserve it.
fn recycle_probability(p: vec3<f32>,surfel_count: u32,s: State) -> f32 {
    let recency=smoothstep(32.0,200.0,f32(recycle(s)));
    let distance_bias=mix(1.0,3.0,sat(distance(p,frame.camera_scale.xyz)/(200.0*frame.camera_scale.w)));
    let pressure=f32(surfel_count)/80000.0;
    let overflow=sat(pressure-1.0);
    let trickle=sat((pressure-0.75)/max(1e-3,1.0-0.75));
    var probability=max(recency*distance_bias*0.02*trickle,overflow*distance_bias*0.25);
    if (s.properties&(1u<<19u))!=0u { probability=max(probability,0.1); }
    return probability;
}
fn spacing(level: u32) -> f32 { return mix(0.2, 0.5, sat(f32(level)/7.0)); }
fn cell_index(c: vec3<i32>, level: u32) -> u32 {
    // HLSL's unsigned-prime multiplication and power-of-two modulo.
    let u = bitcast<vec3<u32>>(c);
    let h = (u.x * 73856093u) ^ (u.y * 19349663u) ^ (u.z * 83492791u);
    return level * TABLE_SIZE + h % TABLE_SIZE;
}
fn cell_intersects(g: Geometry, c: vec3<i32>, level: u32) -> bool {
    let sz = cell_size(level);
    let lo = vec3<f32>(c)*sz;
    let hi = vec3<f32>(c+vec3<i32>(1))*sz;
    return distance(clamp(g.position_radius.xyz, lo, hi), g.position_radius.xyz) < g.position_radius.w;
}
fn radial_weight(dist2: f32, radius: f32) -> f32 { return sq(sat(1.0-dist2/sq(radius))); }
fn geometry_weight(delta: vec3<f32>, n: vec3<f32>, radius: f32, dist2: f32, dot_n: f32) -> f32 {
    return radial_weight(dist2,radius)*pow(sat(dot_n),2.0)*sat(1.0-abs(dot(delta,n))/(radius*0.7));
}
fn moment_weight(m: vec2<f32>, dist: f32) -> f32 {
    if dist > m.x {
        let v = abs(sq(m.x)-m.y);
        return max(0.0,pow(v/(v+sq(max(0.0,dist-m.x))),3.0));
    }
    return 1.0;
}
fn tangent_basis(n: vec3<f32>) -> mat3x3<f32> {
    let helper = select(vec3<f32>(1,0,0),vec3<f32>(0,0,1),abs(n.x)>0.99);
    let tangent = normalize(cross(n,helper));
    return mat3x3<f32>(tangent,normalize(cross(n,tangent)),n);
}
fn hemi_decode(e: vec2<f32>) -> vec3<f32> {
    let t = vec2<f32>(e.x+e.y,e.x-e.y)*0.5;
    return normalize(vec3<f32>(t,1.0-abs(t.x)-abs(t.y)));
}
fn hemi_encode(v: vec3<f32>) -> vec2<f32> {
    let p = v.xy/(abs(v.x)+abs(v.y)+v.z);
    return vec2<f32>(p.x+p.y,p.x-p.y);
}
fn texel_direction(n: vec3<f32>, t: u32) -> vec3<f32> {
    let xy = vec2<f32>(f32(t%4u),f32(t/4u));
    return normalize(tangent_basis(n)*hemi_decode((xy+0.5)*0.5-1.0));
}
fn cosine_direction(n: vec3<f32>, random: vec2<f32>) -> vec3<f32> {
    let phi = random.y * 2.0 * PI;
    let c = sqrt(1.0-random.x);
    let s = sqrt(1.0-c*c);
    return normalize(tangent_basis(n)*vec3<f32>(cos(phi)*s,sin(phi)*s,c));
}
fn guided_direction(n: vec3<f32>, sh: SH, base_random: vec2<f32>, choose: f32, guide_random: vec2<f32>) -> vec3<f32> {
    var direction = cosine_direction(n,base_random);
    let dom = vec3<f32>(dot(sh.c3.xyz,LUMA),dot(sh.c1.xyz,LUMA),dot(sh.c2.xyz,LUMA));
    let dc = max(dot(sh.c0.xyz,LUMA),1e-4);
    let strength = sat(length(dom)/dc);
    if strength>0.05 && choose<0.5*strength {
        let guided = cosine_direction(normalize(dom),guide_random);
        if dot(guided,n)>0.0 { direction=guided; }
    }
    return direction;
}
// surfel_raytraceCS's finite range guard before packing. The future trace
// caller must apply it to completed ray results before integration.
fn sanitize_radiance(v: vec3<f32>) -> vec3<f32> {
    let exponent = bitcast<vec3<u32>>(v) & vec3<u32>(0x7f800000u);
    if any(exponent == vec3<u32>(0x7f800000u)) { return vec3<f32>(0); }
    return min(v,vec3<f32>(16000.0));
}
fn sh_zero() -> SH { return SH(vec4<f32>(0),vec4<f32>(0),vec4<f32>(0),vec4<f32>(0)); }
fn sh_add(a: SH,b: SH) -> SH { return SH(a.c0+b.c0,a.c1+b.c1,a.c2+b.c2,a.c3+b.c3); }
fn sh_mul(a: SH,w: f32) -> SH { return SH(a.c0*w,a.c1*w,a.c2*w,a.c3*w); }
fn sh_project(d: vec3<f32>,v: vec3<f32>) -> SH {
    let c = vec4<f32>(v,0);
    return SH(c*BASIS_L0,c*(BASIS_L1*d.y),c*(BASIS_L1*d.z),c*(BASIS_L1*d.x));
}
fn sh_evaluate(sh: SH,d: vec3<f32>) -> vec3<f32> {
    return sh.c0.xyz*BASIS_L0 + BASIS_L1*(sh.c1.xyz*d.y+sh.c2.xyz*d.z+sh.c3.xyz*d.x);
}
fn sh_irradiance(sh: SH,n: vec3<f32>) -> vec3<f32> {
    // SH_Lite ConvolveWithCosineLobe (A0=pi,A1=2pi/3), then Evaluate.
    return sh.c0.xyz*(PI*BASIS_L0) + (2.0*PI/3.0*BASIS_L1)*(sh.c1.xyz*n.y+sh.c2.xyz*n.z+sh.c3.xyz*n.x);
}
fn estimate(input_value: vec3<f32>, data: Variance, blend: f32) -> Variance {
    var mean = data.mean_vbbr.xyz;
    var short_mean = data.short_mean_inconsistency.xyz;
    var variance = data.variance.xyz;
    var vbbr = data.mean_vbbr.w;
    var inconsistency = data.short_mean_inconsistency.w;
    let threshold = 0.1+short_mean+sqrt(max(vec3<f32>(1e-5),variance))*8.0;
    let y = input_value-max(vec3<f32>(0),input_value-threshold);
    let delta = y-short_mean;
    short_mean = mix(short_mean,y,blend);
    variance = mix(variance,delta*(y-short_mean),blend*0.5);
    let dev = sqrt(max(vec3<f32>(1e-5),variance));
    let relative = dot(LUMA,abs(mean-short_mean)/max(vec3<f32>(1e-5),dev));
    inconsistency = mix(inconsistency,relative,0.08);
    let reduction = clamp(dot(LUMA,0.5*short_mean/max(vec3<f32>(1e-5),dev)),1.0/32.0,1.0);
    let catchup = clamp(smoothstep(0.0,1.0,relative*max(0.02,inconsistency-0.2)),1.0/256.0,1.0)*vbbr;
    vbbr = mix(vbbr,reduction,0.1);
    mean = mix(mean,y,sat(catchup));
    return Variance(vec4<f32>(mean,vbbr),vec4<f32>(short_mean,inconsistency),vec4<f32>(variance,0));
}

// Grid update/count and binning use exactly the same intersection predicate.
@compute @workgroup_size(32)
fn count_grid(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=min(frame.counts.x,atomicLoad(&counters.live_count)) { return; }
    let id = alive[gid.x];
    let g = load_geometry(id);
    if g.position_radius.w<=0.0 { return; }
    let level = level_from_radius(g.position_radius.w);
    let center = cell_of(g.position_radius.xyz,level);
    for(var x=-1; x<=1; x++) { for(var y=-1; y<=1; y++) { for(var z=-1; z<=1; z++) {
        let c = center+vec3<i32>(x,y,z);
        if cell_intersects(g,c,level) { atomicAdd(&grid[cell_index(c,level)].count,1u); }
    } } }
}
@compute @workgroup_size(256)
fn grid_offsets(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=TOTAL_CELLS { return; }
    let count = atomicLoad(&grid[gid.x].count);
    if count==0u { return; }
    grid[gid.x].offset = atomicAdd(&counters.cell_allocator,count);
    atomicStore(&grid[gid.x].count,0u);
}
@compute @workgroup_size(32)
fn bin_grid(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=min(frame.counts.x,atomicLoad(&counters.live_count)) { return; }
    let id=alive[gid.x];
    let g=load_geometry(id);
    if g.position_radius.w<=0.0 { return; }
    let level=level_from_radius(g.position_radius.w);
    let center=cell_of(g.position_radius.xyz,level);
    for(var x=-1; x<=1; x++) { for(var y=-1; y<=1; y++) { for(var z=-1; z<=1; z++) {
        let c=center+vec3<i32>(x,y,z);
        if cell_intersects(g,c,level) {
            let i=cell_index(c,level);
            let offset=atomicAdd(&grid[i].count,1u);
            cell_ids[grid[i].offset+offset]=id;
        }
    } } }
}

// Ray allocation subset of surfel_updateCS. Caller owns attachment, radius changes,
// alive/dead recycling, RNG and actual trace. Slots use original surfel ordering.
@compute @workgroup_size(32)
fn schedule_rays(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x>=min(frame.counts.x,atomicLoad(&counters.live_count)) { return; }
    let id=alive[gid.x];
    let g=load_geometry(id);
    var s=load_state(id);
    s.ray_offset=0u; s.ray_count=0u;
    if g.position_radius.w>0.0 {
        let level=level_from_radius(g.position_radius.w);
        let boost=u32(mix(64.0,8.0,f32(level)/7.0));
        let continuous=continuous_level(g.position_radius.xyz);
        let period=u32(clamp(round(mix(1.0,8.0,sat(continuous/7.0))*exp2(max(0.0,continuous-7.0))),1.0,32.0));
        let phase=u32(hash01(id)*f32(period));
        // Keep one refresh ray on eligible surfels even after convergence: JKA
        // dynamic lights can arrive after the variance has fallen to zero.
        var request=max(1u,u32(sat(s.max_inconsistency)*f32(boost)));
        if recycle(s)>10u { request=1u; }
        if recycle(s)>60u || ((frame.counts.y+phase)%period)!=0u { request=0u; }
        if request>0u {
            let offset=atomicAdd(&counters.ray_count,request);
            // Avoid unsigned subtraction underflow for an exhausted budget.
            s.ray_offset=offset;
            if offset<frame.counts.z { s.ray_count=min(request,frame.counts.z-offset); }
            for(var r=0u;r<s.ray_count;r++) {
                rays[offset+r].w=id;
            }
        }
    }
    store_state(id,s);
}

// Clamped ray dispatch count from surfel_indirectprepareCS, generated after
// allocation for this staged ABI rather than relying on CPU readback.
@compute @workgroup_size(1)
fn prepare_trace_args() {
    let n=min(atomicLoad(&counters.ray_count),frame.counts.z);
    trace_args[0]=(n+31u)/32u; trace_args[1]=1u; trace_args[2]=1u;
    // One integration workgroup per live surfel, wrapped at the dispatch width.
    let live=min(frame.counts.x,atomicLoad(&counters.live_count));
    trace_args[3]=min(live,frame.counts.w);
    trace_args[4]=(live+frame.counts.w-1u)/frame.counts.w;
    trace_args[5]=1u;
}

// Convert distances before squaring so every cascade fits in half precision.
// Both Chebyshev moments and the comparison distance use these same units.
fn moment_distance(distance_map_units: f32) -> f32 {
    return distance_map_units / (2.0 * frame.camera_scale.w);
}

fn moment_sample(id: u32,n: vec3<f32>,direction: vec3<f32>) -> vec2<f32> {
    var hemi_local=normalize(transpose(tangent_basis(n))*direction);
    hemi_local.z=sat(hemi_local.z);
    // Exactly opposite the normal has undefined hemioct projection upstream.
    if dot(hemi_local,hemi_local)==0.0 { hemi_local=vec3<f32>(0,0,1); }
    let pixel=clamp((hemi_encode(hemi_local)*0.5+0.5)*4.0,vec2<f32>(0.5),vec2<f32>(3.5));
    return filter_moment(id,pixel);
}
fn visibility_weight(id: u32,n: vec3<f32>,delta: vec3<f32>,dist: f32) -> f32 {
    // At zero separation the receiver is the surfel itself. Avoid L/dist NaN.
    if dist==0.0 { return 1.0; }
    return moment_weight(moment_sample(id,n,delta/dist),moment_distance(dist));
}

// Birth seeding and integration from surfel_integrateCS. One 4x4 workgroup
// per live surfel; all 16 directional texels are independent until SH reduction.
// Snapshot the packed radiance before any integration workgroup writes it.
@compute @workgroup_size(64)
fn snapshot_radiance(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= min(frame.counts.x, atomicLoad(&counters.live_count)) { return; }
    let id = alive[gid.x];
    previous_sh[id] = surfels[id].radiance;
}

var<workgroup> live_limit: u32;
var<workgroup> seed_sh: SH;
var<workgroup> seed_weight: f32;
var<workgroup> seed_max_lum: f32;
var<workgroup> texels: array<vec3<f32>,16>;
var<workgroup> inconsistencies: array<f32,16>;

fn surfel_redundant(id: u32,p: vec3<f32>,n: vec3<f32>,radius: f32) -> bool {
    let level=level_from_radius(radius);
    let thin_dist2=sq(radius*spacing(level)*0.75);
    let ci=cell_index(cell_of(p,level),level);
    let count=atomicLoad(&grid[ci].count);
    for(var i=0u;i<count;i++) {
        let other=cell_ids[grid[ci].offset+i];
        if other>=id { continue; }
        let og=load_geometry(other);
        let delta=p-og.position_radius.xyz;
        if dot(delta,delta)<thin_dist2 && dot(n,normalize(og.normal.xyz))>0.5 { return true; }
    }
    return false;
}
// Life, unseen age and thinning; everything integration owes an idle surfel.
fn advance_state(id: u32,state: State,g: Geometry,max_inconsistency: f32) {
    let next_life=min(life(state)+1u,255u);
    let unseen=select(min(recycle(state)+1u,255u),0u,(state.properties&(1u<<17u))!=0u);
    var redundant=false;
    if next_life>1u {
        redundant=surfel_redundant(id,g.position_radius.xyz,normalize(g.normal.xyz),g.position_radius.w);
    }
    var updated=state;
    updated.properties=next_life|(unseen<<8u)|(state.properties&(1u<<16u))|select(0u,1u<<19u,redundant);
    updated.max_inconsistency=max_inconsistency;
    store_state(id,updated);
}

@compute @workgroup_size(4,4,1)
fn integrate(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let live_index=group.x+group.y*frame.counts.w;
    if lane==0u {
        live_limit=min(frame.counts.x,atomicLoad(&counters.live_count));
        if live_index<live_limit {
            let idle_id=alive[live_index];
            let idle=load_state(idle_id);
            // No new rays: the accumulated radiance is already stored.
            if idle.ray_count==0u && life(idle)>0u {
                advance_state(idle_id,idle,load_geometry(idle_id),idle.max_inconsistency);
                live_limit=0u;
            }
        }
    }
    if live_index>=workgroupUniformLoad(&live_limit) { return; }
    let id=alive[live_index];
    let g=load_geometry(id);
    let state=load_state(id);
    let age=life(state);
    let n=normalize(g.normal.xyz);
    let p=g.position_radius.xyz;
    let radius=g.position_radius.w;
    let d=texel_direction(n,lane);
    if lane==0u {
        seed_sh=sh_zero(); seed_weight=0.0; seed_max_lum=0.0;
        if age==0u {
            let level=level_from_radius(radius);
            for(var l=level-min(level,1u); l<=min(level+1u,7u); l++) {
                let ci=cell_index(cell_of(p,l),l);
                let count=atomicLoad(&grid[ci].count);
                for(var i=0u;i<count;i++) {
                    let other=cell_ids[grid[ci].offset+i];
                    if other==id { continue; }
                    let og=load_geometry(other);
                    let on=normalize(og.normal.xyz);
                    let dot_n=dot(n,on);
                    let delta=p-og.position_radius.xyz;
                    let dist2=dot(delta,delta);
                    if dot_n<=0.0 || dist2>=sq(og.position_radius.w) { continue; }
                    let w=geometry_weight(delta,on,og.position_radius.w,dist2,dot_n);
                    if w<=0.0 { continue; }
                    let sh=unpack_sh(previous_sh[other]);
                    seed_sh=sh_add(seed_sh,sh_mul(sh,w));
                    seed_weight+=w;
                    seed_max_lum=max(seed_max_lum,dot(LUMA,max(vec3<f32>(0),sh_evaluate(sh,n))));
                }
            }
            if seed_weight>0.0 { seed_sh=sh_mul(seed_sh,1.0/seed_weight); }
        }
    }
    workgroupBarrier();
    var result=vec3<f32>(0);
    var result_depth=vec2<f32>(0);
    var total_weight=0.0;
    var depth_weight_sum=0.0;
    for(var r=0u;r<state.ray_count;r++) {
        let ray=rays[state.ray_offset+r];
        let direction_depth=ray_direction_depth(ray);
        let depth=moment_distance(select(radius,clamp(direction_depth.w,0.0,radius),direction_depth.w>0.0));
        let w=sat(dot(d,direction_depth.xyz)+0.01);
        if w>WEIGHT_EPSILON { result+=unpack_r11g11b10(ray.z)*w; total_weight+=w; }
        let dw=pow(w,32.0);
        if dw>WEIGHT_EPSILON { result_depth+=vec2<f32>(depth,sq(depth))*dw; depth_weight_sum+=dw; }
    }
    if total_weight>WEIGHT_EPSILON { result/=total_weight; }
    if depth_weight_sum>WEIGHT_EPSILON { result_depth/=depth_weight_sum; }
    let index=id*16u+lane;
    var v=unpack_variance(variance_data[index]);
    if age==0u {
        var seed=result;
        if seed_weight>0.0 {
            seed=max(vec3<f32>(0),sh_evaluate(seed_sh,d));
            let lum=dot(LUMA,seed);
            if lum>seed_max_lum { seed*=seed_max_lum/max(lum,1e-5); }
        }
        v=Variance(vec4<f32>(seed,0.0),vec4<f32>(seed,1.0),vec4<f32>(0));
    }
    let has_rays=total_weight>WEIGHT_EPSILON;
    if has_rays || age==0u {
        if has_rays { v=estimate(result,v,0.1); }
        variance_data[index]=pack_variance(v);
    }
    if depth_weight_sum>WEIGHT_EPSILON || age==0u {
        if age==0u && depth_weight_sum<=WEIGHT_EPSILON {
            let depth=moment_distance(radius);
            result_depth=vec2<f32>(depth,sq(depth));
        } else if age>0u { result_depth=mix(load_moment(id,lane),result_depth,0.02); }
        store_moment(id,lane,result_depth);
    }
    texels[lane]=v.mean_vbbr.xyz;
    inconsistencies[lane]=v.short_mean_inconsistency.w;
    storageBarrier();
    workgroupBarrier();
    if lane==0u {
        var out_sh=sh_zero();
        var max_inc=0.0;
        for(var t=0u;t<16u;t++) {
            out_sh=sh_add(out_sh,sh_project(texel_direction(n,t),texels[t]));
            max_inc=max(max_inc,inconsistencies[t]);
        }
        surfels[id].radiance=pack_sh(sh_mul(out_sh,2.0*PI/16.0));
        advance_state(id,state,g,max_inc);
    }
}

// The two upstream lookup paths intentionally have DIFFERENT weights.
// feedback: loose radial*normal*depth, 0.95 energy retention, no age fade.
// coverage: sharp normal/plane*depth and 64-frame fade, coverage separate.
fn sample_cache(p: vec3<f32>,n: vec3<f32>,feedback: bool) -> Gathered {
    return sample_cache_impl(p,n,feedback,!feedback);
}
fn sample_cache_impl(p: vec3<f32>,n: vec3<f32>,feedback: bool,mark_seen: bool) -> Gathered {
    let level=level_at(p);
    var sum=vec3<f32>(0);
    var weight_sum=0.0;
    var coverage=0.0;
    var nearest=1e30;
    for(var l=level-min(level,1u); l<=min(level+1u,7u); l++) {
        let ci=cell_index(cell_of(p,l),l);
        let count=atomicLoad(&grid[ci].count);
        // The supplied coverage shader visits the whole cell (including the LDS tail).
        let iterations=count;
        for(var i=0u;i<iterations;i++) {
            let id=cell_ids[grid[ci].offset+i];
            let delta=p-surfels[id].position;
            let dist2=dot(delta,delta);
            let radius=unpack_radius(surfels[id].radius);
            if dist2>=sq(radius) { continue; }
            let gn=normalize(unpack_normal(surfels[id].normal));
            let dot_n=dot(n,gn);
            if dot_n<=0.0 { continue; }
            let loose=sat(dot_n)*radial_weight(dist2,radius);
            var w=loose;
            if !feedback {
                let props=atomicLoad(&states[id].properties);
                if mark_seen && (props&(1u<<17u))==0u { atomicOr(&states[id].properties,1u<<17u); }
                coverage+=loose;
                if dot_n>0.5 { nearest=min(nearest,dist2); }
                w=geometry_weight(delta,gn,radius,dist2,dot_n)*sat(f32(props&255u)/64.0);
            }
            if w<=0.0 { continue; }
            w*=visibility_weight(id,gn,delta,sqrt(dist2));
            sum+=max(vec3<f32>(0),sh_irradiance(unpack_sh(surfels[id].radiance),n))*w;
            weight_sum+=w;
        }
    }
    if weight_sum>0.0 { sum*=select(1.0,0.95,feedback)/(PI*weight_sum); }
    return Gathered(vec4<f32>(sum,weight_sum),vec4<f32>(coverage,nearest,0,0));
}
// Wicked globals.hlsli RNG (xoroshiro64*, Wang seed hash).
fn rng_hash(seed: u32) -> u32 {
    var x=(seed^61u)^(seed>>16u); x*=9u; x^=x>>4u; x*=0x27d4eb2du; return x^(x>>15u);
}
fn rng_rotl(x:u32,k:u32)->u32 { return (x<<k)|(x>>(32u-k)); }
fn rng_next(r:ptr<function,vec2<u32>>)->u32 {
    let a=(*r).x; let b=(*r).y^a;
    *r=vec2<u32>(rng_rotl(a,26u)^b^(b<<9u),rng_rotl(b,13u));
    return a*0x9e3779bbu;
}
fn rng_init(id:vec2<u32>,f:u32)->vec2<u32> {
    var r=vec2<u32>(rng_hash((id.x<<16u)|id.y),rng_hash(f));
    let discarded=rng_next(&r); return r;
}
fn rng_float(r:ptr<function,vec2<u32>>)->f32 { return bitcast<f32>(0x3f800000u|(rng_next(r)>>9u))-1.0; }
fn rng_pair(r:ptr<function,vec2<u32>>)->vec2<f32> { let x=rng_float(r); let y=rng_float(r); return vec2<f32>(x,y); }

// Static-world attachment adapter: scan slots and compact instead of Wicked's
// two GPU live lists. Positions/barycentrics are immutable for this map; the
// map identity invalidates the whole pool. Recycle BEFORE counting any cells.
@compute @workgroup_size(1)
fn prepare_pool() {
    pool.previous_live=atomicLoad(&counters.live_count)+atomicLoad(&pool.births);
    atomicStore(&counters.live_count,0u);
    atomicStore(&pool.dead_count,0u);
    atomicStore(&pool.spawn_requests,0u);
    atomicStore(&pool.births,0u);
}
@compute @workgroup_size(64)
fn update_pool(@builtin(global_invocation_id) gid:vec3<u32>) {
    let id=gid.x;
    if id>=frame.counts.x { return; }
    let radius=unpack_radius(surfels[id].radius);
    if radius>0.0 {
        let position=surfels[id].position;
        var s=load_state(id);
        if (s.properties&(1u<<17u))!=0u { s.properties &= ~(255u<<8u); }
        var rng=rng_init(vec2<u32>(id,0u),frame.counts.y);
        if rng_float(&rng)<recycle_probability(position,pool.previous_live,s) {
            surfels[id].radius=0u;
        } else {
            let level=stable_level(position,radius,id,life(s)==0u);
            surfels[id].radius=pack_radius(cell_size(level));
            store_state(id,s);
            let index=atomicAdd(&counters.live_count,1u);
            alive[index]=id;
            return;
        }
    }
    let index=atomicAdd(&pool.dead_count,1u);
    dead[index]=id;
}

