//! Private Fluid Ninja ground smoke of a vortex (FNL 2 `Levels/Misc/VolumeDemo_SVOL_Small`)
//! provider boundary: a flat field of smoke drawn inward and around, which its material
//! raises into a sheet with a cone in the middle.

/// Solver inputs: painter noise, density noise, amplitude noise, density bitmap.
pub const TORNADO_SMOKE_IMAGES: usize = 4;

/// `tornado_smoke_slang()` (no bindings) defines
/// `float ninja_tornado_smoke(float density, float out_share, float w, out float open)`:
/// `density` is blue of `TornadoSmoke::view`, `out_share` the distance from the middle over
/// half the field's side, `w` the height over the volume's. The field turns from +U to +V.
pub const TORNADO_SMOKE_CONTRACT: () = ();
