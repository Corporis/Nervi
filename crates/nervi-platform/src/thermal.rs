//! Windows reports passive cooling when it limits performance to reduce heat.
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, PO_TZ_PASSIVE, SYSTEM_POWER_INFORMATION, SystemPowerInformation,
};

/// Whether the OS is throttling for cooling. Some machines have no thermal zone.
#[allow(unsafe_code)]
pub fn passive_cooling() -> bool {
    let mut info = SYSTEM_POWER_INFORMATION::default();
    // SAFETY: this read-only query takes no input and fills the indicated structure.
    let status = unsafe {
        CallNtPowerInformation(
            SystemPowerInformation,
            std::ptr::null(),
            0,
            std::ptr::from_mut(&mut info).cast(),
            size_of::<SYSTEM_POWER_INFORMATION>() as u32,
        )
    };
    status >= 0 && info.CoolingMode == PO_TZ_PASSIVE
}
