//! Measured-value contract (Phase 03, ADR-0007). Every live number S shows travels as a `Metric`: value, unit,
//! sample time, source, status, sampling interval, quality and — when there is no value — a reason key.
//! Invariant: `value` is `Some` only for `Available` and `Stale`. A missing value is never sent as 0.
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MetricStatus {
    /// fresh value from the named source
    Available,
    /// a rate/percentage needs a second sample; no value yet
    WarmingUp,
    /// last good value is older than its interval allows (source failed or sampling paused)
    Stale,
    /// this computer / driver does not offer the value through any safe source
    Unsupported,
    /// Windows refused access without elevation (S never asks for admin rights)
    PermissionDenied,
    /// source exists but cannot be read right now (or the user turned it off)
    Unavailable,
    /// the source returned an error
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Unit {
    Percent,
    Bytes,
    BytesPerSec,
    BitsPerSec,
    Mhz,
    Celsius,
    Watts,
    Milliseconds,
    Seconds,
    Count,
}

/// Where a value came from. Shown in the technical detail panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// Performance Data Helper counters (English counter paths)
    Pdh,
    /// documented Win32 call (GlobalMemoryStatusEx, GetPerformanceInfo, GetTickCount64 …)
    Win32,
    /// NtQuerySystemInformation(SystemProcessInformation)
    NtQuery,
    /// SMBIOS firmware table (GetSystemFirmwareTable)
    Smbios,
    Registry,
    Dxgi,
    /// NVIDIA Management Library from the installed driver (System32)
    Nvml,
    IpHelper,
    /// storage IOCTL on a device handle opened without read/write access
    Ioctl,
    /// Service Control Manager
    Scm,
    DockerApi,
    Wsl,
    /// computed by S from other values
    Derived,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Quality {
    /// read directly from the source
    Measured,
    /// computed from counter deltas or other measured values
    Derived,
    /// approximation (documented in the detail panel)
    Estimated,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub value: Option<f64>,
    pub unit: Unit,
    /// unix epoch milliseconds of the sample (0 = never sampled)
    pub at: f64,
    pub source: Source,
    pub status: MetricStatus,
    pub interval_ms: u32,
    pub quality: Quality,
    /// i18n key explaining a missing/limited value; never raw OS error text or a path
    pub reason: Option<String>,
}

impl Metric {
    pub fn ok(
        value: f64,
        unit: Unit,
        source: Source,
        quality: Quality,
        at: f64,
        interval_ms: u32,
    ) -> Self {
        if !value.is_finite() {
            return Self::missing(MetricStatus::Error, unit, source, "sys.reason.notFinite");
        }
        Self {
            value: Some(value),
            unit,
            at,
            source,
            status: MetricStatus::Available,
            interval_ms,
            quality,
            reason: None,
        }
    }
    pub fn missing(status: MetricStatus, unit: Unit, source: Source, reason: &str) -> Self {
        debug_assert!(!matches!(
            status,
            MetricStatus::Available | MetricStatus::Stale
        ));
        Self {
            value: None,
            unit,
            at: 0.0,
            source,
            status,
            interval_ms: 0,
            quality: Quality::None,
            reason: Some(reason.to_owned()),
        }
    }
    pub fn warming(unit: Unit, source: Source) -> Self {
        Self::missing(
            MetricStatus::WarmingUp,
            unit,
            source,
            "sys.reason.warmingUp",
        )
    }
    /// Keep the last value but mark it stale (the source failed this round or sampling is paused).
    pub fn into_stale(mut self, reason: &str) -> Self {
        if self.value.is_some() {
            self.status = MetricStatus::Stale;
            self.reason = Some(reason.to_owned());
        }
        self
    }
    /// Mark stale when older than `max_age_ms` at `now`.
    pub fn aged(self, now: f64, max_age_ms: f64) -> Self {
        if self.status == MetricStatus::Available && now - self.at > max_age_ms {
            self.into_stale("sys.reason.stale")
        } else {
            self
        }
    }
    pub fn is_available(&self) -> bool {
        self.status == MetricStatus::Available
    }
}

#[cfg(test)]
mod tests {
    use crate::metric::{Metric, MetricStatus, Quality, Source, Unit};

    #[test]
    fn missing_values_never_carry_a_number() {
        for st in [
            MetricStatus::WarmingUp,
            MetricStatus::Unsupported,
            MetricStatus::PermissionDenied,
            MetricStatus::Unavailable,
            MetricStatus::Error,
        ] {
            let m = Metric::missing(st, Unit::Celsius, Source::None, "x");
            assert_eq!(m.value, None);
            assert!(m.reason.is_some());
        }
        // a real zero stays a real zero
        let z = Metric::ok(
            0.0,
            Unit::Percent,
            Source::Pdh,
            Quality::Measured,
            1.0,
            1000,
        );
        assert_eq!((z.value, z.status), (Some(0.0), MetricStatus::Available));
        // NaN / inf are errors, not numbers
        assert_eq!(
            Metric::ok(
                f64::NAN,
                Unit::Percent,
                Source::Pdh,
                Quality::Measured,
                1.0,
                1000
            )
            .value,
            None
        );
    }

    #[test]
    fn stale_keeps_value_and_ageing_works() {
        let m = Metric::ok(
            42.0,
            Unit::Percent,
            Source::Pdh,
            Quality::Measured,
            1000.0,
            1000,
        );
        assert_eq!(
            m.clone().aged(1500.0, 3000.0).status,
            MetricStatus::Available
        );
        let s = m.aged(10_000.0, 3000.0);
        assert_eq!((s.status, s.value), (MetricStatus::Stale, Some(42.0)));
        // a missing value cannot become stale
        assert_eq!(
            Metric::warming(Unit::Percent, Source::Pdh)
                .into_stale("r")
                .status,
            MetricStatus::WarmingUp
        );
    }

    #[test]
    fn serialises_with_screaming_status() {
        let j = serde_json::to_value(Metric::warming(Unit::BytesPerSec, Source::IpHelper)).unwrap();
        assert_eq!(j["status"], "WARMING_UP");
        assert_eq!(j["unit"], "bytesPerSec");
        assert!(j["value"].is_null());
    }
}
