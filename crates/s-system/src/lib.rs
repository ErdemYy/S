//! s-system — layer 3 (MODULE_CATALOG §1). Native, read-only system telemetry for S.
//! - `model`: IPC contracts (tauri-specta → TypeScript)
//! - `calc`: pure measurement math
//! - `win`: Windows collectors (PDH, Win32, NtQuery, IP Helper, SCM, DXGI, NVML, SMBIOS, IOCTL, Docker pipe, WSL)
//! - `sampler`: the single adaptive sampler and subscription fan-out
//! - `history`: memory ring + downsampled SQLite history
//! - `health`: rule-based alerts and insights
//!
//! Phase 03 boundary: nothing here terminates processes, changes services, starts Docker/WSL, writes to
//! disks other than S's own database, or needs administrator rights.
pub mod calc;
pub mod docker;
pub mod health;
pub mod history;
pub mod model;
pub mod sampler;
pub mod win;

