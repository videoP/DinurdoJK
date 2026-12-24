//! Process-lifetime switches for isolating native RT pipeline compiler crashes.
use std::{
    sync::{Mutex, MutexGuard, OnceLock},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::renderer) struct ReceiverFeatures {
    pub glass: bool,
}

pub(in crate::renderer) struct Diagnostics {
    pub receiver: ReceiverFeatures,
    pub trace: bool,
    pub serialize: bool,
}

pub(in crate::renderer) fn config() -> &'static Diagnostics {
    static CONFIG: OnceLock<Diagnostics> = OnceLock::new();
    CONFIG.get_or_init(|| {
        let flag = |name: &str, default: bool| {
            std::env::var(name).ok().map_or(default, |v| match v.trim() {
                "0" => false,
                "1" => true,
                _ => {
                    eprintln!("[RT isolation] {name} expects 0 or 1; using {default}");
                    default
                }
            })
        };
        let receiver = ReceiverFeatures {
            glass: flag("JKA_RT_RECEIVER_GLASS", true),
        };
        let serialize = flag("JKA_RT_SERIALIZE_WORLD_PIPELINES", false);
        let trace = flag("JKA_RT_PIPELINE_TRACE", false)
            || !receiver.glass || serialize;
        if trace {
            println!("[RT isolation] receiver={receiver:?} serialize_world={serialize}; switches require a process restart");
        }
        Diagnostics { receiver, trace, serialize }
    })
}

pub(in crate::renderer) fn compile_guard(is_rt: bool) -> Option<MutexGuard<'static, ()>> {
    static COMPILE: Mutex<()> = Mutex::new(());
    (is_rt && config().serialize).then(|| {
        COMPILE
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    })
}
