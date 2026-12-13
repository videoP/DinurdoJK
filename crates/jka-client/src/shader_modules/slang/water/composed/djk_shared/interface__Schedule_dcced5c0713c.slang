


















struct Schedule {
    uint4 counts;
    uint4 table;
    int4 seeds[40];
};[[vk::binding(0, 0)]] ConstantBuffer<Schedule> schedule : register(b0, space0);
