//! What the Mac's battery and temperature allow: below
//! [`LOW_BATTERY_PERCENT`] on battery, or once macOS calls the Mac seriously
//! hot, Nerve lets it sleep whatever its agents are doing.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_foundation::{
    NSArray, NSDictionary, NSNumber, NSProcessInfo, NSProcessInfoThermalState, NSString,
};

/// At or below this charge, on battery, the Mac sleeps as usual.
pub(crate) const LOW_BATTERY_PERCENT: i64 = 20;

/// `kIOPSBatteryPowerValue`.
const BATTERY_POWER: &str = "Battery Power";
/// `kIOPSCurrentCapacityKey` and `kIOPSMaxCapacityKey`.
const CURRENT_CAPACITY: &str = "Current Capacity";
const MAX_CAPACITY: &str = "Max Capacity";

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSCopyPowerSourcesList(blob: *const c_void) -> *const c_void;
    fn IOPSGetPowerSourceDescription(blob: *const c_void, source: *const c_void) -> *const c_void;
    fn IOPSGetProvidingPowerSourceType(blob: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

/// The battery and temperature at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Power {
    /// The charge in percent while running on battery; `None` on power.
    pub(crate) battery: Option<i64>,
    /// macOS reports a serious or critical thermal state.
    pub(crate) hot: bool,
}

impl Power {
    pub(crate) fn now() -> Self {
        let state = NSProcessInfo::processInfo().thermalState();
        Self {
            battery: battery_percent(),
            hot: state.0 >= NSProcessInfoThermalState::Serious.0,
        }
    }

    /// On battery at or below the floor.
    pub(crate) fn low_battery(self) -> bool {
        self.battery
            .is_some_and(|percent| percent <= LOW_BATTERY_PERCENT)
    }
}

/// The internal battery's charge while it powers the Mac, else `None`.
fn battery_percent() -> Option<i64> {
    // SAFETY: a Copy function; the blob is released below.
    let blob = unsafe { IOPSCopyPowerSourcesInfo() };
    if blob.is_null() {
        return None;
    }
    let percent = on_battery(blob).then(|| charge(blob)).flatten();
    // SAFETY: `blob` came from a Copy function and is released once.
    unsafe { CFRelease(blob) };
    percent
}

fn on_battery(blob: *const c_void) -> bool {
    // SAFETY: a Get function on a live blob; the string is borrowed and
    // `NSString` is toll-free bridged to `CFStringRef`.
    let kind = unsafe { IOPSGetProvidingPowerSourceType(blob) };
    !kind.is_null() && unsafe { &*kind.cast::<NSString>() }.to_string() == BATTERY_POWER
}

fn charge(blob: *const c_void) -> Option<i64> {
    // SAFETY: a Copy function on a live blob; `CFArrayRef` is toll-free
    // bridged to `NSArray`, and `from_raw` takes over the +1 reference.
    let list: Retained<NSArray> =
        unsafe { Retained::from_raw(IOPSCopyPowerSourcesList(blob).cast_mut().cast())? };
    (0..list.count()).find_map(|index| {
        let source = list.objectAtIndex(index);
        // SAFETY: a Get function; the dictionary is borrowed from `blob`,
        // which outlives this call, and `CFDictionaryRef` is toll-free
        // bridged to `NSDictionary`.
        let description = unsafe {
            IOPSGetPowerSourceDescription(blob, Retained::as_ptr(&source).cast())
                .cast::<NSDictionary<NSString, NSNumber>>()
                .as_ref()?
        };
        let value = |key: &str| {
            description
                .objectForKey(&NSString::from_str(key))
                .map(|number| number.integerValue() as i64)
        };
        percent(value(CURRENT_CAPACITY)?, value(MAX_CAPACITY)?)
    })
}

fn percent(current: i64, max: i64) -> Option<i64> {
    (max > 0).then(|| current * 100 / max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_low_battery_that_powers_the_mac_counts() {
        assert!(
            Power {
                battery: Some(20),
                hot: false
            }
            .low_battery()
        );
        assert!(
            !Power {
                battery: Some(21),
                hot: false
            }
            .low_battery()
        );
        assert!(
            !Power {
                battery: None,
                hot: false
            }
            .low_battery(),
            "on power"
        );
        assert_eq!(percent(50, 200), Some(25));
        assert_eq!(percent(50, 0), None);
    }

    /// The real IOKit reading: it must come back, on a desktop as `None`.
    #[test]
    fn this_macs_power_reads_without_fault() {
        let power = Power::now();
        assert!(
            power
                .battery
                .is_none_or(|percent| (0..=100).contains(&percent))
        );
    }
}
