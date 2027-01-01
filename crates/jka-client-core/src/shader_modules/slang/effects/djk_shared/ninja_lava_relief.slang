// Height of the lava over its authored plane, UE cm. The renderer adds the private lava material.
// The sea has upstream's relief. The pools' is deepened about its usual level, so a pool as a whole stays where it
// was (DinurdoJK); `deepen` 0 leaves it at upstream's.
static const float LAVA_POOL_RELIEF = 2.0;
static const float LAVA_POOL_LEVEL_CM = 24.0;
float3 lava_relief_cm(bool pool, float sim_density, float tile_density, float3 normal_ws, float deepen) {
    if (!pool) { return ninja_lava_wpo_cm(sim_density, tile_density, normal_ws); }
    let relief = lerp(1.0, LAVA_POOL_RELIEF, deepen);
    return normal_ws * (LAVA_POOL_LEVEL_CM * (1.0 - relief))
        + ninja_lava_pool_wpo_cm(sim_density, tile_density, normal_ws) * relief;
}
