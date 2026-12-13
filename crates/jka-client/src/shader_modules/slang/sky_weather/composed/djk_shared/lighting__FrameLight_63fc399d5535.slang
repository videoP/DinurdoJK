
struct FrameLight {
    SunSky ground;
    SunSky lowest;
    SunSky highest;
};
FrameLight make_FrameLight(SunSky a0, SunSky a1, SunSky a2) { FrameLight result; result.ground = a0; result.lowest = a1; result.highest = a2; return result; }
