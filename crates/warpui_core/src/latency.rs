//! Stage timestamps for measuring input latency and startup.
//!
//! Everything here compiles to nothing unless the `latency_trace` feature is on, so
//! call sites need no `cfg` and the shipping build carries no cost. With the feature
//! on, recording is still off until `WARP_LATENCY_TRACE` names a file to append to.
//!
//! Each record is one line: `<stage> <nanoseconds since boot> <aux>`. The clock is
//! `CLOCK_UPTIME_RAW`, the same base as `NSEvent.timestamp` and
//! `CAMetalDrawable.presentedTime`, so hardware, CPU-side and on-glass times compare
//! directly. Records are correlated offline by time order (see `script/bench`).

/// A point in the life of an input event or a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Stage {
    /// The key event's hardware timestamp, as AppKit reports it.
    KeyHardware,
    /// The key event reached the view's `keyDown:`.
    KeyDown,
    /// A key or text event entered the app's event handling. Synthetic events from
    /// the bench driver start here. `aux` is 0 for a key and 1 for typed text.
    InputEvent,
    /// Bytes were handed to the PTY thread. `aux` is the byte count.
    PtyQueued,
    /// `write(2)` to the PTY returned. `aux` is the byte count.
    PtyWritten,
    /// `read(2)` from the PTY returned bytes. `aux` is the byte count.
    PtyRead,
    /// The PTY thread finished parsing what it read and asked for a redraw.
    WakeupSent,
    /// The terminal view handled a wakeup on the main thread.
    Wakeup,
    /// A window was asked to redraw.
    RedrawRequested,
    /// A window began a frame. `aux` is the frame's sequence number, as it is for
    /// every frame stage below.
    FrameStart,
    /// The scene for the frame was built (layout and paint done).
    SceneBuilt,
    /// The layer handed over a drawable; before this the frame may wait on the display.
    DrawableAcquired,
    /// The frame's command buffer was committed.
    FrameCommitted,
    /// The frame reached the display. Only for windows that are on screen.
    FramePresented,
    /// A named point reported by the app or the bench driver. `aux` is a [`Note`].
    Note,
}

/// Named points for [`Stage::Note`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u64)]
pub enum Note {
    /// `main` was entered.
    ProcessStart,
    /// The first window was opened.
    WindowOpened,
    /// A shell finished bootstrapping.
    Bootstrapped,
    /// A shell reported that it is about to show its prompt.
    Precmd,
    /// A command's block finished.
    BlockFinished,
    /// The bench driver is about to perform a step. Followed by its own line.
    DriverStep,
    /// The bench driver finished.
    DriverDone,
    /// A character was inserted into the input editor.
    EditorInsert,
    /// A new terminal session was requested (new tab or pane).
    SessionRequested,
}

#[cfg(feature = "latency_trace")]
mod imp {
    use std::fs::OpenOptions;
    use std::io::Write as _;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use parking_lot::Mutex;

    use super::{Note, Stage};

    struct Record {
        stage: Stage,
        at_ns: u64,
        aux: u64,
    }

    static ENABLED: AtomicBool = AtomicBool::new(false);
    static BUFFER: Mutex<Vec<Record>> = Mutex::new(Vec::new());
    static LABELS: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
    static STARTED: OnceLock<()> = OnceLock::new();

    /// Nanoseconds since boot, not counting sleep.
    pub fn now_ns() -> u64 {
        #[cfg(target_os = "macos")]
        {
            unsafe extern "C" {
                fn clock_gettime_nsec_np(clock_id: libc::c_int) -> u64;
            }
            /// `CLOCK_UPTIME_RAW` from `<time.h>`.
            const CLOCK_UPTIME_RAW: libc::c_int = 8;
            // SAFETY: `clock_gettime_nsec_np` has no preconditions.
            unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
        }
        #[cfg(not(target_os = "macos"))]
        {
            static EPOCH: OnceLock<std::time::Instant> = OnceLock::new();
            EPOCH
                .get_or_init(std::time::Instant::now)
                .elapsed()
                .as_nanos() as u64
        }
    }

    /// Starts recording if `WARP_LATENCY_TRACE` names a file. Safe to call repeatedly.
    pub fn init() {
        STARTED.get_or_init(|| {
            let Some(path) = std::env::var_os("WARP_LATENCY_TRACE") else {
                return;
            };
            let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
                eprintln!("latency trace: cannot open {path:?}");
                return;
            };
            BUFFER.lock().reserve(1 << 16);
            ENABLED.store(true, Ordering::Release);
            let spawned = std::thread::Builder::new()
                .name("latency trace".into())
                .spawn(move || {
                    loop {
                        std::thread::sleep(Duration::from_millis(200));
                        write_out(&mut file);
                    }
                });
            if spawned.is_err() {
                ENABLED.store(false, Ordering::Release);
            }
        });
    }

    fn write_out(file: &mut std::fs::File) {
        let records = std::mem::take(&mut *BUFFER.lock());
        let labels = std::mem::take(&mut *LABELS.lock());
        if records.is_empty() && labels.is_empty() {
            return;
        }
        let mut out = String::with_capacity(records.len() * 40);
        for record in &records {
            use std::fmt::Write as _;
            let _ = writeln!(out, "{:?} {} {}", record.stage, record.at_ns, record.aux);
        }
        for (at_ns, label) in &labels {
            use std::fmt::Write as _;
            let _ = writeln!(out, "Label {at_ns} {label}");
        }
        let _ = file.write_all(out.as_bytes());
        // Give back the allocation's worth of capacity for the next interval.
        BUFFER.lock().reserve(records.capacity().min(1 << 16));
    }

    #[inline]
    pub fn enabled() -> bool {
        ENABLED.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn mark_at(stage: Stage, at_ns: u64, aux: u64) {
        if enabled() {
            BUFFER.lock().push(Record { stage, at_ns, aux });
        }
    }

    #[inline]
    pub fn mark(stage: Stage) {
        if enabled() {
            mark_at(stage, now_ns(), 0);
        }
    }

    #[inline]
    pub fn mark_with(stage: Stage, aux: u64) {
        if enabled() {
            mark_at(stage, now_ns(), aux);
        }
    }

    #[inline]
    pub fn note(note: Note) {
        if enabled() {
            mark_at(Stage::Note, now_ns(), note as u64);
        }
    }

    /// Records free text, for the bench driver's step names.
    pub fn label(text: &str) {
        if enabled() {
            LABELS.lock().push((now_ns(), text.replace('\n', " ")));
        }
    }
}

#[cfg(not(feature = "latency_trace"))]
mod imp {
    use super::{Note, Stage};

    #[inline(always)]
    pub fn now_ns() -> u64 {
        0
    }
    #[inline(always)]
    pub fn init() {}
    #[inline(always)]
    pub fn enabled() -> bool {
        false
    }
    #[inline(always)]
    pub fn mark_at(_stage: Stage, _at_ns: u64, _aux: u64) {}
    #[inline(always)]
    pub fn mark(_stage: Stage) {}
    #[inline(always)]
    pub fn mark_with(_stage: Stage, _aux: u64) {}
    #[inline(always)]
    pub fn note(_note: Note) {}
    #[inline(always)]
    pub fn label(_text: &str) {}
}

pub use imp::{enabled, init, label, mark, mark_at, mark_with, note, now_ns};
