//! Domain models, configuration, clock abstractions, and typed errors for LogForge-SIEM.

pub mod clock;
pub mod config;
pub mod domain;
pub mod error;

pub use clock::{Clock, FixedClock, SystemClock};
pub use config::{AppConfig, DropPolicy, ThemeChoice};
pub use domain::*;
pub use error::{LogforgeError, Result};
