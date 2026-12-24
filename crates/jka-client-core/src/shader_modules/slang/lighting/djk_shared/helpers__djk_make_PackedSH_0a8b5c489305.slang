PackedSH djk_make_PackedSH(uint a, uint b, uint c, uint d, uint e, uint f) { PackedSH r; r.v = { a, b, c, d, e, f }; return r; }
PackedSH djk_zero_PackedSH() { return djk_make_PackedSH(0u, 0u, 0u, 0u, 0u, 0u); }
