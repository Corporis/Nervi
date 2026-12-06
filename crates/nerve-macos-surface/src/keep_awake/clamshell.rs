//! Whether the lid is shut.

use std::ffi::{c_char, c_void};

use objc2::rc::Retained;
use objc2_foundation::{NSNumber, NSString};

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const c_void,
        allocator: *const c_void,
        options: u32,
    ) -> *const c_void;
    fn IOObjectRelease(object: u32) -> i32;
}

/// Whether the lid is shut, as the power manager's root domain reports it.
pub(super) fn closed() -> bool {
    // SAFETY: `IOServiceMatching` returns a dictionary that
    // `IOServiceGetMatchingService` consumes; port 0 is the default main
    // port; the service is released once below.
    let service =
        unsafe { IOServiceGetMatchingService(0, IOServiceMatching(c"IOPMrootDomain".as_ptr())) };
    if service == 0 {
        return false;
    }
    let key = NSString::from_str("AppleClamshellState");
    // SAFETY: a Create function on a live entry; `NSString` is toll-free
    // bridged to `CFStringRef`; the result is a +1 `CFBooleanRef`, bridged to
    // `NSNumber`, which `from_raw` takes over.
    let state: Option<Retained<NSNumber>> = unsafe {
        let value = IORegistryEntryCreateCFProperty(
            service,
            Retained::as_ptr(&key).cast(),
            std::ptr::null(),
            0,
        );
        IOObjectRelease(service);
        Retained::from_raw(value.cast_mut().cast())
    };
    state.is_some_and(|state| state.boolValue())
}

#[cfg(test)]
mod tests {
    /// The real registry reading, which a desktop Mac answers with no lid.
    #[test]
    fn the_lid_reads_without_fault() {
        let _ = super::closed();
        let _ = super::closed();
    }
}
