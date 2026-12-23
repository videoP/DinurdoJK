

bool uses_legacy_constant_tint(uint flags_w) {
return LEGACY_WORLD_ENCODED_BLEND && !JK2_LEGACY_COLOR
        && (flags_w & MATERIAL_FLAG_LEGACY_CONSTANT_TINT) != 0u;
}
