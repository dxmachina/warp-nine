//! Frame sequence numbers and the AppKit-side entry points for the latency trace.
//!
//! See `warpui_core::latency`. Everything here is a no-op without the
//! `latency_trace` feature.

use objc2::runtime::ProtocolObject;
use objc2_quartz_core::CAMetalDrawable;
use warpui_core::latency::Stage;

#[cfg(feature = "latency_trace")]
mod imp {
    use std::sync::atomic::{AtomicU64, Ordering};

    use objc2::runtime::{AnyObject, ProtocolObject};
    use objc2_quartz_core::CAMetalDrawable;
    use warpui_core::latency::{self, Stage};

    static FRAME_SEQ: AtomicU64 = AtomicU64::new(0);

    unsafe extern "C" {
        fn warp_latency_watch_drawable(drawable: *const AnyObject, seq: u64);
    }

    pub fn begin_frame() {
        if latency::enabled() {
            let seq = FRAME_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
            latency::mark_with(Stage::FrameStart, seq);
        }
    }

    pub fn frame_stage(stage: Stage) {
        if latency::enabled() {
            latency::mark_with(stage, FRAME_SEQ.load(Ordering::Relaxed));
        }
    }

    pub fn watch_drawable(drawable: &ProtocolObject<dyn CAMetalDrawable>) {
        if latency::enabled() {
            let drawable: *const ProtocolObject<dyn CAMetalDrawable> = drawable;
            // SAFETY: the drawable is a live Objective-C object, and the handler the
            // callee installs is copied and released by Metal.
            unsafe {
                warp_latency_watch_drawable(drawable.cast(), FRAME_SEQ.load(Ordering::Relaxed))
            }
        }
    }

    /// Called by Metal, on a thread of its choosing, once a drawable has been shown.
    /// `presented_time` is zero when the drawable never reached the display.
    #[unsafe(no_mangle)]
    extern "C" fn warp_latency_frame_presented(presented_time: f64, seq: u64) {
        if presented_time > 0.0 {
            latency::mark_at(Stage::FramePresented, (presented_time * 1e9) as u64, seq);
        }
    }

    /// Called from `keyDown:` with the event's hardware timestamp.
    #[unsafe(no_mangle)]
    extern "C" fn warp_latency_key_down(timestamp: f64) {
        latency::mark_at(Stage::KeyHardware, (timestamp * 1e9) as u64, 0);
        latency::mark(Stage::KeyDown);
    }
}

#[cfg(not(feature = "latency_trace"))]
mod imp {
    use objc2::runtime::ProtocolObject;
    use objc2_quartz_core::CAMetalDrawable;
    use warpui_core::latency::Stage;

    #[inline(always)]
    pub fn begin_frame() {}
    #[inline(always)]
    pub fn frame_stage(_stage: Stage) {}
    #[inline(always)]
    pub fn watch_drawable(_drawable: &ProtocolObject<dyn CAMetalDrawable>) {}
}

pub(crate) fn begin_frame() {
    imp::begin_frame()
}

pub(crate) fn frame_stage(stage: Stage) {
    imp::frame_stage(stage)
}

pub(crate) fn watch_drawable(drawable: &ProtocolObject<dyn CAMetalDrawable>) {
    imp::watch_drawable(drawable)
}
