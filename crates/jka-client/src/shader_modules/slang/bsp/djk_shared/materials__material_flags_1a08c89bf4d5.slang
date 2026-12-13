

uint material_flags() {
return (material.header.z & ~MATERIAL_KEY_FLAGS_MASK) | (MATERIAL_KEY_FLAGS & MATERIAL_KEY_FLAGS_MASK);
}


uint material_flags_w() {
return (material.header.w & ~MATERIAL_KEY_FLAGS_W_MASK) | (MATERIAL_KEY_FLAGS_W & MATERIAL_KEY_FLAGS_W_MASK);
}


uint material_tc_gen() {
if ((MATERIAL_KEY_TC_GEN != 4294967295u)) {
        return MATERIAL_KEY_TC_GEN;
    }
    return material.header.x;
}


bool material_alpha_rejects(float alpha) {
let cutoff = material.params.x;
    if ((MATERIAL_KEY_ALPHA_FUNC == 1u)) {
        return false;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 2u)) {
        return alpha < cutoff;
    }
    if ((MATERIAL_KEY_ALPHA_FUNC == 3u)) {
        return alpha >= -cutoff;
    }
    return (cutoff > 0.0 && alpha < cutoff) || (cutoff < 0.0 && alpha >= -cutoff);
}
