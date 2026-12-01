//! WSL, READ_ONLY. Distributions and versions come from the user's registry (Lxss); which ones are running
//! comes from the SafeCommand `wsl.exe --list --running --quiet`, run only while the WSL view is open.
//! S never starts, stops, updates or removes a distribution and offers no way to run commands inside one.
use crate::model::{Distro, WslFrame};
use s_core::MetricStatus;
use s_security::command::SafeCommand;
use s_security::command::decode_console;

pub fn registry() -> (Vec<Distro>, bool) {
    let Ok(root) =
        windows_registry::CURRENT_USER.open(r"Software\Microsoft\Windows\CurrentVersion\Lxss")
    else {
        return (vec![], false);
    };
    let default = root
        .get_string("DefaultDistribution")
        .ok()
        .map(|s| s.to_lowercase());
    let mut out = Vec::new();
    if let Ok(keys) = root.keys() {
        for k in keys {
            let Ok(sub) = root.open(&k) else { continue };
            let Ok(name) = sub.get_string("DistributionName") else {
                continue;
            };
            out.push(Distro {
                name,
                version: sub.get_u32("Version").ok(),
                default: default.as_deref() == Some(&k.to_lowercase()),
                running: None,
            });
        }
    }
    out.sort_by(|a, b| {
        b.default
            .cmp(&a.default)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    (out, true)
}

pub fn parse_running(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.trim().trim_matches('\0').to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

pub fn sample(now: f64, query_running: bool) -> WslFrame {
    let installed = SafeCommand::WslListRunning.resolve().is_some();
    let (mut distros, has_key) = registry();
    if !installed && !has_key {
        return WslFrame {
            state: "notInstalled".into(),
            reason: Some("sys.reason.wslNotInstalled".into()),
            at: now,
            distros,
            running_status: MetricStatus::Unsupported,
        };
    }
    let mut running_status = MetricStatus::Unavailable;
    if query_running && !distros.is_empty() {
        match SafeCommand::WslListRunning.run() {
            Ok(out) => {
                let names = parse_running(&decode_console(&out.stdout));
                // only exact registry names count; any other output (e.g. a localized "no running
                // distributions" message) matches nothing, which correctly means "none running"
                for d in &mut distros {
                    d.running = Some(names.iter().any(|n| n.eq_ignore_ascii_case(&d.name)));
                }
                running_status = MetricStatus::Available;
            }
            Err(s_security::command::CmdError::Timeout) => running_status = MetricStatus::Error,
            Err(_) => running_status = MetricStatus::Unavailable,
        }
    }
    WslFrame {
        state: "available".into(),
        reason: None,
        at: now,
        distros,
        running_status,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_list_parsing() {
        assert_eq!(
            parse_running("Ubuntu\r\ndocker-desktop\r\n\r\n"),
            vec!["Ubuntu", "docker-desktop"]
        );
        assert!(parse_running("").is_empty());
    }
}
