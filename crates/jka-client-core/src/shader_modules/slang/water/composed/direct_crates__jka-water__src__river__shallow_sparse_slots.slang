// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"





int2 invocation_cell(uint3 id) {
    let slot = min(id.z, max(tiles.counts.x, 1u) - 1u);
    return slot_tiles[slot] * int(tiles.table.z) + int2(id.xy);
}
#include "djk_shared/helpers__invocation_active_6c333242bbf9.slang"



groupshared Atomic<uint> group_occupied;
#include "djk_shared/helpers__tile_occupancy_a16da49a646f.slang"


