
struct Counters {
    uint cell_allocator;
    uint ray_count;
    uint live_count;
    uint _pad;
};

struct Pool {
    uint previous_live;
    uint dead_count;
    uint spawn_requests;
    uint births;
};
