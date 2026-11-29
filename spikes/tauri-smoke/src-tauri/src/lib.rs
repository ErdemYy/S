//! S — Phase 00 Tauri smoke test.
//! Purpose: verify the Windows native toolchain (MSVC + WebView2 + Tauri 2) and
//! the IPC boundary pattern. This is NOT product code.

use serde::Serialize;

const MAX_NAME_LEN: usize = 64;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmokePong {
    message: String,
    tauri_version: &'static str,
    target_os: &'static str,
    target_arch: &'static str,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmokeError {
    code: &'static str,
}

/// Validates IPC input on the Rust side (the frontend is untrusted).
pub fn validate_name(name: &str) -> Result<&str, SmokeError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > MAX_NAME_LEN {
        return Err(SmokeError { code: "INVALID_INPUT" });
    }
    if trimmed.chars().any(char::is_control) {
        return Err(SmokeError { code: "INVALID_INPUT" });
    }
    Ok(trimmed)
}

#[tauri::command]
fn smoke_ping(name: String) -> Result<SmokePong, SmokeError> {
    let name = validate_name(&name)?;
    Ok(SmokePong {
        message: format!("S native core reachable: {name}"),
        tauri_version: tauri::VERSION,
        target_os: std::env::consts::OS,
        target_arch: std::env::consts::ARCH,
    })
}

const MAX_REPORT_LEN: usize = 4096;

/// Lets the frontend report the IPC round-trip outcome back to the native side
/// so an automated harness can verify it. Writes only when the harness sets
/// S_SMOKE_REPORT to a file path; otherwise it is a no-op.
#[tauri::command]
fn smoke_report(report: String) -> Result<(), SmokeError> {
    if report.len() > MAX_REPORT_LEN {
        return Err(SmokeError { code: "INVALID_INPUT" });
    }
    if let Some(path) = std::env::var_os("S_SMOKE_REPORT") {
        std::fs::write(path, report).map_err(|_| SmokeError { code: "INTERNAL" })?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![smoke_ping, smoke_report])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_name() {
        assert_eq!(validate_name("  Ada ").unwrap(), "Ada");
        assert_eq!(validate_name("Çağrı İşık").unwrap(), "Çağrı İşık");
    }

    #[test]
    fn rejects_empty_long_and_control() {
        assert!(validate_name("").is_err());
        assert!(validate_name("   ").is_err());
        assert!(validate_name(&"a".repeat(65)).is_err());
        assert!(validate_name("a\u{0007}b").is_err());
    }

    #[test]
    fn report_rejects_oversize_input() {
        assert!(smoke_report("x".repeat(MAX_REPORT_LEN + 1)).is_err());
    }

    #[test]
    fn ping_returns_platform_info() {
        let pong = smoke_ping("test".into()).unwrap();
        assert_eq!(pong.target_os, "windows");
        assert!(!pong.tauri_version.is_empty());
    }
}
