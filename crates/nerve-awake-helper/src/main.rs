//! `nerve-awake-helper`: Nerve.app's root LaunchDaemon.
//!
//! It does one thing: while the app's lease (`nerve_platform::awake`) is
//! fresh, it sets `pmset disablesleep 1`, so a closed lid does not sleep the
//! Mac, on battery too. When the lease ends it sets `disablesleep 0` again
//! and, if the lid is shut with nothing else keeping it awake, sleeps the Mac
//! as closing the lid would have. A crash is recovered on the next start,
//! and launchd's SIGTERM releases the hold before it exits.
//!
//! The app decides when (agents at work, its setting, battery and heat); this
//! process never reads jobs, the hub or the user's settings.

#[cfg(target_os = "macos")]
mod lease;
#[cfg(target_os = "macos")]
mod pmset;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod signal;

#[cfg(target_os = "macos")]
fn main() {
    use std::time::Duration;

    /// How often the lease is read.
    const POLL: Duration = Duration::from_secs(2);

    signal::install();
    pmset::recover();
    let mut held = false;
    while !signal::stopping() {
        let wanted = lease::live();
        if wanted != held {
            held = if wanted {
                pmset::hold()
            } else {
                pmset::release();
                pmset::sleep_if_lid_closed();
                false
            };
        }
        std::thread::sleep(POLL);
    }
    if held {
        pmset::release();
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("nerve-awake-helper runs only on macOS.");
    std::process::exit(1);
}
