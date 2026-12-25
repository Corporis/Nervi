//! Whether somebody is at this machine: the screen's lock, and how long since
//! the last keyboard or mouse input.
#![allow(unsafe_code)]

/// The two facts, as the OS had them when asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Presence {
    pub locked: bool,
    pub idle_seconds: f64,
}

/// The facts now; `None` where this does not know how to ask.
pub fn read() -> Option<Presence> {
    #[cfg(target_os = "macos")]
    return Some(Presence {
        locked: mac::screen_locked(),
        idle_seconds: seconds(mac::idle()),
    });
    #[cfg(not(target_os = "macos"))]
    None
}

#[cfg(any(target_os = "macos", test))]
fn seconds(idle: f64) -> f64 {
    if idle.is_finite() { idle.max(0.) } else { 0. }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;

    use objc2::{rc::Retained, runtime::AnyObject};
    use objc2_foundation::{NSDictionary, NSNumber, NSString};

    /// The login session's lock flag, present only while locked.
    const SESSION_LOCKED: &str = "CGSSessionScreenIsLocked";
    /// `kCGEventSourceStateCombinedSessionState` and `kCGAnyInputEventType`.
    const COMBINED_SESSION_STATE: i32 = 0;
    const ANY_INPUT_EVENT: u32 = u32::MAX;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(source: i32, event_type: u32) -> f64;
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }

    pub(super) fn idle() -> f64 {
        // SAFETY: a pure query with constant arguments.
        unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT) }
    }

    /// Whether the login session's screen is locked. No session dictionary —
    /// no GUI session at all — counts as locked: nobody is at this screen.
    pub(super) fn screen_locked() -> bool {
        // SAFETY: a Copy function; `CFDictionaryRef` is toll-free bridged to
        // `NSDictionary`, and `from_raw` takes over the +1 reference.
        let Some(session): Option<Retained<NSDictionary<NSString, AnyObject>>> =
            (unsafe { Retained::from_raw(CGSessionCopyCurrentDictionary().cast_mut().cast()) })
        else {
            return true;
        };
        session
            .objectForKey(&NSString::from_str(SESSION_LOCKED))
            .and_then(|flag| flag.downcast::<NSNumber>().ok())
            .is_some_and(|flag| flag.boolValue())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_time_that_is_no_time_is_none() {
        assert_eq!(seconds(-1.), 0.);
        assert_eq!(seconds(f64::NAN), 0.);
        assert_eq!(seconds(42.5), 42.5);
    }

    #[test]
    fn a_mac_answers_and_others_say_they_cannot() {
        let seen = read();
        assert_eq!(seen.is_some(), cfg!(target_os = "macos"));
        assert!(seen.is_none_or(|seen| seen.idle_seconds >= 0.));
    }
}
