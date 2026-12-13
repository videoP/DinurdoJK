

void store_state(uint id, State s) {
states[id].ray_data=(s.ray_offset & 0xffffffu) | (s.ray_count << 24u);
    states[id].properties = s.properties;
    states[id].max_inconsistency=s.max_inconsistency;
}
