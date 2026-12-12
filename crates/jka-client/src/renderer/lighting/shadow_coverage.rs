//! Live CSM caster-layer bookkeeping.

/// Live depth must be cleared once after the last caster leaves, including
/// before its first use. An already empty layer needs no further render pass.
pub(in crate::renderer) fn update_live_layer(
    initialized: &mut u32, occupied: &mut u32, layer: usize, has_casters: bool,
) -> bool {
    let bit = 1 << layer;
    let render = has_casters || *initialized & bit == 0 || *occupied & bit != 0;
    *initialized |= bit;
    *occupied = (*occupied & !bit) | if has_casters { bit } else { 0 };
    render
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shadow_coverage_live_layers_clear_once_after_departure() {
        let (mut initialized, mut occupied) = (0, 0);
        for (has_casters, expected) in [(false,true),(false,false),(true,true),(true,true),(false,true),(false,false),(true,true)] {
            assert_eq!(update_live_layer(&mut initialized, &mut occupied, 2, has_casters), expected);
        }
        assert_eq!(initialized, 4);
        assert_eq!(occupied, 4);
    }
}
