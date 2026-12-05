// WP04 translated source fragment: crates/jka-river/src/river_ninja_inputs.wgsl
// Source candidate: see source_catalog.json; composition and ABI verification required.







uint4 ninja_native_block_rect(uint2 lo, uint2 hi, uint2 dst, uint2 native_size, uint2 grid, uint2 halo) {
    let a = lo * native_size / dst;
    let b = (hi * native_size + dst - uint2(1u)) / dst;
    let lower = a - min(a, halo);
    let upper = b + min(native_size - b, halo);
    let block = uint2(16u);
    return uint4(min(lower / block, grid), min((upper + block - uint2(1u)) / block, grid));
}


