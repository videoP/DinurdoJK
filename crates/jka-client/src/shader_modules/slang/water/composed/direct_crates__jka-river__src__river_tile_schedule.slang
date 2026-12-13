// WP04 source candidate, offline assembled before translation.
// Direct declaration candidate; host composition must be matched
#include "../translated/wp04_compat.slang"


















struct Schedule {
    uint4 counts;
    uint4 table;
    int4 seeds[40];
};[[vk::binding(0, 0)]] ConstantBuffer<Schedule> schedule : register(b0, space0);
#include "djk_shared/helpers__declarations_54c6dead9494.slang"

groupshared Atomic<uint> group_dirty;
#include "djk_shared/helpers__classify_tiles_d026b0c6f501.slang"


