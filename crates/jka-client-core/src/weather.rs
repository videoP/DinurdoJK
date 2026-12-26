//! Map weather data and CPU simulation. GPU passes live in jka-environment.
pub mod cpu_field;
pub mod field;
pub mod melt;
pub mod melt_impacts;
pub mod slope;
pub mod wake;
pub mod fog;
pub mod rain;

pub use cpu_field::CpuField;
pub use rain::WeatherOcclusionJob;
