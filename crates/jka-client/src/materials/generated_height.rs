/// OpenJK/Rend2 RGBAtoNormal() height channel: convert RGB to its integer
/// Y-like height, square it to approximate linear intensity, and level the
/// maximum to 255. Runs on the source bytes exactly; the reference generator
/// operates before sRGB GPU sampling. Shared by the generated normal map and
/// HMM so both read identical heights.
pub(crate) fn generated_height_samples(rgba: &[u8]) -> Vec<u8> {
    let mut maximum = 1_u8;
    let mut heights = rgba
        .chunks_exact(4)
        .map(|src| {
            let y = (src[0] >> 2) as u16 + (src[1] >> 1) as u16 + (src[2] >> 2) as u16;
            let linear = ((y * y) / 255).min(255) as u8;
            maximum = maximum.max(linear);
            linear
        })
        .collect::<Vec<_>>();
    if maximum < 255 {
        let lift = 255_u8 - maximum;
        for value in &mut heights {
            *value = value.saturating_add(lift);
        }
    }
    heights
}
