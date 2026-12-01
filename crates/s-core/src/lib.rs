//! s-core — layer 0 (MODULE_CATALOG §1). Shared types only; this crate performs no I/O.
pub mod availability;
pub mod error;
pub mod metric;
pub mod prefs;
pub mod text;

pub use availability::Availability;
pub use error::{ErrorCode, SError};
pub use metric::{Metric, MetricStatus, Quality, Source, Unit};
