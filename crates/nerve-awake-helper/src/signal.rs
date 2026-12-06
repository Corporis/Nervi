//! SIGTERM and SIGINT end the loop, so the hold is released before exit.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

pub(crate) fn install() {
    for signal in [libc::SIGTERM, libc::SIGINT] {
        // SAFETY: the handler only stores to an atomic, which is
        // async-signal-safe; `signal` is given a valid `extern "C"` function.
        let previous = unsafe {
            libc::signal(
                signal,
                stop as extern "C" fn(libc::c_int) as libc::sighandler_t,
            )
        };
        if previous == libc::SIG_ERR {
            eprintln!("cannot handle signal {signal}");
        }
    }
}

pub(crate) fn stopping() -> bool {
    STOP.load(Ordering::SeqCst)
}
