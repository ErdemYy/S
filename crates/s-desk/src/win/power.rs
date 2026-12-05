//! Battery and power source as Windows reports them (`GetSystemPowerStatus`). Called when Windows broadcasts a
//! power change, never on a timer. A desktop without a battery reports `present: false`.
use crate::model::Battery;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

pub fn battery() -> Battery {
    let mut s = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut s) }.is_err() {
        return Battery {
            present: false,
            percent: None,
            ac: None,
            charging: false,
            seconds_left: None,
            saver: false,
        };
    }
    from_status(
        s.ACLineStatus,
        s.BatteryFlag,
        s.BatteryLifePercent,
        s.SystemStatusFlag,
        s.BatteryLifeTime,
    )
}

/// Pure mapping (unit-tested): 255 / u32::MAX mean "unknown" in the Win32 structure.
pub fn from_status(ac: u8, flag: u8, pct: u8, sys: u8, life: u32) -> Battery {
    let present = flag != 128 && flag != 255;
    Battery {
        present,
        percent: (present && pct <= 100).then_some(pct as u32),
        ac: match ac {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        },
        charging: present && flag & 8 != 0,
        seconds_left: (present && ac == 0 && life != u32::MAX).then_some(life),
        saver: sys & 1 != 0,
    }
}

#[cfg(test)]
mod tests {
    use super::from_status;

    #[test]
    fn power_mapping() {
        let desktop = from_status(1, 128, 255, 0, u32::MAX);
        assert!(!desktop.present && desktop.percent.is_none() && desktop.ac == Some(true));
        let charging = from_status(1, 8 | 2, 55, 0, u32::MAX);
        assert_eq!(
            (charging.present, charging.percent, charging.charging),
            (true, Some(55), true)
        );
        assert_eq!(charging.seconds_left, None);
        let on_battery = from_status(0, 1, 80, 1, 7200);
        assert_eq!(
            (on_battery.ac, on_battery.seconds_left, on_battery.saver),
            (Some(false), Some(7200), true)
        );
        let unknown = from_status(255, 255, 255, 0, u32::MAX);
        assert!(!unknown.present && unknown.ac.is_none());
        assert_eq!(from_status(0, 1, 200, 0, u32::MAX).percent, None);
    }
}
