//! One IOKit assertion that holds off idle sleep, as `caffeinate -i` does:
//! the display may still sleep.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_foundation::NSString;

/// The assertion type `caffeinate -i` takes: idle sleep is held off, the
/// display may still sleep.
const ASSERTION_TYPE: &str = "PreventUserIdleSystemSleep";
/// What `pmset -g assertions` shows for Nerve's hold.
const ASSERTION_NAME: &str = "Nerve: agents are working";
/// `kIOPMAssertionLevelOn`.
const LEVEL_ON: u32 = 255;
/// `kIOReturnSuccess`.
const SUCCESS: i32 = 0;

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPMAssertionCreateWithName(
        assertion_type: *const c_void,
        level: u32,
        name: *const c_void,
        id: *mut u32,
    ) -> i32;
    fn IOPMAssertionRelease(id: u32) -> i32;
}

/// One held assertion; dropping it lets the Mac sleep again.
pub(super) struct Assertion(u32);

impl Assertion {
    pub(super) fn take() -> Result<Self, i32> {
        let kind: Retained<NSString> = NSString::from_str(ASSERTION_TYPE);
        let name: Retained<NSString> = NSString::from_str(ASSERTION_NAME);
        let mut id = 0;
        // SAFETY: `NSString` is toll-free bridged to `CFStringRef`; both
        // strings outlive the call, and `id` is a valid out pointer.
        let status = unsafe {
            IOPMAssertionCreateWithName(
                Retained::as_ptr(&kind).cast(),
                LEVEL_ON,
                Retained::as_ptr(&name).cast(),
                &mut id,
            )
        };
        if status == SUCCESS {
            Ok(Self(id))
        } else {
            Err(status)
        }
    }
}

impl Drop for Assertion {
    fn drop(&mut self) {
        // SAFETY: the id came from a successful create and is released once.
        let status = unsafe { IOPMAssertionRelease(self.0) };
        if status != SUCCESS {
            tracing::warn!(status, "cannot release the keep-awake assertion");
        }
    }
}
