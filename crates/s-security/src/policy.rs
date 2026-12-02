//! Data-source permission policy (Phase 03 basic Permission Center). Every system source S reads is listed
//! here with its access level (all READ_ONLY), whether the user can switch it off, and i18n keys for "what" and
//! "why". The engine asks `allowed()` before every collection, so a switched-off source is never touched.
use s_core::prefs::SystemPrefs;
use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DataSource {
    /// CPU, memory, disk capacity/activity, network counters, GPU via DXGI/PDH (core telemetry)
    Hardware,
    /// NVIDIA driver library for temperature/power/clocks
    GpuVendor,
    Processes,
    Services,
    Ports,
    Docker,
    Wsl,
    /// downsampled history in S's own database
    History,
    /// Phase 04: folders the user granted in Projects (consent is per folder: added / removed there)
    ProjectFolders,
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: DataSource,
    /// always "READ_ONLY" in Phase 03
    pub access: String,
    pub enabled: bool,
    pub can_disable: bool,
    /// i18n keys
    pub what_key: String,
    pub why_key: String,
    /// Windows mechanisms used (technical, shown verbatim)
    pub mechanisms: Vec<String>,
}

pub fn allowed(src: DataSource, p: &SystemPrefs) -> bool {
    // per-folder consent, independent of the system telemetry master switch
    if src == DataSource::ProjectFolders {
        return true;
    }
    if !p.enabled {
        return false;
    }
    match src {
        DataSource::Hardware => true,
        DataSource::GpuVendor => p.gpu_vendor,
        DataSource::Processes => p.processes,
        DataSource::Services => p.services,
        DataSource::Ports => p.ports,
        DataSource::Docker => p.docker,
        DataSource::Wsl => p.wsl,
        DataSource::History => p.history,
        DataSource::ProjectFolders => true,
    }
}

pub fn sources(p: &SystemPrefs) -> Vec<SourceInfo> {
    let mk = |id, can_disable, key: &str, mech: &[&str]| SourceInfo {
        id,
        access: "READ_ONLY".into(),
        enabled: allowed(id, p),
        can_disable,
        what_key: format!("perm.src.{key}.what"),
        why_key: format!("perm.src.{key}.why"),
        mechanisms: mech.iter().map(|s| (*s).to_owned()).collect(),
    };
    vec![
        mk(
            DataSource::Hardware,
            true,
            "hardware",
            &[
                "PDH",
                "GlobalMemoryStatusEx",
                "GetPerformanceInfo",
                "DXGI",
                "SMBIOS",
                "IP Helper (GetIfTable2)",
                "Storage IOCTL (no read access)",
            ],
        ),
        mk(
            DataSource::GpuVendor,
            true,
            "gpuVendor",
            &["NVML (System32\\nvml.dll, driver-installed)"],
        ),
        mk(
            DataSource::Processes,
            true,
            "processes",
            &[
                "NtQuerySystemInformation",
                "QueryFullProcessImageNameW (limited query)",
            ],
        ),
        mk(
            DataSource::Services,
            true,
            "services",
            &[
                "Service Control Manager (enumerate only)",
                "Registry (read)",
            ],
        ),
        mk(
            DataSource::Ports,
            true,
            "ports",
            &["GetExtendedTcpTable", "GetExtendedUdpTable"],
        ),
        mk(
            DataSource::Docker,
            true,
            "docker",
            &["Docker Engine API over the local named pipe (GET only)"],
        ),
        mk(
            DataSource::Wsl,
            true,
            "wsl",
            &[
                "Registry (Lxss, read)",
                "SafeCommand: wsl.exe --list --running --quiet",
            ],
        ),
        mk(
            DataSource::History,
            true,
            "history",
            &["S database (metric_history)"],
        ),
        mk(
            DataSource::ProjectFolders,
            false,
            "projectFolders",
            &[
                "Folders chosen in the Windows folder dialog (IFileOpenDialog)",
                "File metadata + bounded manifest/README reads (no writes)",
                "git.exe status / log -1 (fixed arguments, no fetch)",
                "Launch: typed tool list (folder, terminal, IDEs, AI CLIs)",
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use s_core::prefs;

    #[test]
    fn master_switch_and_per_source_switches() {
        let mut st = prefs::default_state();
        let p = prefs::system(&st);
        assert!(allowed(DataSource::Docker, &p));
        st["prefs"]["system"]["sources"]["docker"] = serde_json::json!(false);
        let p = prefs::system(&st);
        assert!(!allowed(DataSource::Docker, &p));
        assert!(allowed(DataSource::Processes, &p));
        st["prefs"]["system"]["enabled"] = serde_json::json!(false);
        let p = prefs::system(&st);
        for s in sources(&p) {
            assert_eq!(s.access, "READ_ONLY");
            if s.id == DataSource::ProjectFolders {
                // consent is per granted folder (Projects), not the system telemetry switch
                assert!(s.enabled && !s.can_disable);
                continue;
            }
            assert!(!s.enabled, "{:?} must be off when telemetry is off", s.id);
        }
    }
}
