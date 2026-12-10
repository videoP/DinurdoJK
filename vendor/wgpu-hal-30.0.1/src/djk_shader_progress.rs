//! Shader input provenance for the runtime pipeline HUD, not compiler timings.
//! The observer is worker-local and restored even when pipeline creation panics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Naga,
    Slang,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    pub naga: u32,
    pub slang: u32,
    pub unknown: u32,
}

impl Inputs {
    pub fn add(&mut self, origin: Origin) {
        match origin {
            Origin::Naga => self.naga += 1,
            Origin::Slang => self.slang += 1,
            Origin::Unknown => self.unknown += 1,
        }
    }
}

// These are the backends for which HAL already imports std.
#[cfg(any(dx12, gles_with_std, metal, vulkan))]
mod imp {
    use super::{Inputs, Origin};
    use core::cell::Cell;

    static NAGA_STAGE: std::sync::OnceLock<fn(Option<&str>, &str, &str)> = std::sync::OnceLock::new();
    static DX12_STAGE: std::sync::OnceLock<fn(Option<&str>, &str, &str, bool)> = std::sync::OnceLock::new();

    pub fn set_dx12_stage_observer(observer: fn(Option<&str>, &str, &str, bool)) {
        let _ = DX12_STAGE.set(observer);
    }

    pub fn report_dx12_stage(label: Option<&str>, stage: &str, entry: &str, slang_bridge: bool) {
        if let Some(observer) = DX12_STAGE.get() { observer(label, stage, entry, slang_bridge); }
    }

    /// Told about every pipeline stage built from a Naga module (label, stage,
    /// entry), whichever client code asked for the pipeline.
    pub fn set_naga_stage_observer(observer: fn(Option<&str>, &str, &str)) {
        let _ = NAGA_STAGE.set(observer);
    }

    pub fn report_naga_stage(label: Option<&str>, stage: &str, entry: &str) {
        if let Some(observer) = NAGA_STAGE.get() { observer(label, stage, entry); }
    }

    std::thread_local! {
        static OBSERVER: Cell<Option<fn(Inputs)>> = const { Cell::new(None) };
        static NATIVE_COMPUTE: Cell<Option<Origin>> = const { Cell::new(None) };
        static NATIVE_PAIR: Cell<Option<(Origin, Origin)>> = const { Cell::new(None) };
    }

    pub fn observe<T>(observer: fn(Inputs), build: impl FnOnce() -> T) -> T {
        struct Restore(Option<fn(Inputs)>);
        impl Drop for Restore {
            fn drop(&mut self) { OBSERVER.set(self.0); }
        }
        let _restore = Restore(OBSERVER.replace(Some(observer)));
        build()
    }

    /// Explicit provenance supplied by the owner of the native stage pair.
    /// Ordinary WGPU/Naga modules always take precedence over this hint.
    pub fn with_native_pair<T>(pair: Option<(Origin, Origin)>, build: impl FnOnce() -> T) -> T {
        struct Restore(Option<(Origin, Origin)>);
        impl Drop for Restore {
            fn drop(&mut self) { NATIVE_PAIR.set(self.0); }
        }
        let _restore = Restore(NATIVE_PAIR.replace(pair));
        build()
    }

    /// Explicit origin for a single native compute entry. Keep graphics pair
    /// provenance independent so nesting cannot relabel a graphics stage.
    pub fn with_native_compute<T>(origin: Option<Origin>, build: impl FnOnce() -> T) -> T {
        struct Restore(Option<Origin>);
        impl Drop for Restore {
            fn drop(&mut self) { NATIVE_COMPUTE.set(self.0); }
        }
        let _restore = Restore(NATIVE_COMPUTE.replace(origin));
        build()
    }

    pub fn native_compute() -> Option<Origin> { NATIVE_COMPUTE.get() }
    pub fn native_pair() -> Option<(Origin, Origin)> { NATIVE_PAIR.get() }
    pub fn report(inputs: Inputs) {
        if let Some(observer) = OBSERVER.get() { observer(inputs); }
    }
}

#[cfg(not(any(dx12, gles_with_std, metal, vulkan)))]
mod imp {
    use super::{Inputs, Origin};
    pub fn observe<T>(_: fn(Inputs), build: impl FnOnce() -> T) -> T { build() }
    pub fn with_native_pair<T>(_: Option<(Origin, Origin)>, build: impl FnOnce() -> T) -> T { build() }
    pub fn with_native_compute<T>(_: Option<Origin>, build: impl FnOnce() -> T) -> T { build() }
    pub fn native_compute() -> Option<Origin> { None }
    pub fn native_pair() -> Option<(Origin, Origin)> { None }
    pub fn report(_: Inputs) {}
    pub fn set_naga_stage_observer(_: fn(Option<&str>, &str, &str)) {}
    pub fn report_naga_stage(_: Option<&str>, _: &str, _: &str) {}
    pub fn set_dx12_stage_observer(_: fn(Option<&str>, &str, &str, bool)) {}
    pub fn report_dx12_stage(_: Option<&str>, _: &str, _: &str, _: bool) {}
}

pub use imp::{native_compute, native_pair, observe, report, report_naga_stage,
    set_naga_stage_observer, with_native_compute, with_native_pair,
    set_dx12_stage_observer, report_dx12_stage};
