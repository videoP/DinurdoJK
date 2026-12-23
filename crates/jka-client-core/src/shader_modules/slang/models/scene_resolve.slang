#include "djk_shared/scene_transfer_interface.slang"

uint djk_samples_image() { uint w,h,count; image.GetDimensions(w,h,count); return count; }
#include "djk_shared/fullscreen_vertex.slang"

[shader("fragment")]
float4 resolve(float4 p : SV_Position) : SV_Target0 {
    let pixel = int2(p.xy);
    let count = djk_samples_image();
    var sum = float4(0.0);
    for (var s = 0u; s < count; s = s + 1u) {
        sum = sum + image.Load(pixel, int(s));
    }
    return sum / float(count);
}
