use windows::System::Power::{BatteryStatus, PowerManager};
pub(crate) const LOW_BATTERY_PERCENT: i64 = 20;
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Power {
    pub(crate) battery: Option<i64>,
    pub(crate) hot: bool,
}
impl Power {
    pub(crate) fn now() -> Self {
        let battery = (PowerManager::BatteryStatus().ok() == Some(BatteryStatus::Discharging))
            .then(|| PowerManager::RemainingChargePercent().ok())
            .flatten()
            .filter(|n| (0..=100).contains(n))
            .map(i64::from);
        Self {
            battery,
            hot: nervi_platform::thermal::passive_cooling(),
        }
    }
    pub(crate) fn low_battery(self) -> bool {
        self.battery.is_some_and(|p| p <= LOW_BATTERY_PERCENT)
    }
}
