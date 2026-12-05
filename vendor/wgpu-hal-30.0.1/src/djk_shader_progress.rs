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

    std::thread_local! {
        static OBSERVER: Cell<Option<fn(Inputs)>> = const { Cell::new(None) };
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
    pub fn native_pair() -> Option<(Origin, Origin)> { None }
    pub fn report(_: Inputs) {}
}

pub use imp::{native_pair, observe, report, with_native_pair};
