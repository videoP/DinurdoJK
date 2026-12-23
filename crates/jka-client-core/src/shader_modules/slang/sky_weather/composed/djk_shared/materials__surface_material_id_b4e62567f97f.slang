
uint surface_material_id(uint material_word) { return (material_word & MATERIAL_SURFACE_KIND_MASK) >> MATERIAL_SURFACE_KIND_SHIFT; }
