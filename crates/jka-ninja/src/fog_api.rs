//! An authored texture of the private Fluid Ninja materials.

#[derive(Clone, Copy)]
pub struct FogImage {
    pub qpath: &'static str,
    /// Width, height and depth. Zero depth denotes a 2D image.
    pub size: [u32; 3],
    pub srgb: bool,
}
